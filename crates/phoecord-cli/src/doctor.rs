//! `mugcord doctor`: the setup at a glance (config, CA certificate, plugins, themes, proxy log),
//! with optional live checks through the existing `selftest` and `check` code.

use crate::tf;
use anyhow::Result;
use phoecord_i18n::Localizer;
use phoecord_proxy::config::{Config, Paths};
use std::path::Path;

/// One line of the table: `Some(true)` passed, `Some(false)` failed, `None` is a note.
pub struct Row {
    pub ok: Option<bool>,
    pub label: String,
}

/// The rows that need no network: everything read from disk under `paths`.
pub fn quick_rows(paths: &Paths, l10n: &Localizer) -> Vec<Row> {
    let mut rows = Vec::new();
    let cfg = if paths.config.exists() {
        match Config::load(&paths.config) {
            Ok(c) => {
                rows.push(Row {
                    ok: Some(true),
                    label: l10n.t("cli-doctor-config"),
                });
                Some(c)
            }
            Err(e) => {
                let reason = format!("{e:#}");
                rows.push(Row {
                    ok: Some(false),
                    label: tf(l10n, "cli-doctor-config-bad", &[("reason", &reason)]),
                });
                None
            }
        }
    } else {
        rows.push(Row {
            ok: None,
            label: l10n.t("cli-doctor-config-default"),
        });
        None
    };

    let ca = crate::ca_dir_shown(paths).join("ca.pem");
    if ca.is_file() {
        rows.push(Row {
            ok: Some(true),
            label: l10n.t("cli-doctor-ca"),
        });
    } else {
        let path = ca.display().to_string();
        rows.push(Row {
            ok: Some(false),
            label: tf(l10n, "cli-doctor-ca-missing", &[("path", &path)]),
        });
    }

    let builtin = phoecord_plugins::builtin();
    let count = match &cfg {
        Some(c) => builtin
            .iter()
            .filter(|p| c.is_enabled(&p.manifest().id))
            .count(),
        None => {
            let default = Config::default();
            builtin
                .iter()
                .filter(|p| default.switched_on(&p.manifest().id))
                .count()
        }
    };
    let count = count.to_string();
    rows.push(Row {
        ok: Some(true),
        label: tf(l10n, "cli-doctor-plugins", &[("count", &count)]),
    });

    let themes = paths.data.join("themes");
    let n = std::fs::read_dir(&themes)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "toml"))
                .count()
        })
        .unwrap_or(0);
    if n > 0 {
        let n = n.to_string();
        rows.push(Row {
            ok: Some(true),
            label: tf(l10n, "cli-doctor-themes", &[("count", &n)]),
        });
    } else {
        let path = themes.display().to_string();
        rows.push(Row {
            ok: Some(false),
            label: tf(l10n, "cli-doctor-themes-missing", &[("path", &path)]),
        });
    }

    let log = paths.data.join("proxy.log");
    rows.push(Row {
        ok: if log.is_file() { Some(true) } else { None },
        label: if log.is_file() {
            l10n.t("cli-doctor-log")
        } else {
            let path = log.display().to_string();
            tf(l10n, "cli-doctor-log-missing", &[("path", &path)])
        },
    });

    rows
}

/// Prints every row, runs the live checks asked for, and returns whether all passed.
pub fn run(
    paths: &Paths,
    l10n: &Localizer,
    selftest: bool,
    check: Option<&Path>,
    signatures: &Path,
) -> Result<bool> {
    let mut rows = quick_rows(paths, l10n);
    if selftest {
        let live = Paths {
            config: paths.config.clone(),
            data: paths.data.clone(),
        };
        rows.push(live_row(
            l10n,
            l10n.t("cli-doctor-selftest"),
            "cli-doctor-selftest-failed",
            crate::runtime()?.block_on(crate::selftest::run(live, l10n)),
        ));
    }
    if let Some(exe) = check {
        let path = exe.display().to_string();
        rows.push(live_row(
            l10n,
            tf(l10n, "cli-doctor-check", &[("exe", &path)]),
            "cli-doctor-check-failed",
            crate::check::run(exe, signatures, true, l10n),
        ));
    }

    for r in &rows {
        let mark = match r.ok {
            Some(true) => "✓",
            Some(false) => "✗",
            None => "!",
        };
        println!("{mark} {}", r.label);
    }
    let failed = rows.iter().filter(|r| r.ok == Some(false)).count();
    if failed == 0 {
        println!("{}", l10n.t("cli-doctor-all-ok"));
    } else {
        let n = failed.to_string();
        println!("{}", tf(l10n, "cli-doctor-failed", &[("count", &n)]));
    }
    Ok(failed == 0)
}

fn live_row(l10n: &Localizer, label: String, fail_key: &str, result: Result<()>) -> Row {
    match result {
        Ok(()) => Row {
            ok: Some(true),
            label,
        },
        Err(e) => {
            let reason = format!("{e:#}");
            Row {
                ok: Some(false),
                label: tf(l10n, fail_key, &[("reason", &reason)]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lt() -> Localizer {
        Localizer::new("en")
    }

    #[test]
    fn an_empty_folder_reports_the_missing_pieces() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            config: dir.path().join("config.toml"),
            data: dir.path().join("data"),
        };
        let rows = quick_rows(&paths, &lt());
        let failed = rows.iter().filter(|r| r.ok == Some(false)).count();
        assert!(failed >= 2, "CA and themes must fail in an empty folder");
        assert!(
            rows.iter().any(|r| r.ok.is_none()),
            "a missing config is a note"
        );
    }

    #[test]
    fn a_prepared_folder_passes_the_quick_checks() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("themes")).unwrap();
        std::fs::write(data.join("ca.pem"), "x").unwrap();
        std::fs::write(data.join("themes").join("jarvis.toml"), "x").unwrap();
        std::fs::write(data.join("proxy.log"), "x").unwrap();
        let paths = Paths {
            config: dir.path().join("config.toml"),
            data,
        };
        let rows = quick_rows(&paths, &lt());
        assert!(rows.iter().all(|r| r.ok != Some(false)), "nothing fails");
        assert!(
            rows.iter()
                .any(|r| r.label.contains("theme") && r.label.contains('1'))
        );
    }
}
