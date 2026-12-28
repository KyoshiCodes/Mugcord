# Jarvis HUD: what it does and what it can't

Mugcord's built-in Jarvis HUD (`themes/jarvis.toml`) is Mugcord's own theme: a holographic
heads-up display look — deep navy panels, arc-reactor cyan lines, HUD gold highlights and
squared boxes with a cut corner. It is written for Phoenix and borrows no code or art; it is
not affiliated with Marvel, and "Jarvis" is used only as a style name.

The font is **Rajdhani** (Indian Type Foundry, SIL OFL 1.1, `LICENSES/OFL-rajdhani.txt`), four
weights in `themes/fonts/`; Mugcord writes them into its themes folder.

Needs Discord's Dark appearance (Settings > Appearance).

Pair it with the `jarvis` preset of the MugcordEffects plugin: cyan and gold drifting sparks,
an arc-reactor companion in the bottom-right corner and gold brackets with cyan ticks framing
the window. With the `mugcord_hud` plugin on, `/mugcord hud on` switches both at once; with
`mugcord_theme` on, `/mugcord theme jarvis` switches just the theme.

## What it looks like

| Look | Here |
|:---|:---|
| Arc-reactor cyan lines (`#00d4ff`) | `border-*` tokens (25%, 50%, full), Phoenix's frame line (`app-frame-border`); a 2px line under the top bar, the channel header, the Friends header and the server name / DM search; a 1px line over the user panel, under the chat bar, left of the member list, the DM profile and Active Now, right of the settings sidebar; tooltips framed cyan with a cyan arrow |
| Ice-blue text (`#a8e8ff`) | strong text, links, names, channel names and icons (65% at rest, full on hover), outlined buttons |
| HUD gold (`#f5c542`) | the selected row's text and icons, mentions and mentioned messages, warnings, the idle status, the reactions you added |
| Reactor teal (`#38ffd0`) | brand text, online, positive; the new-messages bar dark teal (`#1fae9a`) |
| Cyan filled buttons | `control-primary-*`, `control-critical-*`, switches, boxes, sliders, badges |
| Near-black bars (`#020a12`), navy panels (`#071a2b`) | top bar, server list, headers, user panel and settings sidebar near-black; channel list, member list, DM profile, popouts, menus, modals and inputs navy; the chat `#04101c` |
| Rajdhani | `@font-face`: stands for Discord's "gg sans" (all UI and message text); code keeps Discord's font |
| Square boxes, the bottom-right corner cut | `#root::box { border-radius: 0 }` squares buttons, inputs, menus, popouts, badges; channel, DM and member rows, messages, embeds and the chat bar get a 10px bottom-right corner |
| Thin cyan scrollbars | `scrollbar-*` tokens: cyan thumb at 50%, no track |

## Hologram activation (effects overlay)

With the `jarvis` effects preset (set by `/mugcord hud on` or `/mugcord theme jarvis`), the
transparent overlay plays a 3.4-second hologram power-on whenever the preset switches on:

| Time | What appears |
|:---|:---|
| 0.0–0.55 s | A cyan power-on beam expands from the centre of the window |
| 0.25–1.25 s | Gold/cyan corner brackets unfold outward from the corners, with a glow and a tip dot |
| 0.55–3.4 s | Centre reticle: two rings, 24 rotating ticks, crosshairs and a pulsing core |
| 0.9–2.6 s | Boot readout types out line by line (`MUGCOD // J.A.R.V.I.S. MK II`, `ARC REACTOR ......... ONLINE`, `HOLOGRAPHIC FIELD ... LOCKED`, `NEURAL LINK .......... 100%`) with a progress bar and percentage |
| 2.7–3.4 s | A closing sweep hands over to the idle HUD |

After activation the overlay settles into: edge ruler ticks along all four sides, gold
side markers, a slow scan sweep (11-second loop), a UTC clock with `J.A.R.V.I.S. // ONLINE`
at the top left, and an arc-reactor dial (rotating gold outer ring, counter-rotating cyan
inner ring, pulsing core, `ARC REACTOR 98%` / `SYS OK  LINK 12MS`) at the bottom right.
The overlay follows Discord's main window if it is recreated (for example after a renderer
reload). The activation plays again each time the preset comes back on.

## Different, and why

| A HUD would need | Here | Why |
|:---|:---|:---|
| Glowing lines and text shadows | flat colours only | element rules read no shadows or glows |
| Scanlines, grid overlays, gradients | none | element rules paint solid colours only |
| A full-window translucent glass | navy panels at full strength | no backdrop blur or transparency in element rules; Discord's window stays opaque |
| Corner brackets drawn on the window | none in the theme | element rules cannot draw borders in two colours or shapes at the corners; the `jarvis` effects preset draws the gold/cyan corner brackets in the overlay instead |
| Avatars as hexagons or rings | Discord's round avatars | an avatar's shape is its image's; a rule on every image would square emoji and server icons too |
| Discord's Light appearance | the dark sheet | the theme is dark only |

## Checking it

The loader's theme test `the_shipped_jarvis_and_mug_themes_load_and_are_readable` in
`crates/phoecord-loader/src/theme/mod.rs` loads the file, checks that every key is a real
Phoenix token, that the main surfaces are painted, and that `text-default` keeps WCAG 4.5
contrast on the chat and panels.
