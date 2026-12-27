//! Mugcord's physical names: the files, folders, registry values, services and environment
//! variables it installs. User-visible prose (titles, settings, buttons) stays in the locale
//! bundles; these are the names on disk that another program or an existing install sees.
//!
//! The `LEGACY_*` constants are the PhoeCord names an install from before the rebrand still has.
//! The installer and the path resolution migrate from them once; nothing new is written under them.

use std::ffi::OsString;

/// The product name in folders, shortcuts and the installers' metadata; not the prose in the UI.
pub const BRAND: &str = "Mugcord";
/// The name of the same things in an install made before the rebrand.
pub const LEGACY_BRAND: &str = "PhoeCord";

/// The command line program, without `.exe`.
pub const CLI_BIN: &str = "mugcord";
pub const LEGACY_CLI_BIN: &str = "phoecord";
pub const EXE: &str = "mugcord.exe";
pub const LEGACY_EXE: &str = "phoecord.exe";

/// The installer window, without and with `.exe`.
pub const INSTALLER_BIN: &str = "mugcord-installer";
pub const LEGACY_INSTALLER_BIN: &str = "phoecord-installer";
pub const INSTALLER_EXE: &str = "mugcord-installer.exe";
pub const LEGACY_INSTALLER_EXE: &str = "phoecord-installer.exe";

/// The per-user install folder: `%LOCALAPPDATA%\Mugcord` on Windows.
pub const LOCAL_DIR: &str = "Mugcord";
pub const LEGACY_LOCAL_DIR: &str = "PhoeCord";

/// The folder holding `config.toml`, plugins, themes and logs: `%APPDATA%\mugcord`, the OS
/// config/data folder on Unix.
pub const CONFIG_DIR: &str = "mugcord";
pub const LEGACY_CONFIG_DIR: &str = "phoecord";

/// The log `mugcord launch` writes in the data folder.
pub const CLI_LOG: &str = "mugcord.log";
pub const LEGACY_CLI_LOG: &str = "phoecord.log";

/// The AppUserModel ID and window title of the Discord window the loader starts.
pub const APP_ID: &str = "Mugcord.DiscordPhoenix";
pub const LEGACY_APP_ID: &str = "PhoeCord.DiscordPhoenix";
pub const DISPLAY_NAME: &str = "Discord Phoenix (Mugcord)";
pub const LEGACY_DISPLAY_NAME: &str = "Discord Phoenix (PhoeCord)";

/// The macOS launch agent label and the systemd user unit `mugcord setup` installs.
pub const LAUNCH_AGENT: &str = "dev.mugcord.proxy";
pub const LEGACY_LAUNCH_AGENT: &str = "dev.phoecord.proxy";
pub const SYSTEMD_UNIT: &str = "mugcord.service";
pub const LEGACY_SYSTEMD_UNIT: &str = "phoecord.service";

/// The Windows Run value and the Discord sign-in entry made by `mugcord autostart discord`.
pub const RUN_KEY: &str = "Mugcord";
pub const LEGACY_RUN_KEY: &str = "PhoeCord";
pub const DISCORD_AUTOSTART: &str = "Mugcord Discord";
pub const LEGACY_DISCORD_AUTOSTART: &str = "PhoeCord Discord";

/// The name of the local CA in the Windows and macOS trust stores.
pub const CA_NAME: &str = "Mugcord local CA (this computer only)";
pub const LEGACY_CA_NAME: &str = "PhoeCord local CA (this computer only)";

/// The desktop entry and Linux package name.
pub const DESKTOP_FILE: &str = "mugcord.desktop";
pub const PACKAGE_NAME: &str = "mugcord";

/// Moves a folder from its pre-rebrand name to its Mugcord name. Does nothing when the new folder
/// already exists (the migration ran before) or there is no old folder. Renames when the folder
/// is on one volume, else copies the tree and removes the old folder only after the copy worked.
pub fn migrate_legacy_dir(new_dir: &std::path::Path, legacy_dir: &std::path::Path) -> bool {
    if new_dir.exists() || !legacy_dir.is_dir() {
        return false;
    }
    if std::fs::rename(legacy_dir, new_dir).is_ok() {
        return true;
    }
    if copy_tree(legacy_dir, new_dir).is_err() {
        let _ = std::fs::remove_dir_all(new_dir);
        return false;
    }
    let _ = std::fs::remove_dir_all(legacy_dir);
    true
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Reads environment variable `name` as Mugcord's `MUGCORD_<name>`, falling back to the
/// pre-rebrand `PHOECORD_<name>` so a wrapper or shortcut made before the upgrade keeps working.
pub fn env(name: &str) -> Option<OsString> {
    std::env::var_os(format!("MUGCORD_{name}"))
        .or_else(|| std::env::var_os(format!("PHOECORD_{name}")))
}

/// Like [`env`], for a variable read as UTF-8 text.
pub fn env_var(name: &str) -> Option<String> {
    env(name).and_then(|v| v.into_string().ok())
}

/// Whether `key` is one of the environment variables Mugcord owns (`MUGCORD_*` or `PHOECORD_*`),
/// used to tell the client's inherited environment from the one the portable hooks restore.
pub fn is_ours(key: &str) -> bool {
    key.starts_with("MUGCORD_") || key.starts_with("PHOECORD_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_names_are_the_mugcord_ones_and_the_legacy_ones_stay_available() {
        assert_eq!(EXE, "mugcord.exe");
        assert_eq!(LEGACY_EXE, "phoecord.exe");
        assert_eq!(CLI_BIN, "mugcord");
        assert_eq!(INSTALLER_BIN, "mugcord-installer");
        assert_eq!(CONFIG_DIR, "mugcord");
        assert_eq!(LEGACY_CONFIG_DIR, "phoecord");
        assert_eq!(APP_ID, "Mugcord.DiscordPhoenix");
        assert_eq!(LEGACY_APP_ID, "PhoeCord.DiscordPhoenix");
        assert_eq!(SYSTEMD_UNIT, "mugcord.service");
        assert_eq!(LAUNCH_AGENT, "dev.mugcord.proxy");
        assert!(env("THIS_VARIABLE_IS_NOT_SET_MUGCORD").is_none());
    }

    #[test]
    fn ours_covers_both_prefixes_and_nothing_else() {
        assert!(is_ours("MUGCORD_SKIP"));
        assert!(is_ours("PHOECORD_SKIP"));
        assert!(!is_ours("PATH"));
        assert!(!is_ours("XMUGCORD_SKIP"));
    }

    #[test]
    fn migrate_moves_the_old_folder_once_and_keeps_its_files() {
        let base = std::env::temp_dir().join(format!("mugcord-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let old = base.join("phoecord");
        let new = base.join("mugcord");
        std::fs::create_dir_all(old.join("plugins")).unwrap();
        std::fs::write(old.join("config.toml"), "a = 1").unwrap();
        std::fs::write(old.join("plugins").join("x.toml"), "b = 2").unwrap();

        assert!(migrate_legacy_dir(&new, &old));
        assert!(!old.exists());
        assert_eq!(
            std::fs::read_to_string(new.join("config.toml")).unwrap(),
            "a = 1"
        );
        assert_eq!(
            std::fs::read_to_string(new.join("plugins").join("x.toml")).unwrap(),
            "b = 2"
        );
        // A second run leaves the new folder alone and does not bring the old one back.
        std::fs::write(new.join("config.toml"), "c = 3").unwrap();
        std::fs::create_dir_all(&old).unwrap();
        assert!(!migrate_legacy_dir(&new, &old));
        assert_eq!(
            std::fs::read_to_string(new.join("config.toml")).unwrap(),
            "c = 3"
        );
        std::fs::remove_dir_all(&base).unwrap();
    }
}
