# Mugcord — Project Handoff & Continuity Guide

> **Last updated:** 2026-12-29
> **Repo:** `https://github.com/KyoshiCodes/Mugcord` (public, auto-merge on)
> **Active branch:** `main` (PRs from short-lived feature branches; wait for CI green before merging)
> **Upstream remote:** `https://github.com/Nanda070/phoecord.git` (v1.6.4 merged in PR #38, GPL-3.0)

This document lets any AI agent or human pick up Mugcord immediately with zero lost context. Update this file locally and push to GitHub after every meaningful task.

**2026-12-29 — Mugcord 1.6.5: launch banner/notes, own-key guidance, setup descriptions, Flow rebrand, default model (`feat/mugcord-rebrand-v165`):**
- **Banner and patch notes:** `crates/phoecord-cli/src/banner.rs` prints the Mugcord art, `Mugcord v<version>` and the lines of `PATCH_NOTES.md` in `mugcord banner`, `mugcord start` and `mugcord upgrade`; `Mugcord-Test-Ready.ps1` prints the same before installing. A test checks every banner line is in `PATCH_NOTES.md`. `PATCH_NOTES.md` is user-facing only; `docs/CHANGELOG.md` keeps developer detail.
- **Version:** `Cargo.toml` workspace version is 1.6.5; `docs/CHANGELOG.md` has the 1.6.5 Added/Changed/Fixed entries.
- **Setup choices:** `installer.nsi` opens the components page (no longer silent from the test script), MugcordAi and Jarvis HUD stay unticked by default, unticking on an existing install disables the plugin, and silent/passive updates keep the previous choice. Descriptions in English, Russian, Turkish and Indonesian.
- **MugcordAi:** default model `nvidia/nemotron-3.5-super-vl-120b-a12b` (`DEFAULT_MODEL` in `mugcord_ai.rs`), no automatic fallback. Users see where to put their own free NVIDIA key (`/mugcord ai key <key>` or `NVIDIA_API_KEY`); requests go only to `https://integrate.api.nvidia.com/v1/chat/completions` — no model download.
- **Flow rebrand:** `phoecord_bypass::SERVICE` is `MugcordFlow`, `PIPE` is `\\.\pipe\MugcordFlow`, folder is `%ProgramFiles%\Mugcord Flow`; `phoecord-flow` `setup.rs` calls `Host::remove_legacy` on install and uninstall, which stops/deletes the old `PhoeCordFlow` service and `PhoeCord Flow` folder. `uninstall.rs` removes Flow under the new names. Not renamed: crate package names, `PhoeCord Portable.exe`, CA display name.
- **Checks:** local `cargo test -j 2 --workspace --exclude phoecord-installer-gui` (all green after adding `1.6.5` to `RELEASES` and `docs/releases/1.6.5.md`), `cargo clippy -p phoecord-cli -p phoecord-plugins --all-targets -- -D warnings`, `cargo test -p phoecord-plugins --lib mugcord_ai` (8 passed; stored `/mugcord ai key` now wins over `NVIDIA_API_KEY`), `cargo test -p phoecord-cli -p phoecord-loader` (2099 passed); PR #84 CI 10/10 and main CI after #84 (`cdd376219`) and #86 (`226e087d3`) 10/10 green; live NIM call with the vault key and `nvidia/nemotron-3.5-super-vl-120b-a12b` returned HTTP 200.
- **Pins:** Release run `52471832249` (main `061ffcdfbb07c51584b31e8bf852947db75f6a29`), artifact `18124268705`, `Mugcord_1.6.5_x64-setup.exe` sha256 `AD56C854A3B2BD42F92962A677E37C94855304F4D0020C206BE4109044149BE7` in `Mugcord-Test-Ready.ps1` (matches `SHA256SUMS-windows-latest.txt`).
- **Live model check (2026-12-29, vault key):** `nvidia/nemotron-3.5-super-vl-120b-a12b` returns HTTP 200; `moonshotai/kimi-k3.1-pro` sends no bytes for 120 s (stream and non-stream), so the 15 s `TIMEOUT` in `phoecord-transport` `net_rules.rs` makes the plugin report `mugcord_ai-fetch-failed`; `nvidia/nemotron-3-ultra-550b-a55b` returns 404 `Not found for account` even though `/v1/models` lists it (not enabled for this key). Neither is a client bug; the default stays Nemotron 3.5 Super VL 120B.
- **App icon:** the owner's fox-mask emblem (2048×2048 source) replaces the old flame icon: `crates/phoecord-installer-gui/assets/icon/` (`icon-1024.png`, `icon-256.png`, 7-size `icon.ico`, 11-chunk `icon.icns`, `icon.svg` embedding a 512 PNG), `mugcord-profile/themes/icons/mugcord.ico` (16/32/48/256), and `crates/phoecord-installer-gui/assets/installer/nsis-sidebar.bmp` + `nsis-header.bmp` (same layout as `scripts/package/make_art.py`). `assets/logo.svg`, `site/public/favicon.svg` and `site/public/social.png` are unchanged.
- **Setup hang, duplicate icons and fox window icon (2026-12-29, PR #90):** `installer.nsi` now runs `mugcord.exe enable|disable` via `nsExec` for the MugcordAi/HUD sections (the GUI binary hung the setup), finishes with `mugcord.exe start`, creates one `Mugcord` shortcut and offers `Desktop shortcut` / `Pin to taskbar` as components-page sections (`SecDesktopShortcut`, `SecTaskbarPin`, EN/RU/TR/ID strings), removes old `Mugcord Setup` / `Discord Phoenix (Mugcord)` / `PhoeCord` shortcuts and pins (`RemoveLegacyShortcuts`), and copies `$INSTDIR\mugcord.ico` to `%APPDATA%\mugcord\mugcord.ico` (uninstall deletes it). `crates/phoecord-installer-gui/Cargo.toml` ships `assets/icon/icon.ico` as `mugcord.ico`. `early_access::ensure_shortcuts` (installer + CLI) and `phoenix_release::create_shortcuts` no longer create Phoenix shortcuts and delete legacy ones; `repair_shortcut_icons` brands the single `Mugcord.lnk` (start menu, desktop, pins) with `mugcord.ico` or `mugcord.exe`'s embedded fox and `Mugcord.DiscordPhoenix`. Checks: `cargo test -j 2 -p phoecord-installer` 362 passed, `-p phoecord-cli` 101 passed / 1 ignored, `-p phoecord-loader` passed, `cargo clippy` on the three crates with `-D warnings` and `cargo fmt --all --check` clean, `check_i18n.py` / `check_code_map.py` / `gen_decisions.py --check` pass. `phoecord-installer-gui` 131 passed (ALSA pkg-config shim `/tmp/alsa-pc`); its Windows-only assertion in `discord_build.rs` now checks legacy shortcut removal instead of runtime shortcut creation (fixed Windows CI on PR #90). `crates/phoecord-cli/src/banner.rs` also now renders a clean 5-row block wordmark spelling `MUGCORD` (garbled figlet glyph read as "MUGCRODE" removed) in the Mug Root Beer palette (red 160 top rows, gold 178 lower rows and tag, brown 130 mug, beige 223 fizz/foam/version); new `PATCH_NOTES.md` line and changelog entry. Not verified: NSIS template not compiled (no `makensis` here), PC-side end-to-end needs a new Release build pinned in `Mugcord-Test-Ready.ps1`.
- **Still open:** Release publish is tag-only, so 1.6.5 is not on the GitHub Releases page yet.

**2026-12-28 — MugcordAi (`/mugcord ai`) with NVIDIA NIM (`feat/mugcord-ai`):**
- New plugin `crates/phoecord-plugins/src/mugcord_ai.rs` (`MugcordAi`): `/mugcord ai ask <prompt> | model [id] | key [key] | reset | status`. Calls `https://integrate.api.nvidia.com/v1/chat/completions` through `Host::fetch_with`; key from `NVIDIA_API_KEY` or stored in plugin kv; rolling 12-message history in kv; replies clipped to 1900 chars. i18n `mugcord_ai.ftl` (en, ru), registered in `lib.rs`, `plugin_marks.rs` (1.6.5), `docs/PLUGINS.md`, `docs/CODE_MAP.md`.
- `crates/phoecord-transport/src/host.rs`: `BEARER_GRANT` became `BEARER_GRANTS = [("spotify_controls", "api.spotify.com"), ("mugcord_ai", "integrate.api.nvidia.com")]`, with a test that each grant is limited to its own plugin and host.
- Checks: `cargo test -j 2 -p phoecord-plugins --lib -- mugcord_ai` 5 passed; `cargo test -j 2 -p phoecord-transport --lib -- host::tests` 25 passed; `check_code_map.py`, `check_i18n.py`, `gen_decisions.py --check` pass.
- OpenClaw provider (`feat/mugcord-ai-openclaw`, on top of `feat/mugcord-ai`): `/mugcord ai provider openclaw`, `endpoint [url]`, `token [token]`; default endpoint `http://127.0.0.1:18789/v1/chat/completions`, model `openclaw/default`; token from kv or `OPENCLAW_GATEWAY_TOKEN`. `net_rules::parse_loopback_http_url` accepts plain `http://127.0.0.1:<port>` only when the plugin's `fetch` list names `127.0.0.1` (not a wildcard); `LoaderNet` and proxy `hostnet` send it without TLS and with `Host: 127.0.0.1:<port>`; Android bridge refuses plain-HTTP loopback; `BEARER_GRANTS` adds `("mugcord_ai", "127.0.0.1")`. OpenClaw's `/v1/chat/completions` is off by default (`gateway.http.endpoints.chatCompletions.enabled: true`) and its gateway token grants full operator access. Tests: transport net_rules + host 39 passed; mugcord_ai 8 passed.

**2026-12-28 — Jarvis hologram activation and `/mugcord theme` fixes (`feat/jarvis-hologram`):**
- **Overlay activation:** `crates/phoecord-plugins/src/mugcord_effects.rs` adds the pure timeline helpers (`JARVIS_ACTIVATION_SECS` 3.4, `jarvis_activation`, `jarvis_bracket_reveal`, `jarvis_boot_lines`, `jarvis_typed_chars`, `jarvis_boot_alpha`, `jarvis_reticle_alpha`) and `write_atomic`. `crates/phoecord-loader/src/effects_window.rs` draws the Jarvis HUD (`draw_jarvis_hud`, `draw_jarvis_idle`: power-on beam, reticle, unfolding corner brackets, typed boot readout and progress bar, edge ticks, scan sweep, UTC clock, arc reactor dial) and re-attaches the overlay to a new Discord main window if the old one is destroyed. The Jarvis preset no longer also draws the snow/companion layer.
- **Theme switching:** `mugcord_theme.rs` resolves `jarvis`/`mug` built-ins without files on disk, matches names case-insensitively, and syncs the effects preset on every switch (sidecar `effects-preset-before-hud.txt` written by `hud_on`, restored by `hud_off` or a non-Jarvis theme). `mugcord_hud.rs` exposes `builtin_theme` and writes files atomically.
- **Checks:** `cargo test -j 2 -p phoecord-plugins --lib` 1710 passed / 0 failed / 1 ignored; `cargo clippy -p phoecord-plugins -p phoecord-loader --all-targets -- -D warnings` clean; `cargo fmt --all --check` clean; `check_code_map.py`, `check_i18n.py`, `gen_decisions.py --check` pass. The Jarvis drawing block was compiled and rendered as a Linux harness at 1280x800 (frames at 0.3–8 s) to check the layout. Not verified: the Windows-only `mod win` loop (cross-check blocked by missing C cross-compiler; covered by Windows CI).

**2026-12-27 — Phase 3: `/mugcord theme [name]` (`feat/phase3-theme`):**
- **Theme plugin:** `crates/phoecord-plugins/src/mugcord_theme.rs` (plugin id `mugcord_theme`, off by default): `installed` lists `<data>/themes/*.toml` stems (sorted, letters/digits/`-`/`_` only); `/mugcord theme` lists them, `/mugcord theme <name>` copies that theme over `theme.toml` beside `config.toml` (the loader reloads it live); unknown or unsafe names are refused with the installed list. Reuses `mugcord_hud::MugcordPaths` for path resolution. i18n keys `mugcord_theme-*` in `en`/`ru`, `plugin-desc-mugcord_theme` in `main.ftl`; 4 unit tests; site help and slash-word entries; CODE_MAP/PLUGINS/README/CHANGELOG/PLAN updated.
- **Not verified live:** not run inside a Discord client or on Windows; the shipped `themes/` folder (`jarvis`, `mug`, etc.) feeds `<data>/themes` through the loader.

**2026-12-27 — Phase 3: `/mugcord hud on|off` (`feat/phase3-hud`):**
- **HUD plugin:** `crates/phoecord-plugins/src/mugcord_hud.rs` (plugin id `mugcord_hud`, off by default like the other plugins): `hud_on` copies the shipped `<data>/themes/jarvis.toml` over `theme.toml` beside `config.toml` (the loader reloads it live) and writes the `jarvis` effects preset to `effects-preset.txt`, saving the old theme and preset in the plugin key-value store; `hud_off` restores them, and leaves a custom theme alone when the HUD was never turned on from here. `mugcord_effects::write_preset_file` is the shared file writer. Paths follow `MUGCORD_CONFIG` / `MUGCORD_DATA`, portable mode, then the OS folders.
- **Command:** `/mugcord hud [on|off]` (`/mugcord hud` flips), i18n keys `mugcord_hud-*` in `en`/`ru` plugin bundles and `plugin-desc-mugcord_hud` in `main.ftl`; 4 unit tests; CODE_MAP row; README/CHANGELOG/PLAN updated.
- **Still open in Phase 3 (PLAN.md):** verifying/documenting `/mugcord theme <name>` on Windows, and the third top-3 pick.

**2026-12-27 — Phase 3: `mugcord doctor` (`feat/phase3-doctor`):**
- **Doctor:** `crates/phoecord-cli/src/doctor.rs`: `mugcord doctor` prints ✓/✗/! rows for the config file (missing = note, bad = fail), CA certificate, enabled built-in plugins, themes in `<data>/themes`, and the proxy log; `--selftest` and `--check <exe> [--signatures <dir>]` add the existing live checks; exits 1 when any row fails. i18n keys `cmd-doctor` / `cli-doctor-*` in all six `main.ftl`; CODE_MAP row; README/CHANGELOG updated.
- **Preset sync path:** `mugcord_effects::preset_sync_path` now writes `<config>/mugcord/effects-preset.txt`; `read_synced_preset` still reads the old `phoecord` file when the new one is missing.
- **Still open in Phase 3 (PLAN.md):** `/mugcord hud on|off` via the `/mugcord` slash command, and verifying/documenting `/mugcord theme <name>` on Windows.

**2026-12-27 — Phase 2: physical rename with install migration (`feat/phase2-mugcord-physical-rename`):**
- **Names:** `crates/phoecord-core/src/names.rs` is the one source of the physical names (`Mugcord`, `mugcord`, binaries `mugcord`/`mugcord-installer`, app id `Mugcord.DiscordPhoenix`, Run value `Mugcord`, Discord autostart `Mugcord Discord`, LaunchAgent `dev.mugcord.proxy`, systemd unit `mugcord.service`, desktop file `mugcord-installer.desktop`, package `mugcord`) with the old `LEGACY_*` PhoeCord names; `env(name)` reads `MUGCORD_<name>` then `PHOECORD_<name>`, `is_ours(prefix)` matches both, `migrate_legacy_dir` renames a folder once.
- **Folders:** config/data folder is `mugcord` on every OS; `phoecord_proxy::config::migrate_legacy_os_dirs()` renames `%APPDATA%\phoecord` (and `$XDG_CONFIG_HOME/phoecord`, macOS Application Support) to `mugcord` once and prints a notice. Portable data is `<portable>/data/mugcord`, env root `MUGCORD_PORTABLE_ROOT` (old `PHOECORD_PORTABLE_ROOT` read too).
- **Installer migration:** `crates/phoecord-installer/src/migrate.rs` runs at the start of `install_with_progress` (skipped in portable mode): moves the OS config folders, removes legacy Run values (`PhoeCord`, `PhoeCord Discord`) and their StartupApproved entries, Start-menu `.lnk` files ending `(PhoeCord)` / `(PhoeCord, ...)`, the legacy LaunchAgent plist and `.app` folders on macOS, and the legacy systemd unit and `.desktop` files on Linux. Failures never stop the install; idempotent.
- **Binaries/packaging:** CLI bin is `mugcord`, installer GUI bin `mugcord-installer`, package metadata `product-name = "Mugcord"`, `identifier = "dev.mugcord.installer"`, deb/rpm package `mugcord`; ship to `/usr/bin/mugcord`, `/usr/bin/mugcord-installer`, `/usr/share/applications/mugcord-installer.desktop`, `/usr/lib/mugcord-installer/`. NSIS template uses `mugcord.exe`, `mugcord-installer.exe`, `warm-mugcord.exe`, `MugcordSetup`, `$APPDATA\mugcord\updates\relaunch.json`. Artifacts/zips are `mugcord-<tag>-<os>` / `mugcord-<tag>-windows-x86_64.zip`, installed files `Mugcord_<version>_*` (`scripts/package/name-files.sh`).
- **Updater:** package `mugcord`, assets `Mugcord_*`, signature comment `mugcord <version>` (old `phoecord <version>` accepted), repository `KyoshiCodes/Mugcord` (`Cargo.toml` workspace repository). Flow zip stays `phoecord-flow-<version>.zip`; its artifact is `mugcord-flow`.
- **Kept internal:** crate package names (`phoecord-*`), loader library filenames (`phoecord_loader.dll`, `libphoecord_loader.so/dylib`), Flow (`phoecord-flow`) binary name, build-time `PHOECORD_*` compile env.
- **Locales/docs:** command examples in all six `main.ftl` say `mugcord`, shortcut names `(Mugcord)`, `mugcord.log`, `Mugcord Portable`; plugin `mugcord disable` example; README/CHANGELOG updated; CODE_MAP rows for `names.rs` and `migrate.rs`.
- **Checks:** installer 362 tests, CLI + loader check, `site` npm test 72, i18n (159 files), CODE_MAP, decisions, fmt. `phoecord-installer-gui` could not be compiled on the cloud machine (missing ALSA dev library); covered by CI.

**2026-12-27 — Rebrand, CLI art, Jarvis HUD (`feat/mugcord-rebrand-and-cli-art`):**
- **Rebrand (brand layer):** all six locale bundles (`crates/phoecord-i18n/i18n/*/main.ftl`) and the per-plugin i18n bundles say Mugcord; the Discord slash command is now `/mugcord` (`COMMAND_NAME` in `crates/phoecord-plugins/src/commands.rs`; hardcoded name checks in `rmcord`, `silent_delete`, `voice_chat_utilities` use the constant). Physical names stay `phoecord` until Phase 2 of `PLAN.md`: `phoecord.exe`, `%LOCALAPPDATA%\PhoeCord`, `%APPDATA%\phoecord`, crate names, `product-name` in the installer GUI (it drives artifact filenames and the NSIS install dir), `PhoeCord.app`, `PhoeCord Flow`.
- **CLI banner:** `crates/phoecord-cli/src/banner.rs` — ASCII Mugcord wordmark + root beer mug (fizz, foam head, handle) in the Mug palette (root beer brown 52, caramel gold 178, cream 223, 256-color). `phoecord banner` prints it; `--help` shows it on a terminal and the plain tag line when piped. `cmd-banner` added to all six locales.
- **Jarvis HUD:** `Season::Jarvis` (`"jarvis"`) added to `mugcord_effects` (preset list, `as_str`, `from_preset`, cycle after `celebration`, cyan `◉` name glyph, upward drift, labels in en/ru `mugcord_effects.ftl`); overlay in `crates/phoecord-loader/src/effects_window.rs`: cyan/gold/blue particles, arc-reactor companion (two cyan rings + gold core + gold corner brackets), gold full-window corner brackets with cyan ticks.
- **Themes:** `themes/jarvis.toml` ("Jarvis HUD") and `themes/mug.toml` ("Mug Root Beer"), both Mugcord's own (cyberpunk-style token coverage, own palettes and element CSS); docs `docs/themes/jarvis.md`, `docs/themes/mug.md`; rows in `docs/plugins/themes.md`; credit entries in the installer themes tab. Test `the_shipped_jarvis_and_mug_themes_load_and_are_readable` loads both, checks real tokens, main surfaces and WCAG 4.5 body contrast.
- **Docs:** README rewritten for Mugcord (upstream credit kept), `docs/CHANGELOG.md` Unreleased entries, `docs/CODE_MAP.md` row for `banner.rs`, `PLAN.md` with the three phases (Phase 1 this run; Phase 2 physical rename with install migration; Phase 3 QoL plugins).

**2026-12-27 — CI green-up:** `cargo fmt --all`; clippy clean (dropped the duplicate `better_role_context` setting arm left by the v1.5.10 merge, `season_for_month` ranges, `TAU`, test struct update). Removed the duplicate `better_role_context` builtin registration; added gateway flags to `summaries`, `full_user_in_chatbox`, `mugcord_name_style`, `mugcord_effects`; `summaries` menu icon is now `ImageSparkle`. `open_in_app` layers are `Network + Ui`; added `setting-open-links-in-app` and the missing Studio option strings to en/ru; added `SHIPPED` 1.5.10 marks and `docs/PLUGINS.md` rows for the six restored/new plugins. `mugcord_effects` uses `current_month()` instead of a hard-coded 12 (plugin and overlay) and the overlay `ID` is a literal so non-`dll` loader builds work; two new preset/month tests.

---

## 1. Local Machine Paths

| Purpose | Path |
| :--- | :--- |
| **Project / Repo** | `C:\Projects\Mugcord` |
| **Discord Phoenix binary (active)** | `C:\Users\Kyosh\AppData\Local\Discord\phoenix-2.0.101989\Discord.exe` |
| **Mugcord installed binaries & loader (was `PhoeCord` before Phase 2)** | `C:\Users\Kyosh\AppData\Local\Mugcord` |
| **Mugcord live config, themes & plugin data (migrated from `phoecord`)** | `C:\Users\Kyosh\AppData\Roaming\mugcord` |
| **Previous Vencord settings (reference)** | `C:\Users\Kyosh\AppData\Roaming\Vencord\settings\settings.json` |
| **Winlibs `dlltool.exe` (required for GNU target builds)** | `C:\Users\Kyosh\Documents\Codex\2026-12-22\i-r\work\gcc\mingw64\bin` |

> **Security Rule:** Never commit `ca.key`, `ca.pem`, `dev-token`, `access-gate.json`, `*.log`, `kv.json`, `messages.jsonl`, `deletions.jsonl`, `questmaster.log`, or `updates/` from `%APPDATA%\phoecord`.

---

## 2. Build & Test Commands

Always prepend winlibs `mingw64\bin` to `PATH` when building/testing crates that link `windows-sys` or `getrandom`:

```powershell
$env:PATH = "C:\Users\Kyosh\Documents\Codex\2026-12-22\i-r\work\gcc\mingw64\bin;$env:PATH"

# Fast plugin check + targeted tests
cargo test -p phoecord-plugins -- summaries better_role_context better_folders open_in_app

# Loader check
cargo check -p phoecord-loader

# Build debug binaries (already built once)
cargo build -p phoecord-loader -p phoecord-cli

# Release build (for live deployment, ~50 MB instead of ~800 MB–1 GB debug)
cargo build --release -p phoecord-loader -p phoecord-cli
```

---

## 3. Completed Work (Chronological)

1. **Repo & Profile Setup (`c083494b`, `main`)**
   - Cloned `Nanda070/phoecord` into `C:\Projects\Mugcord`, renamed upstream to `upstream`, created private `KyoshiCodes/Mugcord` as `origin`.
   - Snapshotted non-secret config, `kyoshi` theme, and 4 third-party WASM plugins (`copy_sticker_links`, `deleted_history_manager`, `server_info`, `show_hidden_channels`) into `mugcord-profile/`.
2. **Enabled 3 Installed WASM Plugins (`bb3b06d0`, `main`)**
   - Added `enabled = true` for `copy_sticker_links`, `server_info`, and `show_hidden_channels` in both live and repo `config.toml`; confirmed hot-reload in `phoecord.log`.
3. **Vencord Parity Audit & Config Sync (`c616f91a`, `mugcord/restore-deleted-plugins`)**
   - Compared all 105 enabled plugins in `Vencord\settings\settings.json`:
     - 73 matched built-in & enabled; 3 matched installed WASM; 21 internal/replaced/N/A; `better_youtube_embeds` covers both `FixYoutubeEmbeds` (`fixBlockedEmbeds=true`) and `YoutubeAdblock` (`blockAds=true`).
   - Synced exact valid keys in both live & repo `config.toml`:
     - `spotify_tweaks`: `freeListenAlong=true`, `keepPlayingInVoice=true`, `keepActivityWhenIdle=false`
     - `better_settings`: `disableFade=true`, `organizeMenu=true`
     - `server_list_indicators`: `mode="both"`
     - `typing_indicator`: `indicatorMode="both"`
     - `better_youtube_embeds`: `fixBlockedEmbeds=true`, `blockAds=true`
4. **Restored Deleted Upstream Plugins (`c616f91a`, `b38f844c`)**
   - Restored **`better_role_context`**, **`better_folders`** (including full rail-order loader hook in `ui/lists.rs`, `hooks/lists.rs`, `entry.rs`, `worker.rs`, `ui/restart.rs`, and `ask_settings` in `full_ready.rs`), and **`open_in_app`** (including `APP_OPENER`, `may_open_app`, `open_app_url`).
   - Left `BlurNSFW`, `CollapseChannels`, and `FontChanger` removed.
   - Built debug `target\debug\phoecord.exe` and `target\debug\phoecord_loader.dll`.
5. **New Plugin: `summaries.rs` + Hook-Order Bug Fix (`1fe1e7ae`)**
   - Implemented `crates/phoecord-plugins/src/summaries.rs` (+ `en`/`ru` `.ftl` files): zero external APIs, bounded memory (`MAX_CHANNELS=64`, `MAX_MESSAGES=60`, `MAX_CONTENT_CHARS=240`), time-gap topic clustering, keyword ranking, jump links via `MenuKind::ChatBar` and `MenuKind::Channel`.
   - Fixed a real hook-install ordering bug in `crates/phoecord-loader/src/entry.rs` (`set.install_since(before)` was running before `prepare_rail_order`). Zero warnings in `phoecord-loader`.
   - Unit tests: **19 passed; 0 failed** (`summaries`, `better_folders`, `better_role_context`, `open_in_app`).
6. **Theme Suite & Higgsfield Assets (current commit)**
   - **Installed live & repo theme presets** (Obsidian-Emerald `#06100c`, War-Fan Gold `#e6b84c`, Spirit Jade `#3bff9c`):
     - `kyoshi.toml` (`kyoshi.jpg` — original)
     - `kyoshi-shrine.toml` (`Main-App-Background.png` / `kyoshi-shrine.png`)
     - `kyoshi-dawn.toml` (`Kyoshi-Dawn-(Warm-Gold).png` / `kyoshi-dawn.png`)
     - `kyoshi-storm.toml` (`Kyoshi-Storm-(Cyber-HUD).png` / `kyoshi-storm.png`)
   - **Brand/UI icons in `mugcord-profile/themes/`:**
     - `Custom-Mugcord-+-Kyoshi-Server-App-Icon.png`
     - `icons/mugcord.ico` (256×256 Windows icon, 91 KB)
     - `icons/war-fan.png`, `icons/jade-seal.png`, `icons/spirit-lantern.png` (256×256 transparent cutouts from the white-background glyphs)
   - **Banner asset (ready):** `Custom-Profile-Modal-Banner-V2.png` (widescreen, seamless, gold fan ribs + jade veins + calm dark center). *(Supersedes v1 `Custom-Profile-Modal-Banner.png`.)*
7. **Performance Fix: `member_count.rs` + Transparent Icons (current commit)**
   - Fixed a real timer bug in `crates/phoecord-plugins/src/member_count.rs`: it previously handled *every* `PHOECORD_TIMER` event regardless of `d.tag`, triggering `GET /users/@me/guilds?with_counts=true` on unrelated plugin timers (causing the `800–1358 ms` spikes seen in live `phoecord.log`). Now ignores any timer whose `tag != "member_count_counts"`.
   - Added unit test `ignores_unrelated_plugin_timers`.
   - Flood-fill cut out white backgrounds and downsampled `war-fan.png`, `jade-seal.png`, and `spirit-lantern.png` to 256×256 transparent PNGs, plus built `mugcord.ico` (256×256 PNG-in-ICO) in `mugcord-profile/themes/icons/`.
8. **New Plugin: `full_user_in_chatbox.rs` Stage 1 (`2995c946`)**
   - Implemented `crates/phoecord-plugins/src/full_user_in_chatbox.rs` (+ `en`/`ru` `.ftl` files, wired into `lib.rs`, `settings.rs`, `phoecord-i18n`).
   - Strictly bounded memory (`MAX_CHANNELS=64`, `MAX_USERS_PER_CHANNEL=32`, `MAX_GLOBAL_USERS=256`, `MAX_NAME_CHARS=64`), zero external network calls, zero loader hooks.
   - Adds a `MenuKind::ChatBar` button ("Recent Users") for a local roster of `Display Name (@username · id) — <@id>` and a `MenuKind::User` entry ("Insert Full Mention") that pastes `<@id> ` (with clipboard fallback).
11. **Kyoshi `#user-panels` Overlap Fix + Mugcord Studio Design (`255d561e`)**
    - Removed `#user-panels::after` (`AVATAR` label) and added solid `rgba(6, 16, 12, 0.94)` backing, `padding-top: 6px`, `overflow: hidden`, and aligned `::before` inset across all 4 Kyoshi theme presets (repo + live + active `theme.toml`) so Quest cards and Call Timer never collide with the label or bleed onto the channel list.
    - Activated `kyoshi-shrine.toml` as live `%APPDATA%\phoecord\theme.toml`.
    - Added `docs/MUGCORD_STUDIO_DESIGN.md` specifying **`mugcord_name_style`** and **`mugcord_effects`**.
12. **Built MVP 1 (`mugcord_name_style.rs`) & MVP 2 (`mugcord_effects.rs`) (`aeddd947`)**
    - `crates/phoecord-plugins/src/mugcord_name_style.rs` (+ `en`/`ru` `.ftl` files): presets (`kyoshi_gold_jade`, `sakura_dawn`, `storm_cyan`, `obsidian_gold`, `custom`), patterns (`solid`, `gradient`, `pulse`, `shimmer`), client-side icon glyph choices (`war-fan`, `jade-seal`, `spirit-lantern`), shared `StyleModel`, and titlebar preview entry.
    - `crates/phoecord-plugins/src/mugcord_effects.rs` (+ `en`/`ru` `.ftl` files): seasonal/event presets (`auto`, `winter`, `spring`, `summer`, `autumn`, `storm`, `kyoshi`, `celebration`, `off`), strict caps (`MAX_PARTICLES_CAP=40`, `FPS_CAP=30`, `pauseWhenUnfocused=true`, `audioEnabled=false`, `audioVolume<=25`), winter panel-top accumulation flag, shared `EffectsModel`, and titlebar cycle entry.
    - Verified: **4 passed; 0 failed** (`mugcord_name_style` + `mugcord_effects`).
13. **Shortcuts Fixed + `mugcord_name_style` Hook Wired (`3f33d249`)**
    - Updated **both** Start Menu (`Programs\Discord Phoenix (PhoeCord).lnk`) and **Pinned TaskBar** (`User Pinned\TaskBar\Discord Phoenix (PhoeCord).lnk`) to target `C:\Users\Kyosh\AppData\Local\PhoeCord\phoecord.exe` with `launch --channel phoenix` (required for `version.dll` injection; raw `launch -- <path>` skips loader injection) and custom icon `C:\Projects\Mugcord\mugcord-profile\themes\icons\mugcord.ico`.
    - Wired `mugcord_name_style::shared_style()` live into `crates/phoecord-loader/src/hooks/row_ui.rs` (`Plugins::name_color`) and `crates/phoecord-loader/src/worker.rs` so colors/gradients/patterns animate across message headers (`47 passed; 0 failed` in `phoecord-loader -- row_ui`).
15. **TitleBar Clicks, Interactive Weather/Snowdrift, `#user-panels` Clip & Taskbar `WM_SETICON` (current commit)**
    - Registered Mugcord in `C:\Projects\Kyoshi-Island\10-Projects\mugcord\` (`STATE.md`, `CONVENTIONS.md`, `TASKS.md`, `10-Projects/README.md`, `00-Meta/PROJECTS.md`).
    - Fixed `#user-panels` clipping in all 4 `kyoshi*.toml` themes (removed `padding-top: 6px; overflow: hidden;` so Quest cards are unclipped).
    - Fixed `UiEvent::TitleBarAction` handling in `mugcord_name_style.rs` and `mugcord_effects.rs` so **Name Style Preview** and **Cycle Seasonal Effect** titlebar buttons work.
    - Upgraded `mugcord_effects.rs` & `effects_window.rs`: growing organic snowdrift accumulation (`snow_bins`), cursor-reactive wind repulsion, and presets `christmas`, `blizzard`, `halloween`, `lightning` (flash + bolt), `sandstorm`, `tornado`, `hurricane` (`5 passed; 0 failed`).
    - Updated `crates/phoecord-loader/src/taskbar.rs` to set Discord's main `HWND` icon via `WM_SETICON` (`ICON_BIG` / `ICON_SMALL`) from `%APPDATA%\phoecord\mugcord.ico` + `RelaunchIconResource`.
    - Rebuilt `--release` and deployed `phoecord.exe` & `loader\version.dll` to `%LOCALAPPDATA%\PhoeCord`.

---

16. **In-App Cycle Feedback, `#user-panels` Spacing, `CLAUDE.md` & `AGENT_WORKFLOW.md` (`f261d5a1`)**
    - Updated `mugcord_effects.rs` so clicking **Cycle Seasonal Effect** posts a local-only in-chat confirmation message (`local_message`) inside Discord in addition to the Windows toast.
    - Updated `#user-panels` spacing (`padding: 4px 6px;`, removed negative `margin-right: -4px`) across all 4 `kyoshi*.toml` themes (repo + live + active `theme.toml`).
    - Added `CLAUDE.md` (low-token startup rules) and `docs/AGENT_WORKFLOW.md` (ChatGPT 5.2 Instant + ML.ai 7-day unlimited + Claude Code Pro + Antigravity routing + single copy-paste prompts).
17. **Merged Upstream PhoeCord `v1.5.10` for Discord `2.0.102170` & Redeployed (current commit)**
    - Merged tag `v1.5.10` (`c3473fcb`) bringing updated locators/signatures for `phoenix-2.0.102170`, `AppIcon` window-icon support (with `mugcord.ico` fallback in `taskbar.rs`), and upstream `better_role_context` role-menu support.
    - Fixed `ICON_FORMATS` → `FORMATS` in `crates/phoecord-plugins/src/settings.rs`.
    - Verified: **24 passed; 0 failed** (`phoecord-plugins`), `phoecord-loader` check passed, `--release` built & deployed to `%LOCALAPPDATA%\PhoeCord`.

18. **Multi-Size `mugcord.ico`, Cross-Process `Cycle Seasonal Effect` Sync & Seasonal Companions (current commit)**
    - Regenerated `mugcord-profile/themes/icons/mugcord.ico` (and `%APPDATA%\phoecord\mugcord.ico`) with **16×16, 32×32, 48×48, and 256×256** frames so Win32 `LoadImageW` (`SM_CXICON` / `SM_CXSMICON`) renders cleanly instead of a blank page.
    - Added cross-process preset sync (`%APPDATA%\phoecord\effects-preset.txt` written by `mugcord_effects.rs` and polled every 1s by `effects_window.rs`) so **Cycle Seasonal Effect** immediately changes live weather in `Discord.exe`.
    - Upgraded `effects_window.rs` with two-tone layered snowdrifts (`snow_bins`) and corner companions (scarf snowman + Christmas tree in `Christmas`, Jack-o'-lantern in `Halloween`, Spirit Shrine Lantern in `Kyoshi`/`Spring`/`Summer`).

## 4. Machine Side-Note (AntiPod Updater)

Unrelated to Mugcord code, resolved during this session:
- Both Windows Scheduled Tasks (`AntiPod English Pending Update` & `AntiPod English Upstream Check`) were flashing a terminal window because they ran `powershell.exe -WindowStyle Hidden` directly.
- Fixed by wrapping them in `C:\Windows\System32\wscript.exe //B //Nologo "C:\Users\Kyosh\Documents\Codex\2026-12-22\i-r\work\run-hidden.vbs" <pending|upstream>`.
- Changed `AntiPod English Pending Update` from **every 15 minutes** to **daily at 10:05 AM** (right after the 10:00 AM upstream check).

---

## 5. Next Steps / Backlog

1. **Phase 2 — physical rename with migration (see `PLAN.md`):** binary `phoecord.exe` -> `mugcord.exe`, install dir `%LOCALAPPDATA%\PhoeCord` -> `Mugcord`, config dir `%APPDATA%\phoecord` -> `mugcord`, env vars `PHOECORD_*`, crate names, installer `product-name`, `PhoeCord.app`, `PhoeCord Flow`. Start by centralizing the names as constants; add one-time migration for existing installs/config; then swap the `phoecord <cmd>` command examples in the locale bundles. Also swap `assets/logo.svg` and the installer icons (a multi-size `mugcord.ico` already exists in `mugcord-profile/themes/icons/`).
2. **QoL scan candidates (from the code and Vencord gap map in `docs/PLUGINS.md`):**
   - `/mugcord hud` — one slash subcommand that switches to the Jarvis HUD theme and turns on the `jarvis` effects preset together (and `off` to revert). Low risk, builds on `client_theme`'s theme command and `mugcord_effects`.
   - `/mugcord banner` / `mugcord` CLI `doctor`: check loader, proxy, enabled plugins and themes, print a pass/fail table (uses the existing `selftest` and `check` modules).
   - `/mugcord theme <jarvis|mug|...>`: `client_theme` already takes a theme name, so `jarvis` and `mug` work once shipped themes reach the themes folder — verify on Windows and document.
   - Borrowed utility ideas not yet in the gap map: quick theme switcher hotkey per time of day (two built-in themes already switch by time), copy-message-as-markdown, per-channel notification profiles.
3. **Live smoke test on Windows:** install the CI build from the merged `main`, run `phoecord banner`, `/mugcord` in Discord, turn on the Jarvis HUD theme and the `jarvis` effects preset, confirm the overlay (brackets + reactor companion) is click-through, <=30 FPS and pauses when Discord is unfocused.
