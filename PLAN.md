# Mugcord: Rebrand, CLI Art, Jarvis HUD

## Goal and users
Mugcord is the user's private fork of PhoeCord (Discord client mod). This plan makes it
"truly our own": every place a user reads the product name says **Mugcord**, the terminal
gets custom ASCII art (Mugcord wordmark + root beer mug, root beer colors), and the client
can be skinned as a futuristic Jarvis-style HUD. Users: the owner, on Windows; contributors
via GitHub.

"Working" means: the app still builds, all checks pass (`scripts/check.sh`), the user's
existing install keeps working, and CI is green on the merged branch.

## Scope
In scope (Phase 1, this run):
- Brand rebrand: every user-visible string (CLI help via i18n `.ftl`, installer GUI,
  loader menus/titles, plugin strings) PhoeCord -> Mugcord. Docs: README, handoff,
  plugin/theme docs, CHANGELOG.
- CLI art: `banner` ASCII wordmark + root beer mug with Mug root beer colors
  (root beer brown, cream, caramel gold), printed on `banner` command and `--help`.
- Jarvis HUD: new `jarvis` preset in mugcord_effects (arc-reactor blue/gold ambient
  overlay, reusing the bounded effects engine) + `themes/jarvis.toml` client theme
  (holographic navy/gold) + theme docs.
- QoL scan: list of borrow/upgrade candidates in the handoff (no new plugins this run).

Out of scope for now (later phases):
- **Physical rename** (Phase 2): binary `phoecord.exe` -> `mugcord.exe`, install dir
  `%LOCALAPPDATA%\PhoeCord` -> `Mugcord`, config dir `%APPDATA%\phoecord` -> `mugcord`,
  crate names (`phoecord-*`), env vars (`PHOECORD_*`). Deferred because the names are
  scattered literals across installer/loader/core (83+ refs) and a live-install migration
  (moving the user's working config) cannot be tested on this Linux workspace. Until then,
  strings that reference real paths/commands keep the physical names.
- Icon/logo swap in `assets/` and installer GUI imagery.
- New utility plugins from the QoL scan.

## Architecture
- i18n: all user-facing CLI/GUI strings live in `crates/phoecord-i18n/i18n/{en,ru,es,id,pl,tr}/main.ftl`;
  `scripts/check_i18n.py` enforces locale parity.
- CLI: clap derive in `crates/phoecord-cli/src/main.rs`; art in a new `banner.rs`, no deps beyond std.
- Effects: preset enum `Season` in `crates/phoecord-plugins/src/mugcord_effects.rs`,
  drawing/colors in `crates/phoecord-loader/src/effects_window.rs`; overlay is click-through,
  FPS-capped, pauses when unfocused (guardrails preserved).
- Themes: TOML files in `themes/`, documented one-per-page in `docs/themes/`.
- Checks: `bash scripts/check.sh` (fmt, clippy -D warnings, tests, decisions, i18n).

## Risks and assumptions
- Assumed: brand-name swap in `.ftl` must not touch message ids, paths (`%APPDATA%\phoecord`)
  or command examples (`phoecord launch`) — those are physical and stay until Phase 2.
- Risk: `b"PhoeCord"` in android-patcher key material is length-sensitive (8 bytes);
  inspected before touching, skipped if it is hash/key material.
- Risk: locale files (ru, ...) need brand swaps too; i18n check catches drift.

## Phases
## Phase 1: Brand rebrand + CLI art + Jarvis HUD (this run)
Goal: Mugcord looks like Mugcord everywhere a user reads it.
- [x] Rebrand user-visible strings in all 6 locale bundles (brand name only)
- [x] Rebrand Rust display strings (loader menus/titles, installer GUI, plugin authors)
- [x] CLI `banner` art: Mugcord wordmark + mug, root beer colors, on help/banner
- [x] `jarvis` preset in effects (plugin + overlay colors/behaviour, tests)
- [x] `themes/jarvis.toml` + `themes/mug.toml` + docs pages
- [x] Docs: README, MUGCORD_HANDOFF, docs/themes/jarvis.md, CHANGELOG Unreleased
- [x] All checks pass; branch pushed, PR merged, CI green
Acceptance: `phoecord --help` and every GUI/message string read Mugcord; `banner` shows the
art; the client can enable the Jarvis theme and preset; checks/CI green.

## Phase 2: Physical rename with install migration
Goal: binary, dirs, crates, env vars all say mugcord; old installs migrate.
- [x] Centralize name constants, rename exe/dirs/env vars, migrate `%APPDATA%\phoecord`
- [x] Installer migration path for existing PhoeCord installs
Acceptance: fresh install + migrated install both run; CI green. (Internal crate package names, loader library filenames and Flow stay unchanged; see `MUGCORD_HANDOFF.md`.)

## Phase 3: QoL/utility roadmap
Goal: ship the best candidates from the scan (new plugins, borrowed features).
- [x] Pick top 3 from handoff list, one task each (all 3 shipped: `mugcord doctor`, `/mugcord hud on|off`, `/mugcord theme [name]`)
- [x] `mugcord doctor` setup table (config, CA, plugins, themes, proxy log; `--selftest`, `--check <exe>`)
- [x] `/mugcord hud on|off` slash subcommand (Jarvis theme + `jarvis` effects preset, previous ones restored on `off`)
- [x] `/mugcord theme [name]` slash subcommand (installed themes listed and switched; tests, docs, site help)
Acceptance: each ships as a reviewed plugin with tests and docs.

## Phase 4: Mugcord 1.6.5 (launcher, AI, setup choices, full rebrand)
Goal: the one-click Mugcord launcher, MugcordAi, optional features at setup, and the remaining PhoeCord -> Mugcord names.
- [x] Pre-update plugin compatibility check (`compat.rs`) in `mugcord start` / `mugcord run` / background update
- [x] Optional MugcordAi and Jarvis HUD choices on the Windows setup components page (EN/RU/TR/ID)
- [x] `mugcord start` one-click launcher (`mugcord.exe` shortcut)
- [x] Terminal banner with `Mugcord` art, version and user-facing `PATCH_NOTES.md`
- [x] MugcordAi default model `nvidia/nemotron-3.5-super-vl-120b-a12b`; own-key and cloud-only guidance
- [x] Flow rebrand: `MugcordFlow` service/pipe, `%ProgramFiles%\Mugcord Flow`, old `PhoeCordFlow` removed on install/uninstall
- [x] 1.6.5 tests/builds run, PRs #84 and #86 merged (`cdd376219`, `226e087d3`), main CI 10/10, Release installer built and pinned in `Mugcord-Test-Ready.ps1`
- [x] New app icon swapped in (fox-mask emblem: png/ico/icns/svg, `mugcord.ico`, installer sidebar/header art)
