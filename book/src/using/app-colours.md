# App colours

tonish can colour your other apps in its [colour scheme](settings.md#the-colours): GTK and Qt apps, Hyprland's borders, the terminal programs kitty, btop, cava, yazi and lazygit, and Vesktop, Zed and Zen. For each app you switch on, it writes the scheme's colours into a file of its own, points the app's own config at that file once, and has a running app read it again. From then on the app follows every change of the scheme and of the side tonish shows, and kitty and Vesktop follow [`font.family`](settings.md#the-settings) too.

Every app is off as shipped, and tonish changes nothing of an app's until you switch it on.

## Switching an app on

Each app has a switch in [`theme.apps`](settings.md#the-settings), `true` or `false`:

```lua
return { theme = { apps = { gtk = true, kitty = true } } }
```

In the settings, the switches are in the App Colours area, second in the sidebar, in three groups: Desktop holds GTK, Qt and Hyprland, Terminal holds kitty, btop, cava, yazi and lazygit, and Programs holds Vesktop, Zed and Zen. Each row says what tonish writes for its app.

tonish writes the colours of every app that is on as it starts, at every change of the scheme's colours or of the side it shows, at every change of `font.family`, and when you switch another app on. It writes on a thread of its own, so the bar never waits for it, and the [log](logging.md) names the apps it wrote. A file that already holds what tonish would write isn't written again, so that an app that watches its files, and dotfiles you keep under git, see no change.

tonish colours only the apps it finds. An app whose folder isn't in your config folder, `~/.config` unless `XDG_CONFIG_HOME` names another, is left out, such as kitty without `~/.config/kitty`, and tonish makes no folder for it. Zen's folder is `~/.zen` or `~/.config/zen`.

Switched off, an app keeps the files tonish wrote and the change its config was given, which only stop changing. To undo them, switch the app off first, since tonish puts the change back at its next write while the app is on, then take the change out of the app's config and delete tonish's file.

## What tonish changes

Each app gets a file of tonish's own, which tonish writes over at every change, and one change to its own config, such as a line that includes tonish's file, which tonish makes at a write where the config lacks it, but for lazygit and Zed, as the table below says. Every other line of the app's config stays as it was, byte for byte. Where a file is a symbolic link, as into a folder of dotfiles, tonish writes the file it points to and keeps the link. A file keeps its permissions, and is written whole: tonish writes the new text beside it, with `.tonish-new` after its name and never more permissions than the file has, and renames that over it, so that an app never reads half a file.

The paths are in your config folder:

| App | tonish's own file | The change to the app's config | When the app shows a change |
|---|---|---|---|
| GTK | `gtk-3.0/tonish.css` and `gtk-4.0/tonish.css`, for each version that has its folder | `@import url("tonish.css");` at the end of that folder's `gtk.css`, which tonish makes where it is missing | As each app starts |
| Qt | `qt5ct/colors/tonish.conf` and `qt6ct/colors/tonish.conf`, for each of qt5ct and qt6ct that has its folder | `color_scheme_path` set to that file, and `custom_palette=true`, in the `[Appearance]` of `qt5ct.conf` or `qt6ct.conf`; a config the tool hasn't written yet is left for it to write | As each app starts |
| Hyprland | `hypr/tonish.lua` where `hypr/hyprland.lua` is there, else `hypr/tonish.conf` | `require("tonish").apply_theme()` at the end of `hyprland.lua`, unless a Lua file in `hypr/` or in a folder in it requires `tonish` already; for a classic config, `source = ~/.config/hypr/tonish.conf` at the end of `hyprland.conf`, unless a line there sources it already | At once: tonish asks Hyprland to reload |
| kitty | `kitty/themes/tonish.conf` | `include themes/tonish.conf` at the end of `kitty.conf`, which tonish makes where it is missing, and the theme `kitty +kitten themes` wrote, between `# BEGIN_KITTY_THEME` and `# END_KITTY_THEME`, taken out, since it would win over tonish's | At once: tonish sends every kitty SIGUSR1 |
| btop | `btop/themes/tonish.theme` | `color_theme = "tonish"` in `btop.conf`; a config btop hasn't written yet is left for it to write | At once: tonish sends every btop SIGUSR2 |
| cava | `cava/themes/tonish` | `theme = "tonish"` in the `[color]` of cava's `config`; a missing config is left so | At once: tonish sends every cava SIGUSR1, but for one that reads its config from stdin, as a bar's visualiser does, which keeps the colours it started with |
| yazi | the flavour `yazi/flavors/tonish.yazi`, its `flavor.toml`, and `tmtheme.xml` for the code it previews | `dark = "tonish"` and `light = "tonish"` in the `[flavor]` of `theme.toml`, which tonish makes where it is missing | At once from yazi 26.5.6, which `ya emit-to 0 app:theme` reaches; an older yazi as it starts |
| lazygit | none, since lazygit reads no other file | the `theme` under `gui` in `config.yml`, which tonish writes over at every change; a missing config is left so | As lazygit starts |
| Vesktop | `vesktop/themes/tonish.theme.css` | `tonish.theme.css` first in the `enabledThemes` of `settings/settings.json`, made only while Vesktop is closed | At once, as Vesktop watches its themes |
| Zed | `zed/themes/tonish.json` | none: you pick tonish's theme in Zed's theme selector | At once, as Zed watches its themes |
| Zen | `tonish-userChrome.css` and `tonish-userContent.css`, in each profile's `chrome` folder | an `@import` of each on the first line of `userChrome.css` and `userContent.css`, which tonish makes where they are missing, and `toolkit.legacyUserProfileCustomizations.stylesheets` set to true in the profile's `user.js`, where neither it nor `prefs.js` sets it already | Light and dark at once; a new scheme as Zen starts |

tonish asks a running app to read its colours again only where something of the app's changed, and an app that isn't running takes them as it starts. Colours of your own win over tonish's where they come after the include or the import of tonish's file, in `kitty.conf`, `gtk.css`, `userChrome.css` or `userContent.css`, and anywhere in yazi's `theme.toml`.

### GTK and the desktop's light or dark

GTK's switch also sets your desktop's light or dark preference, `color-scheme` in `org.gnome.desktop.interface`, to the side tonish shows, through `gsettings`, wherever it holds another. GTK 4 apps follow it, and so do the apps that ask the settings portal for it, such as Zen, Chromium and Electron's apps, at once. It is the preference [`theme.mode`](settings.md#the-colours) follows as `Mode.Auto`: then tonish already shows the side the desktop prefers, and a desktop that prefers neither is set to prefer dark, the side tonish shows for it. With `Mode.Light` or `Mode.Dark`, the desktop follows tonish. Without `gsettings`, the preference stays as it is.

### Hyprland

`tonish.lua` is a module with three parts: `apply_theme()`, which sets the borders' and the groups' colours; `palette`, every colour of the scheme by its role, as bare hex such as `"98a0b3"`; and `mode`, `"light"` or `"dark"`, the side tonish shows. A config of your own that takes the palette, as in `local palette = require("tonish").palette`, gets no `apply_theme()` line, so that it can colour the borders itself. Where Hyprland has both a Lua and a classic config, it reads the Lua one, and tonish writes for that. After Hyprland's reload, the [game mode](settings.md#the-game-mode) sets its looks over it again while it is on.

### kitty

Where fontconfig picks a monospaced font for `font.family`, tonish's file sets kitty's font to that family too, with bold and italic following it. kitty takes only a monospaced font and would fall back on one of its own for another, so with a family such as the shipped `sans-serif`, kitty keeps its own font, the one its `kitty.conf` names or its default. It keeps it too for a family with a control character in it, such as a line's end, which would start a setting of its own in kitty's file.

kitty reads the system's `kitty.conf`, such as `/etc/xdg/kitty/kitty.conf` in `XDG_CONFIG_DIRS`, only while you have none. Where the system has one and you don't, tonish makes no `kitty.conf` for you, which would hide the system's, and the log warns about it once while it lasts. Copy the system's file to `~/.config/kitty/kitty.conf`, and tonish adds its include there at its next write.

### yazi and lazygit

tonish edits yazi's `theme.toml` and lazygit's `config.yml` by their lines, so that their comments and their layout stay. What it can't edit that way it leaves as it is, with a warning in the log: a flavour set before the first table of `theme.toml`, as `flavor = { dark = "…" }` or `flavor.dark = "…"`, and lazygit's `gui` or `theme` written on one line, in YAML's flow form. Write them as a `[flavor]` table and as blocks, as lazygit writes its config, and tonish edits them.

### Vesktop

tonish's theme is [Midnight](https://github.com/refact0r/midnight-discord) in tonish's colours and in `font.family`, with Discord's own fonts after it for a family the machine lacks. Vesktop reads its settings as it starts and writes them all back at its next change of them, so tonish enables the theme only while no Vesktop runs: where one runs as tonish writes, the log says so, and the theme is enabled at the next write after Vesktop has closed, such as `tonish msg colours apply`. Once enabled, the theme changes in a running Vesktop at once. A `settings.json` Vesktop hasn't made yet is left for it to make. Noctalia's Discord themes, `noctalia.theme.css`, `noctalia-material.theme.css` and `discord-system24.css`, which style what tonish's does, are taken out of the list, and your other themes stay after tonish's, in their order.

### Zed

`tonish.json` holds two themes, tonish and tonish Transparent, both of the side tonish shows, so that the one you pick follows tonish's light and dark. tonish Transparent is for a compositor that blurs what is behind a window: its background is seven tenths opaque, the surfaces on it are clear, so that one tint shows through rather than several, and its popups are nine tenths opaque, to stay readable. tonish leaves Zed's `settings.json` alone, since the choice of theme is yours, and writes `tonish.json` over at every change, so a change you make in it doesn't last.

### Zen

tonish colours every profile in Zen's `profiles.ini` that Zen has started in, both Zen's own interface and its pages, such as a new tab; websites keep their own colours. Each of tonish's stylesheets holds both sides of the scheme, and Zen shows the one the desktop prefers and follows a change of it at once, which GTK's switch keeps on tonish's side. That works only while Zen's theme is its default, System theme — auto: any other theme holds Zen and the websites on its own side, and the log says so once, and again whenever the theme changes. Noctalia's imports in `userChrome.css` and `userContent.css` are taken out, since they would win over tonish's. Of a profile, tonish reads only `prefs.js`, `user.js` and the stylesheets, and nothing of what you browsed.

## Writing them again

`tonish msg colours apply` writes the colours into every app that is on, puts back each change to an app's config that was undone since, as after you edit the config by hand, and has every running app read its colours again. It prints the apps, such as `gtk, kitty`, or `no app is on`; see [Messages](running.md#messages).

## How the colours are made

The templates name the colours by Noctalia's roles: the palette's own, such as `primary`, `surface` and `on_surface`, the Material roles made from them, such as `primary_container` and `surface_container_high`, and the terminal's sixteen colours, with its foreground, background, cursor and selection. tonish makes them for both sides of the scheme, as Noctalia makes them from a palette, and most templates take the side tonish shows, where Zen's take both. It makes the terminal colours a [palette file](settings.md#the-colours) leaves out by rules of its own: black and white from the raised surface and the dimmer text, the six others at hues of tonish's own, at the saturation and lightness of the primary colour, each bright colour a step lighter on a dark side and darker on a light one, and every one readable on the terminal's background.

## Licences

The templates for GTK, Qt, Hyprland, kitty, btop and cava, and the way the roles are made, are adapted from Noctalia v5.7.0, under the MIT licence in `assets/app-colours/LICENSE-noctalia`. Vesktop's theme is Midnight, by refact0r, under the MIT licence in `assets/app-colours/LICENSE-midnight`. Each file tonish writes from them says where it comes from in its first lines.
