# Make it yours

Right-click the bar to open the settings. Every change shows at once, and nothing needs a restart.

| To change | Look under |
|---|---|
| Which widgets are on the bar, and where | Shell → Bar → Widgets |
| The colours, light or dark | Look → Colours → Scheme |
| The colours of [your other apps](app-colours.md) | Look → Colours → App Colours |
| The font, the text's size and the icons | Look → Appearance |
| How panels move | Look → Motion |
| The bar's size, and hiding it over a maximised window (on Hyprland) | Shell → Bar → Size & Position |
| How one widget looks and works | Widgets, then its group |

## The settings file

Prefer a file? It is `~/.config/tonish/config.luau`. tonish writes it on its first start, with a comment on every setting, and applies it each time you save. You only need to keep what you change:

```lua
return {
    bar = { thickness = 30 },
    theme = { scheme = "Nord" },
}
```

What you change in the window is kept apart from this file, and wins over it.

**A mistake in the file?** tonish keeps running with the last settings that worked, and [its log](troubleshooting.md#the-log) names the line or the setting.

**Start over?** Delete the file, and tonish writes a new one on its next start. To drop what you changed in the window too, delete `changes.luau` beside it.

[Every setting](../reference/settings.md) lists them all, with what each one takes.

## Each monitor its own

The file runs once for every monitor, so a setting can depend on which one it is:

```lua
return {
    bar = { thickness = if monitor.name == "DP-1" then 30 else 44 },
}
```

`monitor` also has a `width`, a `height` and a `scale`.

## Profiles

A profile is a set of the changes you made in the window, such as one for work and one for home. The button at the top of the settings' sidebar adds, renames and switches them, and `tonish msg profile Work` switches from a key or a script. The file can depend on `profile` as it does on `monitor`.

## Completion in your editor

tonish writes the settings' types to `tonish.d.luau` beside the file. Give that file to luau-lsp as a definitions file, and your editor completes the settings and marks a misspelt one.

## Your own colour schemes

Put a palette in Noctalia's format into `~/.config/tonish/palettes` and restart tonish. Its name then shows among the schemes. With skwd-wall, the scheme `skwd-wall` takes its colours from your wallpaper.
