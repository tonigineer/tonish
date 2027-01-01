# Installing

## From a release

Every [release](https://github.com/tonigineer/tonish/releases) comes with a package for x86-64 Linux, `tonish-vX.Y.Z-x86_64-linux.tar.gz`, and a `.sha256` file to check it against:

{{#include ../../../README.md:install}}

The release binary is built for x86-64-v2, which practically every x86-64 CPU still in use supports.

tonish uses these libraries and programs when it runs, and every Wayland desktop has most of them:
- `libwayland-client`, always;
- `libEGL` with a GPU driver, and `libwayland-egl`, once tonish starts the [GPU](running.md#the-gpu), which `--disable-gpu` prevents. Without them, tonish draws everything on the CPU.
- `libxkbcommon`, for the keys you type into the [settings'](settings.md#changing-settings-in-tonish) text fields as your keyboard's layout has them. Without it, the keys that edit, such as Backspace, work, and typing adds nothing.
- `fc-match`, from fontconfig, with a font for the family and the weight the [`font`](settings.md#the-settings) settings name, sans-serif unless you set another, for the [clock](settings.md#the-clock) and the panels, and a monospace font for the [figures in the corner](running.md#the-figures-in-the-corner). Without them, they show without text.
- `ping`, from iputils, and `ip`, from iproute2, while a bar holds the [traffic](settings.md#the-traffic) or its panel shows: `ping` for its ping, which `net.ping = false` turns off, and `ip` for the addresses in its list of interfaces. Without `ping`, the traffic shows no ping, and tonish logs a warning; without `ip`, the list shows no addresses.
- `pw-play`, from PipeWire, or else `paplay`, from PulseAudio, while [`notifications.sound`](settings.md#the-notifications) names a sound to play as a notification comes. Without either, no sound plays, and tonish logs a warning once.
- `wl-paste` and `wl-copy`, from wl-clipboard, for Ctrl+V, Ctrl+C and Ctrl+X in the [text fields](settings.md#changing-settings-in-tonish), the launcher's and the [network's](settings.md#the-network) too, and for copying the result of a [sum](settings.md#sums) in the launcher. Without them, nothing pastes or copies, and tonish logs a warning once.
- `libmpv`, mpv's library, from mpv 0.38 or later, while [the video](settings.md#the-video) plays, which tonish loads as a video starts: a video resumes with the third argument of mpv's `loadfile` command, which mpv 0.38 added. Without it, nothing plays, the card says `needs mpv (libmpv)`, and tonish logs a warning.
- `yt-dlp`, for a page's video, such as YouTube's, which mpv plays through it, and for your [YouTube recommendations](settings.md#the-recommendations). Without it, a page's video doesn't play, and the card says `needs yt-dlp` in place of the recommendations.
- `curl`, for the recommendations' thumbnails, and for the covers [the player](settings.md#the-player) shows from the web. Without it, the recommendations show without thumbnails, and the player a note in place of such a cover.

Beside the binary, the package holds:
- `config.luau`, the default settings. You don't need to copy it: tonish writes the same file on its first start (see [Settings](settings.md)).
- `icons/`, with each [icon set's](settings.md#icons) licence in its folder and a `README.md` that names its authors, since tonish draws those sets from its binary.

## From source

With the tools from [Getting started](../developing/getting-started.md):

```sh
just install              # builds tonish and installs it to ~/.local/bin
just install ~/bin        # or to a folder of your choice
```

This build is tuned to the CPU it was built on, so it may not run on another machine. For that, use a release.

## Starting it with your session

Start tonish from your compositor's configuration, for example:

{{#include ../../../README.md:start}}

The compositor has to find `tonish` on its own `PATH`, which isn't always the one your shell has. If it doesn't start, give the full path, such as `~/.local/bin/tonish`.

tonish animates its own panels: they grow out of the bar and fold back into it. Hyprland animates every layer surface as it appears and goes, which plays on top of that, so turn its animation off for tonish's surfaces, whose namespaces all start with `tonish-`. In a Lua configuration:

```lua
hl.layer_rule({
    name = "tonish",
    match = { namespace = "^tonish-.+$" },
    no_anim = true,
})
```
