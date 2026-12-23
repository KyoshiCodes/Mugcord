# Mugcord Profile Snapshot

This folder holds a non-secret snapshot of the active PhoeCord customization copied from the local machine.

## Local Installation Locations

- **Discord Phoenix binary:** `C:\Users\Kyosh\AppData\Local\Discord\phoenix-2.0.101989\Discord.exe`
- **PhoeCord binaries & loader (v1.5.1):** `C:\Users\Kyosh\AppData\Local\PhoeCord`
- **PhoeCord live config, themes & plugin data:** `C:\Users\Kyosh\AppData\Roaming\phoecord`

## Included Here

- `config.toml` — PhoeCord proxy & plugin enablement settings
- `theme.toml` — Active theme configuration
- `plugins-page.toml` — Plugin page state
- `parts-off.json` — Disabled UI parts
- `kyoshi.jpg` & `themes/kyoshi.toml`, `themes/kyoshi.jpg` — Custom Kyoshi theme
- `plugins/` — Installed third-party WASM plugins (manifest, `plugin.wasm`, and `i18n/` only):
  - `copy_sticker_links`
  - `deleted_history_manager`
  - `server_info`
  - `show_hidden_channels`

## Intentionally Excluded

Sensitive and runtime-only files from `%APPDATA%\phoecord` are **not** stored in git:
`ca.key`, `ca.pem`, `dev-token`, `access-gate.json`, `*.log`, `kv.json`, `messages.jsonl`, `deletions.jsonl`, `questmaster.log`, and `updates/`.

## Git Remotes

- `origin` → `https://github.com/KyoshiCodes/Mugcord.git` (private Mugcord repository)
- `upstream` → `https://github.com/Nanda070/phoecord.git` (official PhoeCord source)

To pull upstream PhoeCord updates later:

```powershell
git fetch upstream
git merge upstream/main
```
