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

/// The NVIDIA card with the most dedicated memory: its memory (MiB) and
/// name, as play-nvidia reads them; `(0, "")` when there is none or
/// nvidia-smi is missing.
fn nvidia_card() -> (u64, String) {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total,name", "--format=csv,noheader,nounits"])
        .output();
    out.ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| {
                    let (mib, name) = l.split_once(',')?;
                    Some((mib.trim().parse::<u64>().ok()?, name.trim().to_owned()))
                })
                .max_by_key(|c| c.0)
        })
        .unwrap_or_default()
}

/// Whether the card has DLSS upscaling: NVIDIA RTX cards (GeForce,
/// workstation "RTX A..." and the like). GTX cards and other vendors' have
/// not; Streamline then leaves DLSS off and the scene would be rendered at
/// the full output size with no upscaler at all.
fn has_dlss(name: &str) -> bool {
    name.to_ascii_uppercase().contains("RTX")
}

/// Commit the system can still give (MiB): physical memory plus the
/// pagefile, less what is committed.
fn commit_left_mib() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut perf = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
    // SAFETY: a sized structure.
    if unsafe { K32GetPerformanceInfo(&mut perf, perf.cb) } == 0 {
        return u64::MAX;
    }
    (perf.CommitLimit.saturating_sub(perf.CommitTotal) * perf.PageSize) as u64 >> 20
}

/// Whether the measured defaults apply (`VICTORY_DEFAULTS` is not `0`).
/// The scripts set it to 0: they name everything, the console included.
pub fn on() -> bool {
    !std::env::var("VICTORY_DEFAULTS").is_ok_and(|v| v.trim() == "0")
}

/// SHA-256 of this victory.exe, as the release page lists it: a log names
/// the build it came from (a tester's log of an older build could not be
/// told from one of the newest but by what was missing in it).
pub fn exe_sha256() -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let bytes = std::fs::read(std::env::current_exe().ok()?).ok()?;
    let mut out = [0u8; 32];
    // SAFETY: the system's SHA-256 handle, our buffers with their lengths.
    let status = unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, bytes.as_ptr(), bytes.len() as u32, out.as_mut_ptr(), 32)
    };
    (status == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}

/// Sets every unset variable of the measured configuration. Runs before
/// any thread is started.
pub fn apply() {
    println!(
        "victory        {} (victory.exe SHA-256 {})",
        env!("CARGO_PKG_VERSION"),
        exe_sha256().as_deref().unwrap_or("unknown")
    );
    // Commit left: with a small pagefile the run pages or fails (a tester's
    // 16 GB machine had 1 GB left at the start and ran at 0.9 fps).
    let left = commit_left_mib();
    if left < 12 * 1024 {
        println!(
            "memory         WARNING: only {:.1} GB of commit left (RAM + pagefile). The game and this layer need about 20 GB: set the pagefile to \"System managed\" on an SSD.",
            left as f64 / 1024.0
        );
    }
    if !on() {
        return;
    }
    let (vram, card) = nvidia_card();
    let low_vram = vram > 0 && vram <= 6144;
    let dlss = has_dlss(&card);
    let mut set = Vec::new();
    let mut give = |k: &str, v: &str| {
        if std::env::var_os(k).is_none() {
            // SAFETY: called first thing in `main`, before any other thread exists.
            unsafe { std::env::set_var(k, v) };
            set.push(k.to_owned());
        }
    };
    // A card without DLSS (GTX, other vendors): the title's own temporal
    // upscaler instead, at half the output size on a 4-6 GB card, as
    // play-nvidia.ps1 sets it for such cards (the 3050's settings before
    // DLSS). Set first, so the DLSS settings below do not take their place.
    if !dlss {
        give("VICTORY_DLSS", "0");
        give("VICTORY_OWN_UPSCALER", "1");
        if low_vram {
            give("VICTORY_RENDER_SCALE", "0.5");
        }
    }
    for (k, v) in ALWAYS {
        give(k, v);
    }
    if low_vram {
        for (k, v) in LOW_VRAM {
            give(k, v);
        }
        guard_low_vram_overrides();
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
        "settings       {} of the measured defaults applied ({}, VRAM {vram} MiB{}; {}); VICTORY_DEFAULTS=0 turns them off",
        set.len(),
        if card.is_empty() { "no NVIDIA card found" } else { &card },
        if low_vram { ", 4-6 GB set" } else { "" },
        if dlss { "DLSS" } else { "no DLSS: the title's own upscaler" }
    );
}

/// Checks for desktop/Series-X overrides injected by external launchers (such
/// as Foxhound) that destabilize 4-6 GB GPUs: `VICTORY_LEVELS_ON_DEMAND=1`
/// disables `held_only()` and `VICTORY_TEXTURE_MAX_DIM`, blowing past a 4 GB
/// VRAM budget into `E_OUTOFMEMORY` / `DXGI_ERROR_DEVICE_HUNG`;
/// `VICTORY_RIPE_BLOCKS=0` risks GPU page faults on newly allocated texture
/// blocks; `VICTORY_CARD_AWAKE=1` wastes GPU cycles on laptops.
///
/// Unless `VICTORY_4GB_GUARD=0`, clamps those three back to 4 GB-safe values
/// and warns on any risky external overrides.
fn guard_low_vram_overrides() {
    let enforce = !std::env::var("VICTORY_4GB_GUARD").is_ok_and(|v| v.trim() == "0");
    let mut fixed = Vec::new();
    let mut warned = Vec::new();
    for &(key, unsafe_val, safe_val, why) in LOW_VRAM_CLAMPS {
        if std::env::var(key).ok().as_deref().map(str::trim) == Some(unsafe_val) {
            if enforce {
                // SAFETY: called first thing in `main`, before any other thread exists.
                unsafe { std::env::set_var(key, safe_val) };
                fixed.push(format!("{key}={unsafe_val} -> {safe_val} ({why})"));
            } else {
                warned.push(format!("{key}={unsafe_val} ({why})"));
            }
        }
    }
    if std::env::var("VICTORY_CARD_BUFFERS_MIN_KB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .is_some_and(|kb| kb < 1024)
    {
        warned.push("VICTORY_CARD_BUFFERS_MIN_KB<1024 (floods 4 GB VRAM with small buffers)".to_owned());
    }
    if !fixed.is_empty() {
        println!(
            "4GB guard      clamped unsafe launcher overrides (set VICTORY_4GB_GUARD=0 to allow): {}",
            fixed.join("; ")
        );
    }
    if !warned.is_empty() {
        println!(
            "4GB WARNING    external launcher set high-VRAM options that may OOM/hang 4 GB cards: {}",
            warned.join("; ")
        );
    }
}

const LOW_VRAM_CLAMPS: &[(&str, &str, &str, &str)] = &[
    ("VICTORY_LEVELS_ON_DEMAND", "1", "0", "disables held_only/texture cap on 4 GB"),
    ("VICTORY_RIPE_BLOCKS", "0", "2", "risks GPU page faults on new blocks"),
    ("VICTORY_CARD_AWAKE", "1", "0", "wastes GPU power/clock on 4 GB laptops"),
];

/// The title's own settings start-fg2.ps1 writes before every start
/// (bench\game-settings.ps1; the title writes its values back when it
/// closes): the UI at 1920x1080 instead of 3840x2160, and its ray-traced
/// dynamic shadows off (with them faces turned black at some angles).
const GAME_SETTINGS: &[(&[&str], &str, &str)] = &[
    (&["video", "uiResolution"], "width", "1920"),
    (&["video", "uiResolution"], "height", "1080"),
    (&["advancedGraphics"], "rtDynamicShadows", "false"),
];

/// `<leaf value="...">` inside the nested `parents` tags of `xml`, set to
/// `value`; whether it was found.
fn set_leaf(xml: &mut String, parents: &[&str], leaf: &str, value: &str) -> bool {
    let (mut from, mut to) = (0, xml.len());
    for p in parents {
        let Some(s) = xml[from..to].find(&format!("<{p}>")).map(|i| i + from) else { return false };
        let Some(e) = xml[s..].find(&format!("</{p}>")).map(|i| i + s) else { return false };
        (from, to) = (s, e);
    }
    let open = format!("<{leaf} value=\"");
    let Some(at) = xml[from..to].find(&open).map(|i| i + from + open.len()) else { return false };
    let Some(end) = xml[at..].find('"').map(|i| i + at) else { return false };
    xml.replace_range(at..end, value);
    true
}

/// Writes [`GAME_SETTINGS`] into the title's settings.xml under `data_dir`
/// (kept once as settings.xml.original), as start-fg2 does. A first start
/// has no file yet: the title makes it, and the next start sets it.
pub fn game_settings(data_dir: &std::path::Path) {
    if !on() {
        return;
    }
    let Ok(titles) = std::fs::read_dir(data_dir) else { return };
    for title in titles.filter_map(Result::ok) {
        let file = title.path().join(r"storage\settings\settings.xml");
        let Ok(mut xml) = std::fs::read_to_string(&file) else { continue };
        let before = xml.clone();
        let set = GAME_SETTINGS.iter().filter(|(p, leaf, v)| set_leaf(&mut xml, p, leaf, v)).count();
        if xml != before {
            let original = file.with_extension("xml.original");
            if !original.exists() {
                let _ = std::fs::write(&original, &before);
            }
            match std::fs::write(&file, &xml) {
                Ok(()) => println!("game settings  {set} of the title's settings set as the measured runs have them (UI 1920x1080, ray-traced shadows off)"),
                Err(e) => println!("game settings  not written: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn leaves_are_set_inside_their_parents() {
        let mut x = String::from("<video><uiResolution><width value=\"3840\" /><height value=\"2160\" /></uiResolution></video><advancedGraphics><rtDynamicShadows value=\"true\" /></advancedGraphics>");
        for (p, leaf, v) in super::GAME_SETTINGS {
            assert!(super::set_leaf(&mut x, p, leaf, v));
        }
        assert!(x.contains("<width value=\"1920\""));
        assert!(x.contains("<height value=\"1080\""));
        assert!(x.contains("<rtDynamicShadows value=\"false\""));
        assert!(!super::set_leaf(&mut x, &["nothing"], "width", "1"));
    }

    #[test]
    fn the_titles_file_is_written_and_kept_once() {
        let dir = std::env::temp_dir().join(format!("victory-gs-{}", std::process::id()));
        let settings = dir.join(r"7952987A\storage\settings");
        std::fs::create_dir_all(&settings).unwrap();
        let first = "<x><advancedGraphics>\n  <rtDynamicShadows value=\"true\" />\n</advancedGraphics></x>";
        std::fs::write(settings.join("settings.xml"), first).unwrap();
        super::game_settings(&dir);
        super::game_settings(&dir);
        let now = std::fs::read_to_string(settings.join("settings.xml")).unwrap();
        assert!(now.contains("rtDynamicShadows value=\"false\""));
        assert_eq!(std::fs::read_to_string(settings.join("settings.xml.original")).unwrap(), first);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dlss_by_card_name() {
        assert!(super::has_dlss("NVIDIA GeForce RTX 3050 Laptop GPU"));
        assert!(super::has_dlss("NVIDIA RTX A2000"));
        assert!(!super::has_dlss("NVIDIA GeForce GTX 1660 Ti"));
        assert!(!super::has_dlss(""));
    }

    #[test]
    fn rt_lists_are_hashes() {
        let s = super::skip_pipelines();
        assert!(!s.is_empty());
        assert!(s.split(',').all(|h| h.chars().all(|c| c.is_ascii_hexdigit())));
    }

    #[test]
    fn low_vram_clamps_target_unsafe_launcher_settings() {
        assert!(super::LOW_VRAM_CLAMPS.iter().any(|&(k, bad, good, _)| k == "VICTORY_LEVELS_ON_DEMAND" && bad == "1" && good == "0"));
        assert!(super::LOW_VRAM_CLAMPS.iter().any(|&(k, bad, good, _)| k == "VICTORY_RIPE_BLOCKS" && bad == "0" && good == "2"));
        assert!(super::LOW_VRAM_CLAMPS.iter().any(|&(k, bad, good, _)| k == "VICTORY_CARD_AWAKE" && bad == "1" && good == "0"));
    }
}
