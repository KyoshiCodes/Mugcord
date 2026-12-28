//! MugcordNameStyle: client-side username color, gradient & pattern flair for Mugcord
//! (MVP 1 per `docs/MUGCORD_STUDIO_DESIGN.md`).
//!
//! Zero external network calls and purely local/client-side:
//! - Presets: `kyoshi_gold_jade`, `sakura_dawn`, `storm_cyan`, `obsidian_gold`, `custom`.
//! - Pattern modes: `solid`, `gradient`, `pulse`, `shimmer`.
//! - Icon choices: `none`, `war-fan`, `jade-seal`, `spirit-lantern` (kept in the config; no glyph
//!   is drawn after names until real icon art is shipped).
//! - Exposes [`shared_style`] so the loader's message-header hook can read the active color for a
//!   given animation phase without duplicating config parsing.

use crate::commands::local_message;
use phoecord_core::{
    Event, EventKind, Host, Layer, Manifest, MenuEntry, MenuKind, Plugin, UiEvent, Val, Verdict,
};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

pub const PLUGIN_ID: &str = "mugcord_name_style";
const MENU_PREVIEW: &str = "mugcord_name_style_preview";

pub const PRESETS: &[&str] = &[
    "kyoshi_gold_jade",
    "sakura_dawn",
    "storm_cyan",
    "obsidian_gold",
    "custom",
];

pub const PATTERNS: &[&str] = &["solid", "gradient", "pulse", "shimmer"];
pub const ICONS: &[&str] = &["none", "war-fan", "jade-seal", "spirit-lantern"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameStyleConfig {
    pub preset: String,
    pub pattern: String,
    pub icon: String,
    pub primary_rgb: u32,
    pub secondary_rgb: u32,
    pub apply_to_self_only: bool,
}

impl Default for NameStyleConfig {
    fn default() -> Self {
        Self {
            preset: "kyoshi_gold_jade".into(),
            pattern: "gradient".into(),
            icon: "none".into(),
            primary_rgb: 0xe6b84c,
            secondary_rgb: 0x3bff9c,
            apply_to_self_only: true,
        }
    }
}

pub fn parse_hex_rgb(input: &str) -> Option<u32> {
    let s = input.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

pub fn preset_colors(preset: &str) -> Option<(u32, u32)> {
    match preset {
        "kyoshi_gold_jade" => Some((0xe6b84c, 0x3bff9c)),
        "sakura_dawn" => Some((0xf7b8cc, 0xe6b84c)),
        "storm_cyan" => Some((0x38bdf8, 0x3bff9c)),
        "obsidian_gold" => Some((0xf5d77f, 0xd4a843)),
        _ => None,
    }
}

/// Linearly interpolates between two `0xRRGGBB` colors with `t` clamped to `[0.0, 1.0]`.
pub fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

impl NameStyleConfig {
    pub fn from_host(host: &dyn Host) -> Self {
        let mut cfg = Self::default();
        if let Some(p) = host
            .setting("preset")
            .and_then(|v| v.as_str().map(str::to_string))
            && PRESETS.contains(&p.as_str())
        {
            cfg.preset = p;
        }
        if let Some(pat) = host
            .setting("pattern")
            .and_then(|v| v.as_str().map(str::to_string))
            && PATTERNS.contains(&pat.as_str())
        {
            cfg.pattern = pat;
        }
        if let Some(ic) = host
            .setting("icon")
            .and_then(|v| v.as_str().map(str::to_string))
            && ICONS.contains(&ic.as_str())
        {
            cfg.icon = ic;
        }
        if let Some((a, b)) = preset_colors(&cfg.preset) {
            cfg.primary_rgb = a;
            cfg.secondary_rgb = b;
        } else {
            if let Some(rgb) = host
                .setting("primaryColor")
                .and_then(|v| v.as_str().and_then(parse_hex_rgb))
            {
                cfg.primary_rgb = rgb;
            }
            if let Some(rgb) = host
                .setting("secondaryColor")
                .and_then(|v| v.as_str().and_then(parse_hex_rgb))
            {
                cfg.secondary_rgb = rgb;
            }
        }
        if let Some(b) = host.setting("applyToSelfOnly").and_then(|v| v.as_bool()) {
            cfg.apply_to_self_only = b;
        }
        cfg
    }

    /// Whether the style is drawn for `author`: everyone, or only the signed-in account `me`.
    pub fn applies_to(&self, me: Option<u64>, author: u64) -> bool {
        !self.apply_to_self_only || me == Some(author)
    }

    /// Computes the active display color at normalized phase `0.0..=1.0`.
    pub fn color_at(&self, phase: f32) -> u32 {
        let p = phase.rem_euclid(1.0);
        match self.pattern.as_str() {
            "solid" => self.primary_rgb,
            "gradient" => lerp_rgb(self.primary_rgb, self.secondary_rgb, p),
            "pulse" => {
                // Smooth triangle wave: 0 -> 1 -> 0
                let w = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
                lerp_rgb(self.primary_rgb, self.secondary_rgb, w)
            }
            "shimmer" => {
                // Brief highlight sweep toward secondary
                let peak = ((p - 0.5).abs() * 4.0).clamp(0.0, 1.0);
                lerp_rgb(self.secondary_rgb, self.primary_rgb, peak)
            }
            _ => self.primary_rgb,
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "preset=`{}`, pattern=`{}`, icon=`{}`, colors=`#{:06x}` → `#{:06x}`",
            self.preset, self.pattern, self.icon, self.primary_rgb, self.secondary_rgb
        )
    }
}

#[derive(Clone, Default)]
pub struct StyleModel(Arc<Mutex<NameStyleConfig>>);

impl StyleModel {
    pub fn get(&self) -> NameStyleConfig {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set(&self, cfg: NameStyleConfig) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = cfg;
    }

    pub fn color_at(&self, phase: f32) -> u32 {
        self.get().color_at(phase)
    }
}

pub fn shared_style() -> StyleModel {
    static SHARED: OnceLock<StyleModel> = OnceLock::new();
    SHARED.get_or_init(StyleModel::default).clone()
}

pub struct MugcordNameStyle {
    manifest: Manifest,
    model: StyleModel,
}

impl MugcordNameStyle {
    pub fn new() -> Self {
        Self::with_model(shared_style())
    }

    pub fn with_model(model: StyleModel) -> Self {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "MugcordNameStyle",
            env!("CARGO_PKG_VERSION"),
            "Client-side username color, gradient, pattern & icon glyph flair",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        m.menu = vec![
            MenuEntry::new(MENU_PREVIEW, "mns-preview")
                .with_icon("Sparkles")
                .in_menu(MenuKind::TitleBar),
        ];
        Self { manifest: m, model }
    }
}

impl Default for MugcordNameStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MugcordNameStyle {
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
                self.model.set(NameStyleConfig::from_host(host));
                Verdict::Pass
            }
            Event::Ui(UiEvent::TitleBarAction { entry, channel_id }) if entry == MENU_PREVIEW => {
                self.preview(host, channel_id);
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry, channel_id, ..
            }) if entry == MENU_PREVIEW => {
                self.preview(host, (channel_id != 0).then_some(channel_id));
                Verdict::Pass
            }
            _ => Verdict::Pass,
        }
    }
}

impl MugcordNameStyle {
    fn preview(&self, host: &mut dyn Host, channel: Option<u64>) {
        let cfg = NameStyleConfig::from_host(host);
        self.model.set(cfg.clone());
        let title = host.t("mns-title", &[]);
        let summary = cfg.summary();
        if let Some(ch) = channel {
            let body = host.t("mns-preview-msg", &[("summary", &summary)]);
            let mut frame = local_message(ch, &body);
            if let (Some(d), Some(g)) = (frame.get_mut("d"), host.channel_guild(ch)) {
                d.set("guild_id", Val::Str(g.to_string()));
            }
            host.emit_dispatch(frame);
        } else {
            host.notify(&title, &summary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_interpolates_rgb() {
        assert_eq!(parse_hex_rgb("#e6b84c"), Some(0xe6b84c));
        assert_eq!(parse_hex_rgb("3BFF9C"), Some(0x3bff9c));
        assert_eq!(parse_hex_rgb("invalid"), None);
        assert_eq!(lerp_rgb(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(lerp_rgb(0x000000, 0xffffff, 1.0), 0xffffff);
    }

    #[test]
    fn pattern_modes_produce_expected_colors() {
        let mut cfg = NameStyleConfig {
            pattern: "solid".into(),
            ..Default::default()
        };
        assert_eq!(cfg.color_at(0.75), cfg.primary_rgb);

        cfg.pattern = "gradient".into();
        assert_eq!(cfg.color_at(0.0), cfg.primary_rgb);
        assert_eq!(cfg.color_at(0.9999), cfg.secondary_rgb);

        cfg.pattern = "pulse".into();
        assert_eq!(cfg.color_at(0.0), cfg.primary_rgb);
        assert_eq!(cfg.color_at(0.5), cfg.secondary_rgb);

        cfg.pattern = "shimmer".into();
        assert_eq!(cfg.color_at(0.5), cfg.secondary_rgb);
    }

    #[test]
    fn apply_to_self_only_keeps_the_style_to_my_own_name() {
        let mut cfg = NameStyleConfig::default();
        assert_eq!(cfg.icon, "none");
        assert!(cfg.apply_to_self_only);
        assert!(cfg.applies_to(Some(7), 7));
        assert!(!cfg.applies_to(Some(7), 8));
        assert!(!cfg.applies_to(None, 7));
        cfg.apply_to_self_only = false;
        assert!(cfg.applies_to(Some(7), 8));
    }
}
