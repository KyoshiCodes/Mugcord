//! MugcordHud: `/mugcord hud on|off` switches the whole Jarvis HUD look in one step.
//!
//! On: copies the shipped `jarvis.toml` theme over the active `theme.toml` (the loader reloads
//! it live) and writes the `jarvis` effects preset to `effects-preset.txt` (the overlay polls
//! it). What was there before is kept in this plugin's key-value store; `off` puts it back.
//! With no argument the command flips: off when the active theme is `jarvis`, on otherwise.
//! When the HUD was never turned on from here, `off` leaves the theme alone and clears the
//! effects preset.

use crate::commands::{Args, FnCmd, Subcommand};
use crate::mugcord_effects::{Season, write_preset_file};
use phoecord_core::{Event, EventKind, Host, Layer, Manifest, Plugin, Val, Verdict};
use std::path::{Path, PathBuf};

const PLUGIN_ID: &str = "mugcord_hud";
/// The shipped theme and effects preset the HUD uses.
const THEME: &str = "jarvis";
/// The same theme compiled in, for an install whose themes folder was never seeded.
const BUILTIN_THEME: &str = include_str!("../../../themes/jarvis.toml");
const BUILTIN_MUG_THEME: &str = include_str!("../../../themes/mug.toml");

/// Text of a theme compiled into the plugin, by name (any case).
pub(crate) fn builtin_theme(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "jarvis" => Some(BUILTIN_THEME),
        "mug" => Some(BUILTIN_MUG_THEME),
        _ => None,
    }
}
const KV_ACTIVE: &str = "active";
const KV_HAD_THEME: &str = "had_theme";
const KV_THEME: &str = "theme_before";
const KV_PRESET: &str = "preset_before";

/// Where Mugcord keeps its config and data on this run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MugcordPaths {
    /// `<config>/mugcord/config.toml`.
    pub config: PathBuf,
    /// `<data>/mugcord`.
    pub data: PathBuf,
}

impl MugcordPaths {
    /// `MUGCORD_CONFIG` / `MUGCORD_DATA` (or their `PHOECORD_*` names), else the portable
    /// folders, else the OS config and data folders; the same order as the loader's `Paths`.
    pub fn resolve() -> Self {
        Self::resolve_with(
            phoecord_core::names::env("CONFIG").map(PathBuf::from),
            phoecord_core::names::env("DATA").map(PathBuf::from),
            phoecord_core::portable::current(),
        )
    }

    pub fn resolve_with(
        config_var: Option<PathBuf>,
        data_var: Option<PathBuf>,
        portable: Option<&phoecord_core::portable::Portable>,
    ) -> Self {
        let config = config_var
            .or_else(|| portable.map(|p| p.config_file()))
            .unwrap_or_else(|| {
                config_base()
                    .join(phoecord_core::names::CONFIG_DIR)
                    .join("config.toml")
            });
        let data = data_var
            .or_else(|| portable.map(|p| p.phoecord_data()))
            .unwrap_or_else(|| data_base().join(phoecord_core::names::CONFIG_DIR));
        Self { config, data }
    }

    /// The active theme the loader reloads: `theme.toml` beside `config.toml`.
    pub fn active_theme(&self) -> PathBuf {
        self.config.with_file_name("theme.toml")
    }

    /// The shipped themes: `<data>/themes`.
    pub fn themes_dir(&self) -> PathBuf {
        self.data.join("themes")
    }

    /// The cross-process effects preset file, beside `config.toml`.
    pub fn preset_file(&self) -> PathBuf {
        self.config.with_file_name("effects-preset.txt")
    }

    /// The preset that was active before `/mugcord hud on`, so a theme switch can restore it.
    pub fn preset_before_file(&self) -> PathBuf {
        self.config.with_file_name("effects-preset-before-hud.txt")
    }

    fn shipped_theme(&self) -> PathBuf {
        self.themes_dir().join(format!("{THEME}.toml"))
    }
}

fn config_base() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

fn data_base() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

fn shipped_theme(paths: &MugcordPaths) -> String {
    std::fs::read_to_string(paths.shipped_theme()).unwrap_or_else(|_| BUILTIN_THEME.to_string())
}

/// Whether the active theme already is the shipped `jarvis` one.
pub fn hud_is_on(paths: &MugcordPaths) -> bool {
    std::fs::read_to_string(paths.active_theme()).is_ok_and(|active| active == shipped_theme(paths))
}

pub(crate) fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    crate::mugcord_effects::write_atomic(path, text)
}

pub fn hud_on(paths: &MugcordPaths, host: &mut dyn Host) -> Result<(), String> {
    let theme = shipped_theme(paths);
    let active = paths.active_theme();
    let preset_file = paths.preset_file();
    if matches!(host.kv_get(KV_ACTIVE), Some(Val::Bool(true))) {
        return write_file(&active, &theme)
            .and_then(|()| write_preset_file(&preset_file, Season::Jarvis.as_str()))
            .map_err(|e| host.t("mugcord_hud-write-failed", &[("error", &e.to_string())]));
    }
    let before_theme = std::fs::read_to_string(&active).ok();
    let before_preset = std::fs::read_to_string(&preset_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| Season::Off.as_str().to_string());
    write_file(&active, &theme)
        .and_then(|()| write_preset_file(&preset_file, Season::Jarvis.as_str()))
        .and_then(|()| write_preset_file(&paths.preset_before_file(), &before_preset))
        .map_err(|e| host.t("mugcord_hud-write-failed", &[("error", &e.to_string())]))?;
    host.kv_set(KV_ACTIVE, Val::Bool(true));
    host.kv_set(KV_HAD_THEME, Val::Bool(before_theme.is_some()));
    host.kv_set(KV_THEME, before_theme.map(Val::Str).unwrap_or(Val::Null));
    host.kv_set(KV_PRESET, Val::Str(before_preset));
    Ok(())
}

pub fn hud_off(paths: &MugcordPaths, host: &mut dyn Host) -> Result<(), String> {
    let active = paths.active_theme();
    let restore = matches!(host.kv_get(KV_ACTIVE), Some(Val::Bool(true)));
    if restore {
        let had_theme = matches!(host.kv_get(KV_HAD_THEME), Some(Val::Bool(true)));
        let old_theme = host.kv_get(KV_THEME).and_then(|v| match v {
            Val::Str(s) => Some(s),
            _ => None,
        });
        let put_back = match (had_theme, old_theme) {
            (true, Some(old)) => write_file(&active, &old),
            (false, _) if active.exists() => std::fs::remove_file(&active),
            _ => Ok(()),
        };
        put_back.map_err(|e| host.t("mugcord_hud-write-failed", &[("error", &e.to_string())]))?;
        let old_preset = match host.kv_get(KV_PRESET) {
            Some(Val::Str(s)) if !s.trim().is_empty() => s,
            _ => Season::Off.as_str().to_string(),
        };
        write_preset_file(&paths.preset_file(), &old_preset)
            .map_err(|e| host.t("mugcord_hud-write-failed", &[("error", &e.to_string())]))?;
        let _ = std::fs::remove_file(paths.preset_before_file());
        host.kv_set(KV_ACTIVE, Val::Bool(false));
        host.kv_set(KV_HAD_THEME, Val::Bool(false));
        host.kv_set(KV_THEME, Val::Null);
        host.kv_set(KV_PRESET, Val::Null);
    } else if !hud_is_on(paths) {
        write_preset_file(&paths.preset_file(), Season::Off.as_str())
            .map_err(|e| host.t("mugcord_hud-write-failed", &[("error", &e.to_string())]))?;
    }
    Ok(())
}

fn run(host: &mut dyn Host, args: &Args) -> String {
    run_with(&MugcordPaths::resolve(), host, args)
}

fn run_with(paths: &MugcordPaths, host: &mut dyn Host, args: &Args) -> String {
    let want = match args
        .get("state")
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        None | Some("") => !hud_is_on(paths),
        Some("on") | Some("true") | Some("1") => true,
        Some("off") | Some("false") | Some("0") => false,
        Some(other) => return host.t("mugcord_hud-bad-state", &[("state", other)]),
    };
    match if want {
        hud_on(paths, host)
    } else {
        hud_off(paths, host)
    } {
        Ok(()) => host.t(
            if want {
                "mugcord_hud-on"
            } else {
                "mugcord_hud-off"
            },
            &[],
        ),
        Err(msg) => msg,
    }
}

/// `/mugcord hud [on|off]`. Register it with `Commands::with`.
pub fn command() -> Box<dyn Subcommand> {
    FnCmd::new(
        PLUGIN_ID,
        "hud",
        "Turn the Jarvis HUD theme and effects on or off",
        |host, args| run(host, args),
    )
    .option("state", "on or off (empty flips it)", false)
    .boxed()
}

pub struct MugcordHud {
    manifest: Manifest,
}

impl MugcordHud {
    pub fn new() -> Self {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "MugcordHud",
            env!("CARGO_PKG_VERSION"),
            "Jarvis HUD theme and effects switched from /mugcord hud",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        Self { manifest: m }
    }
}

impl Default for MugcordHud {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MugcordHud {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn wants(&self, _: &EventKind) -> bool {
        false
    }

    fn on_event(&self, _: &mut dyn Host, _: Event<'_>) -> Verdict {
        Verdict::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Rec;

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn setup(theme: Option<&str>, preset: Option<&str>) -> (TempDir, MugcordPaths) {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "mugcord-hud-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dir = TempDir(root.clone());
        let paths = MugcordPaths {
            config: root.join("config").join("config.toml"),
            data: root.join("data"),
        };
        std::fs::create_dir_all(paths.themes_dir()).unwrap();
        std::fs::create_dir_all(paths.config.parent().unwrap()).unwrap();
        std::fs::write(paths.shipped_theme(), "[theme]\nid = \"jarvis\"\n").unwrap();
        if let Some(t) = theme {
            std::fs::write(paths.active_theme(), t).unwrap();
        }
        if let Some(p) = preset {
            std::fs::write(paths.preset_file(), p).unwrap();
        }
        (dir, paths)
    }

    fn args(state: Option<&str>) -> Args {
        Args {
            options: state
                .map(|s| vec![("state".to_string(), s.to_string())])
                .unwrap_or_default(),
        }
    }

    #[test]
    fn on_switches_theme_and_effects_and_off_restores_them() {
        let (_dir, paths) = setup(Some("my theme"), Some("autumn"));
        let mut host = Rec::default();
        assert!(hud_on(&paths, &mut host).is_ok());
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "[theme]\nid = \"jarvis\"\n"
        );
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "jarvis"
        );
        assert!(hud_is_on(&paths));
        assert!(hud_off(&paths, &mut host).is_ok());
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "my theme"
        );
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "autumn"
        );
        assert!(!hud_is_on(&paths));
    }

    #[test]
    fn off_removes_the_theme_it_created_and_flips_with_no_argument() {
        let (_dir, paths) = setup(None, None);
        let mut host = Rec::default();
        let out = run_with(&paths, &mut host, &args(None));
        assert!(out.starts_with("Jarvis HUD is on"), "{out}");
        assert!(paths.active_theme().is_file());
        let out = run_with(&paths, &mut host, &args(None));
        assert!(out.starts_with("Jarvis HUD is off"), "{out}");
        assert!(!paths.active_theme().exists());
        assert_eq!(std::fs::read_to_string(paths.preset_file()).unwrap(), "off");
    }

    #[test]
    fn on_twice_keeps_the_original_theme_and_builtin_covers_a_missing_file() {
        let (_dir, paths) = setup(Some("original"), Some("winter"));
        let mut host = Rec::default();
        assert!(hud_on(&paths, &mut host).is_ok());
        assert!(hud_on(&paths, &mut host).is_ok());
        assert!(hud_off(&paths, &mut host).is_ok());
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "original"
        );
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "winter"
        );

        std::fs::remove_file(paths.shipped_theme()).unwrap();
        let out = run_with(&paths, &mut host, &args(Some("on")));
        assert!(out.starts_with("Jarvis HUD is on"), "{out}");
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            BUILTIN_THEME
        );
        assert!(hud_is_on(&paths));
    }

    #[test]
    fn off_without_prior_on_leaves_a_custom_theme_alone() {
        let (_dir, paths) = setup(Some("custom"), Some("summer"));
        let mut host = Rec::default();
        assert!(hud_off(&paths, &mut host).is_ok());
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "custom"
        );
        assert_eq!(std::fs::read_to_string(paths.preset_file()).unwrap(), "off");
        assert!(
            run_with(&paths, &mut host, &args(Some("maybe")))
                .starts_with("\"maybe\" is not on or off")
        );
    }
}
