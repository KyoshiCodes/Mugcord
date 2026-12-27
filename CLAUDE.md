# CLAUDE.md — Mugcord Project Instructions (Low-Token Startup)

Read `MUGCORD_HANDOFF.md` and `C:\Projects\Kyoshi-Island\10-Projects\mugcord\STATE.md` first — **do not scan the whole repo**.

## Key Paths & Rules
- **Repo:** `C:\Projects\Mugcord` (branch: `mugcord/restore-deleted-plugins`, remote: `KyoshiCodes/Mugcord`)
- **Hub:** `C:\Projects\Kyoshi-Island\10-Projects\mugcord\` (`STATE.md`, `CONVENTIONS.md`, `TASKS.md`)
- **Live Binaries:** `C:\Users\Kyosh\AppData\Local\PhoeCord\` (`phoecord.exe`, `loader\version.dll`)
- **Live Config/Themes:** `C:\Users\Kyosh\AppData\Roaming\phoecord\`
- **Winlibs `dlltool.exe`:** Always prepend `C:\Users\Kyosh\Documents\Codex\2026-12-22\i-r\work\gcc\mingw64\bin` to `PATH`.

## Hard Safety & Performance Rules
1. **Never commit secrets:** Exclude `ca.key`, `ca.pem`, `dev-token`, `access-gate.json`, `*.log`, `kv.json`, `messages.jsonl`, `deletions.jsonl`, `questmaster.log`, `updates/`.
2. **Always launch with `--channel phoenix`** (`launch -- <path>` skips `version.dll` injection).
3. **Scoped tests first:** Run `cargo test -p phoecord-plugins -- <module>` or `cargo check -p phoecord-loader` before full `--release` builds.
4. **Overlay guardrails:** Keep `effects_window.rs` click-through, `<= 30 FPS`, and paused when unfocused/minimized.
5. **After every slice:** Update `MUGCORD_HANDOFF.md` and `Kyoshi-Island/10-Projects/mugcord/STATE.md`, then commit & push `Mugcord`.
