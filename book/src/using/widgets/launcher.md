# Launcher

Finds and starts things. Click the magnifying glass, or [give it a key](../keys.md), and type.

| Type | To |
|---|---|
| `fire` | start an app, or go to its open window (windows on Hyprland only) |
| `12*7,5` | work out a sum; Enter copies the result |
| `!htop` | run a command; Shift+Enter runs it in a terminal |
| `:theme light` | control tonish itself |

Enter takes the row chosen, Tab and the arrows move to another, and Escape closes it. Ctrl+F completes what you typed.

The apps you use most come first among those that match equally well.

After a `:`, the list shows every command. `:set bar.thickness 30` changes almost any setting, `:scheme Nord` the colours, and `:bar hide` does what `tonish msg bar hide` does.

Copying a result needs wl-clipboard.

Its settings are under **Widgets → Desktop → Launcher**, and in the file under [`launcher`](../../reference/settings.md#launcher).
