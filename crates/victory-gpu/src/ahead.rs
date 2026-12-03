//! Buffers of 64 KiB made ahead of the title's need for them.
//!
//! Every title buffer gets a host copy rounded up to 64 KiB, and with
//! `VICTORY_CARD_BUFFERS` a second copy in card memory. Making one pair on the
//! critical frame thread costs ~0.8 ms (two committed resources + MakeResident),
//! causing multi-second stalls at scene start and 3-4 FPS drops while walking
//! into new areas.
//!
//! A low-priority background thread pre-allocates 64 KiB buffers once the first
//! title buffer copy is created (`VICTORY_BUFFERS_AHEAD=<n>`: initial lot; `0`
//! disables). On 16 GB laptops (`residency::very_low_ram()`), defaults are
//! scaled conservatively (512 initial / 256 kept = 16-32 MiB) and the thread
//! pauses and trims immediately under host memory or VRAM pressure.
//!
//! Ported from trustno1-coder/VIctory-NVIDIA (`ahead.rs`, GPL-3.0).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

/// The size of the buffers made ahead: what a title buffer of up to 64 KiB is rounded to.
pub(crate) const SIZE: u64 = 1 << 16;

/// Kept in store once the first lot is made (`VICTORY_BUFFERS_KEPT=<n>`;
/// 256 on <= 20 GiB RAM hosts, 1024 otherwise, at most 16384).
fn kept() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let default = if crate::residency::very_low_ram() { 256 } else { 1024 };
        std::env::var("VICTORY_BUFFERS_KEPT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(default)
            .min(16384)
    })
}

/// Share of the card's VRAM budget (hundredths) under which the background
/// store keeps making device-local buffers (`VICTORY_AHEAD_CARD_PCT`; 70 default).
fn card_pct() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("VICTORY_AHEAD_CARD_PCT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(70)
            .clamp(10, 97)
    })
}

struct Shared(ID3D12Resource, usize);
// SAFETY: D3D12 resources are free-threaded; the mapping lives as long as the resource.
unsafe impl Send for Shared {}

struct Card(ID3D12Resource);
// SAFETY: D3D12 resources are free-threaded.
unsafe impl Send for Card {}

static SHARED: Mutex<Vec<Shared>> = Mutex::new(Vec::new());
static CARD: Mutex<Vec<Card>> = Mutex::new(Vec::new());
static CARD_WANTED: AtomicBool = AtomicBool::new(false);
static TAKEN: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

fn first() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let default = if crate::residency::very_low_ram() { 512 } else { 4096 };
        std::env::var("VICTORY_BUFFERS_AHEAD")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(default)
            .min(16384)
    })
}

/// Starts the background pre-allocation thread once. Not called during
/// `victory warm` or short-lived tools (only when title buffer copies begin).
pub(crate) fn start() {
    if first() == 0 {
        return;
    }
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if std::thread::Builder::new().name("victory-ahead".into()).spawn(fill).is_err() {
            tracing::warn!("no thread for buffers made ahead: each buffer is made on demand");
        }
    });
}

/// Marks that title buffers use device-local copies too and starts the worker.
pub(crate) fn want_card() {
    CARD_WANTED.store(true, Ordering::Relaxed);
    start();
}

/// Takes a pre-allocated 64 KiB CPU-mapped shared buffer if one is ready.
pub(crate) fn shared() -> Option<(ID3D12Resource, *mut u8)> {
    if first() == 0 {
        return None;
    }
    let made = SHARED.lock().unwrap_or_else(|e| e.into_inner()).pop()?;
    TAKEN[0].fetch_add(1, Ordering::Relaxed);
    Some((made.0, made.1 as *mut u8))
}

/// Takes a pre-allocated 64 KiB device-local UAV buffer if ready (marks card wanted).
pub(crate) fn card() -> Option<ID3D12Resource> {
    if first() == 0 {
        return None;
    }
    CARD_WANTED.store(true, Ordering::Relaxed);
    let made = CARD.lock().unwrap_or_else(|e| e.into_inner()).pop()?;
    TAKEN[1].fetch_add(1, Ordering::Relaxed);
    Some(made.0)
}

/// Takes a pre-allocated 64 KiB device-local UAV buffer only if `want_card()`
/// has already been called. Never spawns the worker thread.
pub(crate) fn card_if_ready() -> Option<ID3D12Resource> {
    if first() == 0 || !CARD_WANTED.load(Ordering::Relaxed) {
        return None;
    }
    let made = CARD.lock().unwrap_or_else(|e| e.into_inner()).pop()?;
    TAKEN[1].fetch_add(1, Ordering::Relaxed);
    Some(made.0)
}

fn card_keep_floor() -> Option<usize> {
    static N: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let n = std::env::var("VICTORY_AHEAD_CARD_KEEP")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok());
        if let Some(n) = n {
            tracing::info!(floor = n, "ahead card buffer store adapts to demand (VICTORY_AHEAD_CARD_KEEP)");
        }
        n
    })
}

const RATE_SECONDS: usize = 8;

fn card_keep(floor: usize, taken: &[usize], most: usize) -> usize {
    let busiest = taken.iter().copied().max().unwrap_or(0);
    busiest.saturating_mul(2).max(floor).min(most.max(floor))
}

fn trim_idle<T>(pool: &Mutex<Vec<T>>, keep: usize) {
    let gone = {
        let mut pool = pool.lock().unwrap_or_else(|e| e.into_inner());
        let keep = keep.min(pool.len());
        pool.split_off(keep)
    };
    drop(gone);
}

const RETRY_DELAY: Duration = Duration::from_millis(50);

#[derive(Default)]
struct RetryGate(Option<Instant>);

impl RetryGate {
    fn ready(&self, needed: bool, now: Instant) -> bool {
        needed && self.0.is_none_or(|at| now >= at)
    }

    fn completed(&mut self, now: Instant, success: bool) {
        self.0 = if success { None } else { Some(now + RETRY_DELAY) };
    }
}

fn fill() {
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL,
        };
        let priority = if std::env::var_os("VICTORY_AHEAD_NORMAL").is_some_and(|v| v == "1") {
            THREAD_PRIORITY_NORMAL
        } else {
            THREAD_PRIORITY_BELOW_NORMAL
        };
        // SAFETY: setting this thread's own priority.
        unsafe { SetThreadPriority(GetCurrentThread(), priority) };
    }
    let mut waited = 0;
    let host = loop {
        if let Some(host) = crate::host::host() {
            break host;
        }
        waited += 1;
        if waited > 1200 {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let began = Instant::now();
    let mut want = first();
    let mut said = false;
    let mut shared_retry = RetryGate::default();
    let mut card_retry = RetryGate::default();
    let mut card_want = want;
    let mut taken_ring = std::collections::VecDeque::<usize>::with_capacity(RATE_SECONDS);
    let mut taken_before = 0usize;
    let mut looked = Instant::now();
    loop {
        if crate::residency::critical_commit() {
            trim_idle(&SHARED, 0);
            trim_idle(&CARD, 0);
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        if crate::residency::pressured() {
            // Stop filling under host memory pressure so 16 GB systems never
            // push commit over the limit; keep any already-made buffers small.
            trim_idle(&SHARED, 64);
            trim_idle(&CARD, 0);
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        if said
            && let Some(floor) = card_keep_floor()
            && looked.elapsed() >= Duration::from_secs(1)
        {
            looked = Instant::now();
            let taken = TAKEN[1].load(Ordering::Relaxed);
            if taken_ring.len() == RATE_SECONDS {
                taken_ring.pop_front();
            }
            taken_ring.push_back(taken.saturating_sub(taken_before));
            taken_before = taken;
            card_want = card_keep(floor, taken_ring.make_contiguous(), want);
            trim_idle(&CARD, card_want);
        } else if !said {
            card_want = want;
            taken_before = TAKEN[1].load(Ordering::Relaxed);
        }
        let shared_len = SHARED.lock().unwrap_or_else(|e| e.into_inner()).len();
        let card_len = CARD.lock().unwrap_or_else(|e| e.into_inner()).len();
        let card_wanted = CARD_WANTED.load(Ordering::Relaxed);
        let card_room = card_wanted
            && host
                .video_memory()
                .is_none_or(|[budget, used, ..]| used + SIZE <= budget / 100 * card_pct());
        if !card_room && card_len > 0 {
            trim_idle(&CARD, 0);
        }
        let more_shared = shared_len < want;
        let more_card = card_len < card_want && card_room;
        if !more_shared && !more_card {
            if !said && shared_len >= want && (card_len >= want || !card_room) {
                said = true;
                tracing::info!(
                    "buffers of 64 KiB made ahead (VICTORY_BUFFERS_AHEAD={}): {} CPU-mapped, {} on card, ready {:.1} s after start; \
                     taken meanwhile {} and {}; keeping {} going forward",
                    first(),
                    shared_len,
                    card_len,
                    began.elapsed().as_secs_f64(),
                    TAKEN[0].load(Ordering::Relaxed),
                    TAKEN[1].load(Ordering::Relaxed),
                    first().min(kept()),
                );
                want = first().min(kept());
                card_want = want;
            }
            std::thread::sleep(Duration::from_millis(if said { 20 } else { 50 }));
            continue;
        }
        let try_shared = shared_retry.ready(more_shared, Instant::now());
        if try_shared {
            let made = host.shared_buffer_now(SIZE);
            shared_retry.completed(Instant::now(), made.is_some());
            if let Some((buffer, data)) = made {
                SHARED.lock().unwrap_or_else(|e| e.into_inner()).push(Shared(buffer, data as usize));
            }
        }
        let try_card = card_retry.ready(more_card, Instant::now());
        if try_card {
            let made = host.uav_buffer_now(SIZE);
            card_retry.completed(Instant::now(), made.is_some());
            if let Some(buffer) = made {
                CARD.lock().unwrap_or_else(|e| e.into_inner()).push(Card(buffer));
            }
        }
        if !try_shared && !try_card {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_keep_bounds_by_floor_and_cap() {
        assert_eq!(card_keep(64, &[], 1024), 64);
        assert_eq!(card_keep(64, &[0, 0, 0], 1024), 64);
        assert_eq!(card_keep(64, &[10, 200, 35], 1024), 400);
        assert_eq!(card_keep(64, &[900], 1024), 1024);
        assert_eq!(card_keep(2048, &[900], 1024), 2048);
        assert_eq!(card_keep(0, &[usize::MAX], 1024), 1024);
    }

    #[test]
    fn trim_idle_releases_only_excess() {
        let pool = Mutex::new(vec![1, 2, 3, 4]);
        trim_idle(&pool, 2);
        assert_eq!(*pool.lock().unwrap(), vec![1, 2]);
        trim_idle(&pool, 0);
        assert!(pool.lock().unwrap().is_empty());
    }

    #[test]
    fn card_if_ready_stays_inert_without_starting_ahead_thread() {
        if !CARD_WANTED.load(Ordering::Relaxed) {
            assert!(card_if_ready().is_none());
            assert!(!CARD_WANTED.load(Ordering::Relaxed));
        }
    }

    #[test]
    fn retry_gate_rate_limits_failures_independently() {
        let start = Instant::now();
        let mut shared = RetryGate::default();
        let mut card = RetryGate::default();
        shared.completed(start, false);
        let before = start + RETRY_DELAY - Duration::from_millis(1);
        assert!(!shared.ready(true, before));
        assert!(card.ready(true, before));
        card.completed(before, true);
        assert!(shared.ready(true, start + RETRY_DELAY));
    }
}
