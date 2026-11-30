//! `VICTORY_COSTS=1`: time spent in named steps of a draw or dispatch's
//! preparation, summed over all threads, logged a frame at a time.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub(crate) const NAMES: [&str; 24] = [
    "early_textures",
    "tables",
    "memory_ready",
    "root_views",
    "root_uavs",
    "indirect_refresh",
    "indirect_bound",
    "indirect_prepare",
    "heaps_roots",
    "user_data",
    "t_snapshot",
    "t_direct",
    "t_key",
    "t_known",
    "t_new",
    "t_new_slots(count=slots)",
    "s_make_listed",
    "s_readable",
    "s_tabled_mirror",
    "s_unlisted",
    "i_batch_refresh",
    "i_batched",
    "t_used_entries(count)",
    "t_selected(count)",
];
static NS: [AtomicU64; 24] = [const { AtomicU64::new(0) }; 24];
static N: [AtomicU64; 24] = [const { AtomicU64::new(0) }; 24];

/// Counts `n` under step `i` (no time).
pub(crate) fn count(i: usize, n: u64) {
    if on() {
        N[i].fetch_add(n, Relaxed);
    }
}

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_COSTS").is_ok_and(|v| v.trim() == "1"))
}

#[inline]
pub(crate) fn probe<R>(i: usize, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let t = std::time::Instant::now();
    let r = f();
    NS[i].fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    N[i].fetch_add(1, Relaxed);
    r
}

pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let text: Vec<String> = (0..NAMES.len())
        .map(|i| {
            let ms = NS[i].swap(0, Relaxed) as f64 / frames / 1e6;
            let n = N[i].swap(0, Relaxed) as f64 / frames;
            format!("{} {:.1} ms/{:.0}", NAMES[i], ms, n)
        })
        .collect();
    tracing::info!("preparation steps per frame, all threads (VICTORY_COSTS): {}", text.join(", "));
}

/// Adds the time since `began` to step `i` (when on).
#[inline]
pub(crate) fn add(i: usize, began: std::time::Instant) {
    NS[i].fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    N[i].fetch_add(1, Relaxed);
}
