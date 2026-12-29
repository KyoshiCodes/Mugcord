//! The pre-update plugin compatibility check: what an automatic Mugcord update would leave not
//! loading, known before the setup is started, so the launch skips installing it and says why.

use phoecord_catalog::store::Store;
use phoecord_core::plugin::{API_VERSION, Layer};
use phoecord_proxy::config::{Config, Paths};

/// Enabled plugin packages that would not load: their manifest does not read, or targets another
/// Plugin API version. Each is `id (reason)`.
pub(crate) fn packages(paths: &Paths, cfg: &Config) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for installed in Store::new(&paths.data, &paths.config).list() {
        if !cfg.is_enabled(&installed.id) {
            continue;
        }
        match &installed.manifest {
            Some(m) if m.manifest.api == API_VERSION => {}
            Some(m) => out.push(format!("{} (Plugin API v{})", installed.id, m.manifest.api)),
            None => out.push(format!(
                "{} ({})",
                installed.id,
                installed
                    .problem
                    .as_deref()
                    .unwrap_or("unreadable manifest")
            )),
        }
    }
    out.sort();
    out
}

/// Enabled built-in plugins that hook the client binary (every layer but `Network`): a build
/// that fails Mugcord's check or starts gate-only leaves these off.
pub(crate) fn client_plugins(cfg: &Config) -> Vec<String> {
    let mut out: Vec<String> = crate::chain()
        .manifests()
        .into_iter()
        .filter(|m| cfg.is_enabled(&m.id))
        .filter(|m| m.layers.iter().any(|l| !matches!(l, Layer::Network)))
        .map(|m| m.id)
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("mugcord-compat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths {
            config: root.join("config.toml"),
            data: root.join("data"),
        };
        std::fs::create_dir_all(paths.data.join("plugins")).unwrap();
        paths
    }

    fn package(paths: &Paths, id: &str, toml: &str) {
        let dir = paths.data.join("plugins").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), toml).unwrap();
        std::fs::write(dir.join("plugin.wasm"), b"wasm").unwrap();
    }

    #[test]
    fn an_enabled_package_that_loads_is_not_a_blocker() {
        let paths = temp("ok");
        package(
            &paths,
            "good_one",
            &format!(
                "id = \"good_one\"\nname = \"Good\"\nversion = \"1.0.0\"\napi = {API_VERSION}\n"
            ),
        );
        let mut cfg = Config::default();
        let _ = cfg.set_enabled("good_one", true);
        assert!(packages(&paths, &cfg).is_empty());
        let _ = std::fs::remove_dir_all(paths.data.parent().unwrap());
    }

    #[test]
    fn an_enabled_package_targeting_another_api_is_a_blocker() {
        let paths = temp("api");
        package(
            &paths,
            "old_one",
            "id = \"old_one\"\nname = \"Old\"\nversion = \"1.0.0\"\napi = 99\n",
        );
        let mut cfg = Config::default();
        let _ = cfg.set_enabled("old_one", true);
        let blockers = packages(&paths, &cfg);
        assert_eq!(blockers.len(), 1);
        assert!(blockers[0].starts_with("old_one ("));
        let _ = std::fs::remove_dir_all(paths.data.parent().unwrap());
    }

    #[test]
    fn a_disabled_broken_package_is_not_a_blocker() {
        let paths = temp("off");
        package(
            &paths,
            "broken_one",
            "id = \"broken_one\"\nname = \"Broken\"\nversion = \"1.0.0\"\napi = 99\n",
        );
        let cfg = Config::default();
        assert!(packages(&paths, &cfg).is_empty());
        let _ = std::fs::remove_dir_all(paths.data.parent().unwrap());
    }

    #[test]
    fn client_plugins_lists_only_enabled_ones_with_a_client_layer() {
        let mut cfg = Config::default();
        let _ = cfg.set_enabled("global_badges", false);
        let _ = cfg.set_enabled("no_track", true);
        assert!(client_plugins(&cfg).is_empty());
        let _ = cfg.set_enabled("add_attachments", true);
        assert_eq!(client_plugins(&cfg), vec!["add_attachments".to_string()]);
    }
}
