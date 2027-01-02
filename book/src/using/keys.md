# Keys and scripts

`tonish msg` tells the running tonish what to do. Bind it to a key in your compositor's configuration, or use it in a script.

## Bind a key

These open the launcher with the Super key and Space, and turn the brightness up with its key.

In sway:

```text
bindsym $mod+space exec tonish msg launcher toggle
bindsym XF86MonBrightnessUp exec tonish msg brightness up
```

In Hyprland:

```text
bind = SUPER, space, exec, tonish msg launcher toggle
bindel = , XF86MonBrightnessUp, exec, tonish msg brightness up
```

In niri, inside `binds`:

```text
Mod+Space { spawn "tonish" "msg" "launcher" "toggle"; }
XF86MonBrightnessUp { spawn "tonish" "msg" "brightness" "up"; }
```

If a key does nothing, give the full path, such as `~/.local/bin/tonish` in sway and Hyprland.

## The ones used most

| Message | What it does |
|---|---|
| `tonish msg launcher toggle` | opens or closes the [launcher](widgets/launcher.md) |
| `tonish msg settings toggle` | opens or closes the settings |
| `tonish msg power toggle` | opens or closes the [power menu](widgets/power.md) |
| `tonish msg notifications dnd` | turns [Do not disturb](widgets/notifications.md) on or off |
| `tonish msg bar toggle` | hides or shows the bar |
| `tonish msg brightness up` | turns the [brightness](widgets/brightness.md) up; `down` turns it down |
| `tonish msg player play-pause` | pauses or plays; `next` and `previous` change the song |
| `tonish msg powermode next` | switches the [power mode](widgets/powermode.md) |
| `tonish msg gamemode toggle` | turns the [game mode](widgets/gamemode.md) on or off |
| `tonish msg quit` | ends tonish |

`toggle` works for every widget with a panel but the network, such as `tonish msg clock toggle`, whether it is on the bar or not.

For a script, a name alone prints what the widget on your bar shows: `tonish msg battery` prints `79% 3:42 left`.

[Messages and command line](../reference/messages.md) lists them all.
