# Mug Root Beer: what it does and what it can't

Mugcord's built-in Mug Root Beer theme (`themes/mug.toml`) is Mugcord's own: the colors of a
root beer in a frosted mug — root beer brown panels, near-black bars, caramel lines, cream
text and gold highlights, squared boxes with a cut corner. It borrows no code or art. "Mug" is
the root beer brand whose colors inspired the palette; Mugcord is not affiliated with it.

The font is **Rajdhani** (Indian Type Foundry, SIL OFL 1.1, `LICENSES/OFL-rajdhani.txt`), four
weights in `themes/fonts/`; Mugcord writes them into its themes folder.

Needs Discord's Dark appearance (Settings > Appearance).

## What it looks like

| Look | Here |
|:---|:---|
| Caramel lines (`#c9822f`) | `border-*` tokens (25%, 50%, full), Phoenix's frame line (`app-frame-border`); a 2px line under the top bar, the channel header, the Friends header and the server name / DM search; a 1px line over the user panel, under the chat bar, left of the member list, the DM profile and Active Now, right of the settings sidebar; tooltips framed caramel with a caramel arrow |
| Cream text (`#f3e5c6`) | strong text, links, names, channel names and icons (65% at rest, full on hover), outlined buttons |
| Gold (`#ffc857`) | the selected row's text and icons, mentions and mentioned messages, warnings, the idle status, the reactions you added |
| Leaf green (`#8fd16a`) | brand text, online, positive; the new-messages bar dark green (`#5f8f46`) |
| Caramel filled buttons | `control-primary-*`, `control-critical-*`, switches, boxes, sliders, badges |
| Dark bars (`#150a05`), root beer panels (`#3a2012`) | top bar, server list, headers, user panel and settings sidebar dark; channel list, member list, DM profile, popouts, menus, modals and inputs root beer brown; the chat `#1e0f07` |
| Rajdhani | `@font-face`: stands for Discord's "gg sans" (all UI and message text); code keeps Discord's font |
| Square boxes, the bottom-right corner cut | `#root::box { border-radius: 0 }` squares buttons, inputs, menus, popouts, badges; channel, DM and member rows, messages, embeds and the chat bar get a 10px bottom-right corner |
| Thin caramel scrollbars | `scrollbar-*` tokens: caramel thumb at 50%, no track |

## Different, and why

| A root beer mug would need | Here | Why |
|:---|:---|:---|
| A foam-to-root-beer gradient | flat panels and bars | element rules paint solid colours only; no gradients |
| A frothy foam header | gold and cream text on dark bars | no pictures or gradients in element rules |
| Discord's Light appearance | the dark sheet | the theme is dark only |

## Checking it

The loader's theme test `the_shipped_jarvis_and_mug_themes_load_and_are_readable` in
`crates/phoecord-loader/src/theme/mod.rs` loads the file, checks that every key is a real
Phoenix token, that the main surfaces are painted, and that `text-default` keeps WCAG 4.5
contrast on the chat and panels.
