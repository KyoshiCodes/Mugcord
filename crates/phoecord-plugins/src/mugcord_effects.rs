//! MugcordEffects: bounded, interactive seasonal, weather & disaster ambient effects engine
//! for Mugcord (`docs/MUGCORD_STUDIO_DESIGN.md`).
//!
//! Guardrails:
//! - Strictly capped at [`MAX_PARTICLES_CAP`] (64) active particles.
//! - Target [`FPS_CAP`] (30 FPS) step budget; skips simulation when unfocused/minimized.
//! - Supports growing snow-cap accumulation (`snow_bins` heightmap) and cursor-reactive wind.
//! - Audio is **off by default** and volume-capped at [`MAX_AUDIO_VOLUME`] (25%).

use crate::commands::local_message;
use phoecord_core::{
    Event, EventKind, Host, Layer, Manifest, MenuEntry, MenuKind, Plugin, UiEvent, Val, Verdict,
};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

pub const PLUGIN_ID: &str = "mugcord_effects";
const MENU_CYCLE: &str = "mugcord_effects_cycle";
const MENU_BURST: &str = "mugcord_effects_burst";

pub const MAX_PARTICLES_CAP: usize = 64;
pub const DEFAULT_PARTICLES: usize = 42;
pub const SNOW_BINS: usize = 128;
pub const MAX_SNOW_PX: f32 = 22.0;
pub const FPS_CAP: u32 = 30;
pub const MAX_AUDIO_VOLUME: i64 = 25;
pub const BURST_SPARKS: usize = 60;
pub const BURST_LIFE_SECS: f32 = 2.2;
const BURST_GRAVITY: f32 = 0.55;

/// Path to the lightweight cross-process preset file (`%APPDATA%\mugcord\effects-preset.txt`).
pub fn preset_sync_path() -> Option<std::path::PathBuf> {
    let base = preset_base_dir()?;
    Some(
        base.join(phoecord_core::names::CONFIG_DIR)
            .join("effects-preset.txt"),
    )
}

fn legacy_preset_path() -> Option<std::path::PathBuf> {
    Some(
        preset_base_dir()?
            .join("phoecord")
            .join("effects-preset.txt"),
    )
}

fn preset_base_dir() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    base
}

pub fn write_synced_preset(season: Season) {
    if let Some(path) = preset_sync_path() {
        let _ = write_preset_file(&path, season.as_str());
    }
}

/// Writes one preset name to the cross-process file (creating its folder); used live by the
/// overlay poll and by `/mugcord hud`.
pub fn write_preset_file(path: &std::path::Path, preset: &str) -> std::io::Result<()> {
    write_atomic(path, preset)
}

/// Replaces `path` in one step: a sibling temp file renamed over the target, so the overlay's
/// mtime poll and the loader's theme watcher never read a half-written file.
pub(crate) fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// The new file first, then the pre-rebrand `phoecord` one for a profile not migrated yet.
pub fn read_synced_preset() -> Option<String> {
    let path = preset_sync_path()?;
    let text = std::fs::read_to_string(path).or_else(|_| match legacy_preset_path() {
        Some(old) => std::fs::read_to_string(old),
        None => Err(std::io::ErrorKind::NotFound.into()),
    });
    text.ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub const PRESETS: &[&str] = &[
    "auto",
    "winter",
    "christmas",
    "blizzard",
    "spring",
    "summer",
    "autumn",
    "halloween",
    "storm",
    "lightning",
    "sandstorm",
    "tornado",
    "hurricane",
    "kyoshi",
    "celebration",
    "jarvis",
    "off",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Winter,
    Christmas,
    Blizzard,
    Spring,
    Summer,
    Autumn,
    Halloween,
    Storm,
    Lightning,
    Sandstorm,
    Tornado,
    Hurricane,
    Kyoshi,
    Celebration,
    Jarvis,
    Off,
}

impl Season {
    pub fn as_str(self) -> &'static str {
        match self {
            Season::Winter => "winter",
            Season::Christmas => "christmas",
            Season::Blizzard => "blizzard",
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Halloween => "halloween",
            Season::Storm => "storm",
            Season::Lightning => "lightning",
            Season::Sandstorm => "sandstorm",
            Season::Tornado => "tornado",
            Season::Hurricane => "hurricane",
            Season::Kyoshi => "kyoshi",
            Season::Celebration => "celebration",
            Season::Jarvis => "jarvis",
            Season::Off => "off",
        }
    }

    pub fn from_preset(preset: &str, month: u8) -> Self {
        match preset {
            "winter" => Season::Winter,
            "christmas" => Season::Christmas,
            "blizzard" => Season::Blizzard,
            "spring" => Season::Spring,
            "summer" => Season::Summer,
            "autumn" => Season::Autumn,
            "halloween" => Season::Halloween,
            "storm" => Season::Storm,
            "lightning" => Season::Lightning,
            "sandstorm" => Season::Sandstorm,
            "tornado" => Season::Tornado,
            "hurricane" => Season::Hurricane,
            "kyoshi" => Season::Kyoshi,
            "celebration" => Season::Celebration,
            "jarvis" => Season::Jarvis,
            "off" => Season::Off,
            _ => season_for_month(month),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Season::Kyoshi => Season::Winter,
            Season::Winter => Season::Christmas,
            Season::Christmas => Season::Blizzard,
            Season::Blizzard => Season::Spring,
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Halloween,
            Season::Halloween => Season::Storm,
            Season::Storm => Season::Lightning,
            Season::Lightning => Season::Sandstorm,
            Season::Sandstorm => Season::Tornado,
            Season::Tornado => Season::Hurricane,
            Season::Hurricane => Season::Celebration,
            Season::Celebration => Season::Jarvis,
            Season::Jarvis => Season::Off,
            Season::Off => Season::Kyoshi,
        }
    }

    /// Growing organic snowdrift accumulation enabled for snow/holiday winter presets.
    pub fn accumulates_on_panels(self) -> bool {
        matches!(self, Season::Winter | Season::Christmas | Season::Blizzard)
    }
}

/// Seconds the Jarvis hologram activation sequence plays when the HUD comes online.
pub const JARVIS_ACTIVATION_SECS: f32 = 3.4;

/// The boot lines the Jarvis hologram types out during activation, in order.
pub const JARVIS_BOOT_LINES: [&str; 4] = [
    "MUGCOD // J.A.R.V.I.S. MK II",
    "ARC REACTOR ......... ONLINE",
    "HOLOGRAPHIC FIELD ... LOCKED",
    "NEURAL LINK .......... 100%",
];

fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x) * (1.0 - x)
}

/// 0 at the moment the Jarvis HUD switches on, rising to 1 once activation has settled.
pub fn jarvis_activation(elapsed_secs: f32) -> f32 {
    (elapsed_secs / JARVIS_ACTIVATION_SECS).clamp(0.0, 1.0)
}

/// Corner brackets grow from 0 to their full length between 0.25 s and 1.25 s.
pub fn jarvis_bracket_reveal(elapsed_secs: f32) -> f32 {
    ease_out((elapsed_secs - 0.25) / 1.0)
}

/// Boot lines revealed so far: line `i` starts at 0.9 s + `i` * 0.34 s.
pub fn jarvis_boot_lines(elapsed_secs: f32) -> usize {
    let t = elapsed_secs - 0.9;
    if t < 0.0 {
        0
    } else {
        ((t / 0.34).floor() as usize + 1).min(JARVIS_BOOT_LINES.len())
    }
}

/// Characters of boot line `line` typed out so far (28 a second from its start time).
pub fn jarvis_typed_chars(elapsed_secs: f32, line: usize) -> usize {
    let start = 0.9 + line as f32 * 0.34;
    let total = JARVIS_BOOT_LINES.get(line).map_or(0, |l| l.len());
    if elapsed_secs <= start {
        0
    } else {
        (((elapsed_secs - start) * 28.0) as usize).min(total)
    }
}

/// Opacity (0..=1) of the boot readout: fades in from 0.9 s, out from 2.9 s to 3.4 s.
pub fn jarvis_boot_alpha(elapsed_secs: f32) -> f32 {
    let fade_in = ((elapsed_secs - 0.9) / 0.25).clamp(0.0, 1.0);
    let fade_out = ((JARVIS_ACTIVATION_SECS - elapsed_secs) / 0.5).clamp(0.0, 1.0);
    fade_in.min(fade_out)
}

/// Opacity (0..=1) of the centre reticle: opens at 0.15 s, closes between 1.15 s and 1.6 s.
pub fn jarvis_reticle_alpha(elapsed_secs: f32) -> f32 {
    let fade_in = ((elapsed_secs - 0.15) / 0.2).clamp(0.0, 1.0);
    let fade_out = ((1.6 - elapsed_secs) / 0.45).clamp(0.0, 1.0);
    fade_in.min(fade_out)
}

/// Current calendar month (1..=12) in the local timezone, falling back to UTC.
pub fn current_month() -> u8 {
    time::OffsetDateTime::now_local()
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        .month()
        .into()
}

/// Maps calendar month (1..=12) to its default ambient season.
pub fn season_for_month(month: u8) -> Season {
    match month {
        12 => Season::Christmas,
        1..=2 => Season::Winter,
        3..=5 => Season::Spring,
        6..=8 => Season::Summer,
        9 => Season::Autumn,
        10 => Season::Halloween,
        11 => Season::Autumn,
        _ => Season::Kyoshi,
    }
}

/// The small glyph put after an author's name while `season` is on: a snowflake for the winter
/// seasons, a blossom for spring and so on, or none when the effect shows nothing.
pub fn seasonal_glyph(season: Season) -> Option<(&'static str, u32)> {
    match season {
        Season::Winter => Some(("\u{2744}", 0x9AC7E7)),
        Season::Christmas | Season::Blizzard => Some(("\u{2744}", 0xE0483E)),
        Season::Spring => Some(("\u{2698}", 0xF0A7C4)),
        Season::Summer => Some(("\u{2600}", 0xF5C242)),
        Season::Autumn => Some(("\u{1F342}", 0xC77B3B)),
        Season::Halloween => Some(("\u{1F383}", 0xE07A26)),
        Season::Storm | Season::Lightning => Some(("\u{26A1}", 0xF5D442)),
        Season::Sandstorm => Some(("\u{1F336}", 0xD9A05B)),
        Season::Tornado | Season::Hurricane => Some(("\u{1F32A}", 0x9AA5B1)),
        Season::Kyoshi => Some(("\u{1F343}", 0x7FB069)),
        Season::Celebration => Some(("\u{1F389}", 0xE87BB0)),
        Season::Jarvis => Some(("\u{25C9}", 0x00D4FF)),
        Season::Off => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub alpha: f32,
    pub phase: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectsState {
    pub season: Season,
    pub max_particles: usize,
    pub pause_when_unfocused: bool,
    pub audio_enabled: bool,
    pub audio_volume: i64,
    pub time_secs: f32,
    pub lightning_flash: f32,
    pub next_lightning: f32,
    pub snow_bins: Vec<f32>,
    pub particles: Vec<Particle>,
    pub burst_sparks: Vec<Particle>,
}

impl Default for EffectsState {
    fn default() -> Self {
        Self::new(Season::Kyoshi, DEFAULT_PARTICLES)
    }
}

impl EffectsState {
    pub fn new(season: Season, max_particles: usize) -> Self {
        let cap = max_particles.min(MAX_PARTICLES_CAP);
        let mut s = Self {
            season,
            max_particles: cap,
            pause_when_unfocused: true,
            audio_enabled: false,
            audio_volume: 15,
            time_secs: 0.0,
            lightning_flash: 0.0,
            next_lightning: 3.5,
            snow_bins: vec![0.0; SNOW_BINS],
            particles: Vec::with_capacity(cap),
            burst_sparks: Vec::new(),
        };
        s.seed_particles();
        s
    }

    pub fn seed_particles(&mut self) {
        self.particles.clear();
        self.snow_bins.fill(0.0);
        self.lightning_flash = 0.0;
        self.burst_sparks.clear();
        if self.season == Season::Off || self.max_particles == 0 {
            return;
        }
        let (base_vx, base_vy) = match self.season {
            Season::Winter | Season::Christmas => (0.015, 0.065),
            Season::Blizzard => (-0.22, 0.19),
            Season::Spring => (0.035, 0.045),
            Season::Summer => (0.012, -0.035),
            Season::Autumn | Season::Halloween => (0.045, 0.055),
            Season::Storm | Season::Lightning => (-0.11, 0.36),
            Season::Sandstorm => (0.42, 0.04),
            Season::Tornado => (0.0, -0.08),
            Season::Hurricane => (-0.26, 0.28),
            Season::Kyoshi => (0.012, -0.025),
            Season::Celebration => (0.02, 0.095),
            Season::Jarvis => (0.02, -0.02),
            Season::Off => (0.0, 0.0),
        };
        for i in 0..self.max_particles {
            let fi = i as f32 / self.max_particles.max(1) as f32;
            let jitter = ((i * 37 + 13) % 100) as f32 / 100.0;
            self.particles.push(Particle {
                x: fi,
                y: jitter,
                vx: base_vx * (0.7 + 0.6 * jitter),
                vy: base_vy * (0.7 + 0.6 * fi),
                size: 2.0 + 3.0 * jitter,
                alpha: 0.28 + 0.38 * (1.0 - jitter),
                phase: jitter * std::f32::consts::TAU,
            });
        }
    }

    /// Spawns a radial confetti burst from near the bottom centre (no-op while off).
    pub fn burst(&mut self) {
        if self.season == Season::Off {
            return;
        }
        self.burst_sparks.clear();
        let origin_x = 0.5 + 0.3 * (self.time_secs * 2.1).sin();
        let origin_y = 0.78;
        for k in 0..BURST_SPARKS {
            let spread = (k as f32 / (BURST_SPARKS - 1) as f32 - 0.5) * 2.4;
            let angle = -std::f32::consts::FRAC_PI_2 + spread;
            let jitter = ((k * 53 + 29) % 100) as f32 / 100.0;
            let speed = 0.24 + 0.4 * jitter;
            self.burst_sparks.push(Particle {
                x: origin_x,
                y: origin_y,
                vx: speed * angle.cos(),
                vy: speed * angle.sin(),
                size: 1.6 + 2.2 * jitter,
                alpha: 0.95,
                phase: jitter * std::f32::consts::TAU,
            });
        }
    }

    /// Advances simulation by `dt_secs` with optional normalized cursor `(mx, my)` in `0..=1`.
    pub fn step_with_cursor(
        &mut self,
        dt_secs: f32,
        focused: bool,
        cursor: Option<(f32, f32)>,
    ) -> bool {
        if self.season == Season::Off || (self.pause_when_unfocused && !focused) {
            return false;
        }
        let dt = dt_secs.clamp(0.0, 1.0 / FPS_CAP as f32 * 2.0);
        self.time_secs += dt;

        // Lightning flash decay & trigger
        if self.season == Season::Lightning {
            self.lightning_flash = (self.lightning_flash - dt * 2.8).max(0.0);
            self.next_lightning -= dt;
            if self.next_lightning <= 0.0 {
                self.lightning_flash = 0.85;
                self.next_lightning = 3.0 + ((self.time_secs * 17.3).fract() * 5.0);
            }
        } else {
            self.lightning_flash = 0.0;
        }

        // Gentle snow melt/settle so snowdrifts stay organic and never overtake UI
        if self.season.accumulates_on_panels() {
            for b in &mut self.snow_bins {
                *b = (*b - dt * 0.04).max(0.0);
            }
        }

        let funnel_cx = 0.5 + 0.28 * (self.time_secs * 0.35).sin();
        for p in &mut self.particles {
            let prev_y = p.y;
            match self.season {
                Season::Tornado => {
                    // Swirling vortex funnel
                    let dy = p.y - 0.5;
                    let radius = 0.03 + 0.14 * (1.0 - p.y).clamp(0.0, 1.0);
                    p.phase = (p.phase + dt * (5.5 + 3.0 * (1.0 - p.y)))
                        .rem_euclid(std::f32::consts::TAU);
                    p.x = (funnel_cx + radius * p.phase.cos()).rem_euclid(1.0);
                    p.y = (p.y + p.vy * dt + dy * 0.02 * dt).rem_euclid(1.0);
                }
                Season::Hurricane => {
                    // Spiral eye + gusting rainband
                    let dx = p.x - 0.5;
                    let dy = p.y - 0.5;
                    let swirl_x = -dy * 0.65;
                    let swirl_y = dx * 0.65;
                    p.x = (p.x + (p.vx + swirl_x) * dt).rem_euclid(1.0);
                    p.y = (p.y + (p.vy + swirl_y) * dt).rem_euclid(1.0);
                }
                _ => {
                    let sway = (self.time_secs * 1.6 + p.phase).sin() * 0.012;
                    p.x = (p.x + (p.vx + sway) * dt).rem_euclid(1.0);
                    p.y = (p.y + p.vy * dt).rem_euclid(1.0);
                }
            }

            // Cursor-reactive wind repulsion
            if let Some((mx, my)) = cursor {
                let dx = p.x - mx;
                let dy = p.y - my;
                let dist2 = dx * dx + dy * dy;
                if dist2 > 0.0001 && dist2 < 0.018 {
                    let push = (0.018 - dist2) * 1.8 * dt;
                    p.x = (p.x + dx * push * 12.0).rem_euclid(1.0);
                    p.y = (p.y + dy * push * 12.0).rem_euclid(1.0);
                }
            }

            // Accumulate snow when a flake wraps past the bottom edge
            if self.season.accumulates_on_panels() && prev_y > 0.85 && p.y < 0.15 {
                let bin = ((p.x * SNOW_BINS as f32) as usize).min(SNOW_BINS - 1);
                let add = if self.season == Season::Blizzard {
                    0.85
                } else {
                    0.55
                };
                for offset in [-1isize, 0, 1] {
                    let idx = (bin as isize + offset).clamp(0, (SNOW_BINS - 1) as isize) as usize;
                    let weight = if offset == 0 { 1.0 } else { 0.55 };
                    self.snow_bins[idx] = (self.snow_bins[idx] + add * weight).min(MAX_SNOW_PX);
                }
            }
        }

        // Confetti burst sparks: fly, fall under gravity, fade out; no wrap-around
        if !self.burst_sparks.is_empty() {
            self.burst_sparks.retain_mut(|s| {
                s.vy += BURST_GRAVITY * dt;
                s.x += s.vx * dt;
                s.y += s.vy * dt;
                s.alpha -= dt / BURST_LIFE_SECS;
                s.alpha > 0.0 && s.y < 1.15
            });
        }
        true
    }

    pub fn step(&mut self, dt_secs: f32, focused: bool) -> bool {
        self.step_with_cursor(dt_secs, focused, None)
    }

    pub fn apply_host(&mut self, host: &dyn Host, month: u8) {
        let preset = host
            .setting("preset")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "auto".into());
        self.season = Season::from_preset(&preset, month);
        self.max_particles = host
            .setting("maxParticles")
            .and_then(|v| v.as_i64())
            .map(|n| n.clamp(0, MAX_PARTICLES_CAP as i64) as usize)
            .unwrap_or(DEFAULT_PARTICLES);
        self.pause_when_unfocused = host
            .setting("pauseWhenUnfocused")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        self.audio_enabled = host
            .setting("audioEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.audio_volume = host
            .setting("audioVolume")
            .and_then(|v| v.as_i64())
            .map(|n| n.clamp(0, MAX_AUDIO_VOLUME))
            .unwrap_or(15);
        self.seed_particles();
    }
}

#[derive(Clone, Default)]
pub struct EffectsModel(Arc<Mutex<EffectsState>>);

impl EffectsModel {
    pub fn state(&self) -> EffectsState {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(&mut EffectsState) -> R) -> R {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f(&mut guard)
    }
}

pub fn shared_effects() -> EffectsModel {
    static SHARED: OnceLock<EffectsModel> = OnceLock::new();
    SHARED.get_or_init(EffectsModel::default).clone()
}

/// The glyph for the live season, or none while MugcordEffects is off or the season shows nothing.
pub fn shared_glyph() -> Option<(&'static str, u32)> {
    seasonal_glyph(shared_effects().state().season)
}

pub struct MugcordEffects {
    manifest: Manifest,
    model: EffectsModel,
}

impl MugcordEffects {
    pub fn new() -> Self {
        Self::with_model(shared_effects())
    }

    pub fn with_model(model: EffectsModel) -> Self {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "MugcordEffects",
            env!("CARGO_PKG_VERSION"),
            "Bounded, interactive seasonal, weather & disaster ambient effects engine",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        m.menu = vec![
            MenuEntry::new(MENU_CYCLE, "mfx-cycle")
                .with_icon("Sparkles")
                .in_menu(MenuKind::TitleBar),
            MenuEntry::new(MENU_BURST, "mfx-burst")
                .with_icon("Star")
                .in_menu(MenuKind::TitleBar),
        ];
        Self { manifest: m, model }
    }
}

impl Default for MugcordEffects {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MugcordEffects {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn wants_gateway(&self) -> bool {
        true
    }

    fn wants(&self, kind: &EventKind) -> bool {
        matches!(
            kind,
            EventKind::Ui { .. } | EventKind::Dispatch { name: "READY" }
        )
    }

    fn on_event(&self, host: &mut dyn Host, event: Event<'_>) -> Verdict {
        match event {
            Event::Dispatch { name: "READY", .. } => {
                self.model.with_mut(|s| {
                    let month = current_month();
                    s.apply_host(host, month);
                    if let Some(saved) = read_synced_preset() {
                        s.season = Season::from_preset(&saved, month);
                        s.seed_particles();
                    }
                });
                Verdict::Pass
            }
            Event::Ui(UiEvent::TitleBarAction { entry, channel_id }) if entry == MENU_CYCLE => {
                self.cycle_effect(host, channel_id);
                Verdict::Pass
            }
            Event::Ui(UiEvent::TitleBarAction { entry, channel_id }) if entry == MENU_BURST => {
                self.fire_burst(host, channel_id);
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry, channel_id, ..
            }) if entry == MENU_CYCLE => {
                self.cycle_effect(host, (channel_id != 0).then_some(channel_id));
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry, channel_id, ..
            }) if entry == MENU_BURST => {
                self.fire_burst(host, (channel_id != 0).then_some(channel_id));
                Verdict::Pass
            }
            _ => Verdict::Pass,
        }
    }
}

impl MugcordEffects {
    fn cycle_effect(&self, host: &mut dyn Host, channel: Option<u64>) {
        let (season, count) = self.model.with_mut(|s| {
            s.season = s.season.next();
            s.seed_particles();
            (s.season, s.particles.len())
        });
        write_synced_preset(season);
        let title = host.t("mfx-title", &[]);
        let body = host.t(
            "mfx-switched",
            &[("preset", season.as_str()), ("count", &count.to_string())],
        );
        if let Some(ch) = channel {
            let msg = format!("**{title}:** {body}");
            let mut frame = local_message(ch, &msg);
            if let (Some(d), Some(g)) = (frame.get_mut("d"), host.channel_guild(ch)) {
                d.set("guild_id", Val::Str(g.to_string()));
            }
            host.emit_dispatch(frame);
        }
        host.notify(&title, &body);
    }

    fn fire_burst(&self, host: &mut dyn Host, channel: Option<u64>) {
        let sparks = self.model.with_mut(|s| {
            s.burst();
            s.burst_sparks.len()
        });
        let title = host.t("mfx-title", &[]);
        let body = host.t("mfx-burst-fired", &[("sparks", &sparks.to_string())]);
        if let Some(ch) = channel {
            let msg = format!("**{title}:** {body}");
            let mut frame = local_message(ch, &msg);
            if let (Some(d), Some(g)) = (frame.get_mut("d"), host.channel_guild(ch)) {
                d.set("guild_id", Val::Str(g.to_string()));
            }
            host.emit_dispatch(frame);
        }
        host.notify(&title, &body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_particle_cap_and_pause_when_unfocused() {
        let mut st = EffectsState::new(Season::Winter, 500);
        assert_eq!(st.particles.len(), MAX_PARTICLES_CAP);
        assert!(st.season.accumulates_on_panels());

        let before = st.particles[0].y;
        assert!(!st.step(0.033, false), "must pause when unfocused");
        assert_eq!(st.particles[0].y, before);

        assert!(st.step(0.033, true), "must step when focused");
        assert_ne!(st.particles[0].y, before);
    }

    #[test]
    fn snow_accumulates_over_time_and_stays_bounded() {
        let mut st = EffectsState::new(Season::Blizzard, 32);
        for _ in 0..300 {
            st.step(0.033, true);
        }
        let max_bin = st.snow_bins.iter().copied().fold(0.0f32, f32::max);
        assert!(max_bin > 0.5, "snow should accumulate over time");
        assert!(max_bin <= MAX_SNOW_PX, "snow must stay capped");
    }

    #[test]
    fn auto_season_and_cycle_cover_all_presets() {
        assert_eq!(season_for_month(12), Season::Christmas);
        assert_eq!(season_for_month(4), Season::Spring);
        assert_eq!(season_for_month(7), Season::Summer);
        assert_eq!(season_for_month(10), Season::Halloween);

        let mut s = Season::Kyoshi;
        let cycle = PRESETS.iter().filter(|p| **p != "auto").count();
        for _ in 0..cycle {
            s = s.next();
        }
        assert_eq!(s, Season::Kyoshi);

        let off = EffectsState::new(Season::Off, 30);
        assert!(off.particles.is_empty());
    }

    #[test]
    fn presets_parse_and_round_trip() {
        for name in PRESETS {
            if *name == "auto" {
                continue;
            }
            let season = Season::from_preset(name, 6);
            assert_eq!(season.as_str(), *name, "preset {name} should round-trip");
        }
        for month in 1..=12 {
            assert_eq!(Season::from_preset("auto", month), season_for_month(month));
            assert_eq!(Season::from_preset("bogus", month), season_for_month(month));
        }
    }

    #[test]
    fn current_month_is_calendar_month() {
        assert!((1..=12).contains(&current_month()));
    }

    #[test]
    fn seasonal_glyph_covers_every_season_and_off_shows_none() {
        let seasons = [
            Season::Winter,
            Season::Christmas,
            Season::Blizzard,
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Halloween,
            Season::Storm,
            Season::Lightning,
            Season::Sandstorm,
            Season::Tornado,
            Season::Hurricane,
            Season::Kyoshi,
            Season::Celebration,
            Season::Off,
        ];
        for season in seasons {
            let glyph = seasonal_glyph(season);
            assert_eq!(glyph.is_some(), season != Season::Off, "{season:?}");
            if let Some((text, color)) = glyph {
                assert!(!text.is_empty(), "{season:?}");
                assert_eq!(color & 0xFF00_0000, 0, "{season:?}");
            }
        }
        assert_eq!(seasonal_glyph(Season::Off), None);
    }

    #[test]
    fn burst_sparks_fly_fade_and_clear() {
        let mut st = EffectsState::new(Season::Celebration, 42);
        st.burst();
        assert_eq!(st.burst_sparks.len(), BURST_SPARKS);

        let y0 = st.burst_sparks[0].y;
        assert!(st.step(1.0 / FPS_CAP as f32, true));
        assert!(st.burst_sparks[0].y != y0, "sparks must move");

        let steps = (BURST_LIFE_SECS * FPS_CAP as f32) as usize + 2;
        for _ in 0..steps {
            st.step(1.0 / FPS_CAP as f32, true);
        }
        assert!(st.burst_sparks.is_empty(), "sparks fade away completely");
    }

    #[test]
    fn burst_is_gated_like_the_effects() {
        let mut off = EffectsState::new(Season::Off, 42);
        off.burst();
        assert!(off.burst_sparks.is_empty(), "off shows no burst");

        let mut st = EffectsState::new(Season::Winter, 42);
        st.burst();
        let alpha = st.burst_sparks[0].alpha;
        assert!(
            !st.step(0.033, false),
            "paused like the rest when unfocused"
        );
        assert_eq!(st.burst_sparks[0].alpha, alpha);
    }

    #[test]
    fn jarvis_activation_timeline_runs_through_its_phases() {
        assert_eq!(jarvis_activation(0.0), 0.0);
        assert_eq!(jarvis_activation(JARVIS_ACTIVATION_SECS), 1.0);
        assert_eq!(jarvis_activation(99.0), 1.0);

        assert_eq!(jarvis_bracket_reveal(0.0), 0.0);
        assert_eq!(jarvis_bracket_reveal(0.25), 0.0);
        assert_eq!(jarvis_bracket_reveal(1.25), 1.0);
        let mid = jarvis_bracket_reveal(0.75);
        assert!(mid > 0.5 && mid < 1.0, "eased in the middle: {mid}");

        assert_eq!(jarvis_boot_lines(0.0), 0);
        assert_eq!(jarvis_boot_lines(0.89), 0);
        assert_eq!(jarvis_boot_lines(0.9), 1);
        assert_eq!(jarvis_boot_lines(2.0), JARVIS_BOOT_LINES.len());
        assert_eq!(jarvis_boot_lines(99.0), JARVIS_BOOT_LINES.len());

        assert_eq!(jarvis_typed_chars(0.5, 0), 0);
        assert_eq!(jarvis_typed_chars(0.9, 0), 0);
        assert!(jarvis_typed_chars(1.0, 0) > 0);
        assert_eq!(jarvis_typed_chars(10.0, 0), JARVIS_BOOT_LINES[0].len());
        assert_eq!(jarvis_typed_chars(10.0, 99), 0);

        assert_eq!(jarvis_boot_alpha(0.0), 0.0);
        assert_eq!(jarvis_boot_alpha(1.5), 1.0);
        assert_eq!(jarvis_boot_alpha(JARVIS_ACTIVATION_SECS), 0.0);

        assert_eq!(jarvis_reticle_alpha(0.0), 0.0);
        assert_eq!(jarvis_reticle_alpha(0.6), 1.0);
        assert_eq!(jarvis_reticle_alpha(2.0), 0.0);
    }

    #[test]
    fn atomic_write_replaces_the_file_without_leaving_a_temp() {
        let dir = std::env::temp_dir().join(format!("mugcord-preset-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("effects-preset.txt");
        write_preset_file(&path, "off").unwrap();
        write_preset_file(&path, "jarvis").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "jarvis");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path() != path)
            .collect();
        assert!(leftovers.is_empty(), "no temp files left: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
