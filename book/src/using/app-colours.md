# Colours for your apps

tonish can give your other apps the colours of its scheme, and keep them in step when you change it or go from dark to light.

Every app is off at first. To switch one on, open the settings under **Look → Colours → App Colours**, or name it in the [settings file](settings.md#the-settings-file):

```lua
return { theme = { apps = { gtk = true, kitty = true } } }
```

tonish writes the colours into a file of its own and adds one line to the app's own configuration, in most apps. It finds an app by its folder, such as `~/.config/kitty`. If that is missing, start the app once, or make the folder.

| App | What to know |
|---|---|
| GTK | Also sets the desktop's light or dark, which browsers, Zed and Code follow. Apps change as they start. |
| Qt | Needs qt5ct or qt6ct. Apps change as they start. |
| Hyprland | Colours the borders, the background and the shadows. |
| kitty | Takes tonish's font too, if it is monospaced. A theme picked with `kitty +kitten themes` is taken out. |
| btop, cava, yazi | Nothing to do. |
| Neovim | Pick it yourself: `:colorscheme tonish`. |
| lazygit | Changes as it starts. |
| Vesktop | Close it before you switch this on. |
| Zed | Pick the themes yourself, as below. |
| Code | Code - OSS and VSCodium only. Pick the themes yourself, as below. |
| Zen | Its theme must be "System theme — auto". A new scheme shows as it starts. |
| Spicetify | Must have been applied once, with a theme that has colours. Restart Spotify once after you switch this on. |
| LibreOffice | Changes only while it is closed. The page keeps its colours. |
| Luciole | Writes over your `colors.toml`. |

## Zed and Code

In Zed's `settings.json`:

```json
"theme": {
    "mode": "system",
    "dark": "tonish Dark",
    "light": "tonish Light"
}
```

In Code's `settings.json`:

```json
"window.autoDetectColorScheme": true,
"workbench.preferredDarkColorTheme": "tonish Dark",
"workbench.preferredLightColorTheme": "tonish Light"
```

Both have "tonish Modern" themes too, without lines between the parts of the window.

## Switching one off

tonish takes its files and lines out again, and the app goes back to its own colours. A theme you had before isn't picked again, so pick it yourself, in Neovim, Zed and Code too. A `colors.toml` of yours that Luciole had is gone.

## If an app doesn't follow

Close Vesktop and LibreOffice first, then write all the colours again:

```sh
tonish msg colours apply
```

It prints the apps that are on. [The log](troubleshooting.md#the-log), at `debug`, says why most were left out.
