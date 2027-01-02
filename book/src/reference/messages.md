# Messages and command line

`tonish msg MESSAGE` talks to the tonish running in your session, from a terminal, a script or a [key](../using/keys.md). `tonish msg --help` lists the messages too.

## Messages

Those marked ✓ take four actions after their name, such as `tonish msg clock toggle`: `show`, which the name alone means too, prints the answer below, and `open`, `close` and `toggle` act on the panel, whether the widget is on a bar or not.

| Message | Panel | What it prints or does |
|---|---|---|
| `awake` | | `on` or `off`, for [Stay awake](../using/widgets/power.md). Takes `on`, `off` and `toggle`. |
| `bar` | | `shown`, `hidden` or `revealed`, for the bar on the monitor in focus. `hide` hides it with its room, `reveal` brings it back, over a maximised window too, and `toggle` does whichever it isn't. |
| `battery` | ✓ | The [battery's](../using/widgets/battery.md) level and time, such as `79% 3:42 left`, `no battery` or `no UPower`. |
| `bluetooth` | ✓ | `off`, `on`, or `on:` and what is connected, for [Bluetooth](../using/widgets/bluetooth.md); `no adapter` or `no BlueZ` without one. |
| `brightness` | ✓ | Each monitor's [brightness](../using/widgets/brightness.md), such as `DP-1 80% DP-3 75%`. `up` and `down` turn the monitor in focus by `brightness.step`. |
| `clock` | ✓ | The time the [clock](../using/widgets/clock.md) shows. |
| `colours apply` | | Writes the [colours of your other apps](../using/app-colours.md) again, takes them out of those that are off, and prints the apps that are on. |
| `disks` | ✓ | The fullest [disk](../using/widgets/disks.md) and the busiest drive, such as `disk 92% i/o 6%`. |
| `gamemode` | | `on` or `off`, for the [game mode](../using/widgets/gamemode.md). Takes `on`, `off` and `toggle`, and `reapply`, which sets Hyprland's looks for it again. |
| `gpu` | ✓ | The [GPU's](../using/widgets/gpu.md) use and its memory's, such as `gpu 45% vram 33%`, or `no figures`. |
| `hud` | | Hides or shows the figures in the corner on every monitor, and prints `hidden` or `shown`. It lasts until you change a setting of `hud` or tonish restarts. |
| `launcher` | ✓ | What is typed in the [launcher](../using/widgets/launcher.md), `open` or `closed`. |
| `layout` | | Hyprland's [layout](../using/widgets/layout.md) for the workspace in view, such as `master`, read again at once. Run it after a key of yours changes the layout, which Hyprland tells nobody of. |
| `net` | ✓ | The [traffic's](../using/widgets/net.md) rates, such as `down 2.3 MB/s up 512 B/s`. |
| `notifications` | ✓ | How many [notifications](../using/widgets/notifications.md) are new, or why none show. `clear` dismisses all, `dnd` turns Do not disturb on or off, `dnd-on` and `dnd-off` set it, and `test` sends one. |
| `nzxt` | ✓ | The liquid's temperature in an [NZXT cooler](../using/widgets/nzxt.md), such as `34.5 °C`, or `none`. `quiet`, `normal` and `full` run that mode until the power mode switches or the game mode turns on or off, and `next` the one after. |
| `os` | ✓ | The [system's](../using/widgets/os.md) name, such as `Arch Linux`. |
| `player` | ✓ | The song in the [player](../using/widgets/player.md), such as `Paper Lanterns, Northbound, playing`. Takes `play-pause`, `play`, `pause`, `next` and `previous`. |
| `power` | ✓ | The [power menu's](../using/widgets/power.md) entries this machine can do. An entry's name runs it at once, without a countdown: `lock`, `logout`, `sleep`, `hybrid_sleep`, `sleep_then_hibernate`, `hibernate`, `restart`, `firmware` or `power_off`. |
| `powermode` | ✓ | The [power mode](../using/widgets/powermode.md). `power-saver`, `balanced`, `performance` and `next` switch it. |
| `profile` | | The active [profile](../using/settings.md#profiles), then the others. `profile NAME` switches to one. |
| `quit` | | Ends tonish, and returns once it is gone. |
| `redraw` | | Draws every panel again. |
| `settings` | ✓ | `open` or `closed`, for the settings window. |
| `sound` | ✓ | The [volumes](../using/widgets/sound.md), such as `output 40% input 80%`. |
| `system` | ✓ | The CPU's and the memory's [use](../using/widgets/system.md), such as `cpu 12% mem 40%`. |
| `updates` | ✓ | How many [updates](../using/widgets/updates.md) wait, `up to date` or `not checked yet`. |
| `video` | ✓ | The title and the time of the [video](../using/widgets/video.md). `play LINK` plays a page's video or a file by its full path; `pause`, `resume` and `stop`; `seek -10`, in seconds; `volume 70`; `speed 1.5`, or `faster` and `slower`; `fullscreen`, on or off; and `refresh` loads your recommendations again. |
| `vim` | | Opens the launcher on its [command line](../using/widgets/launcher.md), with a `:` typed. |

An answer that starts with `error:` says why something couldn't be done. Most widgets on no bar gather their figures only while their panel is open, so `show` then prints the last ones, or that there are none yet.

A script can write a message, one line of text, to the socket itself:

```sh
echo "clock toggle" | socat - "UNIX-CONNECT:$XDG_RUNTIME_DIR/tonish-$WAYLAND_DISPLAY.sock"
```

## Options

| Option | What it does |
|---|---|
| `-c`, `--config FILE` | Reads the settings from FILE. What the settings window changes is then kept beside that file. |
| `--disable-gpu` | Draws on the CPU alone, which saves the GPU's memory. |
| `--draw-always` | Draws without a pause, to measure how fast tonish can. It keeps a CPU core busy. |
| `-V`, `--version` | Prints the version. |
| `-h`, `--help` | Prints the help. |

## Environment variables

| Variable | What tonish uses it for |
|---|---|
| `TONISH_LOG` | How much it [logs](../using/troubleshooting.md#the-log), such as `debug`. |
| `TERMINAL` | The terminal commands run in, where `launcher.run.terminal` is blank. |
| `WAYLAND_DISPLAY` | The compositor to connect to. |
| `XDG_RUNTIME_DIR` | The folder of its socket. Without it, `tonish msg` can't reach tonish. |
| `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` | The folders of the files below. |
| `XDG_DATA_HOME`, `XDG_DATA_DIRS` | Where it finds apps, icon themes and sounds. |
| `SKWD_WALL_V2_CACHE` | skwd-wall's cache, for its colours and wallpaper. |
| `__EGL_VENDOR_LIBRARY_FILENAMES`, `__EGL_VENDOR_LIBRARY_DIRS` | Which GPU vendor's driver loads. tonish chooses by itself unless one is set. |

## Files

| File | What it holds |
|---|---|
| `~/.config/tonish/config.luau` | Your [settings](../using/settings.md), which tonish writes once and then only reads. |
| `~/.config/tonish/changes.luau` | What the settings window changed, in the active profile. |
| `~/.config/tonish/profiles/` | The other profiles, a file each. |
| `~/.config/tonish/tonish.d.luau` | The settings' types, for completion in an editor. |
| `~/.config/tonish/palettes/` | Colour schemes of your own, in Noctalia's format. |
| `~/.local/state/tonish/` | What it remembers, such as the commands you ran and the active profile. |
| `~/.cache/tonish/` | What it can fetch again, such as thumbnails. |
| `$XDG_RUNTIME_DIR/tonish-$WAYLAND_DISPLAY.sock` | The socket that `tonish msg` talks to. |

## Exit codes

| Code | When |
|---|---|
| 0 | tonish was asked to end, or the message was carried out. |
| 1 | Something went wrong, and tonish printed what: no Wayland display, another tonish running, a broken settings file at the start, or an `error:` answer. |
| 2 | The command line was wrong. |
