#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::process::Command;

fn launcher_at(dir: &Path, cache: &str) -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_victory"));
    cli.current_dir(dir)
        .env("VICTORY_CONFIG", "")
        .env("VICTORY_DEFAULTS", "0")
        .env("VICTORY_CACHE_DIR", cache)
        .env("VICTORY_DATA_DIR", "test data");
    cli
}

#[test]
fn warm_and_preload_accept_a_fresh_cache_from_a_launcher_working_directory() {
    let launcher = tempfile::tempdir().unwrap();
    let dir = launcher.path();
    fs::create_dir(dir.join("title folder")).unwrap();

    for command in ["warm", "preload"] {
        let cache = format!("{command} cache");
        let output = launcher_at(dir, &cache)
            .args([command, "title folder", "--jobs", "1"])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{command}: {output:?}");
        assert!(stdout.contains("0 pipelines known"), "{stdout}");
        assert!(stdout.contains("pipeline book are separate"), "{stdout}");
        assert!(dir.join(&cache).join("shaders").is_dir());
        assert!(dir.join(&cache).join("pipelines").is_dir());
    }
}

#[test]
fn preload_with_absolute_paths_exits_cleanly_with_twelve_configured_workers() {
    let launcher = tempfile::tempdir().unwrap();
    let install = tempfile::tempdir().unwrap();
    let cache = install.path().join("fresh runner cache");
    let title = install.path().join("title folder");
    fs::create_dir(&title).unwrap();
    let output = launcher_at(launcher.path(), cache.to_str().unwrap())
        .arg("preload")
        .arg(title)
        .args(["--jobs", "12"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout.contains("0 pipelines known"), "{stdout}");
    assert!(stdout.contains("0 to make, 12 processes"), "{stdout}");
    assert!(cache.join("shaders").is_dir());
    assert!(cache.join("pipelines").is_dir());
    assert!(!cache.join("pipelines/warm-done.txt").exists());
    assert!(!launcher.path().join("fresh runner cache").exists());
}

#[test]
fn warm_reads_the_pipeline_book_from_the_selected_cache() {
    let launcher = tempfile::tempdir().unwrap();
    let dir = launcher.path();
    let cache = "existing cache";
    let pipeline_dir = dir.join(cache).join("pipelines");
    fs::create_dir_all(&pipeline_dir).unwrap();
    // One length-prefixed key. A zero limit exercises discovery without
    // sending the synthetic record to a graphics driver.
    let mut book = 16u32.to_le_bytes().to_vec();
    book.extend([0x42; 16]);
    fs::write(pipeline_dir.join("known-pipelines.bin"), &book).unwrap();

    let output = launcher_at(dir, cache)
        .args(["warm", "--limit", "0", "--jobs", "1"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 pipelines known"));
    assert_eq!(fs::read(pipeline_dir.join("known-pipelines.bin")).unwrap(), book);
}

#[test]
fn preload_reports_a_missing_shader_input_relative_to_the_launcher() {
    let launcher = tempfile::tempdir().unwrap();
    let output = launcher_at(launcher.path(), "cold cache")
        .args(["preload", "missing title folder", "--jobs", "1"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains("opening shader input missing title folder"), "{stderr}");
}
