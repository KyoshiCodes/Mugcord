# Mugcord 1.6.5 — Patch notes

## What's new

- MugcordAi now defaults to NVIDIA Nemotron 3.5 Super VL 120B (cloud only, nothing is downloaded)
- Bring your own NVIDIA key: /mugcord ai key <key> in Discord, or NVIDIA_API_KEY
- Setup asks about MugcordAi and Jarvis HUD; unticked plugins stay off
- Remaining Phoecord labels are now Mugcord (Flow service MugcordFlow, folder Mugcord Flow)
- New app icon: the fox-mask emblem now shows in the app, the setup window and the installer
- The setup no longer stalls on the MugcordAi plugin step
- One Mugcord shortcut for everything; old Discord Phoenix and Mugcord Setup shortcuts and pins are removed
- The setup offers a desktop shortcut and a taskbar pin as separate choices
- Discord's window and taskbar button now show the fox icon
- Terminal banner spells MUGCORD in Mug Root Beer red, gold and brown

## How to use the AI assistant

MugcordAi talks only to NVIDIA's hosted NIM API (https://integrate.api.nvidia.com). No AI model
is downloaded to your PC. Get a free NVIDIA developer API key from https://build.nvidia.com and
keep it to yourself:

- In Discord: `/mugcord ai key <your key>`
- Or set the `NVIDIA_API_KEY` environment variable on your PC
- Check the state with `/mugcord ai status`, change the model with `/mugcord ai model <id>`
- Remove the stored key with `/mugcord ai key clear`

## Setup choices

The Windows setup shows two optional plugins: MugcordAi and the Jarvis hologram HUD. Tick what
you want; a plugin you leave unticked is turned off. You can change this later with
`mugcord enable mugcord_ai`, `mugcord enable mugcord_hud` (or `disable`).

## Terminal banner

Run `mugcord banner` to see the Mugcord art with the version and these notes. The same banner
appears when Mugcord starts or upgrades from the terminal.
