//! Diagnostics: a timeline of a few frames. `VICTORY_TIMELINE=<file>` writes
//! one, from the first present after `VICTORY_TIMELINE_AT` seconds (60) on
//! and for `VICTORY_TIMELINE_FRAMES` frames (3);
//! `VICTORY_TIMELINE=<from s>[+<from s>..],<frames>,<file>` one for each of
//! the times (each in a file of its own, the second in its name): a Chrome trace (JSON, for
//! `chrome://tracing` or Perfetto) and beside it a text summary (`.txt`)
//! with the chain of work and waits each frame's present came out of.
//!
//! What is recorded while it runs, by every thread:
//! - spans of ours ([`span`]): the title's calls, the submitting thread's
//!   stages, the relay's, the pools' jobs, texture and streaming work;
//! - waits and the wake-ups that end them ([`hooks`]): the functions the
//!   title's threads wait with (its imports are bound to wrappers) and those
//!   our own code does (the entries of our own import table: every contended
//!   lock, condition and park of the standard library is a `WaitOnAddress`),
//!   each with the thread that woke it and where it waited;
//! - kernel calls on the address space that took long;
//! - the card: when each submission began and ended on it (timestamps).
//!
//! Without the variable nothing is wrapped and a span is one load of a
//! flag; a build without `diagnostics` has nothing of it.

#[cfg(all(windows, feature = "diagnostics"))]
mod hooks;
#[cfg(all(windows, feature = "diagnostics"))]
mod record;
#[cfg(all(windows, feature = "diagnostics"))]
mod report;

#[cfg(all(windows, feature = "diagnostics"))]
pub use hooks::import;
#[cfg(all(windows, feature = "diagnostics"))]
pub use record::{Span, span};
#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) use record::{called, card_wait, on, polled, presented, sent, ticks, title_thread, told};

/// A span of ours. Without `diagnostics` it is nothing unless `VICTORY_STAGES=1`, which sums each
/// span's time by name (per thread, merged every second) and logs the largest every 5 s.
#[cfg(not(all(windows, feature = "diagnostics")))]
pub struct Span(Option<(&'static str, std::time::Instant)>);

#[cfg(not(all(windows, feature = "diagnostics")))]
mod stages {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    pub(super) fn on() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| {
            let on = std::env::var_os("VICTORY_STAGES").is_some_and(|v| v == "1");
            if on {
                let _ = std::thread::Builder::new().name("victory-stages".into()).spawn(report);
            }
            on
        })
    }

    type Sums = HashMap<(&'static str, &'static str), (u64, u64)>;
    static ALL: Mutex<Option<Sums>> = Mutex::new(None);
    thread_local! {
        static MINE: RefCell<(Sums, Option<Instant>)> = RefCell::new((HashMap::new(), None));
        static WHO: &'static str = {
            let name = std::thread::current().name().unwrap_or("other").to_string();
            // Threads of a pool share one key.
            let name: String = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').to_string();
            Box::leak(name.into_boxed_str())
        };
    }

    pub(super) fn add(name: &'static str, took: Duration) {
        let _ = MINE.try_with(|m| {
            let mut m = m.borrow_mut();
            let who = WHO.with(|w| *w);
            let e = m.0.entry((who, name)).or_insert((0, 0));
            e.0 += took.as_nanos() as u64;
            e.1 += 1;
            let now = Instant::now();
            let due = m.1.is_none_or(|at| now.duration_since(at) > Duration::from_secs(1));
            if due {
                m.1 = Some(now);
                let mine = std::mem::take(&mut m.0);
                let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
                let all = all.get_or_insert_with(HashMap::new);
                for (k, (ns, n)) in mine {
                    let e = all.entry(k).or_insert((0, 0));
                    e.0 += ns;
                    e.1 += n;
                }
            }
        });
    }

    fn report() {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let sums = ALL.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
            let mut v: Vec<_> = sums.into_iter().collect();
            v.sort_by(|a, b| b.1.0.cmp(&a.1.0));
            let line: Vec<String> = v
                .iter()
                .take(40)
                .map(|((who, k), (ns, n))| format!("[{who}] {k} {:.0} ms/s ({n})", *ns as f64 / 5e6))
                .collect();
            tracing::info!("stages (VICTORY_STAGES=1), all threads, ms per second: {}", line.join("; "));
        }
    }
}

#[cfg(not(all(windows, feature = "diagnostics")))]
impl Span {
    /// The span ends here and another begins.
    #[inline(always)]
    pub fn next(&mut self, name: &'static str) {
        if let Some((old, at)) = self.0.replace((name, std::time::Instant::now())) {
            stages::add(old, at.elapsed());
        }
    }

    /// The span ends here.
    #[inline(always)]
    pub fn end(self) {}
}

#[cfg(not(all(windows, feature = "diagnostics")))]
impl Drop for Span {
    fn drop(&mut self) {
        if let Some((name, at)) = self.0.take() {
            stages::add(name, at.elapsed());
        }
    }
}

/// A span named `name`.
#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
pub fn span(name: &'static str) -> Span {
    Span(stages::on().then(|| (name, std::time::Instant::now())))
}
