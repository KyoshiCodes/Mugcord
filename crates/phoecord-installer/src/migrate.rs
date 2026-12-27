//! Leaves of an install from before the rebrand that the new install must not inherit: the old
//! Run values, launch agent, systemd unit and shortcuts. The data and config folders are moved to
//! their Mugcord names by [`phoecord_proxy::config::migrate_legacy_os_dirs`], which the path
//! resolution and this module both call (idempotent). A failure here never stops the install.

use crate::system::{Env, Os, System};
use std::path::Path;

/// What the migration removed, for the log or a test.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MigrationReport {
    pub notes: Vec<String>,
}

/// Removes the pre-rebrand autostart entries and shortcuts of an existing PhoeCord install and
/// migrates its config and data folders. Safe to run on every install: it only touches names an
/// install that never had PhoeCord cannot have.
pub fn migrate_legacy(env: &Env, sys: &dyn System) -> MigrationReport {
    let mut report = MigrationReport::default();
    if env.portable {
        return report;
    }
    phoecord_proxy::config::migrate_legacy_os_dirs();
    match env.os {
        Os::Windows => {
            let run = sys.run_key_list().unwrap_or_default();
            for name in [
                phoecord_core::names::LEGACY_RUN_KEY,
                phoecord_core::names::LEGACY_DISCORD_AUTOSTART,
            ] {
                if run.iter().any(|(n, _)| n == name) && sys.run_key_delete(name).is_ok() {
                    report.notes.push(format!("Run value {name}"));
                }
            }
            let approved = sys.startup_approved_list().unwrap_or_default();
            for name in [
                phoecord_core::names::LEGACY_RUN_KEY,
                phoecord_core::names::LEGACY_DISCORD_AUTOSTART,
            ] {
                if approved.iter().any(|(n, _)| n == name) {
                    let _ = sys.startup_approved_delete(name);
                }
            }
            remove_legacy_files(&env.start_menu, ".lnk", &mut report);
        }
        Os::MacOs => {
            let plist = env.home.join("Library/LaunchAgents").join(format!(
                "{}.plist",
                phoecord_core::names::LEGACY_LAUNCH_AGENT
            ));
            if plist.is_file() {
                let _ = sys.launchctl_unload(&plist);
                if std::fs::remove_file(&plist).is_ok() {
                    report.notes.push(plist.display().to_string());
                }
            }
            remove_legacy_files(&env.home.join("Applications"), ".app", &mut report);
        }
        Os::Linux => {
            let unit = env
                .config_home
                .join("systemd/user")
                .join(phoecord_core::names::LEGACY_SYSTEMD_UNIT);
            if unit.is_file() {
                let _ = sys.systemd_disable(phoecord_core::names::LEGACY_SYSTEMD_UNIT);
                if std::fs::remove_file(&unit).is_ok() {
                    report.notes.push(unit.display().to_string());
                }
            }
            remove_legacy_files(&env.applications_dir, ".desktop", &mut report);
        }
    }
    report
}

fn is_legacy_name(name: &str) -> bool {
    name.contains(" (PhoeCord)") || name.contains(" (PhoeCord, ")
}

fn remove_legacy_files(dir: &Path, suffix: &str, report: &mut MigrationReport) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            if suffix == ".app" && name.ends_with(".app") {
                if is_legacy_name(&name) && std::fs::remove_dir_all(&path).is_ok() {
                    report.notes.push(path.display().to_string());
                }
            } else {
                remove_legacy_files(&path, suffix, report);
            }
        } else if name.ends_with(suffix)
            && is_legacy_name(&name)
            && std::fs::remove_file(&path).is_ok()
        {
            report.notes.push(path.display().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::env;
    use anyhow::Result;
    use std::cell::RefCell;
    use std::path::PathBuf;

    #[derive(Default)]
    struct LegacySys {
        run: RefCell<Vec<(String, String)>>,
        approved: RefCell<Vec<(String, Vec<u8>)>>,
        calls: RefCell<Vec<String>>,
    }

    impl System for LegacySys {
        fn trust_ca(&self, _ca_pem: &Path) -> Result<()> {
            Ok(())
        }
        fn untrust_ca(&self) -> Result<()> {
            Ok(())
        }
        fn is_trusted(&self, _ca_pem: &Path) -> Result<bool> {
            Ok(false)
        }
        fn run_key_set(&self, _name: &str, _value: &str) -> Result<()> {
            Ok(())
        }
        fn run_key_delete(&self, name: &str) -> Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("run_key_delete {name}"));
            self.run.borrow_mut().retain(|(n, _)| n != name);
            Ok(())
        }
        fn run_key_list(&self) -> Result<Vec<(String, String)>> {
            Ok(self.run.borrow().clone())
        }
        fn startup_approved_list(&self) -> Result<Vec<(String, Vec<u8>)>> {
            Ok(self.approved.borrow().clone())
        }
        fn startup_approved_set(&self, _name: &str, _bytes: &[u8]) -> Result<()> {
            Ok(())
        }
        fn startup_approved_delete(&self, name: &str) -> Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("startup_approved_delete {name}"));
            self.approved.borrow_mut().retain(|(n, _)| n != name);
            Ok(())
        }
        fn launchctl_load(&self, _plist: &Path) -> Result<()> {
            Ok(())
        }
        fn launchctl_unload(&self, plist: &Path) -> Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("launchctl_unload {}", plist.display()));
            Ok(())
        }
        fn systemd_enable(&self, _unit: &str) -> Result<()> {
            Ok(())
        }
        fn systemd_disable(&self, unit: &str) -> Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("systemd_disable {unit}"));
            Ok(())
        }
        fn systemd_restart(&self, _unit: &str) -> Result<()> {
            Ok(())
        }
        fn stop_proxies(&self, _exes: &[PathBuf]) -> Result<Vec<u32>> {
            Ok(Vec::new())
        }
        fn shortcut_create(
            &self,
            _lnk: &Path,
            _target: &Path,
            _args: &str,
            _description: &str,
        ) -> Result<()> {
            Ok(())
        }
        fn shortcut_brand(&self, _lnk: &Path, _icon: Option<&Path>, _app_id: &str) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn windows_removes_legacy_run_values_and_shortcuts() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Windows, t.path());
        std::fs::create_dir_all(&e.start_menu).unwrap();
        for name in [
            "Discord (PhoeCord).lnk",
            "Discord Phoenix (PhoeCord, 1a2b3c).lnk",
            "Discord (Mugcord).lnk",
        ] {
            std::fs::write(e.start_menu.join(name), b"x").unwrap();
        }
        let sys = LegacySys::default();
        *sys.run.borrow_mut() = vec![
            ("PhoeCord".into(), "cmd".into()),
            ("PhoeCord Discord".into(), "cmd".into()),
            ("Mugcord".into(), "cmd".into()),
        ];
        *sys.approved.borrow_mut() = vec![("PhoeCord".into(), vec![2])];

        let report = migrate_legacy(&e, &sys);
        assert_eq!(names(&sys), ["Mugcord"]);
        assert!(sys.approved.borrow().is_empty());
        assert_eq!(report.notes.len(), 4, "{:?}", report.notes);
        assert!(!e.start_menu.join("Discord (PhoeCord).lnk").exists());
        assert!(
            !e.start_menu
                .join("Discord Phoenix (PhoeCord, 1a2b3c).lnk")
                .exists()
        );
        assert!(e.start_menu.join("Discord (Mugcord).lnk").exists());
        assert!(
            sys.calls
                .borrow()
                .contains(&"startup_approved_delete PhoeCord".to_string())
        );
    }

    #[test]
    fn linux_removes_the_legacy_unit_and_desktop_files() {
        let t = tempfile::tempdir().unwrap();
        let e = env(Os::Linux, t.path());
        let unit = e
            .config_home
            .join("systemd/user")
            .join(phoecord_core::names::LEGACY_SYSTEMD_UNIT);
        std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
        std::fs::write(&unit, b"[Unit]").unwrap();
        std::fs::create_dir_all(&e.applications_dir).unwrap();
        std::fs::write(e.applications_dir.join("Discord (PhoeCord).desktop"), b"x").unwrap();
        std::fs::write(e.applications_dir.join("Discord (Mugcord).desktop"), b"x").unwrap();
        let sys = LegacySys::default();

        let report = migrate_legacy(&e, &sys);
        assert!(!unit.exists());
        assert!(
            !e.applications_dir
                .join("Discord (PhoeCord).desktop")
                .exists()
        );
        assert!(
            e.applications_dir
                .join("Discord (Mugcord).desktop")
                .exists()
        );
        assert!(
            sys.calls
                .borrow()
                .contains(&"systemd_disable phoecord.service".to_string())
        );
        assert_eq!(report.notes.len(), 2, "{:?}", report.notes);
    }

    fn names(sys: &LegacySys) -> Vec<String> {
        let mut v: Vec<_> = sys.run.borrow().iter().map(|(n, _)| n.clone()).collect();
        v.sort();
        v
    }
}
