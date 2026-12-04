# Logging

tonish logs to stderr and nowhere else. In a terminal you see it directly, in colour. When your compositor or systemd starts tonish, they keep its stderr in their own log, along with the rest of your session.

By default, tonish logs what happens once or rarely:
- that it is starting, and which version;
- the settings it reads and changes, and the colour scheme;
- the monitors it finds, and how they change, in size or scale;
- the socket it listens on;
- the GPU: on which device it draws, and how long it took to start;
- the apps, as the launcher reads them;
- what the widgets follow as they first find it: the sound's devices, NetworkManager, BlueZ, power-profiles-daemon, Proton's servers, Hyprland, and the tray, as the watcher or a host;
- the changes you make through them, such as a sound device chosen or its ceiling set, a Wi-Fi network joined or a VPN changed, and the system's updates as they are checked, run and end;
- why it shuts down, and when it restarts into a new build of itself.

A normal run fits on a screen. The time in front of each line counts seconds since tonish started:

```text
   0.000008748s  INFO tonish: starting version=0.0.6
   0.000045645s  INFO tonish::shell: settings read file=~/.config/tonish/config.luau
   0.000082751s  INFO engine::socket: listening socket=/run/user/1000/tonish-wayland-1.sock
   0.000426487s  INFO engine::wayland::outputs: monitor added monitor=HEADLESS-1 size=(1920.0, 1080.0) scale=2 zoom=1.0 surfaces=1
   0.072090913s  INFO engine::gles: GPU started device=NVIDIA GeForce RTX 4090/PCIe/SSE2 took=70.750925ms
   1.499787785s  INFO engine::wayland: shutting down signal=SIGINT
```

## More or less

`TONISH_LOG` sets how much tonish logs, as a level for everything, a level per part, or both:

```sh
TONISH_LOG=debug tonish                   # also every draw with its time, messages, file changes
TONISH_LOG=debug,sctk=info tonish         # the same, without the Wayland toolkit's own details
TONISH_LOG=engine=debug,info tonish       # debug for the engine, info for the rest
TONISH_LOG=warn tonish                    # only what goes wrong
```

The levels, from least to most: `off`, `error`, `warn`, `info`, `debug`, `trace`. The parts are the crates: `tonish` for the shell, `engine` for the Wayland side and the GPU, `sctk` for smithay-client-toolkit, which the engine uses, and `wayland_backend` and `calloop_wayland_source`, the Wayland libraries under it, for their own errors, such as a lost connection. Without a level for everything, a part that isn't named logs nothing at all: `TONISH_LOG=engine=debug` shows the engine's draws, but not the shell's warnings.

If tonish can't read `TONISH_LOG`, it logs a warning that names the mistake and carries on at the default level.

| Level | What it means |
|---|---|
| `error` | Something tonish needs failed, and a panel is wrong or missing until it recovers. Also, as tonish [ends with its compositor](running.md#ending-it), the Wayland libraries' own words on the lost connection, and that the GPU's thread didn't answer, and tonish leaves it behind. |
| `warn` | Something is wrong, such as a broken settings file or colour scheme, a setting from an earlier tonish that this one [leaves out](settings.md#hovers), a GPU that can't be used, no `ping` for the [traffic](settings.md#the-traffic), or one that ends without an answer, a GPU that gives the [GPU widget](settings.md#the-system-and-the-gpu) no figures, a power limit that could not be set, a journal that lists no boots for the [OS](settings.md#the-os), a command the [launcher](settings.md#the-launcher) can't run or keep, a message from its command line that failed, how much the apps are used that it can't keep, no `pactl` for the [sound](settings.md#the-sound) or a volume, a mute or a device it refused, no `i2c-dev` or no access to the I²C buses for [the brightness](settings.md#the-brightness), a monitor's brightness that could not be set, or logind that can't set a laptop's backlight, a change that NetworkManager, Tailscale, BlueZ or [the VPN](settings.md#the-vpn) refused, a Wi-Fi password among them, no power-profiles-daemon for [the power mode](settings.md#the-power-mode), said once, or a mode or the battery's switch it refused, the countries joined that can't be kept, no session bus for the [tray](settings.md#the-tray) or the [notifications](settings.md#the-notifications), an app that can't be told what became of its notification, Hyprland's sockets that can't be read or a workspace it didn't go to, an update that can't run, on the panel or in a terminal app, a notification of its end that can't be sent, news that can't open, a quit while an update runs on the panel, which stops it, a compositor without xdg-shell, on which the [settings'](settings.md#changing-settings-in-tonish) window cannot open, a wallpaper that [`theme.wallpaper`](settings.md#the-wallpaper-in-the-pictures) names and tonish can't read, or a lock that [staying awake](settings.md#staying-awake) can't take, logind's or the compositor's, or the file that keeps it on across a restart, and tonish works around it. |
| `info` | Starting, settings, a setting set from the launcher's command line, the settings' window opened and closed, the colour scheme, monitors, the socket, the GPU and the EGL vendor tonish chose for it, the apps the launcher reads, a power limit set, how many monitors' brightness tonish found it can set, what the widgets first find, a sound device chosen, a sound device's ceiling set, a Wi-Fi network joined, a VPN changed, the tray taken and let go, the notifications served, waited for and let go, the updates checked, an update started and ended, a restart waiting for one to end, staying awake and no longer, shutting down. |
| `debug` | Every event: each draw with its size, its time, whether the CPU or the GPU drew it, and for the GPU how long it waited for its turn; EGL starting, and each surface that moves to the GPU; button presses and keys, the pointer and keyboard as they appear, the surface the keyboard enters, the popup opening and closing, and the window opening, closing and taking a size from the compositor; how many idle inhibitors hold the monitors awake, as they change; surfaces as they are made and reshaped, and the scale the compositor gives one as it changes; the shared memory warmed for the CPU's frames; each font's file as it loads, and the fonts let go; messages and their answers; file changes, and the desktop's light or dark as it changes; each app the launcher starts, command it runs and command line command, and each icon it looks up; the traffic's `ping` as it starts, with its host, and that `ip` is missing for the addresses of its list of interfaces; the boots the journal lists for the OS's uptime; each country joined through Proton, as the VPN's `Recent` counts it; a tray menu an app didn't give; each zoom of a panel's graph, with the widget, the span it zooms to in seconds and whether it follows now; each count of what a drive holds as it ends, with the drive, the files counted, the folders it could not read and how long it took, or that it stopped as its chart closed; each notification as it comes, its actions and how it closed, and the monitor the notifications come out on; each brightness set, with its monitor, its level and how long it took, and each monitor that answers no DDC/CI; each change of the power mode, and the CPU's governor and driver, with how many games GameMode runs, as they change while the power mode's panel shows, or that the session bus can't be reached for GameMode; the wallpaper the settings' pictures show, where it was found and how long it took to read, or that none was found, or that a wallpaper program's answer was not understood; and, as tonish restarts or ends, how many of the programs it ran for its widgets it stopped, and how long that took. [Measuring](../developing/drawing.md#measuring) explains the draws' times. |
