# First steps

After the first start there is a bar at the top of every monitor, with your system's logo on it and the clock. Everything else is there to be added.

| Do this | To |
|---|---|
| Click a widget | open its panel |
| Rest the pointer on it | see more about it |
| Scroll over it | change it, such as the volume |
| Right-click the bar | open the settings |

## Panels

A panel closes when you click elsewhere, press Escape, click its widget again, or move the pointer away for a second.

To keep a panel open, take it by the short bar at its top and pull it off. It then stays where you leave it. Let go of it at an edge of the monitor, and it is pinned there. Its × or its pin closes it.

## Add your first widgets

1. Right-click the bar.
2. Go to **Shell → Bar → Widgets**.
3. Drag widgets from the list to the left, the middle or the right of the bar.

[Widgets](widgets.md) says what each one does. Good ones to start with are the [launcher](widgets/launcher.md), the [sound](widgets/sound.md), the [network](widgets/network.md) and the [power menu](widgets/power.md).

## Find a setting

Press Ctrl+F in the settings and type what you look for, such as `font` or `wifi`. Every change shows at once. The arrow that appears beside a setting you changed takes the change back.

## The figures in the corner

The small figures in a corner of the monitor show how fast tonish draws. To hide them until tonish starts again, run `tonish msg hud`. To hide them for good, put this in the [settings file](settings.md#the-settings-file):

```lua
hud = { show = false },
```

Next: [Make it yours](settings.md).
