# Widgets

The bar holds widgets. At first, the system's logo is at its start and the clock at its end.

To add others, right-click the bar and go to **Shell → Bar → Widgets**. Drag a widget to the left, the middle or the right of the bar, or off it. In the [settings file](settings.md#the-settings-file), list them by name:

```lua
return {
    widgets = {
        left = { "os", "launcher", "workspaces" },
        right = { "sound", "network", "spacer", "clock", "power" },
    },
}
```

A list replaces the one tonish ships, so name every widget you want there.

| Widget | Name | What it is for |
|---|---|---|
| [OS](widgets/os.md) | `os` | Your system's logo, and a panel about your computer |
| [Launcher](widgets/launcher.md) | `launcher` | Find and start apps, windows and commands |
| [Workspaces](widgets/workspaces.md) | `workspaces` | Hyprland's workspaces |
| [Layout](widgets/layout.md) | `layout` | How Hyprland tiles the workspace |
| [Traffic](widgets/net.md) | `net` | What your network sends and receives |
| [System](widgets/system.md) | `system` | The CPU and the memory |
| [GPU](widgets/gpu.md) | `gpu` | The graphics card and its memory |
| [Disks](widgets/disks.md) | `disks` | Free space, and what fills it |
| [Sound](widgets/sound.md) | `sound` | The volume, for the output and each app |
| [Video](widgets/video.md) | `video` | Watch a video in a small card |
| [Player](widgets/player.md) | `player` | The song that plays, and its controls |
| [Brightness](widgets/brightness.md) | `brightness` | Each monitor's brightness |
| [Network](widgets/network.md) | `network` | Wi-Fi, VPN and Tailscale |
| [Bluetooth](widgets/bluetooth.md) | `bluetooth` | Your Bluetooth devices |
| [Updates](widgets/updates.md) | `updates` | Updates for Arch Linux |
| [Notifications](widgets/notifications.md) | `notifications` | The bell, and Do not disturb |
| [Tray](widgets/tray.md) | `tray` | The icons of running apps |
| [Clock](widgets/clock.md) | `clock` | The time and a calendar |
| [NZXT](widgets/nzxt.md) | `nzxt` | An NZXT Kraken cooler |
| [Power](widgets/power.md) | `power` | Lock, log out, sleep and power off |
| [Battery](widgets/battery.md) | `battery` | The battery's level and time left |
| [Power mode](widgets/powermode.md) | `powermode` | Save power, or run faster |
| [Game mode](widgets/gamemode.md) | `gamemode` | Get ready for a game |

`spacer`, `spacer2` and `spacer3` are empty room, each with a width of its own. They may be there more than once.

Every widget can have a colour, a size, a font and icons of its own, under Look in its settings.
