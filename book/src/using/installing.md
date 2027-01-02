# Install

## From a release

Download the package for x86-64 Linux and its `.sha256` from the [latest release](https://github.com/tonigineer/tonish/releases/latest), then check it, unpack it and install it:

{{#include ../../../README.md:install}}

To update, delete the old package and its folder, then do the same with the new release. A running tonish restarts into it by itself.

## From source

With the tools from [Getting started](../developing/getting-started.md), run `just install` in the repository. It puts tonish in `~/.local/bin`, or in the folder you name after it. That build is made for your computer and may not run on another.

## Starting it with your session

Add the line for your compositor to its configuration:

{{#include ../../../README.md:start}}

If it doesn't start, your compositor may not look in `~/.local/bin`. Give the full path instead, such as `~/.local/bin/tonish`.

**On Hyprland**, turn off Hyprland's own animation for tonish's panels, which would play on top of tonish's. In a Lua configuration:

```lua
hl.layer_rule({
    name = "tonish",
    match = { namespace = "^tonish-.+$" },
    no_anim = true,
})
```

Next: [First steps](first-steps.md).

## What else it can use

tonish needs fontconfig and a font for its text, and libxkbcommon for typing. Most desktops have both. The rest is for single parts, and tonish runs without it:

| Program | For |
|---|---|
| A GPU driver with EGL | drawing on the GPU instead of the CPU |
| NetworkManager | the [network](widgets/network.md) |
| BlueZ | [Bluetooth](widgets/bluetooth.md) |
| `pactl`, with PipeWire or PulseAudio | the [sound](widgets/sound.md) |
| UPower | the [battery](widgets/battery.md) |
| power-profiles-daemon or tuned-ppd | the [power mode](widgets/powermode.md) |
| `ddcutil` | the [brightness](widgets/brightness.md) of external monitors, for the access it sets up |
| `checkupdates`, from pacman-contrib | the [updates](widgets/updates.md) on Arch Linux |
| libmpv 0.38 or later, and `yt-dlp` | the [video](widgets/video.md) |
| `ping` and `ip` | the [traffic](widgets/net.md) |
| `curl` | covers, thumbnails and Arch's news |
| wl-clipboard | copying and pasting in tonish |
| `pw-play` or `paplay` | a sound for [notifications](widgets/notifications.md) |
