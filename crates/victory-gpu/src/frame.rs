//! Frame pacing: the title sets a frame interval and waits for each frame
//! to begin. Ours is a clock started by the first interval set, ticking
//! once per interval; the token is the frame number. Each event kind
//! (origin, vblank, flip) happens once per tick, so two waits for the same
//! kind never end on the same tick: the title polls the origin
//! with "token on time-out" (starting its next frame at once) and is paced
//! by a blocking wait for the flip before each present.
//!
//! shortcut: event offsets are ignored (every event is at the tick); tie
//! the clock to presentation if a title paces by them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::object::{HRESULT, S_FALSE, S_OK, This};

/// What a wait returns when its time is up first.
const TIMEOUT: HRESULT = S_FALSE;
/// The frame-origin event: the one that starts frames and makes tokens.
const ORIGIN: u32 = 0;
/// Make the frame's token even if the wait times out (the title starts the
/// frame early).
const TOKEN_ON_TIMEOUT: u32 = 2;
const SIXTIETH: Duration = Duration::from_micros(16_667);

struct Clock {
    start: Instant,
    interval: Duration,
    /// The tick number at `start` (ticks go on across interval changes).
    first: u64,
}

static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);
static FRAME: AtomicU64 = AtomicU64::new(0);

fn clock() -> std::sync::MutexGuard<'static, Option<Clock>> {
    CLOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Device method: a frame every `length` microseconds. The period is how
/// many intervals a frame may take to reach the display (pipeline depth),
/// not part of the rate.
pub(crate) extern "system" fn set_interval(
    _: This,
    _output: This,
    length: u32,
    _period: u32,
    _flags: u32,
) -> HRESULT {
    let interval = match length {
        0 => SIXTIETH,
        us => Duration::from_micros(u64::from(us)),
    };
    tracing::info!(?interval, "frame interval");
    // A new interval starts from now, after the last tick handed out.
    let first = LAST
        .iter()
        .map(|t| t.load(Ordering::Relaxed))
        .max()
        .unwrap_or(0);
    *clock() = Some(Clock {
        start: Instant::now(),
        interval,
        first,
    });
    S_OK
}

/// Device method: events are scheduled at every tick.
pub(crate) extern "system" fn schedule(
    _: This,
    _kind: u32,
    _offset: u32,
    _list: *const u8,
    _flags: u32,
) -> HRESULT {
    S_OK
}

/// Frames begun so far (frame waits that ended).
pub(crate) fn current() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// For tests of what is done once a frame.
#[cfg(test)]
pub(crate) fn test_advance() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

/// Per event kind (origin, vblank, flip and later kinds): the last tick a
/// wait for it ended on.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn last(kind: u32) -> &'static AtomicU64 {
    &LAST[(kind as usize).min(LAST.len() - 1)]
}

/// The next tick after now and after the last one a wait for `kind` ended
/// on (an event happens once per tick: a wait woken a little early must not
/// let the next one end on the same tick), and how long until it.
fn next_tick(kind: u32) -> (u64, Duration) {
    let mut clock = clock();
    let c = clock.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval: SIXTIETH,
        first: 0,
    });
    let elapsed = c.start.elapsed().as_nanos();
    let interval = c.interval.as_nanos().max(1);
    let tick =
        (c.first + (elapsed / interval + 1) as u64).max(last(kind).load(Ordering::Relaxed) + 1);
    let at = u128::from(tick - c.first) * interval;
    (
        tick,
        Duration::from_nanos(at.saturating_sub(elapsed) as u64),
    )
}

/// Device method: blocks until the next tick (or the time-out); an origin
/// wait then hands out the new frame's token. Other events keep the token
/// the title passes. Ticks are absolute (start plus whole intervals), so
/// lateness never accumulates.
pub(crate) extern "system" fn wait(
    _: This,
    kind: u32,
    timeout_ms: u32,
    _list: *const u8,
    flags: u32,
    token: *mut u64,
) -> HRESULT {
    let origin = kind == ORIGIN;
    let (mut tick, mut wait) = next_tick(kind);
    let limit = Duration::from_millis(u64::from(timeout_ms));
    // A blocking wait for an event that has happened since the last wait
    // for it ended (a frame took longer than a tick) ends at once, on the
    // tick that passed: sleeping on to the next one cost 17 ms of every
    // 730 ms frame (run 58: "2.0 frame waits sleeping 16.8 ms"). Polls (a
    // time-out shorter than a tick) answer as before.
    // `VICTORY_LATE_WAITS=1` sleeps to the next tick, as before.
    static SLEEP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*SLEEP.get_or_init(|| std::env::var_os("VICTORY_LATE_WAITS").is_some_and(|v| v == "1"))
        && limit >= wait
        && tick > last(kind).load(Ordering::Relaxed) + 1
    {
        tick -= 1;
        wait = Duration::ZERO;
    }
    let _called = crate::timeline::span("the title's frame wait");
    let hr = if wait > limit {
        std::thread::sleep(limit);
        TIMEOUT
    } else {
        std::thread::sleep(wait);
        last(kind).fetch_max(tick, Ordering::Relaxed);
        S_OK
    };
    #[cfg(all(windows, feature = "diagnostics"))]
    {
        use crate::copystat::{C, add};
        add(C::PaceWaits, 1);
        add(C::PaceUs, wait.min(limit).as_micros() as u64);
    }
    // A frame begun on a time-out takes no tick: its flip still does.
    if origin && (hr == S_OK || flags & TOKEN_ON_TIMEOUT != 0) {
        // Tokens count frames (consecutive), not ticks.
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        #[cfg(windows)]
        pacing::frame(frame);
        if !token.is_null() {
            // SAFETY: checked non-null; the title passes its token.
            unsafe { token.write(frame) };
        }
    }
    #[cfg(feature = "diagnostics")]
    tracing::debug!(
        kind,
        timeout_ms,
        flags,
        hr,
        tick,
        wait_us = wait.as_micros() as u64,
        frame = current(),
        "frame wait"
    );
    hr
}

/// Device method: no statistics are kept, so none are returned.
pub(crate) extern "system" fn statistics(
    _: This,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> HRESULT {
    if !count.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
    }
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_end_on_ticks_and_count_frames() {
        let null = std::ptr::null();
        assert_eq!(set_interval(null, null, 2_000, 1, 0), S_OK);
        let mut first = 0;
        assert_eq!(wait(null, 0, 1_000, std::ptr::null(), 0, &mut first), S_OK);
        let before = Instant::now();
        let mut second = 0;
        assert_eq!(wait(null, 0, 1_000, std::ptr::null(), 0, &mut second), S_OK);
        assert!(second > first);
        // At the tick, not at the time-out (a busy PC may wake it late).
        assert!(before.elapsed() <= Duration::from_millis(500));
        assert_eq!(wait(null, 0, 0, std::ptr::null(), 0, &mut second), TIMEOUT);
        // Tokens count frames, a frame started early on a time-out too.
        let mut early = 0;
        let flags = TOKEN_ON_TIMEOUT;
        assert_eq!(
            wait(null, 0, 0, std::ptr::null(), flags, &mut early),
            TIMEOUT
        );
        let mut next = 0;
        assert_eq!(wait(null, 0, 1_000, std::ptr::null(), 0, &mut next), S_OK);
        assert!(early == second + 1 && next == early + 1);
        assert!(LAST[0].load(Ordering::Relaxed) >= 2);

        // The title's loop (the clock is global, so in the same test): an
        // origin poll that times out (and starts the frame), then a
        // blocking flip wait. Each flip takes its own tick.
        const FLIP: u32 = 2;
        // (The ticks are far apart, and it may take a few tries: a busy PC
        // wakes a wait tens of milliseconds late at times.)
        assert_eq!(set_interval(null, null, 60_000, 3, 0), S_OK);
        let mut token = 0;
        let mut four = || -> Vec<u64> {
            (0..4)
                .map(|_| {
                    let _ = wait(null, 0, 0, std::ptr::null(), TOKEN_ON_TIMEOUT, &mut token);
                    assert_eq!(
                        wait(null, FLIP, u32::MAX, std::ptr::null(), 0, &mut token),
                        S_OK
                    );
                    LAST[2].load(Ordering::Relaxed)
                })
                .collect()
        };
        let mut flips = four();
        for _ in 0..10 {
            if flips.windows(2).all(|w| w[1] == w[0] + 1) {
                break;
            }
            flips = four();
        }
        assert!(flips.windows(2).all(|w| w[1] == w[0] + 1), "{flips:?}");
        // Even when a flip wait begins on the tick another just ended on.
        let (tick, _) = next_tick(FLIP);
        assert!(tick > flips[3]);
    }
}

// From GamingCommunityCC/VIctory-TUFF (frame.rs, `VICTORY_SLOW_FRAMES`, on unless 0), ported
// 2026-11-29 without its two-queue A/B: slow frames with what they waited on, and the
// frame pacing (average, 10 % and 1 % lows, longest frame) every 10 s.
/// What a frame spent waiting on, for the slow-frame report of [`pacing`]:
/// new memory made resident and mapped ([`crate::host::resident`],
/// [`crate::host::mapped`]) and pipelines loaded or compiled, each counted on
/// all threads and on the title's frame thread (the one that waits for the
/// frame's origin) apart.
#[cfg(windows)]
pub(crate) mod spike {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// What is counted.
    #[derive(Clone, Copy)]
    pub(crate) enum K {
        Resident = 0,
        Mapped = 1,
        Pipeline = 2,
    }
    pub(crate) const KINDS: usize = 3;

    /// `[kind][0: all threads, 1: the frame thread][0: times, 1: µs]`.
    static AT: [[[AtomicU64; 2]; 2]; KINDS] = [const { [const { [const { AtomicU64::new(0) }; 2] }; 2] }; KINDS];

    thread_local!(static FRAME_THREAD: Cell<bool> = const { Cell::new(false) });

    pub(crate) fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VICTORY_SLOW_FRAMES").is_none_or(|v| v != "0"))
    }

    /// The calling thread is the one frames are counted on.
    pub(super) fn mark_frame_thread() {
        FRAME_THREAD.with(|c| c.set(true));
    }

    pub(crate) fn add(k: K, us: u64) {
        if !on() {
            return;
        }
        let at = &AT[k as usize];
        at[0][0].fetch_add(1, Relaxed);
        at[0][1].fetch_add(us, Relaxed);
        if FRAME_THREAD.with(Cell::get) {
            at[1][0].fetch_add(1, Relaxed);
            at[1][1].fetch_add(us, Relaxed);
        }
    }

    /// The counts since the last take, zeroed.
    pub(super) fn take() -> [[[u64; 2]; 2]; KINDS] {
        let mut out = [[[0; 2]; 2]; KINDS];
        for (k, at) in AT.iter().enumerate() {
            for t in 0..2 {
                for v in 0..2 {
                    out[k][t][v] = at[t][v].swap(0, Relaxed);
                }
            }
        }
        out
    }

    /// The process's page faults so far (soft and hard: Windows counts both).
    pub(super) fn page_faults() -> u64 {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut c = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: our own process and a sized structure.
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        u64::from(c.PageFaultCount)
    }
}

/// The title's frame times and how even they are: every 10 s the average
/// frame rate, the 10 % low and the 1 % low (the rate of the average of the
/// slowest tenth and hundredth of the frames), and the longest frame. Only
/// frames that drew the world count, by the time between origin waits.
#[cfg(windows)]
pub(crate) mod pacing {
    use std::sync::Mutex;
    use std::time::Instant;

    struct Window {
        last: Option<Instant>,
        started: Option<Instant>,
        ms: Vec<f32>,
        /// Page faults at the last frame.
        faults: u64,
        /// Sums over the window's frames of what [`super::spike`] took:
        /// `[kind][thread][times, µs]`, and page faults.
        sum: [[[u64; 2]; 2]; super::spike::KINDS],
        sum_faults: u64,
        /// Slow frames reported in this window.
        told: u32,
    }

    static WINDOW: Mutex<Window> = Mutex::new(Window {
        last: None,
        started: None,
        ms: Vec::new(),
        faults: 0,
        sum: [[[0; 2]; 2]; super::spike::KINDS],
        sum_faults: 0,
        told: 0,
    });

    /// A frame at least this long is reported with what it waited on
    /// (`VICTORY_SLOW_FRAME_MS`, 150 by default).
    fn slow_ms() -> f32 {
        static MS: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
        *MS.get_or_init(|| std::env::var("VICTORY_SLOW_FRAME_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(150.0))
    }

    /// `n waits µs` as `n in x ms (m in y ms on the frame thread)`.
    fn said(at: [[u64; 2]; 2]) -> String {
        format!(
            "{} in {:.1} ms ({} in {:.1} ms on the frame thread)",
            at[0][0],
            at[0][1] as f64 / 1e3,
            at[1][0],
            at[1][1] as f64 / 1e3
        )
    }

    pub(crate) fn frame(token: u64) {
        let now = Instant::now();
        let spikes = super::spike::on();
        let mut w = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
        if spikes {
            super::spike::mark_frame_thread();
        }
        let (took, faults) = if spikes {
            let f = super::spike::page_faults();
            let d = f.saturating_sub(w.faults);
            w.faults = f;
            (super::spike::take(), d)
        } else {
            Default::default()
        };
        if let Some(last) = w.last.replace(now) {
            let interval = now.duration_since(last);
            let ms = interval.as_secs_f32() * 1e3;
            // Opt-in raw intervals for a manually or visually delimited
            // benchmark. Keep long stalls that the live summary filters out.
            static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *TRACE.get_or_init(|| std::env::var_os("VICTORY_FRAME_TRACE").is_some_and(|v| v == "1")) {
                tracing::info!(
                    target: "victory_frame_trace",
                    token,
                    interval_us = interval.as_micros() as u64,
                    "title origin interval"
                );
            }
            // (menus, loading and pauses longer than 2 s are not play)
            if ms < 2000.0 {
                w.ms.push(ms);
                if spikes {
                    for (k, at) in took.iter().enumerate() {
                        for t in 0..2 {
                            for v in 0..2 {
                                w.sum[k][t][v] += at[t][v];
                            }
                        }
                    }
                    w.sum_faults += faults;
                    if ms >= slow_ms() && w.told < 30 {
                        w.told += 1;
                        use super::spike::K;
                        tracing::info!(
                            "slow frame of {ms:.0} ms (VICTORY_SLOW_FRAMES): new memory made resident {}; new card memory mapped {}; pipelines loaded or made {}; page faults {faults}",
                            said(took[K::Resident as usize]),
                            said(took[K::Mapped as usize]),
                            said(took[K::Pipeline as usize]),
                        );
                    }
                }
            }
        }
        let started = *w.started.get_or_insert(now);
        if now.duration_since(started).as_secs() < 10 {
            return;
        }
        let mut ms = std::mem::take(&mut w.ms);
        w.started = Some(now);
        let sum = std::mem::take(&mut w.sum);
        let sum_faults = std::mem::take(&mut w.sum_faults);
        let told = std::mem::take(&mut w.told);
        drop(w);
        if ms.len() < 20 {
            return;
        }
        crate::host::log_host_memory();
        if spikes {
            use super::spike::K;
            let n = ms.len() as f64;
            let per = |at: [[u64; 2]; 2]| {
                format!(
                    "{:.2} in {:.2} ms ({:.2} in {:.2} ms on the frame thread)",
                    at[0][0] as f64 / n,
                    at[0][1] as f64 / n / 1e3,
                    at[1][0] as f64 / n,
                    at[1][1] as f64 / n / 1e3
                )
            };
            tracing::info!(
                "an average frame of the last 10 s (VICTORY_SLOW_FRAMES), to set the slow frames against: new memory made resident {}; new card memory mapped {}; pipelines loaded or made {}; page faults {:.0}; slow frames told {told}",
                per(sum[K::Resident as usize]),
                per(sum[K::Mapped as usize]),
                per(sum[K::Pipeline as usize]),
                sum_faults as f64 / n,
            );
        }
        ms.sort_unstable_by(|a, b| b.total_cmp(a));
        let rate = |slice: &[f32]| 1000.0 * slice.len() as f32 / slice.iter().sum::<f32>().max(1e-3);
        let n = ms.len();
        let tenth = &ms[..(n / 10).max(1)];
        let hundredth = &ms[..(n / 100).max(1)];
        let over = |limit: f32| ms.iter().filter(|&&m| m > limit).count();
        tracing::info!(
            frames = n,
            "frame pacing, last 10 s: {:.1} fps average, 10% low {:.1}, 1% low {:.1}, longest frame {:.0} ms; frames over 50 ms {}, over 100 ms {}",
            rate(&ms),
            rate(tenth),
            rate(hundredth),
            ms[0],
            over(50.0),
            over(100.0)
        );
    }
}
