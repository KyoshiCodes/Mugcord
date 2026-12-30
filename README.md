<p align="center">
  <img src="assets/logo.svg" alt="Mugcord" width="88" height="88" />
</p>

<h1 align="center">Mugcord</h1>

<p align="center">
  <strong>Mugcord: a private fork of <a href="https://github.com/Nanda070/phoecord">PhoeCord</a>, the mod loader for Discord Phoenix, Discord's new native client written in Rust (GPUI).</strong><br />
  Vencord-style plugins for it, in Rust, plus Mugcord's own look and additions.
</p>

<p align="center">
  <a href="https://github.com/KyoshiCodes/Mugcord/releases"><img src="https://img.shields.io/badge/releases-Mugcord-6f4e37?style=flat-square" alt="Mugcord releases" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-3da639?style=flat-square" alt="GPL-3.0" /></a>
</p>

<p align="center">
  <a href="https://github.com/KyoshiCodes/Mugcord/releases/latest"><b>⬇ Download Mugcord builds</b></a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="MUGCORD_HANDOFF.md">Handoff</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

## What's Mugcord's own

- **Mugcord everywhere you read it**: the app, CLI messages, installer window and messages
  say Mugcord. The Discord slash command is **`/mugcord`**. The programs and folders are
  Mugcord's own too: `mugcord.exe`, `mugcord launch`, `%LOCALAPPDATA%\Mugcord`,
  `%APPDATA%\mugcord`, `Mugcord_<version>_x64-setup.exe`. An install from before the rebrand
  keeps your config, themes and plugins: the installer moves them and removes the old
  shortcuts and autostart entries.
- **Terminal banner**: `mugcord banner` prints the Mugcord ASCII wordmark and a root beer mug
  in the Mug palette (root beer brown, caramel gold, cream); `--help` shows the art on a
  terminal.
- **`mugcord doctor`**: prints a pass/fail table of the setup (config file, CA certificate,
  enabled built-in plugins, installed themes, proxy log). Add `--selftest` to run the live
  self-test or `--check <exe>` for a signature check; exits 1 when a check fails.
- **Jarvis HUD**: the `jarvis` preset of MugcordEffects (arc-reactor cyan and gold sparks, an
  arc-reactor companion and gold/cyan corner brackets in the overlay) plus the
  **Jarvis HUD** built-in theme (`themes/jarvis.toml`): navy panels, cyan lines, gold
  highlights. See [`docs/themes/jarvis.md`](docs/themes/jarvis.md). With the `mugcord_hud`
  plugin on, `/mugcord hud on|off` switches the theme and the effects together and puts back
  what was there before when turned off.
- **Mug Root Beer theme** (`themes/mug.toml`): root beer browns, cream text, caramel lines,
  gold highlights. See [`docs/themes/mug.md`](docs/themes/mug.md).
- **`/mugcord theme [name]`**: with the `mugcord_theme` plugin on, lists the installed themes
  (`/mugcord theme`) or switches the active theme to one of them (`/mugcord theme jarvis`).
- **Mugcord plugins**: `mugcord_effects` (seasons, weather, disasters, confetti burst, Jarvis
  HUD), `mugcord_name_style` (seasonal glyphs after author names; style colours for your own
  name only by default), plus BetterFolders,
  OpenInApp, FullUserInChatbox and Summaries.
- **Mugcord AI (`/mugcord ai`, optional)**: the `mugcord_ai` plugin answers `/mugcord ai ask <prompt>`
  with a Jarvis-style assistant. It calls NVIDIA's hosted NIM endpoint
  (`https://integrate.api.nvidia.com/v1/chat/completions`, default model
  `nvidia/nemotron-3.5-super-vl-120b-a12b`) or a local OpenClaw gateway you run yourself; nothing is
  downloaded to your PC. Bring your own free NVIDIA developer key: save it in the client with
  `/mugcord ai key <your key>` or set `NVIDIA_API_KEY`; `/mugcord ai status` shows the setup
  without printing the key.
- **Patch notes in the terminal**: `mugcord start`, `mugcord upgrade` and `mugcord banner` print the
  Mugcord art, the version and `PATCH_NOTES.md` (what is new for you, no internal details) under it.

## Highlights from upstream PhoeCord

- **194 plugins** with Vencord's names: MessageLogger (deleted messages stay under a red tint with the edit history), FakeNitro, PermissionsViewer, ImageZoom, PinDMs, SpotifyControls, QuestMaster and more.
- **Import from Vencord**: your plugin settings carry over 1:1 (`mugcord import-vencord`), Vencord themes convert with `mugcord theme import`.
- **Plugin list export/import**: the Plugins page and `mugcord plugins export <file>` / `mugcord plugins import <file>` save which plugins are on and their settings to a `mugcord-plugins.toml` and read one back (never tokens, proxy or paths; asks before applying).
- **Themes** that cover the whole Phoenix window (a theme can also style Discord's own panels with CSS rules, [`docs/element-rules.md`](docs/element-rules.md)), themes from a link, Quick CSS, icon packs and animated backgrounds (Windows), plus Mugcord's own settings pages inside the client.
- **Network plugins through a local proxy** on Windows, Linux and macOS: they keep working after client updates. The on-screen layer (settings pages, themes, plugins that draw in the client) runs in Discord Phoenix on Windows, Linux (since 1.0.0) and macOS with Apple Silicon (since 1.2.0, fewer on-screen plugins).
- **Android, in beta** (since 1.6.2): 42 plugins, switched in Discord's own settings or with `/mugcord`. It runs in Discord Phoenix, which it starts by itself since 1.6.3, without Nitro. It works in an emulator; nobody has tried it on a real phone with Phoenix yet.
- **Structural locators**: hooks are found from the client's own code, not from fixed addresses, so an update breaks at most the on-screen layer, never the client.
- **Plugins by anyone**: one plain [`.js` file](docs/plugins/javascript.md) with no build step (since 1.6.4), or a WASM package in Rust or TypeScript from the [plugin template](https://github.com/phoecord/plugin-template). They load without a restart, in a sandbox, and show the rights they ask for first.
- **Safe mode**: when Discord crashes twice right after its start, the next start is without plugins, and Mugcord says which one changed last.
- **Private**: a certificate made on your machine, limited to Discord's domains. No telemetry.
- **Signed updates**: installed copies update themselves and check every file before installing.

## How it works

Phoenix is a compiled Rust binary: there is no JavaScript to patch and no stable ABI between builds. So Mugcord works in two layers (the same as upstream PhoeCord), and an update can break at most the smaller one.

| | |
|:---|:---|
| 🌐 **Network** | A local proxy rewrites Discord's REST and Gateway traffic. Most plugins live here |
| 🎨 **UI** | A small in-process loader for themes, settings pages and on-screen plugins. If it misses after an update, only the UI turns off |

## Install

Grab the Windows installer from the [Mugcord releases](https://github.com/KyoshiCodes/Mugcord/releases) (the `mugcord-installers-windows-latest` artifact on a green Release run), run it, then open Discord from the **Discord Phoenix (Mugcord)** shortcut. Upstream's installers for Linux and macOS live at [phoecord.dev/download](https://phoecord.dev/download).

**Android (beta, arm64, Android 9 or later):** on the phone at **[phoecord.dev/android](https://phoecord.dev/android)**, without a computer, or from the Android page of the Mugcord app on a PC. Beside the normal Discord it is an app of its own. Your own copy of Discord is patched on your side: there is no ready Discord APK of mine anywhere.

Which Discord builds work: [Requirements](https://phoecord.dev/wiki#requirements).

## Plugins

Plugin names match Vencord's. The full list with search: **[phoecord.dev/plugins](https://phoecord.dev/plugins)**; every Vencord plugin is mapped one by one in [`docs/PLUGINS.md`](docs/PLUGINS.md). Languages: English, Russian, Polish, Spanish, Turkish and Indonesian.

<details>
<summary>Some of the plugins that ship today (grouped)</summary>

- **Messages:** MessageLogger, ClearURLs, NormalizeMessageLinks, AnsiColors, TextReplace, PreviewMessage, SilentTyping, SilentMessageToggle, NoReplyMention, ReplyTimestamp, MessageClickActions, QuickReply, QuickMention, AddAttachments, CtrlEnterSend, ComposerSelect, NoMaskedUrlPaste, NoServerEmojis, TypingTweaks, NoTypingAnimation, ViewRaw, Translate, TimezoneDB, ShikiCodeblocks, StatusPresets, ExportMessages, PdfPreview (Windows), SplitLargeMessages, FormattingBar, WriteUppercase, SpoilerMode, KeywordNotify, FixEmbeds, CustomCommands, SendTimestamps, MessageLinkEmbeds
- **Media and nitro:** FakeNitro, ImageZoom, ViewIcons, AlwaysAnimate, NoMosaic, BetterGifAltText, GifPaste, BetterUploadButton, VoiceMessages, VoiceDownload, PictureInPicture, GreetStickerPicker, StickerPaste, StickerServerIcons, SuperReactionTweaks, MediaPlaybackSpeed, FixImagesQuality, ReverseImageSearch, HideMedia
- **Servers, DMs and users:** PinDMs, PermissionsViewer, ShowConnections, MemberCount, PlatformIndicators, RelationshipNotifier, ForceOwnerCrown, RoleColorEverywhere, BetterRoleDot, RadialStatus, ColorSighted, MentionAvatars, IrcColors, UserVoiceShow, WhoReacted, ServerListIndicators, MutedServersActivityBadge, AccountPanelServerProfile, ReadAllNotificationsButton, EditUsers, StaffTags, BetterFriendList, ActiveAccountNotifications, ReviewDB, ShowHiddenThings, TypingIndicator, OnePingPerDM
- **Voice and music:** CallTimer, VolumeBooster, VoiceChatDoubleClick, IgnoreCalls, StreamCodecSelector, WebScreenShare (Windows), VoiceTimeMachine (Windows), WaitForSlot, SpotifyControls, SpotifyTweaks, SpotifyShareCommands, MusicRichPresence, DisableCallIdle, FakeDeafen, FollowUser, VoiceChatUtilities, NotificationVolume (Windows, Linux), SecretRingToneEnabler (Windows, Linux), InstantScreenshare (Windows), SoundboardToVoice (Windows), VoiceChannelLog, VoiceRejoin, CustomSounds (Windows)
- **Privacy and cleanup:** NoTrack (on by default), GameActivityToggle, AnonymiseFileNames, NoBlockedMessages, NoPendingCount, NoF1, NoSystemBadge, AlwaysTrust, StreamerModeOnStream, NoMiddleClickPaste (Linux), HideNitroClutter, BlockKeywords, AntiRickroll, NoAccidentalCalls
- **Client:** BetterSettings, BetterSessions, Experiments, ClientTheme, USRBG, Decor, QuestMaster, CharacterCounter (Windows), LoadingQuotes (Windows), AppIcon (Windows), HorizontalServerList, CollapsibleUI, ChannelTabs
- **Themes:** Default, High Contrast, Light, Midnight, ClearVision, system24, Catppuccin (four flavours), Cyberpunk, Modern Glass, Modern Glass Light, Dark Matter, Discord+ and NotAnotherAnimeTheme, which update themselves with Mugcord (a theme you edited is kept), plus Mugcord's own **Jarvis HUD** and **Mug Root Beer**; two of them can switch by the time of day or with Windows' light and dark

Everything except NoTrack and GlobalBadges (Mugcord badges on profiles) is off until you turn it on.

</details>

## Community

Questions, themes, plugin ideas and release news: **[discord.gg/dV3pVd2aDY](https://discord.gg/dV3pVd2aDY)**. Bugs and feature requests go to [Issues](https://github.com/KyoshiCodes/Mugcord/issues); vulnerabilities and leaks privately, see [`SECURITY.md`](SECURITY.md).

## Around PhoeCord (upstream)

Upstream PhoeCord lives in the [phoecord](https://github.com/phoecord) organization, and its community and site are upstream's:

| | |
|:---|:---|
| [phoecord-portable](https://github.com/phoecord/phoecord-portable) | Discord Phoenix with PhoeCord in one folder, no installer (Windows) |
| [plugin-template](https://github.com/phoecord/plugin-template) | Start your own plugin |
| [phoecord-bot](https://github.com/phoecord/phoecord-bot) | The bot of our Discord server |

## Build

```bash
git clone https://github.com/KyoshiCodes/Mugcord && cd Mugcord
cargo run                       # Rust 1.88+
bash scripts/check.sh           # all checks (Windows: powershell -File scripts/check.ps1)
```

Branches, commits and PRs: [`CONTRIBUTING.md`](CONTRIBUTING.md). Rules for people and AI agents: [`AGENTS.md`](docs/AGENTS.md). Where every file lives: [`docs/CODE_MAP.md`](docs/CODE_MAP.md). Porting a plugin into Mugcord: [`docs/PORTING_PLUGINS.md`](docs/PORTING_PLUGINS.md). Writing your own WASM plugin (Rust or TypeScript): the [template](https://github.com/phoecord/plugin-template) and [`docs/plugins/`](docs/plugins/README.md).

## Contributors

<!-- contributors:start -->
<p>
  <a href="https://github.com/Nanda070" title="Nanda070"><img src="https://github.com/Nanda070.png?size=96" width="64" height="64" alt="Nanda070" /></a>
  <a href="https://github.com/Kennurken" title="Kennurken"><img src="https://github.com/Kennurken.png?size=96" width="64" height="64" alt="Kennurken" /></a>
  <a href="https://github.com/ctyzc" title="ctyzc"><img src="https://github.com/ctyzc.png?size=96" width="64" height="64" alt="ctyzc" /></a>
  <a href="https://github.com/meeeooooowwwwwww" title="meeeooooowwwwwww"><img src="https://github.com/meeeooooowwwwwww.png?size=96" width="64" height="64" alt="meeeooooowwwwwww" /></a>
  <a href="https://github.com/Jinjer07" title="Jinjer07"><img src="https://github.com/Jinjer07.png?size=96" width="64" height="64" alt="Jinjer07" /></a>
  <a href="https://github.com/matveee" title="matveee"><img src="https://github.com/matveee.png?size=96" width="64" height="64" alt="matveee" /></a>
  <a href="https://github.com/buslan07" title="buslan07"><img src="https://github.com/buslan07.png?size=96" width="64" height="64" alt="buslan07" /></a>
  <a href="https://github.com/ibryew" title="ibryew"><img src="https://github.com/ibryew.png?size=96" width="64" height="64" alt="ibryew" /></a>
  <a href="https://github.com/geetcr4ck" title="geetcr4ck"><img src="https://github.com/geetcr4ck.png?size=96" width="64" height="64" alt="geetcr4ck" /></a>
  <a href="https://github.com/mKonic" title="mKonic"><img src="https://github.com/mKonic.png?size=96" width="64" height="64" alt="mKonic" /></a>
  <a href="https://github.com/C4ptainF0xy" title="C4ptainF0xy"><img src="https://github.com/C4ptainF0xy.png?size=96" width="64" height="64" alt="C4ptainF0xy" /></a>
  <a href="https://github.com/ElPistoleroDev" title="ElPistoleroDev"><img src="https://github.com/ElPistoleroDev.png?size=96" width="64" height="64" alt="ElPistoleroDev" /></a>
  <a href="https://github.com/Tymon3310" title="Tymon3310"><img src="https://github.com/Tymon3310.png?size=96" width="64" height="64" alt="Tymon3310" /></a>
  <a href="https://github.com/KAVALDi" title="KAVALDi"><img src="https://github.com/KAVALDi.png?size=96" width="64" height="64" alt="KAVALDi" /></a>
  <a href="https://github.com/trincaxt" title="trincaxt"><img src="https://github.com/trincaxt.png?size=96" width="64" height="64" alt="trincaxt" /></a>
  <a href="https://github.com/Nescabir" title="Nescabir"><img src="https://github.com/Nescabir.png?size=96" width="64" height="64" alt="Nescabir" /></a>
  <a href="https://github.com/claude" title="claude"><img src="https://github.com/claude.png?size=96" width="64" height="64" alt="claude" /></a>
  <a href="https://github.com/u0f" title="u0f"><img src="https://github.com/u0f.png?size=96" width="64" height="64" alt="u0f" /></a>
  <a href="https://github.com/ItsSKYT" title="ItsSKYT"><img src="https://github.com/ItsSKYT.png?size=96" width="64" height="64" alt="ItsSKYT" /></a>
  <a href="https://github.com/VitzS7" title="VitzS7"><img src="https://github.com/VitzS7.png?size=96" width="64" height="64" alt="VitzS7" /></a>
  <a href="https://github.com/callmejaf" title="callmejaf"><img src="https://github.com/callmejaf.png?size=96" width="64" height="64" alt="callmejaf" /></a>
</p>
<!-- contributors:end -->

Everyone with a merged commit, from GitHub's contributors list ([graph](https://github.com/KyoshiCodes/Mugcord/graphs/contributors)); refreshed by itself: the [Contributors workflow](.github/workflows/contributors.yml) reruns `scripts/update_contributors.py` after each merge and once a day, and merges the change once CI is green. Want to join? See [`CONTRIBUTING.md`](CONTRIBUTING.md).

Also thanks to [mKonic](https://github.com/mKonic) for the Linux port (menus, settings, clipboard, frame scripts, MentionAvatars and more, #929-#947) and [VitzS7](https://github.com/VitzS7) for Linux 2.0.101652 menus and settings (#948, closed as a duplicate of work that landed the same day).

Thanks to [Vencord](https://github.com/Vendicated/Vencord) for the plugin ideas and to [Zed](https://github.com/zed-industries/zed) for open-sourcing GPUI. Not affiliated with Discord Inc., Vencord or Zed Industries.

---

<p align="center">
  <sub>© 2026 Cheterin Group · <a href="LICENSE">GPL-3.0</a> · <a href="SECURITY.md">report a leak privately</a></sub>
</p>
