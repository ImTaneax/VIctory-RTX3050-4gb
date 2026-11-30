//! The settings this fork is measured with, for a `run` that is not
//! started through `scripts\play-nvidia.ps1` / `start-fg2.ps1`.
//!
//! Launchers (XSEmu, FurrVI, RecompLauncher) start `victory.exe run <exe>
//! --execute` with none of the `VICTORY_*` variables those scripts set, so
//! a public user got none of the picture fixes (NaN scrub, the dynamic
//! descriptor slots that keep draws from being dropped, the skipped
//! ray-tracing work) and none of the tuning (DLSS, 4 GB textures, ports,
//! frames ahead) that the measurements in `bench/nightlog.md` were made
//! with. Here each variable the scripts set is given the same value when it
//! is unset; anything set (by a script, a launcher or the user) wins.
//! `VICTORY_DEFAULTS=0` turns all of this off.

/// play-nvidia.ps1's settings with start-fg2.ps1's on top (its `-More`),
/// as on every measured run.
const ALWAYS: &[(&str, &str)] = &[
    // Light (play-nvidia).
    ("VICTORY_AMBIENT", "1.2"),
    ("VICTORY_AMBIENT_FLOOR", "1.2"),
    ("VICTORY_SHADOW_LIFT", "1.2"),
    ("VICTORY_AMBIENT_AIR", "1.5"),
    ("VICTORY_AMBIENT_MOST", "2"),
    // Picture fixes (play-nvidia).
    ("VICTORY_NAN_SCRUB", "1"),
    ("VICTORY_DYNAMIC_SLOTS", "524288"),
    ("VICTORY_BVH_MISS", "1"),
    // Engine (play-nvidia).
    ("VICTORY_RELAY", "2"),
    ("VICTORY_WIDE_BACK", "1"),
    ("VICTORY_CARD_REHASH_RUNS", "1"),
    ("VICTORY_JOIN_COPIES", "1"),
    ("VICTORY_INDIRECT_WINDOW", "1"),
    ("VICTORY_RELAY_COPY", "1"),
    ("VICTORY_CARD_STEPS", "2"),
    ("VICTORY_INDIRECT_BATCH", "2"),
    ("VICTORY_MAP_THREADS", "1"),
    ("VICTORY_TITLE_PRIORITIES", "0"),
    ("VICTORY_SHOW_AFTER", "1"),
    ("VICTORY_PORT_CBV", "0"),
    ("VICTORY_PORT_GUARD", "1"),
    ("VICTORY_PORT_JOURNAL", "1"),
    ("VICTORY_PIPELINE_WAIT_MS", "500"),
    ("VICTORY_D3D12_BACKGROUND", "0"),
    ("VICTORY_THIN", "1"),
    ("VICTORY_UPLOAD_AHEAD", "1"),
    ("VICTORY_CARD_BUFFERS_MIN_MB", "1"),
    // start-fg2 (over play-nvidia where both set one).
    ("VICTORY_SUBMIT_FRAMES", "3"),
    ("VICTORY_CARD_AWAKE", "0"),
    ("VICTORY_FILL_TITLE", "1"),
    ("VICTORY_FSR_FRAMEGEN", "0"),
    ("VICTORY_FRAMEGEN_X", "2"),
    ("VICTORY_FRAME_INTERVAL_MS", "16"),
    ("VICTORY_WIDE_THREADS", "4"),
    ("VICTORY_DLSS", "1"),
    ("VICTORY_DLSS_MODE", "balanced"),
    ("VICTORY_CONST_ONCE", "0"),
    ("VICTORY_HELPER_PRIORITY", "0"),
    ("VICTORY_TITLE_BOOST", "2"),
    ("VICTORY_DSTORAGE_PRIORITY", "1"),
    ("VICTORY_PROCESS_PRIORITY", "high"),
    ("VICTORY_LIST_BELOW", "0"),
    ("VICTORY_FSR_NO_SPIN", "0"),
    ("VICTORY_OWN_UPSCALER", "0"),
    ("VICTORY_STREAMLINE_PRESENT", "1"),
    ("VICTORY_CARD_BUFFERS_MB", "640"),
    ("VICTORY_TEXTURE_NO_WAIT", "1"),
    ("VICTORY_TEXTURE_WAIT_US", "2000"),
    ("VICTORY_STAGES", "0"),
    ("VICTORY_PORT_LIMIT_GB", "1024"),
    ("VICTORY_PORT_PLAIN", "0"),
    ("VICTORY_JOIN_PARTS", "16"),
    ("VICTORY_PORT_DESCRIPTORS", "1"),
    ("VICTORY_PORT_CONSTANTS", "1"),
    ("VICTORY_GUARD_REST", "15000"),
    ("VICTORY_LATE_WAIT_LISTS", "256"),
    ("VICTORY_TEXTURE_IDLE_FLOOR", "4,2000"),
    ("VICTORY_PIPELINE_BOOK", "1"),
    ("VICTORY_TEXTURE_ROOM_PERCENT", "85"),
    // The F1 menu's saved step limit of the measured runs.
    ("VICTORY_MAX_STEP_MS", "250"),
];

/// play-nvidia.ps1's 4-6 GB block (what start-fg2 does not set again).
const LOW_VRAM: &[(&str, &str)] = &[
    ("VICTORY_DISPLAY_MODE", "1920x1080"),
    ("VICTORY_LEVELS_ON_DEMAND", "0"),
    ("VICTORY_TEXTURE_MAX_DIM", "512"),
    ("VICTORY_WINDOWS_BAR_MB", "0"),
    ("VICTORY_TEXTURE_STAGE_MB", "256"),
    ("VICTORY_TEXTURE_STAGE_MS", "500"),
    ("VICTORY_EARLY_TEXTURES_MS", "20"),
    ("VICTORY_BAKE_TEXTURES_MS", "2500"),
];

/// The ray-tracing pipelines the scripts skip (`VICTORY_SKIP_PIPELINES`,
/// scripts\rt_off_hashes.txt and rt_work_off_hashes.txt).
const RT_OFF: &[&str] = &[include_str!("../../../scripts/rt_off_hashes.txt"), include_str!("../../../scripts/rt_work_off_hashes.txt")];

fn skip_pipelines() -> String {
    RT_OFF
        .iter()
        .flat_map(|text| text.lines())
        .filter(|l| !l.trim_start().starts_with('#'))
        .flat_map(|l| l.split(|c: char| c == ',' || c.is_whitespace()))
        .filter(|h| !h.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

/// The dedicated memory of the largest NVIDIA card (MiB), as play-nvidia
/// reads it; 0 when unknown.
fn vram_mib() -> u64 {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output();
    out.ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.trim().parse::<u64>().ok()).max().unwrap_or(0))
        .unwrap_or(0)
}

/// Whether the measured defaults apply (`VICTORY_DEFAULTS` is not `0`).
/// The scripts set it to 0: they name everything, the console included.
pub fn on() -> bool {
    !std::env::var("VICTORY_DEFAULTS").is_ok_and(|v| v.trim() == "0")
}

/// Sets every unset variable of the measured configuration. Runs before
/// any thread is started.
pub fn apply() {
    if !on() {
        return;
    }
    let vram = vram_mib();
    let low_vram = vram > 0 && vram <= 6144;
    let mut set = Vec::new();
    let mut give = |k: &str, v: &str| {
        if std::env::var_os(k).is_none() {
            // SAFETY: called first thing in `main`, before any other thread exists.
            unsafe { std::env::set_var(k, v) };
            set.push(k.to_owned());
        }
    };
    for (k, v) in ALWAYS {
        give(k, v);
    }
    if low_vram {
        for (k, v) in LOW_VRAM {
            give(k, v);
        }
    }
    let skip = skip_pipelines();
    if !skip.is_empty() {
        give("VICTORY_SKIP_PIPELINES", &skip);
    }
    // DLSS's files beside victory.exe (a release folder) or in this
    // repository's nvidia-sdk (a build), when nothing names them.
    if let Ok(me) = std::env::current_exe()
        && let Some(dir) = me.parent()
    {
        for candidate in [dir.to_path_buf(), dir.join(r"..\..\nvidia-sdk\Streamline\bin\x64"), dir.join(r"nvidia-sdk\Streamline\bin\x64")] {
            if candidate.join("sl.interposer.dll").is_file() {
                give("VICTORY_STREAMLINE_DIR", &candidate.to_string_lossy());
                break;
            }
        }
    }
    println!(
        "settings       {} of the measured defaults applied (VRAM {vram} MiB{}); VICTORY_DEFAULTS=0 turns them off",
        set.len(),
        if low_vram { ", 4-6 GB set" } else { "" }
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn rt_lists_are_hashes() {
        let s = super::skip_pipelines();
        assert!(!s.is_empty());
        assert!(s.split(',').all(|h| h.chars().all(|c| c.is_ascii_hexdigit())));
    }
}
