//! MugcordTheme: `/mugcord theme [name]` switches the active theme from the installed themes.
//!
//! The themes the settings tab lists live in `<data>/themes/<name>.toml`; the active one is
//! `theme.toml` beside `config.toml`, which the loader reloads live. `theme` with no name lists
//! the installed themes; `theme <name>` copies that theme over the active file. Names are
//! limited to letters, digits, `-` and `_` so a name can never leave the themes folder.

use crate::commands::{Args, FnCmd, Subcommand};
use crate::mugcord_hud::MugcordPaths;
use phoecord_core::{Event, EventKind, Host, Layer, Manifest, Plugin, Verdict};
use std::path::PathBuf;

const PLUGIN_ID: &str = "mugcord_theme";

/// Built-in themes compiled into the plugin, so `/mugcord theme jarvis` works even when the
/// themes folder was never seeded.
const BUILTIN_NAMES: [&str; 2] = ["jarvis", "mug"];

/// Theme file stems in `<data>/themes` plus the built-in themes, sorted; damaged or non-theme
/// files are skipped.
pub fn installed(paths: &MugcordPaths) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(paths.themes_dir())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let stem = path.file_stem()?.to_str()?.to_string();
            (path.extension().and_then(|x| x.to_str()) == Some("toml")
                && valid_name(&stem)
                && path.is_file())
            .then_some(stem)
        })
        .collect();
    for builtin in BUILTIN_NAMES {
        if !names.iter().any(|n| n == builtin) {
            names.push(builtin.to_string());
        }
    }
    names.sort();
    names
}

/// The installed name matching `wanted`, exact first and then ignoring ASCII case.
fn resolve_name<'a>(names: &'a [String], wanted: &str) -> Option<&'a str> {
    names
        .iter()
        .find(|n| n.as_str() == wanted)
        .or_else(|| names.iter().find(|n| n.eq_ignore_ascii_case(wanted)))
        .map(String::as_str)
}

/// A theme name is one file stem under the themes folder: letters, digits, `-`, `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn theme_file(paths: &MugcordPaths, name: &str) -> PathBuf {
    paths.themes_dir().join(format!("{name}.toml"))
}

/// Copies the installed theme `name` (any case) over the active `theme.toml` in one step, and
/// keeps the Jarvis effects overlay in step with it. Falls back to the built-in text when the
/// theme file is missing from the folder.
pub fn apply(paths: &MugcordPaths, name: &str) -> Result<(), std::io::Error> {
    let names = installed(paths);
    let canonical = resolve_name(&names, name).unwrap_or(name);
    let text = match std::fs::read_to_string(theme_file(paths, canonical)) {
        Ok(text) => text,
        Err(e) => match crate::mugcord_hud::builtin_theme(canonical) {
            Some(text) => text.to_string(),
            None => return Err(e),
        },
    };
    crate::mugcord_hud::write_file(&paths.active_theme(), &text)?;
    sync_preset(paths, canonical)
}

/// `jarvis` turns the hologram overlay on; any other theme puts back the preset that was active
/// before `/mugcord hud on` (or `off`), so switching themes no longer leaves the HUD behind.
fn sync_preset(paths: &MugcordPaths, name: &str) -> Result<(), std::io::Error> {
    use crate::mugcord_effects::{Season, write_preset_file};
    let preset_file = paths.preset_file();
    if name.eq_ignore_ascii_case("jarvis") {
        return write_preset_file(&preset_file, Season::Jarvis.as_str());
    }
    let current = std::fs::read_to_string(&preset_file)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if current != Season::Jarvis.as_str() {
        return Ok(());
    }
    let before_file = paths.preset_before_file();
    let before = std::fs::read_to_string(&before_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| Season::Off.as_str().to_string());
    write_preset_file(&preset_file, &before)?;
    let _ = std::fs::remove_file(before_file);
    Ok(())
}

fn run(host: &mut dyn Host, args: &Args) -> String {
    run_with(&MugcordPaths::resolve(), host, args)
}

fn run_with(paths: &MugcordPaths, host: &mut dyn Host, args: &Args) -> String {
    let names = installed(paths);
    let listed = names.join(", ");
    let name = args.get("name").map(str::trim).unwrap_or("");
    if name.is_empty() {
        return if names.is_empty() {
            host.t("mugcord_theme-none", &[])
        } else {
            host.t("mugcord_theme-list", &[("names", &listed)])
        };
    }
    if !valid_name(name) {
        return host.t("mugcord_theme-bad-name", &[("name", name)]);
    }
    let Some(chosen) = resolve_name(&names, name) else {
        return host.t(
            "mugcord_theme-missing",
            &[("name", name), ("names", &listed)],
        );
    };
    match apply(paths, chosen) {
        Ok(()) => host.t("mugcord_theme-set", &[("name", chosen)]),
        Err(e) => host.t("mugcord_theme-write-failed", &[("error", &e.to_string())]),
    }
}

/// `/mugcord theme [name]`. Register it with `Commands::with`.
pub fn command() -> Box<dyn Subcommand> {
    FnCmd::new(
        PLUGIN_ID,
        "theme",
        "List the installed themes or switch to one of them by name",
        |host, args| run(host, args),
    )
    .option(
        "name",
        "theme name from /mugcord theme (empty lists them)",
        false,
    )
    .boxed()
}

pub struct MugcordTheme {
    manifest: Manifest,
}

impl MugcordTheme {
    pub fn new() -> Self {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "MugcordTheme",
            env!("CARGO_PKG_VERSION"),
            "Switch the active theme from Discord with /mugcord theme <name>",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        Self { manifest: m }
    }
}

impl Default for MugcordTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MugcordTheme {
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

    fn setup() -> (TempDir, MugcordPaths) {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "mugcord-theme-test-{}-{}",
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
        std::fs::write(
            paths.themes_dir().join("jarvis.toml"),
            "[theme]\nid = \"jarvis\"\n",
        )
        .unwrap();
        std::fs::write(
            paths.themes_dir().join("mug.toml"),
            "[theme]\nid = \"mug\"\n",
        )
        .unwrap();
        std::fs::write(paths.themes_dir().join("notes.txt"), "not a theme").unwrap();
        (dir, paths)
    }

    #[test]
    fn lists_installed_themes_sorted_and_skips_other_files() {
        let (_dir, paths) = setup();
        assert_eq!(installed(&paths), vec!["jarvis", "mug"]);
    }

    #[test]
    fn applies_a_theme_over_the_active_file() {
        let (_dir, paths) = setup();
        apply(&paths, "jarvis").unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "[theme]\nid = \"jarvis\"\n"
        );
        apply(&paths, "mug").unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.active_theme()).unwrap(),
            "[theme]\nid = \"mug\"\n"
        );
        assert!(apply(&paths, "missing").is_err());
    }

    #[test]
    fn accepts_theme_names_in_any_case_and_uses_builtins_when_the_folder_is_empty() {
        let (_dir, paths) = setup();
        std::fs::remove_dir_all(paths.themes_dir()).unwrap();
        assert_eq!(installed(&paths), vec!["jarvis", "mug"]);
        let mut host = Rec::default();
        let set = run_with(
            &paths,
            &mut host,
            &Args {
                options: vec![("name".into(), "Jarvis".into())],
            },
        );
        assert_eq!(set, "Theme jarvis applied");
        assert!(
            std::fs::read_to_string(paths.active_theme())
                .unwrap()
                .contains("Jarvis HUD")
        );
        let upper = run_with(
            &paths,
            &mut host,
            &Args {
                options: vec![("name".into(), "MUG".into())],
            },
        );
        assert_eq!(upper, "Theme mug applied");
    }

    #[test]
    fn switching_themes_keeps_the_jarvis_hud_in_step() {
        let (_dir, paths) = setup();
        crate::mugcord_effects::write_preset_file(&paths.preset_before_file(), "kyoshi").unwrap();
        apply(&paths, "jarvis").unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "jarvis"
        );
        apply(&paths, "mug").unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "kyoshi"
        );
        assert!(!paths.preset_before_file().exists());
        apply(&paths, "mug").unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.preset_file()).unwrap(),
            "kyoshi"
        );
    }

    #[test]
    fn switching_away_from_jarvis_without_a_saved_preset_turns_the_overlay_off() {
        let (_dir, paths) = setup();
        apply(&paths, "jarvis").unwrap();
        apply(&paths, "mug").unwrap();
        assert_eq!(std::fs::read_to_string(paths.preset_file()).unwrap(), "off");
    }

    #[test]
    fn names_cannot_leave_the_themes_folder() {
        assert!(valid_name("jarvis"));
        assert!(valid_name("catppuccin-mocha"));
        assert!(!valid_name("../theme"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(""));
        let (_dir, paths) = setup();
        assert!(
            !installed(&paths)
                .iter()
                .any(|n| n.contains("..") || n.contains('/'))
        );
    }

    #[test]
    fn command_lists_switches_and_reports_unknown_names() {
        let (_dir, paths) = setup();
        let mut host = Rec::default();
        let list = run_with(
            &paths,
            &mut host,
            &Args {
                options: Vec::new(),
            },
        );
        assert_eq!(list, "Installed themes: jarvis, mug");
        let set = run_with(
            &paths,
            &mut host,
            &Args {
                options: vec![("name".into(), "mug".into())],
            },
        );
        assert_eq!(set, "Theme mug applied");
        let missing = run_with(
            &paths,
            &mut host,
            &Args {
                options: vec![("name".into(), "nope".into())],
            },
        );
        assert_eq!(
            missing,
            "No theme named nope. Installed themes: jarvis, mug"
        );
        let bad = run_with(
            &paths,
            &mut host,
            &Args {
                options: vec![("name".into(), "../theme".into())],
            },
        );
        assert_eq!(bad, "\"../theme\" is not a theme name");
    }
}
