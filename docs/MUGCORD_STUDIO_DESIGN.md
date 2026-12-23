# Mugcord Studio — Name Style & Seasonal Effects Design

> **Last updated:** 2026-12-23
> **Goal:** Make Mugcord feel alive and deeply personal—without ever obscuring chat, stealing clicks, or hurting performance.

---

## 1. `mugcord_name_style` (Client-Side Username Flair)

Builds on PhoeCord's existing `edit_users`, `role_color_everywhere`, and `hooks::message_header` infrastructure so **everything stays local/client-side by default** (zero Discord ToS risk, zero external network calls).

### Planned Features
- **Color & Gradient Presets:** Solid, 2-stop gradient, or 3-stop shimmer on your username (e.g., *War-Fan Gold → Spirit Jade*, *Sakura Dawn*, *Storm Cyan*, custom hex stops).
- **Pattern Modes:** `solid`, `gradient`, `pulse` (gentle slow breathe), `shimmer` (subtle diagonal highlight sweep).
- **Custom Client-Side Icons:** Small 14–16 px glyph drawn next to your name in chat headers & member rows—reusing your transparent Higgsfield icons from `mugcord-profile/themes/icons/` (`war-fan.png`, `jade-seal.png`, `spirit-lantern.png`) or any local PNG.
- **Quick Controls:** Toggle/configure via `[plugins.mugcord_name_style]` in `config.toml` and a clean settings page inside PhoeCord's Settings tab.

---

## 2. `mugcord_effects` (Seasonal & Event Ambient Effects Engine)

Inspired by Antigravity's falling/accumulating snow and companion-style seasonal UI themes—designed specifically for Discord Phoenix so it **never blocks input or overwhelms text readability**.

### Theme Presets
| Preset | Visual Simulation | Optional Ambient Audio (off by default) |
| :--- | :--- | :--- |
| **Winter / Christmas** | Soft falling snow + gentle snow-cap accumulation along panel top borders & subtle cozy companion badge | Soft muffled snowfall / distant wind chime |
| **Spring / Sakura** | Drifting cherry blossom petals (pairs with `Kyoshi Dawn` & `Kyoshi Shrine`) | Gentle breeze + faint wind chime |
| **Summer / Lanterns** | Slow rising spirit jade & warm gold fireflies / lanterns | Subtle evening cricket bed |
| **Autumn / Maple** | Tumbled amber/gold/crimson maple leaves | Soft rustling leaves |
| **Halloween / Storm** | Slanted rain streaks (`Kyoshi Storm`), sparse corner fog, optional distant lightning glow | Gentle rain on roof |
| **Kyoshi / Mugcord Signature** | Floating spirit jade wisps + fine antique gold dust motes | Quiet bamboo shrine ambience |
| **New Year / Celebration** | Sparse muted gold/jade confetti bursts on command or milestone | Soft chime |

### Performance & UX Guardrails (Hard Requirements)
- **Strict pass-through:** Zero click/scroll interception; always drawn behind/above panel borders without covering message text.
- **Low resource budget:** Max `40` active particles, `30 FPS` cap, automatic pause when Discord is minimized or unfocused.
- **Instant toggle:** One-click switch in PhoeCord's titlebar toolbox (`MenuKind::TitleBar`) + auto-season detection option.
- **Audio safety:** Off by default, local bundled files only, global volume cap (≤ 25%), respects mute.

---

## 3. Recommended Build Order

1. **MVP 1 — `mugcord_name_style` (config + message header hook):** Solid/gradient color + local icon glyph next to your own username.
2. **MVP 2 — `mugcord_effects` (overlay particle engine + Winter/Sakura/Kyoshi presets):** Bounded particle system with pause-on-unfocus and titlebar toggle.
3. **MVP 3 — Audio + Accumulation + Remaining Seasons:** Panel-top snow caps, Autumn/Summer/Storm/New Year presets, optional soft ambient audio loop.
