//! The card's time of a submission sent ahead, split (`VICTORY_GPU_SPLIT=1`,
//! release builds too): from its start to the end of its runs' lists (the
//! title's lists with what we record into them and their preludes), and
//! from there to its end (what follows them: the compare of shader writes,
//! ours alone). Three timestamps a submission, from lists made ahead; read
//! once the card has run it, and summed per frame for the frame line.
//!
//! The timeline (`stamps`) has a submission's start and end alone; with the
//! card some 84 ms of a 121 ms frame's chain (2026-11-30, RTX 3050 4 GB),
//! what of it is ours was not known.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::core::Interface;

use super::*;

/// Submissions in the ring; three stamps each.
const RING: usize = 1024;
const MARKS: usize = 3;

struct Split {
    lists: Vec<ID3D12CommandList>,
    back: usize,
    _kept: (ID3D12CommandAllocator, ID3D12QueryHeap, ID3D12Resource),
}

// SAFETY: free-threaded objects, and a mapping only read.
unsafe impl Send for Split {}
// SAFETY: as above.
unsafe impl Sync for Split {}

static SPLIT: OnceLock<Option<Split>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(0);
/// Submissions sent with stamps and not read yet: (fence value, ring place).
static PENDING: Mutex<VecDeque<(u64, usize)>> = Mutex::new(VecDeque::new());
/// Since the last line: card ticks in the runs' part, in the tail, and the
/// submissions read.
static SUMS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_GPU_SPLIT").is_some_and(|v| v == "1"))
}

/// The three lists of the next submission's stamps (ahead, after its runs,
/// behind), and its ring place.
pub(super) fn take(host: &Host) -> Option<(usize, [ID3D12CommandList; MARKS])> {
    if !on() {
        return None;
    }
    let split = SPLIT
        .get_or_init(|| match host.make_split() {
            Ok(split) => Some(split),
            Err(e) => {
                tracing::warn!(error = %e, "no lists for the card's split times (VICTORY_GPU_SPLIT)");
                None
            }
        })
        .as_ref()?;
    read(host);
    // A place still waited for is not taken again: the ring is behind.
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if pending.len() >= RING - 1 {
        return None;
    }
    drop(pending);
    let at = (NEXT.fetch_add(1, Ordering::Relaxed) as usize) % RING;
    let l = |i: usize| split.lists[at * MARKS + i].clone();
    Some((at, [l(0), l(1), l(2)]))
}

/// The submission at ring place `at` was sent, followed by `value` on the
/// host's fence.
pub(super) fn sent(at: usize, value: u64) {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).push_back((value, at));
}

/// Reads the stamps of the submissions the card has run.
fn read(host: &Host) {
    let Some(Some(split)) = SPLIT.get() else {
        return;
    };
    // SAFETY: a plain query.
    let done = unsafe { host.fence.GetCompletedValue() };
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    while let Some(&(value, at)) = pending.front() {
        if value > done {
            break;
        }
        pending.pop_front();
        // SAFETY: the mapping holds `RING * MARKS` tick counts; the card wrote
        // these when it ran the submission, which it has.
        let t = unsafe { std::slice::from_raw_parts((split.back as *const u64).add(at * MARKS), MARKS) };
        if t[0] != 0 && t[1] >= t[0] && t[2] >= t[1] {
            SUMS[0].fetch_add(t[1] - t[0], Ordering::Relaxed);
            SUMS[1].fetch_add(t[2] - t[1], Ordering::Relaxed);
            SUMS[2].fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// For the frame line: the card's time per frame in the two parts.
pub(super) fn line(host: &Host, frames: f64) {
    if !on() || frames <= 0.0 {
        return;
    }
    read(host);
    // SAFETY: a plain query.
    let frequency = unsafe { host.queue.GetTimestampFrequency() }.unwrap_or(0);
    if frequency == 0 {
        return;
    }
    let ms = |ticks: u64| ticks as f64 * 1000.0 / frequency as f64 / frames;
    let [runs, tail, n] = [0, 1, 2].map(|i| SUMS[i].swap(0, Ordering::Relaxed));
    tracing::info!(
        "the card's time per frame by part (VICTORY_GPU_SPLIT): {:.1} ms in the runs' lists (the title's with what we record \
         into them, and their preludes), {:.1} ms after them (ours: the compare of shader writes); {:.1} submissions read",
        ms(runs),
        ms(tail),
        n as f64 / frames,
    );
}

impl Host {
    fn make_split(&self) -> windows::core::Result<Split> {
        let count = RING * MARKS;
        let Some((buffer, back)) = self.shared_buffer(8 * count as u64) else {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_OUTOFMEMORY));
        };
        // SAFETY: plain object creation; a fresh mapping of that size.
        unsafe {
            std::ptr::write_bytes(back, 0, 8 * count);
            let mut heap: Option<ID3D12QueryHeap> = None;
            self.device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count as u32, NodeMask: 0 },
                &mut heap,
            )?;
            let heap = heap.ok_or_else(windows::core::Error::empty)?;
            let allocator: ID3D12CommandAllocator = self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let mut lists = Vec::with_capacity(count);
            for at in 0..count as u32 {
                let list: ID3D12GraphicsCommandList =
                    self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                list.EndQuery(&heap, D3D12_QUERY_TYPE_TIMESTAMP, at);
                list.ResolveQueryData(&heap, D3D12_QUERY_TYPE_TIMESTAMP, at, 1, &buffer, u64::from(at) * 8);
                list.Close()?;
                lists.push(list.cast()?);
            }
            Ok(Split { lists, back: back as usize, _kept: (allocator, heap, buffer) })
        }
    }
}
