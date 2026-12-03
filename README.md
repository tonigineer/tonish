<div align="center">

# tonish

A desktop shell for Wayland: panels on every monitor.

[![Release](https://img.shields.io/github/v/release/tonigineer/tonish)](https://github.com/tonigineer/tonish/releases/latest)
[![CI](https://github.com/tonigineer/tonish/actions/workflows/release.yml/badge.svg)](https://github.com/tonigineer/tonish/actions/workflows/release.yml)
[![Licence](https://img.shields.io/github/license/tonigineer/tonish)](LICENSE)
[![Book](https://img.shields.io/badge/book-read_online-blue)](https://tonigineer.github.io/tonish/)

<img alt="tonish in use" src="book/src/images/impression.gif">

</div>

## Installing

<!-- ANCHOR: compositors -->
tonish needs a compositor that supports the wlr-layer-shell protocol, such as sway, Hyprland, niri, river or KDE's KWin. GNOME's Mutter does not support it.
<!-- ANCHOR_END: compositors -->

Download the package for x86-64 Linux and its `.sha256` from the [latest release](https://github.com/tonigineer/tonish/releases/latest), then check it, unpack it and install the binary:

<!-- ANCHOR: install -->
```sh
sha256sum --check tonish-v*-x86_64-linux.tar.gz.sha256
tar xzf tonish-v*-x86_64-linux.tar.gz
install -Dm755 tonish-v*-x86_64-linux/tonish ~/.local/bin/tonish
```
<!-- ANCHOR_END: install -->

Or build it from source with `just install`, with the tools that [Getting started](https://tonigineer.github.io/tonish/developing/getting-started.html) lists. Then start it from your compositor's configuration:

<!-- ANCHOR: start -->
| Compositor | Line |
|---|---|
| sway | `exec tonish` |
| Hyprland | `exec-once = tonish` |
| niri | `spawn-at-startup "tonish"` |
<!-- ANCHOR_END: start -->

On Hyprland, turn its animation off for tonish's panels, as [Installing](https://tonigineer.github.io/tonish/using/installing.html#starting-it-with-your-session) shows.

## Controlling it

`tonish msg` talks to the tonish running in your session, from a terminal, a script or a key binding:

```sh
tonish msg clock toggle      # opens or closes the clock's panel
tonish msg settings toggle   # opens or closes the settings window
tonish msg power toggle      # opens or closes the power menu
tonish msg quit              # ends tonish
```

In sway, for example, `bindsym $mod+Escape exec tonish msg power toggle` puts the power menu on a key. `tonish msg --help` lists every message, and [Running](https://tonigineer.github.io/tonish/using/running.html#messages) describes them.

The settings are in `~/.config/tonish/config.luau`, which tonish writes on its first start and reads again whenever you save it. A right-click on the bar opens a window that changes them in place. [Settings](https://tonigineer.github.io/tonish/using/settings.html) describes each one.

## Licence

Copyright © 2026 Toni Lubiniecki.

tonish is free software under the [GNU General Public License](LICENSE), version 3 or, at your option, any later version. The icon sets built into it keep their own licences, which [assets/icons/README.md](assets/icons/README.md) names.
