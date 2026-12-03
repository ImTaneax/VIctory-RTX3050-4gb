//! `VICTORY_TEXTURE_QUALITY` = `full` (the default: unchanged) | `high` |
//! `medium` | `half` | `low`: host copies of large textures the title fills are
//! made without their top level(s), for the whole run, to take less of the card.
//!
//! - `high`: a texture whose top level is 2048 or more on a side loses that level.
//! - `medium`: 1024+ loses its top level; 4096+ loses its top two.
//! - `half`: 256+ loses its top level (half resolution on each side, ~75% VRAM saved).
//! - `low`: 64+ loses its top level; 512+ loses its top two (~93.75% VRAM saved on large textures).
//!
//! The sizes are evaluated at the level the copy would otherwise begin at
//! (relative to the first mip its views stream from), so streamed textures that
//! already start past level 0 are still reduced. Screen art (non-power-of-two
//! dimensions or uncompressed 8-bit RGBA8/BGRA8 colour: loading screens, menus,
//! HUD, map art) is always kept at full resolution.
//!
//! Ported from trustno1-coder/VIctory-NVIDIA (`8be4e038`, `c6355687`, `a4e55614`,
//! `0ca3bd2e`, GPL-3.0).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::{Resource, ResourceDesc, This, base_level_raw, fills, footprint, held_only};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quality {
    Full,
    High,
    Medium,
    Half,
    Low,
}

impl Quality {
    pub(crate) fn parse(value: Option<&str>) -> Quality {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("high") => Quality::High,
            Some("medium") => Quality::Medium,
            Some("half") => Quality::Half,
            Some("low") => Quality::Low,
            _ => Quality::Full,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Quality::Full => "full",
            Quality::High => "high",
            Quality::Medium => "medium",
            Quality::Half => "half",
            Quality::Low => "low",
        }
    }

    pub(crate) fn dropped(self, width: u64, height: u32) -> u32 {
        let side = width.max(u64::from(height));
        match self {
            Quality::Full => 0,
            Quality::High => u32::from(side >= 2048),
            Quality::Medium if side >= 4096 => 2,
            Quality::Medium => u32::from(side >= 1024),
            Quality::Half => u32::from(side >= 256),
            Quality::Low if side >= 512 => 2,
            Quality::Low => u32::from(side >= 64),
        }
    }
}

pub(crate) fn mode() -> Quality {
    static MODE: std::sync::OnceLock<Quality> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let q = Quality::parse(std::env::var("VICTORY_TEXTURE_QUALITY").ok().as_deref());
        if q != Quality::Full {
            tracing::info!(
                quality = q.name(),
                "texture quality: large textures' host copies are made without their top level(s) (VICTORY_TEXTURE_QUALITY)"
            );
        }
        q
    })
}

pub(super) fn target_of(desc: &ResourceDesc, q: Quality, from: u32) -> u32 {
    why_not_desc(desc, q, from).unwrap_or(from)
}

pub(super) fn why_not_desc(desc: &ResourceDesc, q: Quality, from: u32) -> Result<u32, Why> {
    const TEXTURE_2D: u32 = 3;
    if q == Quality::Full {
        return Err(Why::Other);
    }
    if !fills(desc) {
        return Err(Why::NotPoolPlaceable);
    }
    if desc.dimension != TEXTURE_2D || desc.depth_or_array_size != 1 {
        return Err(Why::ArrayCube3d);
    }
    if desc.sample_count > 1 {
        return Err(Why::ClearOrSamples);
    }
    let levels = u32::from(desc.mip_levels);
    if levels <= 1 {
        return Err(Why::OneLevel);
    }
    let Some(t) = super::texture_layout(desc) else {
        return Err(Why::Other);
    };
    if t.planes.len() != 1 {
        return Err(Why::Other);
    }
    if t.planes[0].layout.desc.swizzle.xor() {
        return Err(Why::Xor);
    }
    let dropped = q.dropped((desc.width >> from.min(63)).max(1), (desc.height >> from.min(31)).max(1));
    if dropped == 0 {
        return Err(Why::UnderThreshold);
    }
    let want = from.saturating_add(dropped);
    if want >= levels {
        return Err(Why::OneLevel);
    }
    let cut = base_level_raw(desc, want);
    if cut <= from {
        return Err(Why::CannotBeginLower);
    }
    screen_art(desc)?;
    Ok(cut)
}

/// Screen art (loading-screen illustrations, menu, HUD, map images) stays whole
/// regardless of `VICTORY_TEXTURE_QUALITY`: non-power-of-two sides or
/// uncompressed 8-bit RGBA8/BGRA8 colour formats.
pub(super) fn screen_art(desc: &ResourceDesc) -> Result<(), Why> {
    if !desc.width.is_power_of_two() || !desc.height.is_power_of_two() {
        return Err(Why::ScreenArtSize);
    }
    if uncompressed_colour(super::pc_format(desc.format)) {
        return Err(Why::ScreenArtFormat);
    }
    Ok(())
}

fn uncompressed_colour(format: u32) -> bool {
    matches!(format, 27..=32 | 87 | 88 | 90..=93)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Reduced = 0,
    UnderThreshold = 1,
    ArrayCube3d = 2,
    OneLevel = 3,
    Xor = 4,
    ClearOrSamples = 5,
    LevelsOnDemand = 6,
    NotPoolPlaceable = 7,
    AliasOrWritten = 8,
    CannotBeginLower = 9,
    Other = 10,
    ScreenArtSize = 11,
    ScreenArtFormat = 12,
}

const WHYS: usize = 13;

const CUT: u32 = 1;
const NOT_CUT: u32 = 2;

fn kind_why(r: &Resource) -> Result<(), Why> {
    if !held_only() {
        return Err(Why::Other);
    }
    if crate::tiles::wanted() {
        return Err(Why::LevelsOnDemand);
    }
    if !r.host.placed.load(Relaxed) || !crate::pool::on() {
        return Err(Why::NotPoolPlaceable);
    }
    if r.host.clear.is_some() {
        return Err(Why::ClearOrSamples);
    }
    if !fills(&r.desc) {
        return Err(Why::NotPoolPlaceable);
    }
    Ok(())
}

fn eligible(r: &Resource) -> bool {
    match r.host.cut.load(Relaxed) {
        CUT => true,
        NOT_CUT => false,
        _ => {
            mode() != Quality::Full
                && kind_why(r).is_ok()
                && !crate::texture::host_wrote(std::ptr::from_ref(r) as usize)
        }
    }
}

pub(super) fn cut(this: This, r: &Resource, from: u32, aliased: bool) -> Result<u32, Why> {
    let q = mode();
    if q == Quality::Full {
        return Err(Why::Other);
    }
    if r.host.cut.load(Relaxed) == NOT_CUT {
        kind_why(r)?;
        why_not_desc(&r.desc, q, from)?;
        return Err(Why::AliasOrWritten);
    }
    if r.host.cut.load(Relaxed) != CUT {
        let decided = kind_why(r).and_then(|()| {
            if aliased || crate::texture::host_wrote(this as usize) {
                Err(Why::AliasOrWritten)
            } else {
                Ok(())
            }
        });
        r.host.cut.store(if decided.is_ok() { CUT } else { NOT_CUT }, Relaxed);
        decided?;
    }
    why_not_desc(&r.desc, q, from)
}

pub(super) fn target(r: &Resource, from: u32) -> u32 {
    if mode() == Quality::Full || !eligible(r) {
        return from;
    }
    target_of(&r.desc, mode(), from)
}

pub(super) fn saved(desc: &ResourceDesc, from: u32, cut: u32) -> u64 {
    if cut <= from {
        return 0;
    }
    let size = |base: u32| {
        footprint(&if base == 0 { *desc } else { desc.from_level(base) }).map_or(0, |f| f.size)
    };
    size(from).saturating_sub(size(cut))
}

pub(crate) static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static CENSUS: [[AtomicU64; 2]; WHYS] = [const { [const { AtomicU64::new(0) }; 2] }; WHYS];

pub(super) fn census(why: Why, bytes: u64) {
    CENSUS[why as usize][0].fetch_add(1, Relaxed);
    CENSUS[why as usize][1].fetch_add(bytes, Relaxed);
}

pub(super) fn made(bytes: u64, from_views: bool) {
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(bytes, Relaxed);
    COUNTS[2].fetch_add(1, Relaxed);
    COUNTS[3].fetch_add(bytes, Relaxed);
    COUNTS[4].fetch_add(u64::from(from_views), Relaxed);
}

pub(super) fn gone(bytes: u64) {
    COUNTS[0].fetch_sub(1, Relaxed);
    COUNTS[1].fetch_sub(bytes, Relaxed);
}

const EVERY: u64 = 600;

pub(crate) fn report(frame: u64) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let q = mode();
    if q == Quality::Full {
        return;
    }
    let last = LAST.load(Relaxed);
    if frame < last.saturating_add(EVERY)
        || LAST.compare_exchange(last, frame, Relaxed, Relaxed).is_err()
    {
        return;
    }
    let [alive, saved, made, made_saved, from_views] = COUNTS.each_ref().map(|n| n.load(Relaxed));
    let c = CENSUS.each_ref().map(|w| (w[0].load(Relaxed), w[1].load(Relaxed) >> 20));
    tracing::info!(
        "texture quality {} (VICTORY_TEXTURE_QUALITY), frame {frame}: textures reduced now {alive}, {} MB saved versus full; \
         since the start {made} reduced copies made ({from_views} begun past level 0 by their views), {} MB saved; \
         census (copies, MB): reduced {:?}, under_threshold {:?}, array_cube_3d {:?}, one_level {:?}, xor {:?}, \
         clear_or_msaa {:?}, tiled {:?}, not_poolable {:?}, alias_or_written {:?}, cannot_lower {:?}, other {:?}, \
         screen_art_size {:?}, screen_art_format {:?}",
        q.name(),
        saved >> 20,
        made_saved >> 20,
        c[0],
        c[1],
        c[2],
        c[3],
        c[4],
        c[5],
        c[6],
        c[7],
        c[8],
        c[9],
        c[10],
        c[11],
        c[12],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const BC7: u32 = 98;
    const RGBA8: u32 = 28;
    const BC1: u32 = 71;

    fn texture(width: u64, height: u32, format: u32, mip_levels: u16) -> ResourceDesc {
        ResourceDesc {
            dimension: 3,
            alignment: 0,
            width,
            height,
            depth_or_array_size: 1,
            mip_levels,
            format,
            sample_count: 1,
            sample_quality: 0,
            layout: 0,
            flags: 0,
        }
    }

    fn cut_of(desc: &ResourceDesc, q: Quality) -> u32 {
        target_of(desc, q, 0)
    }

    #[test]
    fn the_setting_is_read_from_its_value() {
        assert_eq!(Quality::parse(None), Quality::Full);
        assert_eq!(Quality::parse(Some("")), Quality::Full);
        assert_eq!(Quality::parse(Some("full")), Quality::Full);
        assert_eq!(Quality::parse(Some("low")), Quality::Low);
        assert_eq!(Quality::parse(Some("lowest")), Quality::Full);
        assert_eq!(Quality::parse(Some(" HIGH ")), Quality::High);
        assert_eq!(Quality::parse(Some("medium")), Quality::Medium);
        assert_eq!(Quality::parse(Some("Half")), Quality::Half);
    }

    #[test]
    fn levels_dropped_by_the_longer_side() {
        use Quality::*;
        for (w, h, full, high, medium, half, low) in [
            (64u64, 64u32, 0, 0, 0, 0, 1),
            (256, 256, 0, 0, 0, 1, 1),
            (512, 512, 0, 0, 0, 1, 2),
            (1024, 1024, 0, 0, 1, 1, 2),
            (2048, 2048, 0, 1, 1, 1, 2),
            (4096, 4096, 0, 1, 2, 1, 2),
        ] {
            assert_eq!(
                (Full.dropped(w, h), High.dropped(w, h), Medium.dropped(w, h), Half.dropped(w, h), Low.dropped(w, h)),
                (full, high, medium, half, low),
                "{w}x{h}"
            );
        }
    }

    #[test]
    fn the_cut_follows_the_level_the_views_begin_at() {
        let desc = texture(4096, 4096, BC7, 13);
        assert_eq!(target_of(&desc, Quality::Half, 2), 3);
        assert_eq!(target_of(&desc, Quality::Medium, 2), 3);
        assert_eq!(target_of(&desc, Quality::Low, 2), 4);
        assert_eq!(target_of(&desc, Quality::High, 2), 2);
        assert_eq!(why_not_desc(&desc, Quality::High, 2), Err(Why::UnderThreshold));
        assert_eq!(target_of(&desc, Quality::Full, 2), 2);
        assert_eq!(target_of(&desc, Quality::Half, 3), 4);
        assert_eq!(why_not_desc(&desc, Quality::Half, 5), Err(Why::UnderThreshold));
        for from in 0..12 {
            let cut = target_of(&desc, Quality::Half, from);
            assert!(cut >= from && cut < 13, "{from} -> {cut}");
            assert_eq!(cut, base_level_raw(&desc, cut).max(from), "{from} -> {cut}");
        }
    }

    #[test]
    fn screen_art_and_non_world_textures_stay_whole() {
        const BGRA8_SRGB: u32 = 91;
        for (w, h) in [(1920u64, 1080u32), (3840, 2160), (2048, 1152), (2560, 1440), (1280, 720)] {
            let art = texture(w, h, BC7, 8);
            for q in [Quality::High, Quality::Medium, Quality::Low, Quality::Half] {
                assert!(why_not_desc(&art, q, 0).is_err(), "{w}x{h} {q:?}");
            }
            assert_eq!(why_not_desc(&art, Quality::Half, 0), Err(Why::ScreenArtSize));
        }
        for format in [RGBA8, 29, 87, BGRA8_SRGB] {
            assert_eq!(why_not_desc(&texture(2048, 2048, format, 12), Quality::Half, 0), Err(Why::ScreenArtFormat));
        }
        for (w, h) in [(2048u64, 2048u32), (2048, 1024), (512, 4096), (256, 256)] {
            assert!(why_not_desc(&texture(w, h, BC7, 10), Quality::Half, 0).is_ok(), "{w}x{h}");
        }
        assert!(why_not_desc(&texture(2048, 2048, BC1, 12), Quality::Half, 0).is_ok());
        assert_eq!(cut_of(&texture(4096, 4096, BC7, 1), Quality::Low), 0);
        let array = ResourceDesc { depth_or_array_size: 6, ..texture(2048, 2048, BC7, 12) };
        assert_eq!(why_not_desc(&array, Quality::Half, 0), Err(Why::ArrayCube3d));
        let target = ResourceDesc { flags: 1, ..texture(2048, 2048, BC7, 12) };
        assert_eq!(why_not_desc(&target, Quality::Half, 0), Err(Why::NotPoolPlaceable));
    }

    #[test]
    fn saved_bytes_reflect_dropped_mips() {
        let desc = texture(4096, 4096, BC7, 13);
        let cut = desc.from_level(cut_of(&desc, Quality::Medium));
        assert_eq!((cut.width, cut.height, cut.mip_levels), (1024, 1024, 11));
        let whole = footprint(&desc).unwrap().size;
        let kept = footprint(&cut).unwrap().size;
        assert!(kept * 14 < whole && kept * 18 > whole, "{kept} of {whole}");
        assert_eq!(saved(&desc, 0, 2), whole - kept);
        assert_eq!(saved(&desc, 2, 2), 0);
        assert_eq!(saved(&desc, 1, 2), footprint(&desc.from_level(1)).unwrap().size - kept);
    }
}
