# Running

```sh
tonish                          # with the settings from ~/.config/tonish/config.luau
tonish --config ~/test.luau     # with the settings from another file
```

| Option | What it does |
|---|---|
| `-c`, `--config FILE` | Reads the settings from FILE instead, see [Settings](settings.md#another-file). |
| `--disable-gpu` | Draws every panel on the CPU and never starts the [GPU](#the-gpu), which saves the GPU's memory. It holds three frames of the largest monitor in shared memory from the start instead, about 100 MB at 3840×2160, so that the first panel opens as smoothly as the next; [the CPU rasteriser](../developing/drawing.md#the-cpu-rasteriser) says why. The settings' [Drawing part](settings.md#the-drawing-part) turns it on and off while tonish runs. |
| `--draw-always` | Draws every panel again and again, as fast as tonish can, without waiting for the monitor, so that the [figures in the corner](#the-figures-in-the-corner) show the most frames a second it reaches. For measuring only: it keeps a CPU core busy, unless [`animation.max_fps`](settings.md#the-settings) caps it. The settings' [Drawing part](settings.md#the-drawing-part) turns it on and off while tonish runs. |
| `msg MESSAGE` | Sends a [message](#messages) to the tonish running in this session. |
| `-V`, `--version` | Prints the version. |
| `-h`, `--help`, `help` | Prints the help. `tonish msg --help` describes the messages. |

tonish puts a panel on every monitor and keeps room for it, so that windows stay clear of it, or none while the bar is [hidden](settings.md#hiding-the-bar), but inside a frame, the frame's. A monitor plugged in later gets its panel as soon as it appears.

## One per session

Only one tonish runs in a Wayland session. A second one stops right away, and the first keeps running:

```text
$ tonish
tonish: already running: another instance listens at /run/user/1000/tonish-wayland-1.sock
```

## A new build

A new build of tonish installed over the program it runs from, as `just install` does, takes its place: once the file has stayed as it is for 0.6 s, tonish shuts down as it does for `tonish msg quit` and starts the new build in the same process, with the arguments it was started with. Its panels blink as they go and come back, and an open panel closes. The log says `restarting into the new build`. A file that is empty or can't run, as while an install has only begun, restarts nothing until it changes again. If the new build can't start at all, tonish says why and exits with 1.

While the [updates'](settings.md#the-updates) terminal runs a system update, the restart waits until the update ends, and the log says `restart waits for the update to end`: the new build couldn't follow the update, and stopping it would leave pacman halfway.

Before it starts the new build, and whenever it ends, tonish ends every program it runs for its widgets, such as `nmcli monitor`, `pactl subscribe` and `ping`, and waits for each, so that none is left behind. What it starts for you, such as an app from the launcher, goes on. A [game mode](settings.md#the-game-mode) that is on ends then too: Hyprland's looks go back to what they were, and `gamemode.off_command` runs. A Kraken's channels whose curves follow the CPU get their curves on the liquid back, so that they don't keep the last duty tonish set; see [The NZXT cooler](settings.md#the-nzxt-cooler). The [video](settings.md#where-a-video-was-left) keeps where it was, and the new build's card loads it from there as it first opens.

## Ending it

These all end tonish cleanly: it removes its panels, gives the room back to windows, and exits with 0.

- **`tonish msg quit`** returns only once tonish is gone, so `tonish msg quit; tonish &` restarts it.
- **Ctrl+C** in the terminal it runs in.
- **`kill`**, which sends SIGTERM.

A quit while a system update runs on the [updates'](settings.md#the-updates) panel stops the update, as closing its terminal would, and the log warns `tonish quits during an update, which stops it`.

`kill -9` ends tonish without a word. The compositor still removes its panels, and the next start cleans up what was left behind.

When the compositor goes, as when it crashes or restarts, tonish ends too, since a Wayland client can't move to a new compositor. It removes its socket file, says why, and exits with 1:

```text
   0.043532437s ERROR wayland_backend::sys::client_impl: Io error: Broken pipe (os error 32)
   0.043539095s ERROR calloop_wayland_source: Error trying to flush the wayland display: Broken pipe (os error 32)
tonish: lost the connection to the compositor: Broken pipe (os error 32)
```

The lines before the last are the Wayland libraries' own, in the [log](logging.md) as tonish's lines are. tonish ends at once, or after a second if the [GPU's](#the-gpu) thread doesn't answer, as with NVIDIA's driver while the GPU was drawing: tonish leaves the thread behind and logs an [error](logging.md). Whoever started tonish starts it again, such as the new compositor's autostart.

A script that starts tonish only when none runs should count a tonish as running only while it answers a [message](#messages): one that is still leaving after its compositor, or one that hangs, has a process but answers nothing. Any answer counts, an `error:` too, as for a bar without a clock:

```sh
# Whether a tonish answers within a second.
answers() {
    local reply
    reply=$(timeout 1 tonish msg clock 2>&1) || [[ $reply == *"error: "* ]]
}

if ! answers; then
    pkill -x tonish && sleep 3 && pkill -KILL -x tonish
    tonish &
fi
```

## The GPU

tonish draws its first frame on the CPU, so the panels appear at once, a few milliseconds after it starts. Meanwhile it starts the GPU in the background, and once the GPU is ready, a fraction of a second later, every panel moves to it, and tonish draws with OpenGL ES from then on. The GPU works on a thread of its own, so neither starting it nor drawing holds up the rest of tonish.

The GPU costs memory even while it has nothing to do. Measured on an NVIDIA RTX 4090 with the 615 driver, it adds about 100 MB to tonish, which needs about 5 MB without it, and takes about 0.1 s to start. The CPU draws a panel in a fraction of a millisecond, so while tonish shows only panels, `--disable-gpu` saves that memory at no noticeable cost. It is also the way out when the GPU misbehaves.

libglvnd, the libEGL of most distributions, loads every GPU vendor's EGL it finds, each with its libraries, though only one of them draws. So on a machine whose GPUs all run NVIDIA's driver, tonish has it load NVIDIA's alone, which leaves out Mesa's, with its LLVM, about 95 MB; and on one without NVIDIA's driver, Mesa's alone. It names the vendor in `__EGL_VENDOR_LIBRARY_FILENAMES`, for itself, as it starts, unless you set that or `__EGL_VENDOR_LIBRARY_DIRS` yourself, and the programs it starts, such as an app from the [launcher](settings.md#the-launcher), don't inherit it. The `EGL from the GPUs' vendor alone` line in the [log](logging.md) names the files. A compositor that draws in software shares no buffers on the GPU, and on it only Mesa's EGL works: there, set `__EGL_VENDOR_LIBRARY_FILENAMES` to Mesa's file, such as `/usr/share/glvnd/egl_vendor.d/50_mesa.json`, or tonish draws on the CPU.

CPU Only, in the settings' [Drawing part](settings.md#the-drawing-part), or `:cpu only` on the [launcher's](settings.md#the-launcher) command line, stops the GPU while tonish runs, as if it had started with `--disable-gpu`: every panel moves back to the CPU, and the GPU's memory goes back to the system: the `the GPU's memory is given back` line in the [log](logging.md) says how much tonish held before and after, in KiB. Turned off, the GPU starts again, as at the start.

If the GPU can't be used, because there is no libEGL or the driver fails, at the start or later, tonish logs a warning and draws everything on the CPU from then on. The `GPU started` line in the [log](logging.md) names the device and how long starting took. `llvmpipe` there means Mesa's software renderer, so the CPU does the work in any case, and `--disable-gpu` is the better choice.

## Messages

`tonish msg` sends a message to the tonish running in this session:

| Message | What it does |
|---|---|
| `quit` | Closes all panels and ends tonish |
| `redraw` | Draws every panel again. With `TONISH_LOG=engine=debug`, the log then shows how long each draw took. |
| `hud` | Hides the [figures in the corner](#the-figures-in-the-corner) on every monitor, or shows them again if no monitor shows them, and prints `hidden` or `shown`. It goes over the setting `hud.show` until a save changes that setting. |
| `bar [ACTION]` | Talks to the bar on the monitor in focus, which outside Hyprland is the one the pointer was last on, on any compositor, and needs no widget. `show`, which `tonish msg bar` alone means, prints `shown`, `hidden`, while the bar is hidden, or `revealed`, while it is out where it hides by itself: beside a window that fills the monitor, or once the pointer or a panel has brought it out. `hide` [hides](settings.md#hiding-the-bar) the bar completely, keeping no room for it, and prints `hidden`. `reveal` brings it out with its room and prints `revealed`: beside a window that fills the monitor, it stays out, and the window makes room for it; otherwise `show` then prints `shown`. A `reveal` of a bar that is shown prints `shown` and changes nothing. `toggle` reveals a hidden bar and hides any other, and prints which. What `hide` or `reveal` asked lasts until `toggle` or the other, or until [`bar.hide`](settings.md#the-settings) finds a window filling the monitor where it found none, or none where it found one. |
| `clock [ACTION]` | Talks to the [clock](settings.md#the-clock) on the bar. `show`, which `tonish msg clock` alone means, prints the time it shows. `open` and `close` open and close its panel, below it on the bar of the monitor the pointer was last on, or below the middle of the bar of the monitor in focus where no bar holds it, or docked to the edge [`panel.opens`](settings.md#panels) names, and `toggle` does whichever it isn't and prints `opened` or `closed`. |
| `net [ACTION]` | Talks to the [traffic](settings.md#the-traffic) on the bar, with the same actions as `clock`. `show`, which `tonish msg net` alone means, prints the rates it shows, such as `down 2.3 MB/s up 512 B/s`. |
| `system [ACTION]` | Talks to the [system](settings.md#the-system-and-the-gpu) on the bar, with the same actions as `clock`. `show`, which `tonish msg system` alone means, prints the CPU's and the memory's use, such as `cpu 12% mem 40%`, or `reading` before it has read them twice. |
| `gpu [ACTION]` | Talks to the [GPU](settings.md#the-system-and-the-gpu) on the bar, as `system` does. `show` prints its use and its memory's, such as `gpu 45% vram 33%`, or `no figures` where neither NVIDIA's NVML nor amdgpu gives any. |
| `disks [ACTION]` | Talks to the [disks](settings.md#the-disks) on the bar, as `system` does. `show` prints the fullest filesystem's share used and the busiest drive's share busy, such as `disk 92% i/o 6%`, `reading` before it has read them twice, or `no disks` where it found no filesystem on a drive. |
| `power [ACTION]` | Talks to the [power menu](settings.md#the-power-menu). `show`, which `tonish msg power` alone means, prints the entries the machine can do, by name, such as `lock logout sleep hibernate restart power_off`. `open`, `close` and `toggle` act on the menu as on the clock's panel, out of the right edge of the monitor in focus, which outside Hyprland is the one the pointer was last on, with the power widget on its bar or without. An entry's name, `lock`, `logout`, `sleep`, `hybrid_sleep`, `sleep_then_hibernate`, `hibernate`, `restart`, `firmware` or `power_off`, runs it at once, without the menu or a countdown, and prints `ok`. |
| `awake [ACTION]` | Talks to [Stay awake](settings.md#staying-awake), the power menu's switch, and needs no power widget on a bar. `show`, which `tonish msg awake` alone means, prints `on` or `off`. `on` and `off` turn it on and off, and print `ok`; `toggle` turns it on if it is off, or off if it is on, and prints which. |
| `brightness [ACTION]` | Talks to [the brightness](settings.md#the-brightness), and needs no brightness widget on a bar. `show`, which `tonish msg brightness` alone means, prints each monitor's level by its name, such as `DP-1 80% DP-3 75%`, with `none` for a monitor without one. `open`, `close` and `toggle` act on its panel as on the clock's, on the monitor in focus, which outside Hyprland is the one the pointer was last on, below the widget on its bar or below the bar's middle without one. `up` and `down` turn the monitor in focus by `brightness.step` per cent, and print `ok`, or `error: DP-1 has no brightness tonish can set` for a monitor without a level. |
| `battery [ACTION]` | Talks to [the battery](settings.md#the-battery), with the same actions as `clock`, and needs no battery widget on a bar. `show`, which `tonish msg battery` alone means, prints the level, with the time left or to full where UPower tells one, such as `79% 3:42 left` or `64% 1:05 to full`, `no battery` where UPower knows none or tonish hasn't read it yet, or `no UPower` where UPower can't be reached. |
| `bluetooth [ACTION]` | Talks to [Bluetooth](settings.md#bluetooth), with the same actions as `clock`, and needs no Bluetooth widget on a bar. `show`, which `tonish msg bluetooth` alone means, prints `off` while the adapter is off, `on` while it is on with nothing connected, or `on:` and the connected devices' names, such as `on: Headphones, Wireless Controller`; `no adapter` where BlueZ knows none, `no BlueZ` where BlueZ can't be reached, and `not read yet` before tonish has first read BlueZ. |
| `updates [ACTION]` | Talks to [the updates](settings.md#the-updates), with the same actions as `clock`, and needs no updates widget on a bar. `show`, which `tonish msg updates` alone means, prints how many packages wait for the update, such as `12 updates` or `1 update`, `up to date` where none do, or `not checked yet` before tonish has checked, which it does only while a bar holds the widget. |
| `powermode [ACTION]` | Talks to [the power mode](settings.md#the-power-mode), and needs no power mode widget on a bar. `show`, which `tonish msg powermode` alone means, prints the mode power-profiles-daemon is in, `power-saver`, `balanced` or `performance`, or `no power-profiles-daemon`. `open`, `close` and `toggle` act on its panel as on the clock's. `next` switches to the next mode that can be set, round from performance to the power saver, and `power-saver`, `balanced` and `performance` switch to that mode; each prints the mode set, or answers why none was, such as `error: this machine has no performance mode`, `error: power-saver can't be set: GameMode holds performance` or `error: power-profiles-daemon refused: session not allowed`. |
| `nzxt [ACTION]` | Talks to [the NZXT cooler](settings.md#the-nzxt-cooler), with the same actions as `clock`, and needs no NZXT widget on a bar. `show`, which `tonish msg nzxt` alone means, prints the Kraken's liquid temperature, such as `34.5 °C`, or `none` before a Kraken is read. `quiet`, `normal` and `full` run that [NZXT mode](settings.md#the-nzxt-modes) on the devices until the power mode switches or the game mode turns on or off, the power mode staying as it is, and answer such as `quiet for the cooler until the power mode switches`; `next` runs the mode after the one that runs, round from full to quiet. While the game mode runs its own NZXT mode, they answer `error: The game mode runs full until it is off`, without NZXT devices `error: No NZXT cooler found`, and with `nzxt.control` off `error: The presets are off, as nzxt.control has them`. The power modes' words, `power-saver`, `balanced` and `performance`, which the help leaves out, switch the power mode, as `powermode` does, and answer as it does, so that a key bound to them before the cooler had modes of its own keeps working; where the CPU's governor locks the power mode out of a mode, as GameMode's does during a game, they run the NZXT mode it names on the devices alone, and answer such as `normal for the cooler; the CPU stays at performance while GameMode holds it`. |
| `gamemode [ACTION]` | Talks to [the game mode](settings.md#the-game-mode), and needs no game mode widget on a bar. `show`, which `tonish msg gamemode` alone means, prints `on` or `off`. `on` and `off` turn it on and off, and print `ok`; `toggle` turns it on if it is off, or off if it is on, and prints which. Where power-profiles-daemon doesn't hold the mode `gamemode.power` names, turning it on prints `on, but the power mode couldn't be held:` and why. `reapply` reads Hyprland's looks again and sets the game mode's over them, while it is on, after a change of them that Hyprland tells nothing of, and prints `ok`. It has no panel, so it takes no `open` or `close`. |
| `os [ACTION]` | Talks to the [OS](settings.md#the-os) on the bar, with the same actions as `clock`. `show`, which `tonish msg os` alone means, prints the system's name, such as `Arch Linux`. |
| `sound [ACTION]` | Talks to the [sound](settings.md#the-sound) on the bar, with the same actions as `clock`. `show`, which `tonish msg sound` alone means, prints the output's and the input's volume, such as `output 40% input 80%`, with `muted` for a muted one, or `no sound`. |
| `video [ACTION] [WHAT]` | Talks to [the video](settings.md#the-video), and needs no video widget on a bar. `show`, which `tonish msg video` alone means, prints the title and the time of what plays, such as `Big Buck Bunny 1:42 / 9:56`, `nothing playing`, or what keeps it from playing, such as `needs mpv (libmpv)` or `could not play the link`. `open`, `close` and `toggle` act on its card as on the clock's panel; with the card closed, the video pauses until a card opens again. `play WHAT` plays a page of any site yt-dlp knows, such as a YouTube video's, or a file, by its full path, in place of what plays, and opens the card; without libmpv it answers `error: playing needs mpv's library, libmpv`. `pause` pauses it; `resume` plays it on, opening its card, or plays it again from its start once it has ended; and `stop` stops it, sound and all, and forgets it, so that tonish started again doesn't bring it back. `seek WHAT` seeks WHAT seconds on, or back with a minus, as `seek -10` or `seek +30`, and prints the time it seeks to; `volume WHAT` sets the volume, from 0 to 100, and prints it, such as `70%`; and `speed WHAT` plays it at WHAT times its own speed, from 0.25 to 3, or a step `faster` or `slower`, and prints the speed, such as `1.5×`. While nothing plays, these three answer `error: nothing plays`. `fullscreen` fills the card's monitor with the video, over every window and the bar, opening the card first, or takes it back to the card, and prints `fullscreen` or `card`, or `error: the video does not show, only its sound plays` without the GPU. `refresh` loads your YouTube recommendations again, which the card shows while nothing plays, and prints `loading`, or `error: no login: set video.login` without [`video.login`](settings.md#the-settings). |
| `player [ACTION]` | Talks to [the player](settings.md#the-player), and needs no player widget on a bar. `show`, which `tonish msg player` alone means, prints the song's title, its artist where it has one, and whether it plays, such as `Paper Lanterns, Northbound, playing` or `Paper Lanterns, Northbound, paused`, or `nothing plays`. `open`, `close` and `toggle` act on its panel as on the clock's. `play-pause` pauses the song or plays it on, `play` and `pause` do the one or the other, `next` goes to the next song and `previous` to the one before; each prints `ok`, or answers why it can't, such as `error: nothing plays`, `error: Spotify has no next song` or `error: Spotify cannot be paused`. |
| `launcher [ACTION]` | Talks to the [launcher](settings.md#the-launcher), with the same actions as `clock`, and opens it ready to type into. Where no bar holds it, it opens on the monitor in focus, which outside Hyprland is the one the pointer was last on. `show`, which `tonish msg launcher` alone means, prints what is typed in it, `open` while its field is empty, or `closed`. |
| `notifications [ACTION]` | Talks to the [notifications](settings.md#the-notifications). `show`, which `tonish msg notifications` alone means, prints how many are new, such as `3 new` or `nothing new`, `do not disturb, 2 held back` while Do not disturb is on, or why there are none: `notifications are off`, `another program shows notifications` or `notifications unavailable`. `open`, `close` and `toggle` act on the bell's panel as on the clock's. `clear` dismisses every notification. `dnd` turns Do not disturb on until you end it, or off while it is on, and answers `on` or `off`; `dnd-on` and `dnd-off` turn it on and off. `test` sends a notification of tonish's own, which comes out as an app's would, and answers `sent`, `sent to the open panel` while the bell's panel is open, which lists it at once, `sent, but Do not disturb keeps it quiet` or `sent, but the fullscreen window keeps it quiet` where it is held back, or why tonish shows none, such as `error: another program shows notifications`. |
| `layout` | Reads Hyprland again at once and prints the [layout](settings.md#the-layout) of the workspace in view on the monitor in focus, such as `master`; outside Hyprland, `error: no Hyprland`, and where it names no layout, `error: Hyprland names no layout`. Hyprland tells nothing when a layout changes, so a key that changes one can run it, for the bar to show the change at once. |
| `colours ACTION` | Talks to the [other apps' colours](app-colours.md). `apply`, the one action, writes the colours again into every app the settings turn on, puts back the change each app's config was given where it was undone since, has the running apps read their colours again, takes them out of every app that is off where they are left, and prints the apps that are on, such as `gtk, kitty`, or `no app is on`. |
| `settings [ACTION]` | Talks to the [settings](settings.md#changing-settings-in-tonish), which are no widget and need none on a bar. `show`, which `tonish msg settings` alone means, prints `open` or `closed`. `open` opens their window as [`settings.window`](settings.md#the-settings) says, maximised as it ships, or filling the monitor, and then on Hyprland on their special workspace; where it is open already, Hyprland shows it, and their special workspace where you hid it, and elsewhere it stays as it is. `close` closes it; `toggle` does whichever it isn't and prints `opened` or `closed`. On a compositor without xdg-shell, no window opens, and the [log](logging.md) warns of it. |
| `profile [NAME]` | Switches to the [profile](settings.md#profiles) NAME, found whatever its case, which may hold spaces, as in `tonish msg profile Profile 2`, and prints `switched to` and its name. Without NAME, prints the active profile, such as `Default (active)`, then the others, a line each. A NAME no profile has answers `error: there is no profile` with it, and the profiles there are, and the built-in settings, which have no profiles, `error: profiles need a settings file`. |
| `vim` | Opens the launcher on its [command line](settings.md#the-command-line-after-a-), with a `:` typed, or gives it one while it is open. No bar need hold it. It says so where the command line is turned off. |

Each widget with a message above but the layout and the game mode answers to the same four actions, after its name, as the clock does; the other widgets have none. They answer whether a bar holds the widget or not: a message opens the panel of a widget that no bar holds, such as `net` with the shipped [`widgets`](settings.md#the-bars-widgets), from the middle of the bar, or at the edge [`panel.opens`](settings.md#panels) names, as a [panel](settings.md#panels) like any other. What such a widget shows is gathered only while its panel shows, so `show` answers from what was gathered last, such as `reading` for the system before it has read anything, or `no battery` for the battery before its panel first opened; the power mode asks power-profiles-daemon afresh, and the player the programs that play.

With no tonish running, `tonish msg quit` says that nobody answers and exits with 1. An unknown message or action is a mistake on the command line: tonish lists the known ones and exits with 2, as `tonish msg` alone does.

`tonish msg` prints the answer, unless it is just `ok`, and exits with 0. An answer that starts with `error:` it prints as an error, and exits with 1.

Scripts can also talk to tonish directly. It listens on a socket at `$XDG_RUNTIME_DIR/tonish-$WAYLAND_DISPLAY.sock`. A message is one line of text, its words as `tonish msg` takes them, such as `clock toggle`, and so is the answer, but for the list of profiles, a line each: `ok`, a word such as `hidden` for `hud`, the time for `clock`, the rates for `net`, the figures for `system`, `gpu` and `disks`, the entries for `power`, the levels for `brightness`, the level and the time for `battery`, whether it is on and what is connected for `bluetooth`, how many packages wait for `updates`, the mode for `powermode`, the liquid's temperature, or the mode set, for `nzxt`, the system's name for `os`, the volumes for `sound`, `shown`, `hidden` or `revealed` for `bar`, the title and the time, or what it set, for `video`, the title, the artist and whether it plays for `player`, what is typed for `launcher`, how many are new for `notifications`, `on` or `off` for `awake` and `gamemode`, `open` or `closed` for `settings`, the apps for `colours`, the layout for `layout`, the profiles for `profile`, or `error: …` for a message tonish doesn't know or can't carry out, such as one to a widget while the monitor in focus has no bar.

```sh
echo quit | socat - "UNIX-CONNECT:$XDG_RUNTIME_DIR/tonish-$WAYLAND_DISPLAY.sock"
```

## The figures in the corner

In the top left corner of every monitor, below the bar, tonish shows how it runs, updated twice a second. They let clicks through to the windows under them. The setting [`hud.show`](settings.md#the-settings) hides them for good, and `tonish msg hud` for now. Here, on an NVIDIA RTX 4090 in a headless sway, partway through a panel opening:

```text
tonish 0.0.6
fps 29   frame 0.10 ms  max 0.81 ms
cpu 1.8 %  mem 287.3 MiB  on gpu
gpu NVIDIA GeForce RTX 4090
HEADLESS-2 1920x1080 @2
```

| Line | What it shows |
|---|---|
| `fps` | Frames in the last second of the surface drawn most often, such as a panel while it opens. 0 while nothing moves, since tonish draws only what changes. |
| `frame`, `max` | How long a frame took in the last second, the median and the slowest: building its scene and drawing it, up to handing it to the compositor, as `took` in the [log](logging.md). |
| `cpu` | tonish's share of one CPU core since the last update, as `top` shows it, of every thread, the GPU's included. |
| `mem` | The memory tonish holds, its resident set, the GPU's driver included. |
| `on` | Whether the GPU or the CPU drew the last frame. |
| `gpu` | The device the GPU [started](#the-gpu) on, or `not started`. |
| The last line | The monitor's name, its size in logical pixels and its scale. |

The figures themselves don't count: they would show their own two frames a second. With `--draw-always`, `fps` is the most frames a second tonish reaches; see [Measuring](../developing/drawing.md#on-the-gpu-in-a-compositor) for what it reached on one machine. Their text is set in the monospace font fontconfig picks, which tonish looks up with `fc-match` when it first shows them. Without one, it shows them without text and logs a warning.

## Environment

| Variable | What tonish uses it for |
|---|---|
| `WAYLAND_DISPLAY` | The compositor to connect to, `wayland-0` if unset. Its name is also part of the socket's name, so that a nested session gets a socket of its own. |
| `XDG_RUNTIME_DIR` | The folder for the socket. Without it, tonish runs without a socket: no messages, and nothing stops a second tonish. `tonish msg` then fails. The files tonish hands other programs go in `tonish/` there, such as a Wi-Fi password for NetworkManager while it joins, and so does `awake`, while tonish [stays awake](settings.md#staying-awake), so that it stays awake across a restart but not into a new session, and `video/`, where mpv's yt-dlp hook reads the answer to a [video resolved ahead](settings.md#how-a-video-loads). Neovim's servers have their sockets there too, which tonish asks to load its [colour scheme](app-colours.md#neovim) again. |
| `XDG_CONFIG_HOME`, `HOME` | Where the [settings](settings.md) are, the [colour schemes'](settings.md#the-colours) palettes, and the apps tonish writes its [colours](app-colours.md) into. |
| `XDG_CONFIG_DIRS` | Where the system's configs are, `/etc/xdg` if unset: tonish makes no `kitty.conf` for its [colours](app-colours.md#kitty) where the system has one there. |
| `XDG_DATA_HOME`, `XDG_DATA_DIRS` | Where the [launcher](settings.md#apps) finds the apps' desktop files and the icon themes, and the [notifications](settings.md#the-notifications) the sounds of the freedesktop sound theme. |
| `XDG_CURRENT_DESKTOP` | The desktops whose apps the launcher shows, for apps shown only on some. |
| `XDG_STATE_HOME` | Where the launcher keeps the commands run, the [updates](settings.md#the-updates) the packages left out and the news read, [the network](settings.md#the-vpn) the countries you joined through Proton, [the video](settings.md#where-a-video-was-left) how far you watched each video and the video in its card, and tonish which [profile](settings.md#profiles) is active. |
| `XDG_CACHE_HOME` | Where the list of Proton's servers for [the network's VPN](settings.md#the-vpn) is, the thumbnails of [the video's](settings.md#the-recommendations) recommendations, `tonish/tonish.vsix`, the extension tonish packs for [Code](app-colours.md#code), while Code's command line installs it, and skwd-wall's cache, `skwd-wall-v2`, where `SKWD_WALL_V2_CACHE` names none: the wallpaper's [colour scheme](settings.md#the-colours) and the [wallpaper](settings.md#the-wallpaper-in-the-pictures) skwd shows. |
| `SKWD_WALL_V2_CACHE` | skwd-wall's cache, as skwd-wall reads it, in place of `skwd-wall-v2` in `XDG_CACHE_HOME`: where tonish reads the wallpaper's [colour scheme](settings.md#the-colours) and the [wallpaper](settings.md#the-wallpaper-in-the-pictures) skwd shows. A relative path is passed over, since skwd-wall reads one from its own working folder. |
| `HYPRLAND_INSTANCE_SIGNATURE` | Hyprland's, which names its sockets: tonish follows Hyprland there for the [workspaces](settings.md#the-workspaces) and the [layout](settings.md#the-layout), the monitor in focus, the windows of the [tray's](settings.md#the-tray) apps, and the [open windows](settings.md#open-windows) the launcher finds, and opens the [settings](settings.md#changing-settings-in-tonish) on a special workspace of their own. |
| `DBUS_SESSION_BUS_ADDRESS` | The session's D-Bus bus, which the [tray](settings.md#the-tray) and the [notifications](settings.md#the-notifications) serve on, on which tonish follows GameMode for [the game mode](settings.md#the-game-mode) and what other programs play for [the player](settings.md#the-player), and asks xdg-desktop-portal for a [file chooser](settings.md#changing-settings-in-tonish), `$XDG_RUNTIME_DIR/bus` if unset. |
| `DBUS_SYSTEM_BUS_ADDRESS` | The system's D-Bus bus, on which tonish follows power-profiles-daemon for [the power mode](settings.md#the-power-mode), UPower for [the battery](settings.md#the-battery) and BlueZ for [Bluetooth](settings.md#bluetooth), and asks logind for the [power menu's](settings.md#the-power-menu) entries, [staying awake](settings.md#staying-awake), a laptop's [backlight](settings.md#the-brightness) and the sleeps after which the [NZXT presets](settings.md#the-nzxt-cooler) apply again, `/var/run/dbus/system_bus_socket` if unset. |
| `TERMINAL` | What runs a command in a terminal, where [`launcher.run.terminal`](settings.md#the-settings) is blank. |
| `TONISH_LOG` | How much tonish [logs](logging.md#more-or-less). |
| `__EGL_VENDOR_LIBRARY_FILENAMES`, `__EGL_VENDOR_LIBRARY_DIRS` | libglvnd's, which EGL vendors it loads. Set either, and tonish leaves the [choice of vendor](#the-gpu) to you. |

## Exit codes

| Code | When |
|---|---|
| 0 | It ended through `quit`, Ctrl+C or SIGTERM, or `tonish msg`, `--help` or `--version` did what was asked. |
| 1 | Something went wrong, and tonish printed what, as `tonish: …`. Examples: no Wayland display, a compositor without layer shell, already running, a broken settings file at start, the compositor gone. |
| 2 | The command line was wrong, and tonish printed how. |
