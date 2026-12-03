//! Tiny buffers in the card's memory cut from shared ones
//! (`VICTORY_PACK_SMALL=1`; off by default).
//!
//! A committed D3D12 buffer takes whole 64 KiB blocks of VRAM
//! (`D3D12_DEFAULT_RESOURCE_PLACEMENT_ALIGNMENT`), whatever its width. The
//! "before" hashes of a title buffer's copy on the card (`crate::shadow`'s
//! `Card::before`: 16 bytes per 64 KiB piece, 48 bytes for a 64 KiB copy)
//! were each a committed buffer of their own (~3,200 buffers = ~200 MB of
//! VRAM for a few hundred KB of hashes). With `VICTORY_PACK_SMALL=1`, each
//! small hash table is sub-allocated as a power-of-two slot ([`LEAST`]..=[`MOST`])
//! inside a shared [`CHUNK`] (4 MiB) UAV buffer.
//!
//! Safety invariants:
//! - Chunks stay in `COMMON` (implicit UAV promotion per list, decay on
//!   submit); only unordered-access root views at the slot's GPU address and
//!   UAV barriers touch them.
//! - Slots never overlap ([`Slab`]), and every new owner hashes its full copy
//!   into the slot before any compare reads it.
//! - Dropped slots return via `crate::host::retire` only after in-flight
//!   submissions (+ `bury_lag`) have finished.
//!
//! Ported from trustno1-coder/VIctory-NVIDIA (`8f7f28a7`, GPL-3.0).

use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

/// Smallest slot size (256 B keeps every 16-byte hash aligned and isolated).
pub(crate) const LEAST: u64 = 256;
/// Largest packed slot (wider allocations take their own committed buffer).
pub(crate) const MOST: u64 = 32 << 10;
const CLASSES: usize = (MOST / LEAST).trailing_zeros() as usize + 1;
/// Backing chunk size in VRAM (4 MiB holds up to 16,384 smallest slots).
pub(crate) const CHUNK: u64 = 4 << 20;

/// Whether tiny card hash buffers are packed into shared 4 MiB chunks (`VICTORY_PACK_SMALL=1`).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_PACK_SMALL").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                chunk_mb = CHUNK >> 20,
                least = LEAST,
                most = MOST,
                "tiny card buffers (before-twin hashes) are packed into shared 4 MiB chunks (VICTORY_PACK_SMALL=1)"
            );
        }
        on
    })
}

pub(crate) fn class_of(bytes: u64) -> Option<usize> {
    if bytes == 0 || bytes > MOST {
        return None;
    }
    Some((bytes.max(LEAST).next_power_of_two() / LEAST).trailing_zeros() as usize)
}

pub(crate) const fn class_bytes(class: usize) -> u64 {
    LEAST << class
}

#[derive(Default)]
pub(crate) struct Slab {
    chunks: u32,
    bump: u64,
    free: [Vec<(u32, u64)>; CLASSES],
}

impl Slab {
    pub(crate) fn take(&mut self, class: usize) -> Option<(u32, u64)> {
        if let Some(slot) = self.free[class].pop() {
            return Some(slot);
        }
        if self.chunks == 0 {
            return None;
        }
        let size = class_bytes(class);
        let at = self.bump.next_multiple_of(size);
        if at + size > CHUNK {
            return None;
        }
        self.free_gap(self.bump, at);
        self.bump = at + size;
        Some((self.chunks - 1, at))
    }

    fn free_gap(&mut self, mut from: u64, to: u64) {
        while from < to {
            let mut class = CLASSES - 1;
            while class > 0 && (!from.is_multiple_of(class_bytes(class)) || from + class_bytes(class) > to) {
                class -= 1;
            }
            self.free[class].push((self.chunks - 1, from));
            from += class_bytes(class);
        }
    }

    pub(crate) fn grow(&mut self) -> u32 {
        if self.chunks > 0 {
            self.free_gap(self.bump, CHUNK);
        }
        self.chunks += 1;
        self.bump = 0;
        self.chunks - 1
    }

    pub(crate) fn give(&mut self, class: usize, slot: (u32, u64)) {
        self.free[class].push(slot);
    }

    #[cfg(test)]
    fn chunks(&self) -> u32 {
        self.chunks
    }
}

#[cfg(windows)]
#[derive(Default)]
struct Figures {
    slots: AtomicU64,
    asked: AtomicU64,
    taken: AtomicU64,
    chunks: AtomicU64,
}

#[cfg(windows)]
pub(crate) struct CardPack {
    name: &'static str,
    inner: Mutex<Inner>,
    figures: Figures,
}

#[cfg(windows)]
struct Inner {
    slab: Slab,
    chunks: Vec<(ID3D12Resource, u64)>,
}

/// Shared pack for card copy "before" hashes (`Card::before`).
#[cfg(windows)]
pub(crate) static BEFORE: CardPack = CardPack::new("before-twin");

#[cfg(windows)]
impl CardPack {
    const fn new(name: &'static str) -> CardPack {
        CardPack {
            name,
            inner: Mutex::new(Inner {
                slab: Slab { chunks: 0, bump: 0, free: [const { Vec::new() }; CLASSES] },
                chunks: Vec::new(),
            }),
            figures: Figures {
                slots: AtomicU64::new(0),
                asked: AtomicU64::new(0),
                taken: AtomicU64::new(0),
                chunks: AtomicU64::new(0),
            },
        }
    }

    pub(crate) fn take(&'static self, host: &crate::host::Host, bytes: u64) -> Option<Slot> {
        let class = class_of(bytes)?;
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (chunk, offset) = match inner.slab.take(class) {
            Some(slot) => slot,
            None => {
                let made = host.uav_buffer(CHUNK)?;
                crate::host::name(&made, || format!("{} slots (chunk of {} MiB)", self.name, CHUNK >> 20));
                // SAFETY: `made` is a live D3D12 buffer.
                let gpu = unsafe { made.GetGPUVirtualAddress() };
                inner.chunks.push((made, gpu));
                let n = inner.slab.grow();
                debug_assert_eq!(n as usize, inner.chunks.len() - 1);
                self.figures.chunks.fetch_add(1, Relaxed);
                inner.slab.take(class)?
            }
        };
        let (resource, base) = inner.chunks[chunk as usize].clone();
        drop(inner);
        let taken = class_bytes(class);
        self.figures.slots.fetch_add(1, Relaxed);
        self.figures.asked.fetch_add(bytes, Relaxed);
        self.figures.taken.fetch_add(taken, Relaxed);
        Some(Slot { resource, gpu: base + offset, chunk, offset, class: class as u8, asked: bytes, pack: self })
    }
}

#[cfg(windows)]
pub(crate) struct Slot {
    resource: ID3D12Resource,
    gpu: u64,
    chunk: u32,
    offset: u64,
    class: u8,
    asked: u64,
    pack: &'static CardPack,
}

#[cfg(windows)]
impl Slot {
    pub(crate) fn resource(&self) -> &ID3D12Resource {
        &self.resource
    }

    pub(crate) fn gpu(&self) -> u64 {
        self.gpu
    }

    pub(crate) fn bytes(&self) -> u64 {
        class_bytes(usize::from(self.class))
    }
}

#[cfg(windows)]
impl Drop for Slot {
    fn drop(&mut self) {
        crate::host::retire(Freed {
            pack: self.pack,
            chunk: self.chunk,
            offset: self.offset,
            class: self.class,
            asked: self.asked,
        });
    }
}

#[cfg(windows)]
struct Freed {
    pack: &'static CardPack,
    chunk: u32,
    offset: u64,
    class: u8,
    asked: u64,
}

#[cfg(windows)]
impl Drop for Freed {
    fn drop(&mut self) {
        let pack = self.pack;
        pack.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .slab
            .give(usize::from(self.class), (self.chunk, self.offset));
        let f = &pack.figures;
        let sub = |a: &AtomicU64, n: u64| {
            let _ = a.fetch_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(n)));
        };
        sub(&f.slots, 1);
        sub(&f.asked, self.asked);
        sub(&f.taken, class_bytes(usize::from(self.class)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_are_powers_of_two_from_the_least_to_the_most() {
        assert_eq!(CLASSES, 8);
        assert_eq!(class_of(0), None);
        assert_eq!(class_of(1), Some(0));
        assert_eq!(class_of(48), Some(0));
        assert_eq!(class_of(256), Some(0));
        assert_eq!(class_of(257), Some(1));
        assert_eq!(class_of(MOST), Some(CLASSES - 1));
        assert_eq!(class_of(MOST + 1), None);
        for c in 0..CLASSES {
            assert_eq!(class_of(class_bytes(c)), Some(c));
        }
        let hashes = |size: u64| (size / 65536 + 2) * 16;
        assert_eq!(class_of(hashes(64 << 10)), Some(0));
        assert_eq!(class_of(hashes(1 << 20)), Some(1));
        assert!(class_of(hashes(120 << 20)).is_some());
        assert!(class_of(hashes(128 << 20)).is_none());
    }

    #[test]
    fn slots_never_overlap_and_lie_aligned_in_their_chunks() {
        let mut slab = Slab::default();
        assert_eq!(slab.take(0), None);
        let mut live: Vec<(usize, (u32, u64))> = Vec::new();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..20_000 {
            let r = next();
            if r % 3 == 0 && !live.is_empty() {
                let i = (next() as usize) % live.len();
                let (c, s) = live.swap_remove(i);
                slab.give(c, s);
                continue;
            }
            let class = if r % 8 < 6 { 0 } else { (next() as usize) % CLASSES };
            let slot = match slab.take(class) {
                Some(s) => s,
                None => {
                    slab.grow();
                    slab.take(class).expect("a new chunk has room")
                }
            };
            let size = class_bytes(class);
            assert!(slot.1.is_multiple_of(size) && slot.1 + size <= CHUNK, "{slot:?} of {size}");
            for &(c, o) in &live {
                if o.0 == slot.0 {
                    let other = class_bytes(c);
                    assert!(
                        o.1 + other <= slot.1 || slot.1 + size <= o.1,
                        "{slot:?}+{size} overlaps {o:?}+{other}"
                    );
                }
            }
            live.push((class, slot));
        }
        let bytes: u64 = live.iter().map(|&(c, _)| class_bytes(c)).sum();
        assert!(u64::from(slab.chunks()) * CHUNK >= bytes);
        assert!(u64::from(slab.chunks()) <= bytes / CHUNK + 4);
    }

    #[test]
    fn the_hashes_of_a_downtown_run_fit_one_chunk() {
        let mut slab = Slab::default();
        slab.grow();
        let class = class_of(48).unwrap();
        for _ in 0..3200 {
            assert!(slab.take(class).is_some());
        }
        assert_eq!(slab.chunks(), 1);
    }

    #[test]
    fn a_gap_skipped_for_a_larger_slot_is_cut_into_smaller_ones() {
        let mut slab = Slab::default();
        slab.grow();
        assert_eq!(slab.take(0), Some((0, 0)));
        assert_eq!(slab.take(2), Some((0, 1024)));
        let mut small = vec![slab.take(0).unwrap(), slab.take(1).unwrap()];
        small.sort_unstable();
        assert_eq!(small, vec![(0, 256), (0, 512)]);
        assert_eq!(slab.take(0), Some((0, 2048)));
    }
}
