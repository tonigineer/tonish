# App colours

tonish can colour your other apps in its [colour scheme](settings.md#the-colours): GTK and Qt apps, Hyprland's borders, background and shadows, the terminal programs kitty, btop, cava, yazi, Neovim and lazygit, and Vesktop, Zed, Code, Zen, Spicetify, LibreOffice and Luciole. For each app you switch on, it writes the scheme's colours where the app reads them, for most apps in a file of tonish's own, points the app's own config at them once, and has a running app read them again. From then on the app follows every change of the scheme, of your [overrides](settings.md#the-colours) of its colours and of the side tonish shows, and kitty and Vesktop follow [`font.family`](settings.md#the-settings) too. Switched off, an app loses them again.

Every app is off as shipped, and tonish changes nothing of an app's until you switch it on.

## Switching an app on

Each app has a switch in [`theme.apps`](settings.md#the-settings), `true` or `false`:

```lua
return { theme = { apps = { gtk = true, kitty = true } } }
```

In the settings, the switches are in the App Colours area, second in the sidebar, in three groups: Desktop holds GTK, Qt and Hyprland, Terminal holds kitty, btop, cava, yazi, Neovim and lazygit, and Programs holds Vesktop, Zed, Code, Zen, Spicetify, LibreOffice and Luciole. Each row says what tonish writes for its app.

tonish writes the colours of every app that is on, and [takes them back](#switching-an-app-off) from every app that is off, as it starts, at every change of the scheme's colours or of the side it shows, at every change of `font.family`, and when you switch an app on or off. It works on a thread of its own, so the bar never waits for it, and the [log](logging.md) names the apps it wrote and those it took back. A file that already holds what tonish would write isn't written again, so that an app that watches its files, and dotfiles you keep under git, see no change.

tonish colours only the apps it finds. An app whose folder isn't in your config folder, `~/.config` unless `XDG_CONFIG_HOME` names another, is left out, such as kitty without `~/.config/kitty`, and tonish makes no folder for it. Zen's folder is `~/.zen` or `~/.config/zen`, and Code's `~/.vscode-oss`.

## What tonish changes

Most apps get a file of tonish's own, which tonish writes over at every change, and one change to their own config, such as a line that includes tonish's file, which tonish makes at a write where the config lacks it. lazygit, Spicetify and LibreOffice hold the colours in files of their own, which tonish writes into, and Neovim, Zed, Code and Luciole get theirs without a change to their config, as the table below says. Every other line of the app's config stays as it was, byte for byte. Where a file is a symbolic link, as into a folder of dotfiles, tonish writes the file it points to and keeps the link. A file keeps its permissions, and is written whole: tonish writes the new text beside it, with `.tonish-new` after its name and never more permissions than the file has, and renames that over it, so that an app never reads half a file.

The paths are in your config folder, but for Code's and Zen's:

| App | tonish's own file | The change to the app's config | When the app shows a change |
|---|---|---|---|
| GTK | `gtk-3.0/tonish.css` and `gtk-4.0/tonish.css`, for each version that has its folder | `@import url("tonish.css");` at the end of that folder's `gtk.css`, which tonish makes where it is missing | As each app starts |
| Qt | `qt5ct/colors/tonish.conf` and `qt6ct/colors/tonish.conf`, for each of qt5ct and qt6ct that has its folder | `color_scheme_path` set to that file, and `custom_palette=true`, in the `[Appearance]` of `qt5ct.conf` or `qt6ct.conf`; a config the tool hasn't written yet is left for it to write | As each app starts |
| Hyprland | `hypr/tonish.lua` where `hypr/hyprland.lua` is there, else `hypr/tonish.conf` | `require("tonish").apply_theme()` at the end of `hyprland.lua`, unless a Lua file in `hypr/` or in a folder in it requires `tonish` already; for a classic config, `source = ~/.config/hypr/tonish.conf` at the end of `hyprland.conf`, unless a line there sources it already | At once: Hyprland reads its config again as tonish's file changes, and where it wouldn't, as with `misc:disable_autoreload` set, tonish asks it to reload; see [Hyprland](#hyprland) |
| kitty | `kitty/themes/tonish.conf` | `include themes/tonish.conf` at the end of `kitty.conf`, which tonish makes where it is missing, and the theme `kitty +kitten themes` wrote, between `# BEGIN_KITTY_THEME` and `# END_KITTY_THEME`, taken out, since it would win over tonish's | At once: tonish sends every kitty SIGUSR1 |
| btop | `btop/themes/tonish.theme` | `color_theme = "tonish"` in `btop.conf`; a config btop hasn't written yet is left for it to write | At once: tonish sends every btop SIGUSR2 |
| cava | `cava/themes/tonish` | `theme = "tonish"` in the `[color]` of cava's `config`; a missing config is left so | At once: tonish sends every cava SIGUSR1, but for one that reads its config from stdin, as a bar's visualiser does, which keeps the colours it started with |
| yazi | the flavour `yazi/flavors/tonish.yazi`, its `flavor.toml`, and `tmtheme.xml` for the code it previews | `dark = "tonish"` and `light = "tonish"` in the `[flavor]` of `theme.toml`, which tonish makes where it is missing | At once from yazi 26.5.6, which `ya emit-to 0 app:theme` reaches; an older yazi as it starts |
| Neovim | the colour scheme `nvim/colors/tonish.lua` | none: you pick it with `:colorscheme tonish` | At once in every Neovim that shows it: tonish asks each to load it again |
| lazygit | none, since lazygit reads no other file | the `theme` under `gui` in `config.yml`, which tonish writes over at every change; a missing config is left so | As lazygit starts |
| Vesktop | `vesktop/themes/tonish.theme.css` | `tonish.theme.css` first in the `enabledThemes` of `settings/settings.json`, made only while Vesktop is closed | At once, as Vesktop watches its themes |
| Zed | `zed/themes/tonish.json` | none: you name tonish's themes in Zed's `settings.json` | At once, as Zed watches its themes |
| Code | the extension `tonish.tonish` in `~/.vscode-oss/extensions`, with its four themes, which Code's own command line installs | none: you name tonish's themes in Code's `settings.json` | At once, as Code watches the theme it shows |
| Zen | `tonish-userChrome.css` and `tonish-userContent.css`, in each profile's `chrome` folder | an `@import` of each on the first line of `userChrome.css` and `userContent.css`, which tonish makes where they are missing, and `toolkit.legacyUserProfileCustomizations.stylesheets` set to true in the profile's `user.js`, where neither it nor `prefs.js` sets it already | Light and dark at once; a new scheme as Zen starts |
| Spicetify | `spicetify/Extensions/tonish.js`, an extension that has Spotify read its colours again | the section `[tonish]` in the current theme's `color.ini`, which tonish writes over at every change; `color_scheme = tonish` in the `[Setting]` of `config-xpui.ini`, and `tonish.js` at the end of its `extensions` | At once in a Spotify that runs tonish's extension, which it does from its first start after tonish applied Spicetify |
| LibreOffice | none, since LibreOffice reads its colour schemes only from its own settings | the colour scheme tonish in `libreoffice/4/user/registrymodifications.xcu`, which tonish writes over at every change, selected as `CurrentColorScheme`, and `LibreOfficeTheme` on, all only while LibreOffice is closed; a file LibreOffice hasn't made yet is left for it to make | As LibreOffice starts |
| Luciole | `luciole/colors.toml`, written over one of yours, since Luciole reads its colours from no other file | none: Luciole reads the file by its name | At once, as Luciole watches its folder |

tonish asks a running app to read its colours again only where something of the app's changed, and not where the app reads them again by itself, as Hyprland does; an app that isn't running takes them as it starts. Colours of your own win over tonish's where they come after the include or the import of tonish's file, in `kitty.conf`, `gtk.css`, `userChrome.css` or `userContent.css`, and anywhere in yazi's `theme.toml`.

### GTK and the desktop's light or dark

GTK's switch also sets your desktop's light or dark preference, `color-scheme` in `org.gnome.desktop.interface`, to the side tonish shows, through `gsettings`, wherever it holds another. GTK 4 apps follow it, and so do the apps that ask the settings portal for it, such as Zen, Chromium and Electron's apps, at once, and Zed and Code with the settings below. It is the preference [`theme.mode`](settings.md#the-colours) follows as `Mode.Auto`: then tonish already shows the side the desktop prefers, and a desktop that prefers neither is set to prefer dark, the side tonish shows for it. With `Mode.Light` or `Mode.Dark`, the desktop follows tonish. Without `gsettings`, the preference stays as it is.

### Hyprland

`tonish.lua` is a module with three parts: `apply_theme()`, which sets the colours of the windows' borders, the groups, the background and the shadow, as `tonish.conf` does; `palette`, every colour of the scheme by its role, as bare hex such as `"98a0b3"`; and `mode`, `"light"` or `"dark"`, the side tonish shows. A config of your own that takes the palette, as in `local palette = require("tonish").palette`, gets no `apply_theme()` line, so that it can colour the borders itself. Where Hyprland has both a Lua and a classic config, it reads the Lua one, and tonish writes for that.

Hyprland reads its config again by itself as soon as a file it read changes, `tonish.lua` and `tonish.conf` among them, so tonish asks it for no reload of its own, which would have Hyprland read the config, and run everything it runs as it loads, twice. tonish asks for one where Hyprland wouldn't read the change by itself: with `misc:disable_autoreload` set, for a new `tonish.lua` or `tonish.conf` that your config takes in already, such as through a `pcall` that found it missing, since Hyprland never read it, and at `tonish msg colours apply` where it changed nothing. After Hyprland's reload, by itself or at tonish's asking, the [game mode](settings.md#the-game-mode) sets its looks over it again while it is on.

### kitty

Where fontconfig picks a monospaced font for `font.family`, tonish's file sets kitty's font to that family too, with bold and italic following it. kitty takes only a monospaced font and would fall back on one of its own for another, so with a family such as the shipped `sans-serif`, kitty keeps its own font, the one its `kitty.conf` names or its default. It keeps it too for a family with a control character in it, such as a line's end, which would start a setting of its own in kitty's file.

kitty reads the system's `kitty.conf`, such as `/etc/xdg/kitty/kitty.conf` in `XDG_CONFIG_DIRS`, only while you have none. Where the system has one and you don't, tonish makes no `kitty.conf` for you, which would hide the system's, and the log warns about it once while it lasts. Copy the system's file to `~/.config/kitty/kitty.conf`, and tonish adds its include there at its next write.

### yazi and lazygit

tonish edits yazi's `theme.toml` and lazygit's `config.yml` by their lines, so that their comments and their layout stay. What it can't edit that way it leaves as it is, with a warning in the log: a flavour set before the first table of `theme.toml`, as `flavor = { dark = "…" }` or `flavor.dark = "…"`, and lazygit's `gui` or `theme` written on one line, in YAML's flow form. Write them as a `[flavor]` table and as blocks, as lazygit writes its config, and tonish edits them.

### Neovim

`tonish.lua` is the colour scheme tonish in the side tonish shows: it sets Neovim's `background` to `dark` or `light` as it loads, so that the one scheme you pick follows tonish's light and dark. Its windows, menus and messages take the scheme's surfaces and accents, and the code its terminal colours, as base16 schemes do, each [made darker or lighter](#how-the-colours-are-made) where it would be too faint to read on the background; the warnings take the terminal's yellow. Neovim's own terminal keeps the scheme's terminal colours as they are. tonish writes over the file at every change, so set colours of your own in an autocommand on `ColorScheme` for the pattern `tonish`.

tonish reaches every running Neovim through its server's socket, which Neovim makes in `$XDG_RUNTIME_DIR` as `nvim.<pid>.<n>`, and has each that shows the scheme load it again, through `nvim --server … --remote-expr`. A Neovim that doesn't answer within two seconds, as one waiting at a prompt, is passed over. A Neovim started with `NVIM_APPNAME` reads its config from another folder, and tonish leaves it out.

### Vesktop

tonish's theme keeps Discord's own look, in the side of the scheme tonish shows, whichever of Discord's themes you pick: it sets the colours Discord's themes set, its backgrounds, lines, text, accent and statuses, with what Discord shows in yellow, such as a warning or idle, in the terminal's yellow, and what it shows in green, such as online, in the terminal's green, each [made readable](#how-the-colours-are-made) as text. Discord's high-contrast mode and a profile's own theme keep their colours. Its text is in `font.family`, with Noto Sans and sans-serif after it, as Discord's own fonts end, for the characters the family lacks. Set colours of your own in a theme that comes after tonish's in Vencord's list. Vesktop reads its settings as it starts and writes them all back at its next change of them, so tonish enables the theme only while no Vesktop runs: where one runs as tonish writes, the log says so, and the theme is enabled at the next write after Vesktop has closed, such as `tonish msg colours apply`. Once enabled, the theme changes in a running Vesktop at once. A `settings.json` Vesktop hasn't made yet is left for it to make. Noctalia's Discord themes, `noctalia.theme.css`, `noctalia-material.theme.css` and `discord-system24.css`, which style what tonish's does, are taken out of the list, and your other themes stay after tonish's, in their order.

### Zed

`tonish.json` holds six themes, tonish, tonish Transparent and tonish Modern, each as a dark and a light one, such as `tonish Dark` and `tonish Light`, each in its own side of the scheme whichever side tonish shows. Name a dark and a light one in Zed's `settings.json`, and Zed switches between them as the desktop's light or dark preference changes, which GTK's switch keeps on tonish's side:

```json
{
  "theme": {
    "mode": "system",
    "dark": "tonish Dark",
    "light": "tonish Light"
  }
}
```

tonish Transparent is for a compositor that blurs what is behind a window: its background is seven tenths opaque, the surfaces on it are clear, so that one tint shows through rather than several, and its popups are nine tenths opaque, to stay readable. tonish Modern gives every part of the window the editor's background, the tabs included, with no lines between the parts and a faint tint of the text for a hovered row; the popups keep their own colours and outlines, focus still shows, and the active tab shows by its brighter text, since Zed has no other colour for it. tonish leaves Zed's `settings.json` alone, since the choice of theme is yours, and writes `tonish.json` over at every change, so a change you make in it doesn't last. A change between light and dark alone leaves the file as it is, since Zed holds both sides once it has read it.

### Code

Code here is Code - OSS, which Arch packages as `code`, and VSCodium, which both keep their extensions in `~/.vscode-oss`. Microsoft's Visual Studio Code keeps its own in `~/.vscode`, and tonish leaves it out. tonish packs its themes as the extension `tonish.tonish`, writes it as `tonish/tonish.vsix` in your cache folder, `~/.cache` unless `XDG_CACHE_HOME` names another, and has Code's own command line, `code-oss`, else `codium`, install it from there, within a minute, and then deletes the file. That happens once, and again only where a new tonish brings a new version of the extension, or the extension's folder is gone. From then on, tonish writes the themes into the installed extension's folder at every change. It only reads Code's list of extensions, `extensions.json`, which Code writes itself; a list that isn't JSON is left alone, with a warning in the log.

The extension holds four themes: tonish Dark and tonish Light, and tonish Modern Dark and tonish Modern Light. tonish leaves Code's `settings.json` alone, since the choice of theme is yours. Name a dark and a light one there, and Code switches between them as the desktop's light or dark preference changes, which GTK's switch keeps on tonish's side:

```json
{
  "window.autoDetectColorScheme": true,
  "workbench.preferredDarkColorTheme": "tonish Dark",
  "workbench.preferredLightColorTheme": "tonish Light"
}
```

Code reads the theme it shows again as its file changes, but may switch to the other side after tonish has written, to a theme it read before, so tonish writes every theme file again a second after each write, with the same text. tonish Dark and tonish Light give the window's parts around the editor a step off its background, and the popups a step further, outlined, as tonish's own panels are. tonish Modern takes the look of Code's own Dark Modern and Light Modern in tonish's colours: every part of the window in the editor's background, with no lines between the parts, what is marked, such as the active tab's top line, the buttons and the badges, in the accent, a faint tint of the text for a hovered row, and the popups, inputs and dropdowns raised, with their outlines. Both kinds colour the code and the terminal alike, as kitty, Neovim and Zed do: the code in the terminal's colours, each [made darker or lighter](#how-the-colours-are-made) where it would be too faint to read on the editor's background, and the warnings and the files' changes in its yellow, green and red. Code has no transparent theme, as its main window is always opaque.

### Zen

tonish colours every profile in Zen's `profiles.ini` that Zen has started in, both Zen's own interface and its pages, such as a new tab; websites keep their own colours. Each of tonish's stylesheets holds both sides of the scheme, and Zen shows the one the desktop prefers and follows a change of it at once, which GTK's switch keeps on tonish's side. That works only while Zen's theme is its default, System theme — auto: any other theme holds Zen and the websites on its own side, and the log says so once, and again whenever the theme changes. Noctalia's imports in `userChrome.css` and `userContent.css` are taken out, since they would win over tonish's. Of a profile, tonish reads only `prefs.js`, `user.js` and the stylesheets, and nothing of what you browsed.

### Spicetify

tonish colours Spotify through the theme Spicetify shows, `current_theme` in `config-xpui.ini`, so that the theme's own look stays, in tonish's colours: it writes the section `[tonish]` into the theme's `color.ini`, in place of the one it has, or at the end, and picks it as `color_scheme`. A theme without a `color.ini`, or none, shows Spotify's own colours, and tonish leaves Spicetify as it is.

`spicetify refresh`, which tonish runs at every change, writes the colours into Spotify's own files, which Spotify reads only as it starts. tonish's extension, `tonish.js`, reads them again in a running Spotify, as it is shown and every two seconds while it is, so that the colours change without a restart. Only `spicetify apply` puts an extension into Spotify, so tonish runs it in place of the refresh where the extensions `config-xpui.ini` lists and Spotify's files differ, as after the switch goes on or off, or after a new tonish brings a new `tonish.js`. Where Spotify has updated itself since Spicetify's backup, which a refresh would fail on, tonish runs `spicetify backup apply`, as Spicetify asks you to then. None of them restarts Spotify, which runs the extension from its next start on. tonish gives a refresh 20 seconds, as Spicetify may first look online for a new version of itself, and an apply a minute, and ends one that takes longer. tonish never applies Spicetify for the first time: where it was never applied, or was restored, tonish only refreshes it.

### LibreOffice

tonish's colour scheme for LibreOffice sets its 27 application colours, those of its windows, menus, toolbars and dialogs; the page, its text and every other colour stay LibreOffice's automatic ones. tonish selects it and turns on `LibreOfficeTheme`, LibreOffice's own theme, without which LibreOffice draws its windows in the toolkit's colours, GTK's or Qt's. LibreOffice writes its whole settings file back from memory as it exits, which would undo an edit made while it runs, so tonish edits the file only while no LibreOffice runs: where one runs as tonish writes, the log says so, and the scheme is written at the next write after LibreOffice has closed, such as `tonish msg colours apply`. tonish edits the file by its lines, one setting to a line as LibreOffice writes it, so that every other byte stays.

### Luciole

Luciole reads its colours from `colors.toml` in its config folder, by that name alone, so tonish writes that file whole, over a `colors.toml` of your own or of another program's, which is gone once the switch is on. The file holds all 28 of Luciole's colours in three tables: `[colors]`, for Luciole's Automatic colour scheme, in the side tonish shows, and `[dark]` and `[light]`, for its Dark and Light, each in the scheme's side of that name, so that Luciole shows tonish's colours whichever of the three you pick. tonish changes nothing else of Luciole's. Luciole watches the folder that holds the file and reads it again as soon as it changes, so a running Luciole changes at once, and tonish has nothing to ask of it.

## Switching an app off

Switched off, an app loses tonish's colours: tonish takes the change it made out of the app's config, and then deletes its own files, only once the config no longer points at them, so that the app never reads an include of a file that is gone. What the change replaced, such as a theme you had picked before, isn't put back, and the app takes its own default. A value you set in place of tonish's since stays, such as another theme picked in `btop.conf`, another flavour in yazi's `theme.toml`, or another scheme picked in Spicetify or selected in LibreOffice, and so does every other line of the config. A running app reads its colours again, as after a write.

tonish takes back every app that is off as it starts and at every write, so that an app switched off while tonish wasn't running loses its colours too. Some apps differ:

- **GTK** sets the desktop's light or dark preference back to none, `default`, where GTK held tonish's colours, so that a desktop whose GTK never did keeps a preference of its own.
- **Qt** keeps `custom_palette=true` where you picked a scheme of your own since, which needs it.
- **Hyprland** keeps `tonish.lua` where a Lua file of your config requires it outside `pcall`, since Hyprland would stop at a `require` of a module that is gone. Both forms are taken back, whichever Hyprland reads, so that a config that moved from one to the other loses the first's too.
- **yazi**'s `tonish.yazi` folder goes only where nothing else is in it.
- **Neovim** and **Zed** lose tonish's file alone. A Neovim that shows the scheme keeps its colours until it picks another, and a config that still names tonish's scheme or themes finds none: pick another there.
- **lazygit** loses the theme under `gui` that opens with tonish's comment, and `gui:` too where the theme was all it held, since lazygit stops at a `gui` with nothing under it. A theme without that comment is yours, and stays.
- **Vesktop**'s list of themes changes only while Vesktop is closed, as when tonish enables its theme, and the theme's file stays while the list names it. Noctalia's themes aren't enabled again.
- **Code**'s command line uninstalls tonish's extension. Where a window shows one of tonish's themes, Code then falls back on its default dark theme and writes it into its settings, as it does whenever the theme it shows goes.
- **Zen**'s `user.js` keeps `toolkit.legacyUserProfileCustomizations.stylesheets`, which any stylesheet of your own needs too, and Noctalia's imports aren't put back.
- **Spicetify** shows its theme's first section, and tonish applies Spicetify again, so that Spotify loses the extension. The section goes from every theme's `color.ini`, from a theme you left while the switch was on too.
- **LibreOffice**'s settings change only while LibreOffice is closed, as when tonish writes them. `LibreOfficeTheme` goes back to its default with tonish's scheme, but stays on where you selected a scheme of your own in place of tonish's, which needs it; otherwise LibreOffice falls back on its automatic colours.
- **Luciole** loses `colors.toml` only where it opens with tonish's comment, and a running Luciole takes its own colours again at once. A `colors.toml` without that comment is yours, or another program's, and stays.

## Writing them again

`tonish msg colours apply` writes the colours into every app that is on, puts back each change to an app's config that was undone since, as after you edit the config by hand, and has every running app read its colours again. It takes back every app that is off too, and has one read its colours again only where something of tonish's was left. It prints the apps that are on, such as `gtk, kitty`, or `no app is on`; see [Messages](running.md#messages).

## How the colours are made

tonish makes every colour it writes from the scheme's palette, with your overrides over it, for both sides of the scheme, and names each by its role. The palette's own colours, such as `primary`, `surface` and `on_surface`, pass through as they are. tonish makes the others, under Material's names, such as `primary_container` and `surface_container_high`, by rules of its own, in OKLCH, where a step in lightness looks the same size in every hue: a container mixes its accent into the surface, the raised surfaces climb in steps toward the text, the outline stands out from the surface at 3:1, as WCAG 2 asks of a line, and every text colour tonish makes reads on its background at 4.5:1, as WCAG 2 asks of text. Most apps take the side tonish shows, where Zed and Code take each side in a theme of its own, Zen both in one stylesheet, and Luciole the side shown and both sides in one file.

Your [overrides](settings.md#the-colours), `theme.overrides`, each take the place of one of the palette's own colours on their side, before tonish makes any other from them:

| Override | The palette's colour it replaces |
|---|---|
| `accent` | `primary` |
| `second` | `tertiary` |
| `alert` | `secondary` |
| `bad` | `error` |
| `text` | `on_surface`, and the terminal's foreground |
| `surface` | `surface`, and the terminal's background |
| `raised` | `surface_container` |
| `shadow` | `shadow` |
| `outline` | `outline_variant` |

`good` replaces none of them, and no app takes it: success takes the terminal's green, as below. The palette's other colours stay its own, such as `on_primary`, the text on its primary colour, and the terminal's colours its file names: chosen for the palette's own colours, they may read poorly on yours.

The terminal's sixteen colours, with its foreground, background, cursor and selection, are the palette's own where its file names them, under `terminal`, but for a foreground and a background your text and surface override; see [The colours](settings.md#the-colours). tonish makes those it leaves out: black and white from the raised surface and the dimmer text, the six others at hues of tonish's own, in the primary colour's lightness, each bright colour a step lighter on a dark side and darker on a light one, and every one readable on the terminal's background. A terminal takes them as they are.

A scheme's terminal colours are chosen for its terminal's background, and some read badly as text on a window, as a pale yellow does on a light side. So each has a twin for text: the same colour where it reads on the surface at 4.5:1 already, and otherwise the colour made darker or lighter, in its own hue, until it does. The code in Neovim, Zed and Code takes the twins, and so do the editors' changes and the warnings that GTK, Vesktop and the editors show as text. Warning and success take the terminal's yellow and green, the colours desktops give them, rather than an accent, whose hue is whatever the scheme's is: as a fill, the colour itself, with text that reads on it, and as text, its twin.
