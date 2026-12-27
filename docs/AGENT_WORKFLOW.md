# Mugcord — Multi-Agent & Token-Efficiency Playbook

> Designed for a **beginner coder** using **ChatGPT Plus (5.2 Instant)** + **ML.ai (7-day unlimited)** + **Claude Code Pro** + **Antigravity**, aligned with `C:\Projects\Kyoshi-Island\00-Meta\ROSTER.md`.

---

## 1. Who Does What (Zero-Waste Routing)

| Agent | Role (`Kyoshi-Island`) | Use For | Avoid Using For |
| :--- | :--- | :--- | :--- |
| **ChatGPT Plus (5.2 Instant)** | **Role 1: Coordinator** *(Unlimited / Free)* | Planning next slice, breaking big ideas into small tasks, generating single copy-paste prompts | Reading big codebases or pasting long logs |
| **ML.ai (7-day Unlimited, 4 models)** | **Role 2 & 3: Unlimited Explorer / Drafter** *(Zero token worry)* | Searching `C:\Projects\Mugcord`, drafting new plugins/themes/effects, reviewing diffs, writing tests | Live system installs without backup |
| **Claude Code Pro (Desktop App)** | **Role 3 & 5: Paid Heavy Lifter / Reviewer** | Complex Rust/Win32/GPUI refactors, multi-file edits, final code review | Routine file browsing (let ML.ai do that) |
| **Antigravity** | **Role 3 & 6: Build, Deploy & Hub Sync** | `cargo test` / `cargo build --release`, deploying to `%LOCALAPPDATA%\PhoeCord`, updating `MUGCORD_HANDOFF.md` & `Kyoshi-Island` | Long open-ended exploration (save quota!) |

---

## 2. Token-Saving Habits (Saves 70%+ Quota)

1. **Always start a new chat with a single pointer** (`Read MUGCORD_HANDOFF.md and STATE.md`) instead of re-explaining the project.
2. **One slice per run:** Pick 1–2 concrete features (e.g., *"Add Santa hat & winter decor to Friends icon"*), test, deploy, update `MUGCORD_HANDOFF.md`, then start fresh.
3. **Run targeted tests, not full builds, while iterating:**
   - Fast: `cargo test -p phoecord-plugins -- mugcord_effects` (~15–40s)
   - Full release build **only** when ready to deploy live (~5 min).
4. **Let ML.ai draft, let Claude Code / Antigravity verify & deploy.**

---

## 3. Single Copy-Paste Prompts

### Prompt A — For ML.ai (Unlimited Research & Drafting)
```text
You are working on Mugcord (C:\Projects\Mugcord, branch mugcord/restore-deleted-plugins).
Read CLAUDE.md and MUGCORD_HANDOFF.md first.
Task: [DESCRIBE ONE FEATURE, e.g. "Add Christmas/Halloween themed graphic overlays to effects_window.rs and nameplate weather"].
Follow the performance guardrails (<=30 FPS, click-through, pause when unfocused) and output exact file changes + unit tests.
```

### Prompt B — For Claude Code Pro (Desktop App — Targeted Implementation)
```text
Read CLAUDE.md and MUGCORD_HANDOFF.md (do not scan the whole repo).
Implement [FEATURE] cleanly, run targeted `cargo test -p phoecord-plugins -- <name>` (with C:\Users\Kyosh\Documents\Codex\2026-12-22\i-r\work\gcc\mingw64\bin on PATH), update MUGCORD_HANDOFF.md and C:\Projects\Kyoshi-Island\10-Projects\mugcord\STATE.md, and commit/push Mugcord.
```

### Prompt C — For ChatGPT 5.2 Instant (Coordinator / Prompt Writer)
```text
I am building Mugcord (a custom Rust/GPUI Discord Phoenix client). Here is my current state:
[PASTE THE "Next" SECTION OF MUGCORD_HANDOFF.md]
Give me the next 1-slice plan and a single copy-paste prompt for ML.ai or Claude Code Pro.
```
