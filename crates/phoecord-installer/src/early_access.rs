//! Discord Phoenix as early access inside ordinary Stable Discord (2026-12-11).
//!
//! Turning on early access (User Settings → Phoenix → Switch to Phoenix) makes Discord install
//! Phoenix into `%LOCALAPPDATA%\Discord\phoenix-<version>\` next to the Electron `app-<version>`
//! folders, with its data in `Discord\phoenix`. That Phoenix resolves its static imports from
//! System32 only, so a `version.dll` beside it is never loaded: Mugcord gets in only through
//! `mugcord launch --channel phoenix`, which starts the newest `phoenix-<version>` in place and
//! injects the loader. Nothing of Mugcord's goes into Discord's folder.
//!
//! - [`adopt_phoecord_install`] moves Mugcord's own install (`%LOCALAPPDATA%\DiscordPhoenix\app`,
//!   no longer discovered by default) into the config's `clients`, once.
//! - [`ensure_shortcuts`] removes the Phoenix shortcuts earlier builds made ("Discord Phoenix
//!   (Mugcord)", its "other install" and `PhoeCord` predecessors): Mugcord has one shortcut now,
//!   "Mugcord" (`installer.nsi`), which starts `mugcord.exe start`, and the runtime makes none.
//! - [`repair_shortcut_icons`] gives the "Mugcord" shortcut Mugcord's AppUserModel ID and icon.
//! - [`remove_all`]: an earlier build (0.10.x, #532) placed `version.dll` and `phoecord-loader.txt`
//!   into the `phoenix-*` folders; uninstall still sweeps them.

use crate::discover;
use crate::log::{Entry, InstallLog, Step};
use crate::system::{Env, Os, System};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Phoenix's own boot guard, `boot-state` in its data folder (`Discord\phoenix`): every start adds
/// one to `attempts` and a clean exit puts it back to 0; at 5 the next start hands over to the
/// ordinary Electron Discord (`install-state\handoff.toml`, `trigger = "boot_fallback"`). A
/// Phoenix that was killed or crashed (a forced close, a PC shut down with Discord open, a test
/// run) leaves its count, so after a few of those Mugcord's shortcut would open Electron instead,
/// stuck on "reconnecting" behind a proxy set up for Phoenix. A start through Mugcord is a
/// deliberate one: the count goes back to 0 first. Returns the count it found when it reset one.
pub fn reset_boot_attempts(data: &Path) -> Option<u64> {
    let file = data.join(BOOT_STATE);
    let text = std::fs::read_to_string(&file).ok()?;
    let mut state: serde_json::Value = serde_json::from_str(&text).ok()?;
    let attempts = state.get("attempts")?.as_u64()?;
    if attempts == 0 {
        return None;
    }
    state["attempts"] = serde_json::Value::from(0u64);
    let out = serde_json::to_string(&state).ok()?;
    let tmp = file.with_extension("phoecord-tmp");
    std::fs::write(&tmp, out).ok()?;
    std::fs::rename(&tmp, &file).ok()?;
    Some(attempts)
}

/// Phoenix's boot guard file in its data folder ([`reset_boot_attempts`]).
pub const BOOT_STATE: &str = "boot-state";

/// The `channel` of the [`Step::LoaderWanted`] an earlier build logged when it placed the loader
/// in early-access Phoenix; its `client_dir` is `%LOCALAPPDATA%\Discord`. Nothing logs it now;
/// `uninstall` still reads it to sweep those folders.
pub const CHANNEL: &str = "phoenix-early-access";
/// The file that earlier build wrote beside `version.dll`.
const BESIDE_FILE: &str = "phoecord-loader.txt";
/// In Mugcord's data folder: marks that an existing Mugcord install was added to `clients`.
const ADOPTED: &str = "phoenix-install-adopted";
/// In Mugcord's data folder: what an earlier build's `ensure_shortcuts` last made (`early`,
/// `early+client=<path>`). Uninstall removes it.
const SHORTCUTS: &str = "phoenix-shortcuts";
/// Markers earlier builds kept in the data folder; uninstall removes them if they are there.
const OLD_MARKERS: [&str; 2] = ["phoenix-early-access-seen", "phoenix-shortcuts-retired"];

/// The Discord folder an earlier build placed the loader into (its [`CHANNEL`] step), if any.
pub fn wanted(entries: &[Entry]) -> Option<PathBuf> {
    entries.iter().find_map(|e| match &e.step {
        Step::LoaderWanted {
            channel,
            client_dir,
        } if channel == CHANNEL => Some(client_dir.clone()),
        _ => None,
    })
}

/// Removes Mugcord's `version.dll` (by the hashes `entries` logged for it) and [`BESIDE_FILE`]
/// from every `phoenix-*` folder in `discord_dir`, whatever was logged: Discord may have made
/// folders Mugcord placed the DLL in and the log missed. Returns what was removed.
pub fn remove_all(discord_dir: &Path, entries: &[Entry]) -> Vec<PathBuf> {
    let ours: Vec<&str> = entries
        .iter()
        .filter_map(|e| match &e.step {
            Step::LoaderCopy { sha256, .. } => Some(sha256.as_str()),
            _ => None,
        })
        .collect();
    let mut removed = Vec::new();
    for dir in std::fs::read_dir(discord_dir)
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = dir.file_name().to_string_lossy().into_owned();
        if !phoecord_loader::version::is_early_access_dir(&name) {
            continue;
        }
        let dll = dir.path().join(crate::loader::DLL_NAME);
        if crate::loader::file_sha256(&dll)
            .ok()
            .flatten()
            .is_some_and(|h| ours.contains(&h.as_str()))
            && std::fs::remove_file(&dll).is_ok()
        {
            removed.push(dll);
        }
        let beside = dir.path().join(BESIDE_FILE);
        if std::fs::remove_file(&beside).is_ok() {
            removed.push(beside);
        }
    }
    removed
}

/// The folder in Mugcord's data folder with the icons the AppIcon plugin made
/// (`phoecord_plugins::app_icon::FOLDER`).
pub const APP_ICONS: &str = "app-icon";

/// Removes the icons of [`APP_ICONS`] and the small marker files this module keeps in Mugcord's data folder (uninstall; never
/// logged, Mugcord's by definition). Returns those that were there.
pub fn remove_markers(data_dir: &Path) -> Vec<PathBuf> {
    let icons = data_dir.join(APP_ICONS);
    let mut removed: Vec<PathBuf> = [ADOPTED, SHORTCUTS]
        .iter()
        .chain(&OLD_MARKERS)
        .map(|n| data_dir.join(n))
        .filter(|p| std::fs::remove_file(p).is_ok())
        .collect();
    if std::fs::remove_dir_all(&icons).is_ok() {
        removed.push(icons);
    }
    removed
}

/// Whether the desktop is managed too, not just the Start menu: `[shortcuts] desktop` in
/// `config.toml`, default on. Off, the caller passes no desktop folder, so the runtime removes no
/// legacy shortcut there and gives no "Mugcord" shortcut the Mugcord icon. #845: the old
/// "Discord Phoenix (Mugcord)" shortcut was put back on every `run`/`launch`; the setup now makes
/// the one "Mugcord" shortcut with its own desktop checkbox, and the runtime makes none.
pub fn desktop_shortcut_enabled(extra: &toml::Table) -> bool {
    extra
        .get("shortcuts")
        .and_then(|s| s.get("desktop"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

/// The desktop folder for a desktop shortcut: `None` when the switch is off (#1137: every place
/// that makes or touches a desktop shortcut takes its folder from here), or without a desktop.
pub fn desktop_dir_if_enabled(extra: &toml::Table) -> Option<std::path::PathBuf> {
    desktop_shortcut_enabled(extra)
        .then(dirs::desktop_dir)
        .flatten()
}

/// Set `[shortcuts] desktop` in the config's extra keys.
pub fn set_desktop_shortcut_enabled(extra: &mut toml::Table, on: bool) {
    let t = extra
        .entry("shortcuts")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    if let Some(t) = t.as_table_mut() {
        t.insert("desktop".into(), on.into());
    }
}

/// Adds Mugcord's own Phoenix (`%LOCALAPPDATA%\DiscordPhoenix\app`, discovered by default up to
/// 0.10.x) to `clients` once, so a PC that used it keeps it after the update: launches, its
/// kept builds and data, the shortcut. `true` when `clients` changed (the caller saves the
/// config). Asked again later (the marker is in `data_dir`), it changes nothing, so a folder the
/// user took out of `clients` stays out.
pub fn adopt_phoecord_install(
    local_app_data: &Path,
    data_dir: &Path,
    clients: &mut Vec<PathBuf>,
) -> bool {
    let marker = data_dir.join(ADOPTED);
    if marker.exists() {
        return false;
    }
    let app = discover::phoenix_app_dir(local_app_data);
    let has_client = crate::discord_build::client(&app).is_some();
    let listed = clients.iter().any(|c| {
        discover::clients_at(c)
            .iter()
            .any(discover::is_phoecord_install)
    });
    let added = has_client && !listed;
    if added {
        clients.push(app);
    }
    let _ = std::fs::create_dir_all(data_dir).and_then(|()| std::fs::write(&marker, b""));
    added
}

/// Adds Mugcord's own Phoenix install in `app` to `clients` after Mugcord installed it (it is
/// "installed somewhere else" for discovery). `true` when `clients` changed.
pub fn list_phoecord_install(app: &Path, clients: &mut Vec<PathBuf>) -> bool {
    if clients.iter().any(|c| c == app) {
        return false;
    }
    clients.push(app.to_path_buf());
    true
}

/// The arguments of the "Discord Phoenix (Mugcord)" shortcut that starts Mugcord's own install
/// in `app` by its folder.
#[must_use]
pub fn install_shortcut_arguments(app: &Path) -> String {
    format!(
        "{} --client \"{}\"",
        crate::shortcut::arguments(crate::Channel::Phoenix),
        app.display()
    )
}

/// The name of the second shortcut, for Mugcord's own Phoenix install when the early-access one
/// has the plain name.
#[must_use]
pub fn install_shortcut_name() -> String {
    "Discord Phoenix (Mugcord, other install)".to_string()
}

/// The one shortcut a user sees for Mugcord: "Mugcord.lnk" (Start menu, desktop when chosen, and
/// the taskbar pin when pinned), made by the setup (`installer.nsi`). It starts `mugcord.exe
/// start`. Earlier builds also made "Discord Phoenix (Mugcord)" shortcuts and ran them; the
/// runtime makes none now, it only removes those.
pub const MUGCORD_SHORTCUT: &str = "Mugcord";

/// A `.lnk` name (with the extension) of a Phoenix shortcut an earlier build made and the one
/// "Mugcord" shortcut replaced: "Discord Phoenix (Mugcord)", its "other install" and
/// folder-tagged ones, "Mugcord Setup", and their `PhoeCord` predecessors.
fn is_legacy_shortcut(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".lnk") else {
        return false;
    };
    stem != MUGCORD_SHORTCUT
        && (stem == "Discord Phoenix (Mugcord)"
            || stem.starts_with("Discord Phoenix (Mugcord, ")
            || stem == "Mugcord Setup"
            || stem == "PhoeCord"
            || stem == "PhoeCord Setup"
            || stem.contains(" (PhoeCord)")
            || stem.contains(" (PhoeCord, "))
}

/// Removes the Phoenix shortcuts earlier Mugcord builds made ([`is_legacy_shortcut`]) from the
/// Start menu, `desktop` and the taskbar pins. Mugcord has one shortcut now, "Mugcord", and the
/// runtime makes none (the setup's components page offers the desktop shortcut and the taskbar
/// pin). Does what it can and returns the files removed.
pub fn ensure_shortcuts(env: &Env, desktop: Option<&Path>) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    if env.os != Os::Windows
        || env.skip_host_write("shortcuts (Start menu, desktop, .desktop entries)")
    {
        return removed;
    }
    let dirs = std::iter::once(env.start_menu.clone())
        .chain(desktop.map(Path::to_path_buf))
        .chain(taskbar_pins_dir(env));
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if is_legacy_shortcut(&name) && std::fs::remove_file(&path).is_ok() {
                removed.push(path);
            }
        }
    }
    removed
}

/// The single "Mugcord" shortcuts that exist: in the Start menu, on `desktop`, and on the taskbar
/// (the pin the setup or the user made, and any pin of Mugcord's AppUserModel ID that is not a
/// legacy name). On another OS, none.
#[must_use]
pub fn mugcord_shortcut_files(env: &Env, desktop: Option<&Path>) -> Vec<PathBuf> {
    if env.os != Os::Windows {
        return Vec::new();
    }
    let mut files = Vec::new();
    for dir in std::iter::once(env.start_menu.as_path()).chain(desktop) {
        let f = dir.join(format!("{MUGCORD_SHORTCUT}.lnk"));
        if f.is_file() {
            files.push(f);
        }
    }
    if let Some(dir) = taskbar_pins_dir(env) {
        let f = dir.join(format!("{MUGCORD_SHORTCUT}.lnk"));
        if f.is_file() {
            files.push(f);
        }
    }
    for pin in taskbar_pins(env) {
        let legacy = pin
            .file_name()
            .is_some_and(|n| is_legacy_shortcut(&n.to_string_lossy()));
        if !legacy && !files.contains(&pin) {
            files.push(pin);
        }
    }
    files
}

/// Gives the single "Mugcord" shortcuts ([`mugcord_shortcut_files`]) Mugcord's AppUserModel ID and
/// the Mugcord icon the running window uses: the icon `custom` has for the first Phoenix when the
/// AppIcon plugin set one, else `mugcord.ico` in the data folder (the setup copies the fox there
/// and `phoecord_loader::taskbar` uses it for the window), else `mugcord.exe`'s own embedded icon.
/// An earlier build branded them with Discord's icon, and the taskbar then shows that instead of
/// the fox. Nothing is touched when the shortcut already has both. Returns the files changed.
///
/// `applied` says which shortcut has which custom icon (kept by the caller between starts): the
/// text of a `.lnk` may still name an icon it had before, so it alone does not tell. A shortcut in
/// it without an icon in `custom` gets the Mugcord icon back. `had_icon`: the last start had an
/// icon in `custom`. A pin made since then (or with no Phoenix found) counts as given one, so it
/// gets the Mugcord icon back too.
pub fn repair_shortcut_icons(
    env: &Env,
    sys: &dyn System,
    desktop: Option<&Path>,
    clients: &[discover::Client],
    custom: &BTreeMap<PathBuf, PathBuf>,
    had_icon: bool,
    applied: &mut BTreeMap<PathBuf, PathBuf>,
) -> Vec<PathBuf> {
    let mut changed = Vec::new();
    if env.os != Os::Windows
        || env.skip_host_write("shortcuts (Start menu, desktop, .desktop entries)")
    {
        return changed;
    }
    if had_icon {
        // Noted first, so one that cannot be changed now is tried again at the next start.
        for pin in taskbar_pins(env) {
            applied.entry(pin).or_default();
        }
    }
    let icon = clients
        .iter()
        .find(|c| c.channel == crate::Channel::Phoenix)
        .and_then(|c| custom.get(&c.exe));
    let data_icon = env.data_dir.join("mugcord.ico");
    let mugcord_icon = if data_icon.is_file() {
        data_icon
    } else {
        env.proxy_exe.clone()
    };
    for file in mugcord_shortcut_files(env, desktop) {
        let done = match (icon, applied.get(&file)) {
            (Some(icon), Some(has)) if has == icon => crate::shortcut::repair(sys, &file, icon),
            (Some(icon), _) => crate::shortcut::brand(sys, &file, Some(icon)),
            (None, Some(_)) => crate::shortcut::brand(sys, &file, Some(&mugcord_icon)),
            (None, None) => crate::shortcut::repair(sys, &file, &mugcord_icon),
        };
        if done {
            match icon {
                Some(icon) => applied.insert(file.clone(), icon.clone()),
                None => applied.remove(&file),
            };
            changed.push(file);
        }
    }
    applied.retain(|file, _| file.is_file());
    changed
}

/// The folder of the taskbar pins: `<Microsoft>\Internet Explorer\Quick Launch\User Pinned\
/// TaskBar`; `<Microsoft>\Windows\Start Menu\Programs` is the Start menu's folder.
fn taskbar_pins_dir(env: &Env) -> Option<PathBuf> {
    let microsoft = env.start_menu.ancestors().nth(3)?;
    Some(microsoft.join("Internet Explorer/Quick Launch/User Pinned/TaskBar"))
}

/// The pins on the taskbar that start Phoenix through Mugcord: those with Mugcord's
/// AppUserModel ID.
fn taskbar_pins(env: &Env) -> Vec<PathBuf> {
    let Some(dir) = taskbar_pins_dir(env) else {
        return Vec::new();
    };
    let mut pins: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter(|p| {
            std::fs::read(p).is_ok_and(|b| {
                crate::shortcut::is_branded(&b, None, crate::shortcut::PHOENIX_APP_ID)
            })
        })
        .collect();
    pins.sort();
    pins
}

/// The `.desktop` entries "Discord Phoenix (Mugcord)" on Linux, in `applications_dir`: the plain
/// name starts the first Phoenix of `clients` through `phoecord launch --channel phoenix` (Discord's
/// early-access one first, as `launch` picks it), and when Mugcord's own install is also there,
/// a second entry with [`install_shortcut_name`] starts it by its folder (`--client`). Each
/// entry names the Phoenix package's icon when it ships one. The files are logged, so `uninstall`
/// removes them; a file that already has the wanted text is not touched. Nothing is made when
/// `clients` holds no Phoenix, or on another OS. Returns the files written.
pub fn linux_shortcuts(env: &Env, clients: &[discover::Client]) -> Result<Vec<PathBuf>> {
    if env.os != Os::Linux
        || env.skip_host_write("shortcuts (Start menu, desktop, .desktop entries)")
    {
        return Ok(Vec::new());
    }
    let phoenixes: Vec<&discover::Client> = clients
        .iter()
        .filter(|c| c.channel == crate::Channel::Phoenix)
        .collect();
    let Some(first) = phoenixes.first() else {
        return Ok(Vec::new());
    };
    let channel = crate::Channel::Phoenix;
    let launch: Vec<String> = crate::shortcut::arguments(channel)
        .split(' ')
        .map(str::to_string)
        .collect();
    let mut wanted = vec![(crate::shortcut::name(channel), launch.clone(), *first)];
    if let Some(own) = phoenixes
        .iter()
        .find(|c| discover::is_phoecord_install(c) && !std::ptr::eq(**c, *first))
    {
        let mut args = launch;
        args.push("--client".into());
        args.push(own.root.display().to_string());
        wanted.push((install_shortcut_name(), args, *own));
    }
    std::fs::create_dir_all(&env.applications_dir)?;
    std::fs::create_dir_all(&env.data_dir)?;
    let log = InstallLog::in_dir(&env.data_dir);
    let entries = log.read()?;
    let mut written = Vec::new();
    for (name, args, client) in wanted {
        let file = env.applications_dir.join(format!("{name}.desktop"));
        let icon = discover::linux_icon(client);
        let text = crate::shortcut::desktop_entry(
            &name,
            &env.proxy_exe,
            &args,
            Some(
                &icon
                    .as_deref()
                    .map_or_else(|| "discord".to_string(), |p| p.display().to_string()),
            ),
        );
        let logged = entries
            .iter()
            .any(|e| matches!(&e.step, Step::File { path } if *path == file));
        if logged && std::fs::read_to_string(&file).ok().as_deref() == Some(text.as_str()) {
            continue;
        }
        std::fs::write(&file, text)?;
        if !logged {
            log.record(Step::File { path: file.clone() })?;
        }
        written.push(file);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::{FakeSystem, env};

    #[test]
    fn the_desktop_folder_is_withheld_when_the_switch_is_off() {
        let mut extra = toml::Table::new();
        set_desktop_shortcut_enabled(&mut extra, false);
        assert_eq!(desktop_dir_if_enabled(&extra), None);
    }

    #[test]
    fn desktop_shortcut_defaults_on_and_the_switch_sticks() {
        let mut extra = toml::Table::new();
        assert!(desktop_shortcut_enabled(&extra), "on by default");
        set_desktop_shortcut_enabled(&mut extra, false);
        assert!(!desktop_shortcut_enabled(&extra));
        // A round trip through TOML (what `Config::save`/`load` does) keeps it.
        let text = toml::to_string(&extra).unwrap();
        let back: toml::Table = toml::from_str(&text).unwrap();
        assert!(!desktop_shortcut_enabled(&back));
        set_desktop_shortcut_enabled(&mut extra, true);
        assert!(desktop_shortcut_enabled(&extra));
    }

    fn early(discord: &Path, version: &str) -> PathBuf {
        let dir = discord.join(format!("phoenix-{version}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Discord.exe"), crate::pe_version::fake_pe(None)).unwrap();
        dir
    }

    #[test]
    fn what_an_earlier_build_placed_is_swept_and_nothing_else() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Windows, t.path());
        let discord = t.path().join("Local/Discord");
        let ours = early(&discord, "2.0.101321");
        let foreign = early(&discord, "2.0.101400");
        std::fs::write(ours.join("version.dll"), b"phoecord loader").unwrap();
        std::fs::write(ours.join(BESIDE_FILE), b"mode=proxy\n").unwrap();
        std::fs::write(foreign.join("version.dll"), b"someone else's").unwrap();
        std::fs::create_dir_all(&e.data_dir).unwrap();
        let log = InstallLog::in_dir(&e.data_dir);
        log.record(Step::LoaderWanted {
            channel: CHANNEL.to_string(),
            client_dir: discord.clone(),
        })
        .unwrap();
        log.record(Step::LoaderCopy {
            path: ours.join("version.dll"),
            sha256: crate::loader::file_sha256(&ours.join("version.dll"))
                .unwrap()
                .unwrap(),
        })
        .unwrap();
        let entries = log.read().unwrap();
        assert_eq!(wanted(&entries), Some(discord.clone()));
        let removed = remove_all(&discord, &entries);
        assert_eq!(removed.len(), 2, "{removed:?}");
        assert!(!ours.join("version.dll").exists() && !ours.join(BESIDE_FILE).exists());
        assert!(ours.join("Discord.exe").is_file());
        assert_eq!(
            std::fs::read(foreign.join("version.dll")).unwrap(),
            b"someone else's"
        );
    }

    #[test]
    fn an_existing_phoecord_install_is_added_to_the_clients_once() {
        let t = tempfile::tempdir().unwrap();
        let local = t.path().join("Local");
        let data = t.path().join("data");
        let mut clients = Vec::new();
        // No Mugcord install: nothing added, and never asked again.
        assert!(!adopt_phoecord_install(&local, &data, &mut clients));
        assert!(clients.is_empty());
        let t = tempfile::tempdir().unwrap();
        let local = t.path().join("Local");
        let data = t.path().join("data");
        let app = discover::phoenix_app_dir(&local);
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("Discord.exe"), crate::pe_version::fake_pe(None)).unwrap();
        let mut clients = vec![t.path().join("Games/DiscordCanary")];
        assert!(adopt_phoecord_install(&local, &data, &mut clients));
        assert_eq!(clients.len(), 2);
        assert_eq!(clients[1], app);
        // Found through `clients` as before, and labelled as Mugcord's.
        let found = discover::merge(Vec::new(), &clients);
        assert_eq!(found.len(), 1);
        assert!(discover::is_phoecord_install(&found[0]));
        // Once: taken out of `clients` by the user, it stays out.
        let mut clients = Vec::new();
        assert!(!adopt_phoecord_install(&local, &data, &mut clients));
        assert!(clients.is_empty());
        // Already listed (another way to write it): not added twice.
        let t2 = tempfile::tempdir().unwrap();
        let mut clients = vec![local.join("DiscordPhoenix")];
        assert!(!adopt_phoecord_install(&local, t2.path(), &mut clients));
        assert_eq!(clients.len(), 1);
    }

    #[test]
    fn no_phoenix_shortcuts_are_made_and_the_old_ones_are_removed() {
        let t = tempfile::tempdir().unwrap();
        let mut e = env(Os::Windows, t.path());
        e.start_menu = t.path().join("Microsoft/Windows/Start Menu/Programs");
        let pins = t
            .path()
            .join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar");
        let desktop = t.path().join("Desktop");
        std::fs::create_dir_all(&e.start_menu).unwrap();
        std::fs::create_dir_all(&pins).unwrap();
        std::fs::create_dir_all(&desktop).unwrap();
        let sys = FakeSystem::default();
        // Shortcuts earlier builds made: the plain Phoenix one, the "other install" one, the
        // setup's own, a `PhoeCord` one and the Phoenix pin on the taskbar.
        let legacy = [
            e.start_menu.join("Discord Phoenix (Mugcord).lnk"),
            e.start_menu.join("Mugcord Setup.lnk"),
            desktop.join("Discord Phoenix (Mugcord).lnk"),
            desktop.join("Discord Phoenix (Mugcord, other install).lnk"),
            desktop.join("Discord Phoenix (PhoeCord).lnk"),
            pins.join("Discord Phoenix (Mugcord).lnk"),
        ];
        for f in &legacy {
            std::fs::write(f, b"old").unwrap();
        }
        // The one Mugcord shortcut the setup makes, and a shortcut that is not ours.
        let mugcord = [
            e.start_menu.join("Mugcord.lnk"),
            desktop.join("Mugcord.lnk"),
        ];
        for f in &mugcord {
            std::fs::write(f, b"ours").unwrap();
        }
        let other = e.start_menu.join("Discord.lnk");
        std::fs::write(&other, b"Discord's own").unwrap();
        let mut done = ensure_shortcuts(&e, Some(&desktop));
        done.sort();
        let mut expected = legacy.to_vec();
        expected.sort();
        assert_eq!(done, expected);
        assert!(legacy.iter().all(|f| !f.exists()), "{legacy:?}");
        assert!(mugcord.iter().all(|f| f.exists()));
        assert_eq!(std::fs::read(&other).unwrap(), b"Discord's own");
        // Nothing is made: no shortcut calls, and a second start finds nothing to remove.
        assert!(sys.calls().is_empty(), "{:?}", sys.calls());
        assert!(ensure_shortcuts(&e, Some(&desktop)).is_empty());
    }

    /// The single "Mugcord" shortcut belongs to the setup (`installer.nsi`): deleting it by hand
    /// stays deleted, the runtime never makes or puts back a shortcut, and the desktop folder is
    /// not touched when the caller passes none (the settings switch off).
    #[test]
    fn the_mugcord_shortcut_is_never_made_or_put_back() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Windows, t.path());
        let sys = FakeSystem::default();
        let desktop = t.path().join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::create_dir_all(&e.start_menu).unwrap();
        let start = e.start_menu.join("Mugcord.lnk");
        std::fs::write(&start, b"ours").unwrap();
        let on_desktop = desktop.join("Mugcord.lnk");
        // Off the desktop (`None`): the Start menu file stays, the desktop gets nothing.
        assert!(ensure_shortcuts(&e, None).is_empty());
        assert!(!on_desktop.exists());
        assert!(start.exists());
        // On: still nothing is made; the desktop file, when the setup made one, is left alone.
        assert!(ensure_shortcuts(&e, Some(&desktop)).is_empty());
        assert!(!on_desktop.exists());
        std::fs::write(&on_desktop, b"ours").unwrap();
        // Deleted by hand: not put back.
        std::fs::remove_file(&on_desktop).unwrap();
        assert!(ensure_shortcuts(&e, Some(&desktop)).is_empty());
        assert!(!on_desktop.exists());
        assert!(sys.calls().is_empty(), "{:?}", sys.calls());
    }

    #[test]
    fn the_mugcord_shortcut_gets_the_mugcord_icon_and_the_id_once() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Windows, t.path());
        let sys = FakeSystem::default();
        let desktop = t.path().join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        // The setup's "Mugcord" shortcuts, as an earlier build left them: Discord's icon, no ID.
        std::fs::create_dir_all(&e.start_menu).unwrap();
        let start = e.start_menu.join("Mugcord.lnk");
        std::fs::write(&start, b"old").unwrap();
        let on_desktop = desktop.join("Mugcord.lnk");
        std::fs::write(&on_desktop, b"old").unwrap();
        // A legacy Phoenix shortcut is not the single one: repair leaves it to `ensure_shortcuts`.
        let legacy = e.start_menu.join("Discord Phoenix (Mugcord).lnk");
        std::fs::write(&legacy, b"old").unwrap();
        // The setup copies the fox here and the loader gives it to the window.
        std::fs::create_dir_all(&e.data_dir).unwrap();
        let ico = e.data_dir.join("mugcord.ico");
        std::fs::write(&ico, b"fox").unwrap();
        let client = discover::Client {
            channel: crate::Channel::Phoenix,
            source: discover::Source::Native,
            root: "C:/L/Discord/phoenix-2.0.101321".into(),
            exe: "C:/L/Discord/phoenix-2.0.101321/Discord.exe".into(),
            version: None,
        };
        let listed = [client.clone()];
        let none = BTreeMap::new();
        let mut applied = BTreeMap::new();
        let mut repair = |clients: &[discover::Client], custom: &BTreeMap<PathBuf, PathBuf>| {
            repair_shortcut_icons(
                &e,
                &sys,
                Some(&desktop),
                clients,
                custom,
                false,
                &mut applied,
            )
        };
        let done = repair(&listed, &none);
        assert_eq!(done, vec![start.clone(), on_desktop.clone()]);
        let calls = sys.calls();
        assert!(
            calls
                .iter()
                .all(|c| c.contains("mugcord.ico") && c.contains("Mugcord.DiscordPhoenix")),
            "{calls:?}"
        );
        // The next start leaves them alone; a missing file is not made.
        assert!(repair(&listed, &none).is_empty());
        assert_eq!(sys.calls().len(), calls.len());
        // A chosen icon for a Canary client is not Mugcord's: nothing changes.
        let canary = discover::Client {
            channel: crate::Channel::Canary,
            ..client
        };
        let red: BTreeMap<PathBuf, PathBuf> = [(canary.exe.clone(), PathBuf::from("C:/red.ico"))]
            .into_iter()
            .collect();
        assert!(repair(&[canary], &red).is_empty());
        assert_eq!(std::fs::read(&legacy).unwrap(), b"old");
    }

    #[test]
    fn a_chosen_icon_goes_to_the_shortcuts_and_the_pin_and_back() {
        let t = tempfile::tempdir().unwrap();
        let mut e = env(Os::Windows, t.path());
        e.start_menu = t.path().join("Microsoft/Windows/Start Menu/Programs");
        let pins = t
            .path()
            .join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar");
        std::fs::create_dir_all(&e.start_menu).unwrap();
        std::fs::create_dir_all(&pins).unwrap();
        let sys = FakeSystem::default();
        let start = e.start_menu.join("Mugcord.lnk");
        let pin = pins.join("Mugcord.lnk");
        let foreign = pins.join("Discord.lnk");
        std::fs::write(&start, b"old").unwrap();
        std::fs::write(&foreign, b"Discord's own").unwrap();
        let id: Vec<u8> = crate::shortcut::PHOENIX_APP_ID
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(&pin, &id).unwrap();
        let exe = PathBuf::from("C:/L/Discord/phoenix-2.0.101321/Discord.exe");
        let listed = [discover::Client {
            channel: crate::Channel::Phoenix,
            source: discover::Source::Native,
            root: "C:/L/Discord/phoenix-2.0.101321".into(),
            exe: exe.clone(),
            version: None,
        }];
        let mut applied = BTreeMap::new();
        let mut had = false;
        let mut run = |icon: Option<&str>| {
            let custom = icon
                .map(|i| (exe.clone(), PathBuf::from(i)))
                .into_iter()
                .collect();
            let had = std::mem::replace(&mut had, icon.is_some());
            let done = repair_shortcut_icons(&e, &sys, None, &listed, &custom, had, &mut applied);
            (done, sys.calls().last().cloned().unwrap_or_default())
        };
        // Off: both get Mugcord's own icon (the exe's embedded fox: no `mugcord.ico` here) and
        // the ID; a pin named Mugcord.lnk is Mugcord's too, not left to Discord's icon.
        let (done, call) = run(None);
        assert_eq!(done, vec![start.clone(), pin.clone()]);
        assert!(
            call.contains(&e.proxy_exe.display().to_string())
                && call.contains("Mugcord.DiscordPhoenix"),
            "{call}"
        );
        assert!(run(None).0.is_empty(), "once");
        let both = vec![start.clone(), pin.clone()];
        let (done, call) = run(Some("C:/red.ico"));
        assert_eq!(done, both);
        assert!(call.contains(" C:/red.ico "), "{call}");
        assert!(run(Some("C:/red.ico")).0.is_empty(), "once");
        assert_eq!(run(Some("C:/green.ico")).0, both);
        // Red again: the file still holds the text of the first time.
        assert_eq!(run(Some("C:/red.ico")).0, both);
        let (done, call) = run(None);
        assert_eq!(done, both, "the Mugcord icon is back");
        assert!(call.contains(&e.proxy_exe.display().to_string()), "{call}");
        assert!(run(None).0.is_empty());
        // Pinned while the window had the icon, then switched off: no start has seen that pin.
        assert_eq!(run(Some("C:/red.ico")).0, both);
        let later = pins.join("Phoenix.lnk");
        std::fs::write(&later, &id).unwrap();
        let (done, call) = run(None);
        assert_eq!(done, [start.clone(), pin.clone(), later.clone()]);
        assert!(call.contains("Phoenix.lnk"), "{call}");
        assert!(call.contains(&e.proxy_exe.display().to_string()), "{call}");
        assert!(run(None).0.is_empty(), "once");
        assert!(applied.is_empty());
        assert_eq!(std::fs::read(&foreign).unwrap(), b"Discord's own");
        // No Phoenix found: a pin made while the icon was on still gets Mugcord's icon back.
        let none = BTreeMap::new();
        let mut run = |listed: &[discover::Client], had| {
            repair_shortcut_icons(&e, &sys, None, listed, &none, had, &mut applied)
        };
        assert_eq!(run(&[], true), [pin.clone(), later.clone()]);
        assert!(run(&listed, false).is_empty());
    }
}

#[cfg(test)]
mod boot_state_tests {
    use super::*;

    #[test]
    fn a_left_over_boot_count_goes_back_to_zero_and_the_rest_is_kept() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(
            t.path().join(BOOT_STATE),
            r#"{"schema":1,"version":"2.0.101321","attempts":5,"started_at":1796989706110}"#,
        )
        .unwrap();
        assert_eq!(reset_boot_attempts(t.path()), Some(5));
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(t.path().join(BOOT_STATE)).unwrap())
                .unwrap();
        assert_eq!(v["attempts"], 0);
        assert_eq!(v["version"], "2.0.101321");
        assert_eq!(v["started_at"], 1796989706110u64);
        assert_eq!(reset_boot_attempts(t.path()), None, "nothing to do at 0");
    }

    #[test]
    fn no_or_odd_boot_state_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(reset_boot_attempts(t.path()), None);
        std::fs::write(t.path().join(BOOT_STATE), "not json").unwrap();
        assert_eq!(reset_boot_attempts(t.path()), None);
        assert_eq!(
            std::fs::read_to_string(t.path().join(BOOT_STATE)).unwrap(),
            "not json"
        );
    }
}

#[cfg(test)]
mod linux_tests {
    use super::*;
    use crate::system::Os;
    use crate::system::fake::{FakeSystem, env};
    use crate::uninstall::uninstall_all;

    fn phoenix_build(root: &Path) {
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin/discord-phoenix"), b"\x7fELF").unwrap();
    }

    fn clients_of(config: &Path, own: Option<&Path>) -> Vec<discover::Client> {
        let found = discover::discover_in(&discover::Roots {
            config_dirs: vec![config.to_path_buf()],
            ..discover::Roots::default()
        });
        let extra: Vec<PathBuf> = own.map(Path::to_path_buf).into_iter().collect();
        discover::merge(found, &extra)
            .into_iter()
            .filter(|c| c.channel == crate::Channel::Phoenix)
            .collect()
    }

    #[test]
    fn a_linux_phoenix_gets_a_desktop_entry_that_uninstall_removes() {
        let t = tempfile::tempdir().unwrap();
        let mut e = env(Os::Linux, t.path());
        e.proxy_exe = "/usr/bin/phoecord".into();
        let config = t.path().join("home/.config");
        phoenix_build(&config.join("discord/phoenix-2.0.101321"));
        let clients = clients_of(&config, None);
        assert_eq!(clients.len(), 1, "{clients:?}");
        let made = linux_shortcuts(&e, &clients).unwrap();
        let file = e.applications_dir.join("Discord Phoenix (Mugcord).desktop");
        assert_eq!(made, vec![file.clone()]);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("Name=Discord Phoenix (Mugcord)\n"), "{text}");
        assert!(
            text.contains("Exec=\"/usr/bin/phoecord\" launch --channel phoenix\n"),
            "{text}"
        );
        assert!(text.contains("Icon=discord\n"), "{text}");
        // Asked again: nothing to rewrite, logged once.
        assert!(linux_shortcuts(&e, &clients).unwrap().is_empty());
        let log = InstallLog::in_dir(&e.data_dir).read().unwrap();
        assert_eq!(
            log.iter()
                .filter(|x| matches!(&x.step, Step::File { path } if *path == file))
                .count(),
            1
        );
        // A deleted entry comes back; a retargeted one is rewritten.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(linux_shortcuts(&e, &clients).unwrap(), vec![file.clone()]);
        e.proxy_exe = "/opt/phoecord".into();
        assert_eq!(linux_shortcuts(&e, &clients).unwrap(), vec![file.clone()]);
        let u = uninstall_all(&e, &FakeSystem::default()).unwrap();
        assert!(u.is_clean(), "{:?}", u.failed);
        assert!(!file.exists());
    }

    #[test]
    fn no_phoenix_no_entry_and_windows_makes_none() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Linux, t.path());
        assert!(linux_shortcuts(&e, &[]).unwrap().is_empty());
        assert!(!e.applications_dir.exists());
        let config = t.path().join("home/.config");
        phoenix_build(&config.join("discord/phoenix-2.0.101321"));
        let w = env(Os::Windows, t.path());
        assert!(
            linux_shortcuts(&w, &clients_of(&config, None))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn phoecords_own_install_gets_a_second_entry_and_the_package_icon() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Linux, t.path());
        let config = t.path().join("home/.config");
        phoenix_build(&config.join("discord/phoenix-2.0.101321"));
        let own = discover::linux_phoenix_app_dir(&t.path().join("home/.local/share"));
        phoenix_build(&own);
        std::fs::create_dir_all(own.join("share")).unwrap();
        std::fs::write(own.join("share/discord.png"), b"png").unwrap();
        let clients = clients_of(&config, Some(&own));
        assert_eq!(clients.len(), 2, "{clients:?}");
        let made = linux_shortcuts(&e, &clients).unwrap();
        assert_eq!(made.len(), 2, "{made:?}");
        let other = std::fs::read_to_string(
            e.applications_dir
                .join("Discord Phoenix (Mugcord, other install).desktop"),
        )
        .unwrap();
        assert!(
            other.contains(&format!(
                "--client {}",
                crate::shortcut::exec_word(&own.display().to_string())
            )),
            "{other}"
        );
        assert!(
            other.contains(&format!(
                "Icon={}\n",
                own.join("share/discord.png").display()
            )),
            "{other}"
        );
    }
}
