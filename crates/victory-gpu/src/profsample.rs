//! `VICTORY_SAMPLE=1`: where the threads we did not name spend their time
//! (the title's, the driver's, the system's), in a release build.
//!
//! Every 4 ms a thread of ours stops each such thread for a moment, reads its
//! instruction pointer and lets it go on; every 10 s it logs the share of
//! each module (the title's image, victory.exe, ntdll, the driver...) and the
//! addresses seen most in the title and in victory.exe (to be named with the
//! symbols afterwards). Nothing is allocated while a thread is stopped: one
//! that holds the heap's lock would stop us too.
//!
//! Why: the timeline (tl2, 2026-11-29) shows the frame bound by the title's
//! own threads, and the title waited 0 ms for us at its presents with two
//! frames let ahead, at the same frame rate; what those threads run is not
//! in our spans.

use std::collections::HashMap;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, GetThreadContext};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription, OpenThread, ResumeThread, SuspendThread,
    THREAD_GET_CONTEXT, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> i32;
}

/// `CONTEXT_CONTROL` of AMD64: the instruction and stack pointers.
const CONTEXT_CONTROL: u32 = 0x0010_0001;

/// Starts the sampler if `VICTORY_SAMPLE=1` (once).
pub(crate) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if std::env::var_os("VICTORY_SAMPLE").is_some_and(|v| v == "1") {
            let _ = std::thread::Builder::new().name("victory-sampler".into()).spawn(run);
        }
    });
}

/// The threads without a name of their own, by id (None: named, or not opened).
fn unnamed_threads(known: &mut HashMap<u32, Option<HANDLE>>) {
    // SAFETY: plain system calls on our own process.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return;
        }
        let me = GetCurrentProcessId();
        let mine = GetCurrentThreadId();
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snapshot, &mut entry) != 0;
        while ok {
            let id = entry.th32ThreadID;
            if entry.th32OwnerProcessID == me && id != mine && !known.contains_key(&id) {
                let handle =
                    OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_LIMITED_INFORMATION, 0, id);
                let mut sampled = None;
                if !handle.is_null() {
                    let mut name: *mut u16 = std::ptr::null_mut();
                    let named = GetThreadDescription(handle, &mut name) >= 0 && !name.is_null() && *name != 0;
                    if !name.is_null() {
                        windows_sys::Win32::Foundation::LocalFree(name.cast());
                    }
                    if named {
                        CloseHandle(handle);
                    } else {
                        sampled = Some(handle);
                    }
                }
                known.insert(id, sampled);
            }
            ok = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
}

/// `CONTEXT` on the 16 bytes it needs.
#[repr(C, align(16))]
struct Aligned(CONTEXT);

/// The instruction pointer of a thread, stopped for the read, and the
/// word at its stack pointer: in a system call's stub of ntdll (`syscall;
/// ret`) that is where the call returns to, the code that asked to wait.
fn rip(handle: HANDLE) -> Option<(u64, u64)> {
    // SAFETY: a thread of ours, stopped while its registers are read; nothing
    // here allocates or takes a lock meanwhile.
    unsafe {
        if SuspendThread(handle) == u32::MAX {
            return None;
        }
        let mut context: Aligned = std::mem::zeroed();
        context.0.ContextFlags = CONTEXT_CONTROL;
        let ok = GetThreadContext(handle, &mut context.0) != 0;
        // The stopped thread's own stack: mapped while it lives.
        let back = if ok && context.0.Rsp != 0 && context.0.Rsp % 8 == 0 {
            std::ptr::read_volatile(context.0.Rsp as *const u64)
        } else {
            0
        };
        ResumeThread(handle);
        ok.then_some((context.0.Rip, back))
    }
}

/// The module `address` is in, by its file name, and the module's base.
fn module_of(address: u64) -> (String, u64) {
    let mut module = std::ptr::null_mut();
    // SAFETY: an address, no name; plain queries.
    unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address as usize as *const u16,
            &mut module,
        ) == 0
        {
            return ("(no module)".into(), 0);
        }
        let mut path = [0u16; 260];
        let n = GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) as usize;
        let path = String::from_utf16_lossy(&path[..n]);
        let name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
        (name, module as u64)
    }
}

/// The starts of ntdll's waiting system calls. A thread found in one ran
/// its cycles since the last look before it began to wait, somewhere else:
/// counted at the wait, the cycles were the waits' (2026-11-29: 80% of the
/// title's threads "in" NtWaitForSingleObject and NtDelayExecution).
fn wait_stubs() -> Vec<u64> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    let names: [&[u8]; 8] = [
        b"NtWaitForSingleObject\0",
        b"NtDelayExecution\0",
        b"NtWaitForAlertByThreadId\0",
        b"NtWaitForMultipleObjects\0",
        b"NtRemoveIoCompletion\0",
        b"NtRemoveIoCompletionEx\0",
        b"NtWaitForWorkViaWorkerFactory\0",
        b"NtSignalAndWaitForSingleObject\0",
    ];
    let ntdll: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    // SAFETY: plain lookups in a module every process has.
    unsafe {
        let module = GetModuleHandleW(ntdll.as_ptr());
        if module.is_null() {
            return Vec::new();
        }
        names.iter().filter_map(|n| GetProcAddress(module, n.as_ptr()).map(|f| f as usize as u64)).collect()
    }
}

fn run() {
    let mut known: HashMap<u32, Option<HANDLE>> = HashMap::new();
    // The module of each 64 KiB block of addresses seen: asked for once.
    let mut blocks: HashMap<u64, (String, u64)> = HashMap::new();
    let mut by_module: HashMap<String, u64> = HashMap::new();
    let mut title: HashMap<u64, u64> = HashMap::new();
    let mut ours: HashMap<u64, u64> = HashMap::new();
    let mut system: HashMap<u64, u64> = HashMap::new();
    let mut samples = 0u64;
    let mut since = std::time::Instant::now();
    // A thread counts with the cycles it ran since its last look: one that
    // slept is not counted where it sleeps.
    let mut cycles: HashMap<u32, u64> = HashMap::new();
    let mut rips: Vec<(u64, u64, u64)> = Vec::with_capacity(256);
    // Where the system calls of ntdll the threads stand in return to.
    let mut callers: HashMap<String, u64> = HashMap::new();
    let mut rounds = 0u64;
    let stubs = wait_stubs();
    let mut waited = 0u64;
    loop {
        if rounds.is_multiple_of(250) {
            unnamed_threads(&mut known);
        }
        rounds += 1;
        rips.clear();
        for (&id, handle) in &known {
            let Some(handle) = handle else { continue };
            let mut now = 0u64;
            // SAFETY: a thread handle of ours.
            if unsafe { QueryThreadCycleTime(*handle, &mut now) } == 0 {
                continue;
            }
            let ran = now.saturating_sub(cycles.insert(id, now).unwrap_or(now));
            if ran == 0 {
                continue;
            }
            if let Some((rip, back)) = rip(*handle) {
                rips.push((rip, back, ran / 1000));
            }
        }
        let (base, size) = crate::port_descriptors::image();
        for &(rip, back, weight) in &rips {
            samples += weight;
            if stubs.iter().any(|&stub| rip >= stub && rip < stub + 0x20) {
                waited += weight;
                continue;
            }
            if base != 0 && rip >= base as u64 && rip < (base + size) as u64 {
                *by_module.entry("(the title)".into()).or_default() += weight;
                *title.entry((rip - base as u64) & !0xfff).or_default() += weight;
                continue;
            }
            let (name, module) = blocks.entry(rip >> 16).or_insert_with(|| module_of(rip)).clone();
            if name.eq_ignore_ascii_case("victory.exe") {
                *ours.entry(rip - module).or_default() += weight;
            } else if name.eq_ignore_ascii_case("ntdll.dll") {
                *system.entry(rip - module).or_default() += weight;
                let caller = if base != 0 && back >= base as u64 && back < (base + size) as u64 {
                    format!("title+{:#x}", back - base as u64)
                } else {
                    let (bname, bmodule) = blocks.entry(back >> 16).or_insert_with(|| module_of(back)).clone();
                    format!("{bname}+{:#x}", back.wrapping_sub(bmodule))
                };
                *callers.entry(format!("ntdll+{:#x} <- {caller}", rip - module)).or_default() += weight;
            }
            *by_module.entry(name).or_default() += weight;
        }
        if since.elapsed().as_secs() >= 10 && samples > 0 {
            let share = |n: u64| n as f64 * 100.0 / samples as f64;
            tracing::info!(
                "of that, found waiting (ran before it began to wait: not counted below) {:.1}% (VICTORY_SAMPLE)",
                share(waited)
            );
            waited = 0;
            let mut modules: Vec<_> = by_module.drain().collect();
            modules.sort_by_key(|m| std::cmp::Reverse(m.1));
            let modules: Vec<String> = modules.iter().take(12).map(|(m, n)| format!("{m} {:.1}%", share(*n))).collect();
            let mut t: Vec<_> = title.drain().collect();
            t.sort_by_key(|m| std::cmp::Reverse(m.1));
            let t: Vec<String> = t.iter().take(15).map(|(a, n)| format!("title+{a:#x} {:.1}%", share(*n))).collect();
            let mut o: Vec<_> = ours.drain().collect();
            o.sort_by_key(|m| std::cmp::Reverse(m.1));
            let o: Vec<String> = o.iter().take(120).map(|(a, n)| format!("{a:#x} {:.1}%", share(*n))).collect();
            let mut n: Vec<_> = system.drain().collect();
            n.sort_by_key(|m| std::cmp::Reverse(m.1));
            let n: Vec<String> = n.iter().take(12).map(|(a, c)| format!("ntdll+{a:#x} {:.1}%", share(*c))).collect();
            tracing::info!("ntdll's busiest addresses (VICTORY_SAMPLE): {}", n.join(", "));
            let mut c: Vec<_> = callers.drain().collect();
            c.sort_by_key(|m| std::cmp::Reverse(m.1));
            let c: Vec<String> = c.iter().take(25).map(|(a, w)| format!("{a} {:.1}%", share(*w))).collect();
            tracing::info!("who the system calls of ntdll return to (VICTORY_SAMPLE): {}", c.join(", "));
            tracing::info!(
                samples,
                threads = known.values().flatten().count(),
                "where unnamed threads are (VICTORY_SAMPLE): {}; the title's busiest 4 KiB pages: {}; victory.exe's busiest addresses: {}",
                modules.join(", "),
                t.join(", "),
                o.join(", ")
            );
            samples = 0;
            since = std::time::Instant::now();
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}
