//! MugcordEffects: bounded, pass-through seasonal & event ambient effects engine for Mugcord
//! (MVP 2 per `docs/MUGCORD_STUDIO_DESIGN.md`).
//!
//! Hard performance & comfort guardrails:
//! - Strictly capped at [`MAX_PARTICLES_CAP`] (40) active particles.
//! - Target [`FPS_CAP`] (30 FPS) step budget; completely skips simulation when unfocused/minimized
//!   and `pauseWhenUnfocused` is enabled.
//! - Audio is **off by default** and volume-capped at [`MAX_AUDIO_VOLUME`] (25%).
//! - Presets: `auto`, `winter`, `spring`, `summer`, `autumn`, `storm`, `kyoshi`, `celebration`,
//!   `off`.

use phoecord_core::{
    Event, EventKind, Host, Layer, Manifest, MenuEntry, MenuKind, Plugin, UiEvent, Verdict,
};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

pub const PLUGIN_ID: &str = "mugcord_effects";
const MENU_CYCLE: &str = "mugcord_effects_cycle";

pub const MAX_PARTICLES_CAP: usize = 40;
pub const DEFAULT_PARTICLES: usize = 32;
pub const FPS_CAP: u32 = 30;
pub const MAX_AUDIO_VOLUME: i64 = 25;

pub const PRESETS: &[&str] = &[
    "auto",
    "winter",
    "spring",
    "summer",
    "autumn",
    "storm",
    "kyoshi",
    "celebration",
    "off",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
    Storm,
    Kyoshi,
    Celebration,
    Off,
}

impl Season {
    pub fn as_str(self) -> &'static str {
        match self {
            Season::Winter => "winter",
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Storm => "storm",
            Season::Kyoshi => "kyoshi",
            Season::Celebration => "celebration",
            Season::Off => "off",
        }
    }

    pub fn from_preset(preset: &str, month: u8) -> Self {
        match preset {
            "winter" => Season::Winter,
            "spring" => Season::Spring,
            "summer" => Season::Summer,
            "autumn" => Season::Autumn,
            "storm" => Season::Storm,
            "kyoshi" => Season::Kyoshi,
            "celebration" => Season::Celebration,
            "off" => Season::Off,
            _ => season_for_month(month),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Season::Kyoshi => Season::Winter,
            Season::Winter => Season::Spring,
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Storm,
            Season::Storm => Season::Celebration,
            Season::Celebration => Season::Off,
            Season::Off => Season::Kyoshi,
        }
    }

    /// Subtle panel-top accumulation cap enabled for winter snow themes.
    pub fn accumulates_on_panels(self) -> bool {
        matches!(self, Season::Winter)
    }
}

/// Maps calendar month (1..=12) to its default ambient season.
pub fn season_for_month(month: u8) -> Season {
    match month {
        12 | 1 | 2 => Season::Winter,
        3 | 4 | 5 => Season::Spring,
        6 | 7 | 8 => Season::Summer,
        9 | 10 | 11 => Season::Autumn,
        _ => Season::Kyoshi,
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectsState {
    pub season: Season,
    pub max_particles: usize,
    pub pause_when_unfocused: bool,
    pub audio_enabled: bool,
    pub audio_volume: i64,
    pub particles: Vec<Particle>,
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
            particles: Vec::with_capacity(cap),
        };
        s.seed_particles();
        s
    }

    pub fn seed_particles(&mut self) {
        self.particles.clear();
        if self.season == Season::Off || self.max_particles == 0 {
            return;
        }
        let (base_vx, base_vy) = match self.season {
            Season::Winter => (0.015, 0.06),
            Season::Spring => (0.035, 0.045),
            Season::Summer => (0.01, -0.035),
            Season::Autumn => (0.04, 0.055),
            Season::Storm => (-0.09, 0.32),
            Season::Kyoshi => (0.012, -0.025),
            Season::Celebration => (0.02, 0.09),
            Season::Off => (0.0, 0.0),
        };
        for i in 0..self.max_particles {
            let fi = i as f32 / self.max_particles.max(1) as f32;
            let jitter = ((i * 37) % 100) as f32 / 100.0;
            self.particles.push(Particle {
                x: fi,
                y: jitter,
                vx: base_vx * (0.7 + 0.6 * jitter),
                vy: base_vy * (0.7 + 0.6 * fi),
                size: 2.0 + 3.0 * jitter,
                alpha: 0.25 + 0.35 * (1.0 - jitter),
            });
        }
    }

    /// Advances simulation by `dt_secs`. Returns `false` when paused/off (zero work performed).
    pub fn step(&mut self, dt_secs: f32, focused: bool) -> bool {
        if self.season == Season::Off || (self.pause_when_unfocused && !focused) {
            return false;
        }
        let dt = dt_secs.clamp(0.0, 1.0 / FPS_CAP as f32 * 2.0);
        for p in &mut self.particles {
            p.x = (p.x + p.vx * dt).rem_euclid(1.0);
            p.y = (p.y + p.vy * dt).rem_euclid(1.0);
        }
        true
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
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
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
            "Bounded, pass-through seasonal & event ambient effects engine",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        m.menu = vec![
            MenuEntry::new(MENU_CYCLE, "mfx-cycle")
                .with_icon("Sparkles")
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

    fn wants(&self, kind: &EventKind) -> bool {
        matches!(kind, EventKind::Ui { .. } | EventKind::Dispatch { name: "READY" })
    }

    fn on_event(&self, host: &mut dyn Host, event: Event<'_>) -> Verdict {
        match event {
            Event::Dispatch { name: "READY", .. } => {
                self.model.with_mut(|s| s.apply_host(host, 12));
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction { entry, .. }) if entry == MENU_CYCLE => {
                let (season, count) = self.model.with_mut(|s| {
                    s.season = s.season.next();
                    s.seed_particles();
                    (s.season, s.particles.len())
                });
                let title = host.t("mfx-title", &[]);
                let body = host.t(
                    "mfx-switched",
                    &[
                        ("preset", season.as_str()),
                        ("count", &count.to_string()),
                    ],
                );
                host.notify(&title, &body);
                Verdict::Pass
            }
            _ => Verdict::Pass,
        }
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
    fn auto_season_and_cycle_cover_all_presets() {
        assert_eq!(season_for_month(12), Season::Winter);
        assert_eq!(season_for_month(4), Season::Spring);
        assert_eq!(season_for_month(7), Season::Summer);
        assert_eq!(season_for_month(10), Season::Autumn);

        let mut s = Season::Kyoshi;
        for _ in 0..8 {
            s = s.next();
        }
        assert_eq!(s, Season::Kyoshi);

        let off = EffectsState::new(Season::Off, 30);
        assert!(off.particles.is_empty());
    }
}
