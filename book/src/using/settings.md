# Settings

tonish reads its settings from `$XDG_CONFIG_HOME/tonish/config.luau`, which is `~/.config/tonish/config.luau` unless `XDG_CONFIG_HOME` is set to an absolute path. The file is a script in [Luau](https://luau.org), a small language derived from Lua, that returns a table of settings: each setting is a name and a value, such as `thickness = 44`, in the table of its section, such as `bar = { ... }`. On its first start, tonish writes that file with the default settings and a comment on each one:

```lua
{{#include ../../../assets/default-config.luau}}
```

To get the defaults back, delete the file; tonish writes it again on its next start. If it can't write the file at all, for example because your home is read-only, or if neither `XDG_CONFIG_HOME` nor `HOME` is set, it starts with the built-in settings, which are the same, and logs a warning.

A setting you leave out takes its default, so a file can return only what you change, at any depth:

```lua
return { bar = { thickness = 30 }, animation = { popout = { damping = 0.3 } } }
```

Two kinds of table are single settings rather than sections, and replace the default whole: a `radius` table, in which a corner left out is square rather than its default, and a list, such as `widgets.right`, which holds only what you list.

## Settings for each monitor

The file runs once for every monitor, and what it returns applies to that monitor. The table `monitor` describes it:

| Field | Value |
|---|---|
| `monitor.name` | The name the compositor gives the monitor, such as `"DP-1"`, or `nil` on a compositor that names none. |
| `monitor.width`, `monitor.height` | The monitor's size in tonish's pixels, as every size in the file: logical pixels divided by [`scale`](#the-settings), so that at a scale of 2 a monitor 1920 logical pixels wide is 960 wide. In the line that sets `scale` itself, they are logical pixels. |
| `monitor.scale` | The monitor's scale, a whole number: a monitor at 1.5 has 2. Panels are drawn at 1.5 all the same where the compositor offers fractional scaling. |

A setting can follow them, such as a bar 300 pixels short of either end of every monitor, or a thinner bar on one monitor:

```lua
return {
    bar = {
        length = monitor.width - 600,
        thickness = if monitor.name == "DP-1" then 30 else 44,
    },
}
```

It runs in the active [profile](#profiles) too, whose name is `profile`, so that a setting can follow that as well.

At its start, before it knows any monitor, tonish runs the file once to check it, for a monitor 1920 by 1080 pixels at scale 1 with `name` set to `nil`, in the profile `"Default"`, so the file has to run for that one too. tonish reads the monitors when they appear, and doesn't run the file again when a monitor's mode or scale changes; restart it then.

The file runs in a sandbox, with Luau's standard libraries such as `math` and `string`, but nothing that reads or writes files, and with its globals read-only. It has 500 ms and 64 MiB of memory for each run.

## Completion in your editor

tonish writes `tonish.d.luau` beside `config.luau`, with the types of the settings, `monitor`, `profile` and the constants such as `Orientation`. It writes the file on every start where it differs, so that it matches the tonish that runs; changes you make to it don't last. Load it in [luau-lsp](https://github.com/JohnnyMorganz/luau-lsp), and your editor completes the settings and their values, and marks a misspelt constant such as `Orientation.Vertcal`, in a table annotated with the type `Settings`, as the shipped file's is:

```lua
local settings: Settings = {
    bar = { orientation = Orientation.Vertical },
}

return settings
```

In Zed, add the file to luau-lsp's definitions, with its full path, in the settings of Zed or of the folder:

```json
{
  "lsp": {
    "luau-lsp": {
      "settings": {
        "definitions": ["/home/you/.config/tonish/tonish.d.luau"]
      }
    }
  }
}
```

In VS Code, with the [Luau Language Server](https://marketplace.visualstudio.com/items?itemName=JohnnyMorganz.luau-lsp) extension, add it to the definition files in your settings or the folder's `.vscode/settings.json`, and turn off what the extension does for Roblox:

```json
{
  "luau-lsp.types.definitionFiles": {
    "@tonish": "/home/you/.config/tonish/tonish.d.luau"
  },
  "luau-lsp.platform.type": "standard",
  "luau-lsp.sourcemap.enabled": false
}
```

On the command line, luau-lsp checks the file the same way:

```sh
luau-lsp analyze --platform standard --definitions @tonish="$HOME/.config/tonish/tonish.d.luau" ~/.config/tonish/config.luau
```

tonish itself doesn't check the types. A table without the annotation works the same, and a misspelt setting or constant is an error when tonish runs the file either way.

## The settings

Three settings stand above the sections and apply to the whole shell:

| Setting | Values | Default |
|---|---|---|
| `scale` | How large tonish draws everything, from 0.5 to 3, on top of the monitor's own scale: at 1.5, the bar, the panels, the frame, the figures in the corner and all their text are half as large again, and so is the room the bar keeps from windows. Every other size in the file is in tonish's pixels, which this sets, and so are `monitor.width` and `monitor.height`. | `1` |
| `border` | The width of the line around the bar, the frame, every panel, and what hangs from the bar or the monitor's edge: the [hovers](#hovers), the [notifications'](#the-notifications) column, the [layout's](#the-layout) tab and the sound's [indicator](#the-indicator), in pixels. `0` draws none. The line lies outside them and adds to their size, so that every size the settings give is the room inside it: a bar 22 pixels thick with a border of 4 keeps 22 for its widgets and is 26 deep with its line, and windows keep clear of the line too. Surfaces lie on whole pixels, so where a bar's thickness and its line come to half a pixel, the half goes from the bar's side against its edge. One width for all of them, so that the bar's line always runs on round what opens or hangs from it: no line runs between a panel and the bar, and the bar's line turns into the panel's where they meet, round its concave corners or at a sharp one. On a bar that curves out into its edge, the line keeps its width round the curve and runs out into the edge. No line runs along the monitor's own edges: not along a bar's side against its edge without a `gap`, nor at the ends of a bar that spans the monitor. | `0` |
| `border_color` | The colour of that line: `"scheme"` for the colour scheme's outline; another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, which follows the scheme as it changes; or one of its own, `"#rrggbb"`, or `"#rrggbbaa"` with its opacity. A colour with an opacity of its own shows darker where two lines lie over each other, as where a panel meets the bar. In the settings, Appearance › Lines › Colour. | `"scheme"` |

The rest come in thirty-six sections: `theme` for the [colours](#the-colours), `font` for the text, `bar` for the bar along the edge of the monitor, `panel` for every [panel](#panels) that opens from the bar, `shadow` for [the shadow](#the-shadow) under the bar, every panel and what hangs from the bar or the monitor's edge, `animation` for how panels move, `hud` for the [figures in the corner](running.md#the-figures-in-the-corner), `hover` for [what a widget shows under the pointer](#hovers), `frame` for a frame round the monitor, `corners` for the monitor's own corners, `settings` for how the [settings](#changing-settings-in-tonish) open, `controls` for how their controls look, `icons` for [the icons](#icons), `clock` for [the clock](#the-clock), `os` for [the OS](#the-os), `spacer` for [room on the bar](#the-bars-widgets), `widgets` for [which widgets the bar holds](#the-bars-widgets) and where, `net` for [the traffic](#the-traffic), `system` and `gpu` for [the system and the GPU](#the-system-and-the-gpu), `disks` for [the disks](#the-disks), `launcher` for [the launcher](#the-launcher), `sound` for [the sound](#the-sound), `video` for [the video](#the-video), `brightness` for [the brightness](#the-brightness), `network` for [the network](#the-network), `bluetooth` for [Bluetooth](#bluetooth), `power` for [the power menu](#the-power-menu), `powermode` for [the power mode](#the-power-mode), `nzxt` for [the NZXT cooler](#the-nzxt-cooler), `gamemode` for [the game mode](#the-game-mode), `tray` for [the tray](#the-tray), `updates` for [the updates](#the-updates), `notifications` for [the notifications](#the-notifications), `workspaces` for [the workspaces](#the-workspaces), and `layout` for [the layout](#the-layout).

| `theme` | Values | Default |
|---|---|---|
| `scheme` | The colours of the bar, every panel and the frame, by the scheme's name: `"Tonish"`, tonish's own; one of the nine tonish brings, `"Ayu"`, `"Catppuccin"`, `"Dracula"`, `"Eldritch"`, `"Gruvbox"`, `"Kanagawa"`, `"Nord"`, `"Rosé Pine"` or `"Tokyo Night"`; or a palette in Noctalia's format on this machine, by its file's name without `.json`: yours in `~/.config/noctalia/palettes`, where skwd-wall writes the wallpaper's, or Noctalia's community palettes, as Noctalia downloads them to `~/.cache/noctalia/community-palettes`. A name none of them has shows tonish's own. | `"Tonish"` |
| `mode` | Which side of the scheme shows: `Mode.Light`, `Mode.Dark`, or `Mode.Auto`, as your desktop prefers: its `color-scheme`, which the settings portal tells apps, and `gsettings get org.gnome.desktop.interface color-scheme` prints. | `Mode.Auto` |
| `palette` | Colours of your own, up to 12, each `"#rrggbb"` or `"#rrggbbaa"`, such as `{ "#d9665a", "#8fbf7f" }`, which the settings' [sheet of colours](#changing-settings-in-tonish) offers under Yours, and where it keeps a colour you mix, and takes it out again. Unlike a scheme's palette, they colour nothing themselves: picking one copies it into the setting. More than 12, or one that is no colour, is an error. | `{}` |
| `wallpaper` | The picture the settings' [pictures of the desktop](#the-wallpaper-in-the-pictures) show, a JPEG or a PNG, such as `"~/Pictures/wall.jpg"`: `~` is your home folder, and a path that starts at neither `/` nor `~` is from the settings file's folder. `""` shows the one your wallpaper program shows on the settings' monitor. | `""` |
| `apps` | Which of your other apps tonish writes the scheme's colours into and keeps in step with it, a switch each, `true` or `false`: `gtk`, `qt`, `hyprland`, `kitty`, `btop`, `cava`, `yazi`, `neovim`, `lazygit`, `vesktop`, `zed`, `code`, `zen`, `spicetify` and `libreoffice`, such as `apps = { gtk = true, kitty = true }`. [App colours](app-colours.md) says what tonish writes for each, what it changes in the app's own config, and what it takes back once the switch goes off. In the settings, the App Colours area. | every one `false` |

| `font` | Values | Default |
|---|---|---|
| `family` | The family of the text on the bar and on every panel, but for a widget whose [`look`](#a-widgets-own-look) has a family of its own, as the traffic's has as shipped, by the name fontconfig knows it by, such as `"Inter"`, or `"sans-serif"`, `"serif"` or `"monospace"`, which fontconfig picks a font for. `fc-list : family` lists the families there are. A family fontconfig has no font for shows its default font. | `"sans-serif"` |
| `size` | How large the text is, such as the clock's, in pixels, at least 1. The clock's and the traffic's panels, the hover under a widget and the settings grow with it, each as a whole; the settings within half and twice their size at 13. | `13` |
| `weight` | How heavy the text is, from 1 to 1000 as CSS numbers weights: 100 thin, 400 regular, 700 bold, 900 black. What describes a setting in the settings is set 200 lighter, down to 300, light, and as heavy as the text below that. fontconfig picks the family's nearest weight, a variable font's named instances among them, such as Adwaita Sans Light. | `400` |

| `bar` | Values | Default |
|---|---|---|
| `orientation` | `Orientation.Horizontal` puts the bar along the top of the monitor, `Orientation.Vertical` down the left. | `Orientation.Horizontal` |
| `thickness` | The bar's thickness in pixels, inside its line, at least 1. | `44` |
| `length` | The bar's length along its edge in pixels, inside its line, `0` or at least 1. `0` spans the whole monitor, and so does a length as long as the monitor along the bar, or longer, or within half a pixel of it: its width for a bar along the top, its height for one down a side, in the logical pixels its scale gives, and inside the frame where a `gap` keeps the bar inside it. A shorter bar sits in the middle of the edge, and becomes a panel longer than it while the panel is open, as [Panels](#panels) describes. Windows keep clear of the edge's whole length either way. A bar is never shorter than a twentieth of the monitor's length along it, 96 pixels on a monitor 1920 wide: a shorter length makes it that long. In the settings, Length runs from there to the monitor's length along the bar, which shows as Full, as `0` does, and sets `0`. | `0` |
| `gap` | How far the outside of the bar's line keeps from its edge, in pixels. Windows keep clear of the gap too. | `0` |
| `radius` | How round the bar's corners are inside its line, in pixels, which rounds them by its width more: a table of the corners `top_left`, `top_right`, `bottom_right` and `bottom_left`, such as `radius = { bottom_left = 12, bottom_right = 12 }`, in which a corner left out is square, or one number for every corner, such as `radius = 12`. More than half the thickness counts as half. | `0` |
| `inverse_radius` | Only for a bar shorter than the monitor, with a `gap` of 0: its corners at the edge curve out into the edge with this radius, in pixels. It goes up to the thickness less the radius of the far corners, so that the curve ends before the far corner's rounding begins, and the line curves round it, tighter by its width. `0` rounds those corners like the others. Such a bar runs on to the frame's side beside a panel in the corner, as [Panels](#panels) describes. | `0` |

| `panel` | Values | Default |
|---|---|---|
| `radius` | How round a panel's corners away from the bar are inside its line, in pixels, as for the bar. The corners at the bar follow `inverse_radius` instead. What a panel holds keeps its size, and its line lies outside it. | `14` |
| `inverse_radius` | A panel is part of the bar it opens from, and curves out of it at its corners there with this radius, in pixels. `0` meets the bar in a sharp corner. | `14` |
| `close_after` | How long a panel hanging from the bar stays once the pointer has gone from it and from the bar without a click, in seconds, from 0 to 10, where earlier versions of tonish took [milliseconds](#what-counts-as-broken); then it closes, as a click elsewhere closes it. `0` keeps it open until a click elsewhere. A panel pulled off the bar, or opened from a key, stays either way, and the [power menu](#the-power-menu) closes after its own `power.idle` instead. | `1` |

| `shadow` | Values | Default |
|---|---|---|
| `strength` | How dark [the shadow](#the-shadow) is at its darkest, as the opacity of its black, from 0 to 1. `0` draws none. | `0.35` |
| `softness` | How wide its edge fades, in pixels, from 0 to 32: across that width, centred on the edge of what casts it, half as dark there as at its darkest, which it is from half the width inside. `0` gives it a sharp edge. | `14` |
| `direction` | The way it falls, in degrees, from -180 to 180: `0` straight down, `90` to the right, `-90` to the left and `180` up. One way for everything that casts it, as one light would cast them. | `0` |
| `distance` | How far it falls that way, in pixels, from 0 to 16. | `4` |

| `animation` | Values | Default |
|---|---|---|
| `max_fps` | The most frames a second an animation draws, such as a panel as it opens and closes, and every surface while tonish [draws always](running.md), at least 0. `0` draws every frame the compositor offers, at the monitor's refresh rate. A lower number, such as `60` on a 165 Hz monitor, spares the GPU and the CPU, and the animation takes as long. | `0` |
| `popout` | How a panel grows out of the bar, as a spring: see below. | `{ stiffness = 170, damping = 0.69 }` |
| `fold` | How a panel folds back into the bar. | `{ stiffness = 170, damping = 0.69 }` |
| `drag` | How a panel follows the pointer while you hold its grip. | `{ stiffness = 300, damping = 0.58 }` |
| `detaching` | Pulling a panel off the bar by its grip: see below. | |
| `attaching` | How a panel docks when you let it go while a neck joins it to the bar, as a spring, and `kick`, how hard the bar's edge springs back as it arrives, in pixels a second. A neck reaching out to a panel again pulls the edge out toward it with 0.4 of that. | `{ stiffness = 300, damping = 0.58, kick = 200 }` |
| `wobble` | How much a panel squashes and stretches as it moves, sags as it lands and shakes as it breaks off and docks, `amount`, from `0`, not at all, and how it wobbles once it stops, as a spring. | `{ amount = 1, stiffness = 420, damping = 0.32 }` |
| `ripples` | The waves on the bar's edge where a panel leaves or joins it: `height`, how high they rise in pixels, and `duration`, how many seconds they run where a panel breaks off, 0.55 of that where it docks or folds away; and how the bar's edge rings when kicked, as a spring. | `{ height = 17, duration = 1.1, stiffness = 420, damping = 0.32 }` |

Most motions are springs, set by two numbers. `stiffness`, at least 1, sets how fast the motion is: higher is quicker. `damping`, at least 0.05, sets how it comes to rest: `1` without overshooting, lower overshoots and wobbles for longer. The shipped motions are those of [Vitreus](https://github.com/natepayn3/Vitreus), a shell for pleamar: its panels drop out of the bar on its `drip` spring and follow the pointer on its `desk_sp`, and they and the bar's edge wobble on its `splash`.

The [settings](#changing-settings-in-tonish) set all of these but `max_fps` at once with their presets, Snappy, Calm, Default and Jelly, which they write to `changes.luau` value by value.

While [the game mode](#the-game-mode) is on, [`gamemode.animations`](#the-settings) can play these springs faster or not at all.

| `animation.detaching` | Values | Default |
|---|---|---|
| `distance` | How far out, in pixels, the neck between the panel and the bar breaks, at least 20. | `50` |
| `pull` | How much the bar holds the panel back while the neck holds, from `0`, not at all, to `0.9`. | `0` |
| `thickness` | How thick the neck is, and how far the bar swells toward the panel: `1` as shipped, `2` twice as much. | `1` |
| `kick` | How hard the bar's edge springs back as the neck breaks, in pixels a second. | `280` |

| `hud` | Values | Default |
|---|---|---|
| `show` | `true` shows the [figures in the corner](running.md#the-figures-in-the-corner) on the monitor, `false` hides them. `tonish msg hud` hides or shows them on every monitor until the next save that changes `show`. | `true` |

| `hover` | Values | Default |
|---|---|---|
| `delay` | How long the pointer rests on a widget before its [hover](#hovers) shows, in seconds, from 0 to 3, where earlier versions of tonish took [milliseconds](#what-counts-as-broken). | `0.5` |
| `form` | The form every widget's hover takes, but for a widget whose [look](#a-widgets-own-look) sets its own: `HoverForm.Line`, its figures on one line, each by its name; `HoverForm.Card`, a heading that names the thing, with a few rows of a label and a value under it; or `HoverForm.Pictures`, the card with pictures where they say more than a number, such as meters, the last minute and the month. Its old names are still read: `detail`, `"simple"` as `HoverForm.Line` and `"detailed"` as `HoverForm.Card`, and before it `layout`, `"row"` and `"column"` as those; where a file sets more than one, `form` wins, then `detail`. | `HoverForm.Card` |
| `style` | How the badge it shows on looks: `HoverStyle.Drop`, in the bar's colour, swelling out of the bar as a panel does; `HoverStyle.Underlined`, in the bar's colour, sliding out from behind the bar with a line in the colour of its lead figure along its far side; or `HoverStyle.Outlined`, sliding out with a line round it. | `HoverStyle.Drop` |
| `size` | Its text, as a share of the `font` settings' size, from 0.6 to 1.5. | `0.9` |
| `radius` | How round the badge's far corners are, in pixels, from 0 to 24, and at most half as round as the badge is deep. | `10` |
| `inverse_radius` | How round the concave corners are where the badge curves out of the bar, in pixels, from 0 to 24, and at most as round as the badge is deep, less its far corners. `0` meets the bar square. | `8` |
| `border` | The width of the line round an outlined badge, outside it, in pixels, from 0 to 3, or the bar's `border` where that is wider. `0` draws none. | `1` |
| `shadow` | How strong [the shadow](#the-shadow) under the badge is, in every style, as a share of `shadow.strength`, from 0, none, to 1. | `1` |
| `colors` | `true` draws each figure's mark and the columns of its last minute in the [colour scheme's](#the-colours) colours, `false` all in its text's. | `true` |

| `frame` | Values | Default |
|---|---|---|
| `width` | How wide the frame is along every edge of the monitor, in pixels, inside its line, which lies on the windows' side of it. Windows keep clear of it and its line. A bar without a `gap` takes the frame's place along its edge, and the frame's sides come out of it; with a gap, the bar sits inside the frame, the gap away from it. `0` leaves out the sides, and only the frame's curved corners show. [`corners`](#the-settings) rounds the monitor's own corners, outside the frame. | `0` |
| `inverse_radius` | How round the frame's inside corners are, inside its line, in pixels, where windows meet it, the line curving round them tighter by its width: where two of its sides meet, and where it meets a bar that spans the monitor. Beside a bar with a `gap`, the curves are at most half the gap. A shorter bar curves into the frame with the bar's own `inverse_radius`, as it curves into the monitor's edge without a frame. | `0` |
| `color` | The colour of the frame and its curves into the bar, as `"#rrggbb"`, or `"#rrggbbaa"` with its opacity, as CSS writes them. `"#111318"`, as shipped, takes the colour scheme's surface, the bar's, and follows the [scheme](#the-colours). | `"#111318"` |

With `width` and `inverse_radius` both at 0 there is no frame. With either set, the frame draws the bar's body too, so that the two curve into each other, and a `border` runs on round both without a break, on the windows' side of the frame.

| `corners` | Values | Default |
|---|---|---|
| `radius` | How round the monitor's own corners are, in pixels, over everything on it: the frame, the bar, and with `over_fullscreen` fullscreen windows too. `0` leaves them square. | `0` |
| `color` | What shows outside the curve, as `"#rrggbb"` or `"#rrggbbaa"`. | `"#000000"` |
| `over_fullscreen` | Whether the corners stay over a window that is fullscreen on the monitor, such as a game or a video. `false` leaves the whole picture to the window, as the frame and the bar always do: the compositor puts them under it, and Hyprland can then pass the window straight to the monitor, which anything of tonish's over it keeps it from. A maximised window keeps to the room the bar and the frame keep, and they stay beside it. | `false` |

| `settings` | Values | Default |
|---|---|---|
| `window` | How the [settings](#changing-settings-in-tonish) open: `SettingsWindow.Maximized`, maximised on the workspace you are on, which on Hyprland is below the bar, inside the outer gaps and with the window's border, and on sway, which has no maximise, a normal window; `SettingsWindow.Fullscreen`, filling the monitor, over the bar, and on Hyprland on a special workspace of their own, `special:tonish`, shown over the workspace you are on, where Escape closes them once nothing in them is open; or `SettingsWindow.Normal`, a window your compositor tiles or floats, as its rules say. | `SettingsWindow.Maximized` |

| `controls` | Values | Default |
|---|---|---|
| `slider` | How the settings' sliders look: one of eighteen families, `Look.Soft`, `Look.Bold`, `Look.Material`, `Look.Square`, `Look.Line`, `Look.Field`, `Look.Dots`, `Look.Labels`, `Look.Glow`, `Look.Hardware`, `Look.Outline`, `Look.Brutal`, `Look.Retro`, `Look.Terminal`, `Look.Neumorph`, `Look.Bars`, `Look.Capsule` or `Look.Minimal`. The same family for all three controls gives one design. | `Look.Soft` |
| `toggle` | How its toggles look, from the same families. | `Look.Soft` |
| `choice` | How its choices between a few values look, from the same families. | `Look.Soft` |

| `icons` | Values | Default |
|---|---|---|
| `set` | Who draws every icon tonish draws, on the bar, on the panels and on their buttons: `IconSet.Tonish`, tonish itself, or one of eight open sets, `IconSet.Pixelarticons`, `IconSet.Pepicons`, `IconSet.GameIcons`, `IconSet.FluentEmoji`, `IconSet.IconPark`, `IconSet.Solar`, `IconSet.Kameleon` or `IconSet.Plump`, which [Icons](#icons) describes. | `IconSet.Tonish` |
| `style` | How tonish's own icons look: `IconStyle.Thin`, `IconStyle.Line`, `IconStyle.Bold` or `IconStyle.Square`, lines of four weights, the last with square ends and corners; `IconStyle.Duotone` or `IconStyle.AccentDuotone`, a line over a fill in the icon's colour or in the colour scheme's accent; `IconStyle.Filled` or `IconStyle.Soft`, solid shapes with crisp or rounded corners; or `IconStyle.Glow`, a thin line over a halo in the accent. A set keeps its own drawing, but takes Glow's halo unless it keeps its own colours. | `IconStyle.Line` |
| `size` | The box the icons on the bar fit, in pixels, from 0 to 48. `0` makes it as large as the text, [`font.size`](#the-settings), and follows it. The OS's logo takes it too; the workspaces and the panels keep sizes of their own. | `0` |
| `color` | The colour of the icons on the bar at rest: `"text"`, the text's; `"dimmed"`, the text's but fainter; `"accent"`, `"second"` or `"alert"` from the [colour scheme](#the-colours); or one of your own as `"#rrggbb"`. Anything else is an error. The workspaces and the panels keep colours of their own. | `"text"` |
| `badge_corner` | The corner of its icon every [badge on an icon](#badges-on-the-icons) sits on: `BadgeCorner.BottomRight`, `BadgeCorner.BottomLeft`, `BadgeCorner.TopRight` or `BadgeCorner.TopLeft`. | `BadgeCorner.BottomRight` |
| `badge_style` | How a badge shows its colour: `BadgeStyle.Filled`, a disc in it with its symbol cut out in the bar's colour; `BadgeStyle.Outlined`, a line in it round the bar's colour, with its symbol in it; or `BadgeStyle.Symbol`, its symbol alone in it, as large as the disc. | `BadgeStyle.Filled` |
| `badge_roundness` | How round a badge's corners are, from 0, square, to 1, round, as a share of half its height, so that it keeps its shape at any size. The count of unseen notifications, a pill, follows it. | `1` |
| `badge_outline` | How thick the line round an outlined badge is, in pixels at `size`, from 0.5 to 3; it grows and shrinks with the icon, as `badge_border` does. | `1.2` |
| `badge_size` | How large a badge is across, as a share of its icon's box, from 0.3 to 0.7. | `0.5` |
| `badge_border` | How thick the ring of the bar's colour round each badge is, where the icon's lines stop short of it, in pixels at `size`, from 0 to 3; it grows and shrinks with the icon where a widget is scaled to its bar. `0` draws none, and the badge lies straight on its icon. | `1.3` |
| `badge_offset` | How far past its icon's corner a badge sits, along the bar and across it alike, in pixels at `size`, from -3 to 6; below 0, it moves onto the icon. | `0` |
| `badge_colors` | Each badge's colour, by what it means: see below. | |

| `icons.badge_colors` | Values | Default |
|---|---|---|
| `vpn` | The shield's on the network, while a VPN or Tailscale's exit node carries your traffic: `"scheme"` for the [colour scheme's](#the-colours) good colour; another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, which follows the scheme as it changes; or one of its own as `"#rrggbb"`. Anything else is an error. | `"#8fbf7f"` |
| `tailnet` | Tailscale's mark's on the network, while Tailscale is up; `"scheme"` is the scheme's second colour. | `"#7fc9c0"` |
| `device` | Each connected device's on Bluetooth's rune; `"scheme"` is the scheme's accent. | `"#7fa7d9"` |
| `news` | The dot's on the updates' box, while Arch's news has an item unread; `"scheme"` is the scheme's alert colour. | `"#d9b45a"` |
| `unseen` | The count's on the notifications' bell; `"scheme"` is the scheme's bad colour. | `"#d9665a"` |
| `power_under` | The bolt's on the GPU's card, while its power limit is under its default; `"scheme"` is the scheme's alert colour. | `"#e6c150"` |
| `power_over` | The bolt's while the limit is over its default; `"scheme"` is the scheme's bad colour. | `"#e0524f"` |
| `awake` | The cup's on the power symbol, while tonish [stays awake](#staying-awake); `"scheme"` is the scheme's alert colour. | `"#c99a6e"` |

The badges ship in tonish's own colours rather than the scheme's, since on a scheme whose colours lie near each other, the scheme's would make every badge alike.

| `clock` | Values | Default |
|---|---|---|
| `capsule` | `true` draws a [capsule](#the-bars-widgets) round the clock alone, shaped as `widgets.capsule` says. Every widget has this setting: `os`, `launcher`, `workspaces`, `layout`, `net`, `system`, `gpu`, `disks`, `sound`, `brightness`, `network`, `bluetooth`, `updates`, `notifications`, `tray`, `clock`, `power`, `powermode`, `nzxt` and `gamemode`. | `false` |
| `format` | What the clock shows on the bar: text with times in braces, each `{:` and a format as [strftime](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html) writes one and `}`. `"{:%H:%M}"` is `14:05`, `"{:%-I:%M %p}"` is `2:05 PM`, and `"{:%H:%M %a, %d. %b}"` is `14:05 Wed, 04. Nov`. With seconds, as in `"{:%H:%M:%S}"`, the clock changes every second rather than every minute. `{{` and `}}` stand for the braces themselves. | `"{:%H:%M}"` |
| `panel` | What [its panel](#the-clock) shows, as `format`: a line after each `\n`, the first large at its top beside the week, the second under it, and the others under them, above the month. | `"{:%H:%M}\n{:%A, %-d %B %Y}"` |
| `hover` | What the badge under the clock shows while the pointer rests on it, as `format`. `""` shows none. | `"{:%A, %-d %B %Y}"` |
| `holidays` | Whose public holidays the month in [its panel](#the-clock) marks, by their German names: `""`, none; `"de"`, Germany's; or `"de-"` and a state's code, Germany's and the state's own: `"de-bw"`, Baden-Württemberg; `"de-by"`, Bayern; `"de-be"`, Berlin; `"de-bb"`, Brandenburg; `"de-hb"`, Bremen; `"de-hh"`, Hamburg; `"de-he"`, Hessen; `"de-mv"`, Mecklenburg-Vorpommern; `"de-ni"`, Niedersachsen; `"de-nw"`, Nordrhein-Westfalen; `"de-rp"`, Rheinland-Pfalz; `"de-sl"`, Saarland; `"de-sn"`, Sachsen; `"de-st"`, Sachsen-Anhalt; `"de-sh"`, Schleswig-Holstein; or `"de-th"`, Thüringen. | `""` |
| `look` | The clock's own colour, scale, font, icons and hover, in a table of its own, below, each the shell's until it is set, as [A widget's own look](#a-widgets-own-look) describes. Every widget has this setting, as it has `capsule`. | |

| `clock.look` | Values | Default |
|---|---|---|
| `color` | On the bar, the colour of its icons and its text; on its hover and its panel, the colour in the accent's place. `"scheme"` keeps the shell's colours; another of the [colour scheme's](#the-colours) colours by its word, as [`net.colors.up`](#the-settings) takes them, follows the scheme as it changes; or one of its own as `"#rrggbb"`. Anything else is an error. | `"scheme"` |
| `scale` | How large its icons, its text and its room on the bar are, as a share of the shell's, from 0.5 to 2, as far as the bar has room across. Its hover and its panel keep their size. | `1` |
| `font` | Its text's `family` and `weight`, on the bar, its hover and its panel, as [`font`](#the-settings) takes them: `family = ""` and `weight = 0` keep the shell's. The weight is 0 or from 100 to 900, and shows in the settings once the family is its own. | `{ family = "", weight = 0 }` |
| `icons` | The `set` and the `style` its icons are drawn in, on the bar, its hover and its panel, as [`icons`](#the-settings) takes them: `IconSet.Shell` and `IconStyle.Shell` keep the shell's, and `icons.set` and `icons.style` take neither. | `{ set = IconSet.Shell, style = IconStyle.Shell }` |
| `hover` | The form of its [hover](#hovers), as [`hover.form`](#the-settings) takes them: `HoverForm.Shell` keeps the shell's, and `hover.form` doesn't take it. | `HoverForm.Shell` |

| `os` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `logo` | The icon [the OS](#the-os) shows, by its name in your icon theme, such as `"archlinux-logo"`. `""` shows the one your distribution names as `LOGO` in `/etc/os-release`. | `""` |
| `color` | The colours the logo and the marks on its panel take while its `look.color` is `"scheme"`: `"distro"` for the one your distribution gives as `ANSI_COLOR` in `/etc/os-release`, such as Arch's blue, or the scheme's accent where it gives none; or `"own"` for the logo's own colours, with the distribution's on the panel. A colour of its look's own goes over either. Anything else is an error. | `"distro"` |

| `spacer` | Values | Default |
|---|---|---|
| `width` | The room each `"spacer"` in [`widgets`](#the-bars-widgets) takes along the bar, in pixels, from 1 to 400, the same for every one. | `16` |

| `widgets` | Values | Default |
|---|---|---|
| `left` | The widgets at the bar's start, its top on a bar down a side, by name, in order: any of `"os"` for [the OS](#the-os), `"launcher"` for [the launcher](#the-launcher), `"workspaces"` for [the workspaces](#the-workspaces), `"layout"` for [the layout](#the-layout), `"net"` for [the traffic](#the-traffic), `"system"` and `"gpu"` for [the system and the GPU](#the-system-and-the-gpu), `"disks"` for [the disks](#the-disks), `"sound"` for [the sound](#the-sound), `"video"` for [the video](#the-video), `"brightness"` for [the brightness](#the-brightness), `"network"` for [the network](#the-network), `"bluetooth"` for [Bluetooth](#bluetooth), `"updates"` for [the updates](#the-updates), `"notifications"` for [the notifications](#the-notifications), `"tray"` for [the tray](#the-tray), `"clock"`, `"power"` for [the power menu](#the-power-menu), `"powermode"` for [the power mode](#the-power-mode), `"nzxt"` for [the NZXT cooler](#the-nzxt-cooler), `"gamemode"` for [the game mode](#the-game-mode), and `"spacer"` for room, as often as you like. | `{ "os" }` |
| `center` | The widgets round the bar's middle, as `left`. | `{}` |
| `right` | The widgets toward the bar's end, its bottom on a bar down a side, as `left`. | `{ "clock" }` |
| `capsule` | A rounded box round each widget: see below. | |
| `meter_style` | How the [system's and the GPU's](#the-system-and-the-gpu) meters on the bar look: `MeterStyle.Slim`, a pill three of the icons' lines thick on a faint track; `MeterStyle.Rail`, a track as thin as the icons' line, with the reading over it a little bolder; `MeterStyle.Duotone`, an outline in the icons' line, filled faintly as the Duotone icons are, with the reading inside it; `MeterStyle.Broken`, that outline without its fill, stopping short at its far end as Solar Broken's lines do; or `MeterStyle.Ring`, an arc round the picture, filled clockwise from the bottom, which with a label of text or none is Slim. | `MeterStyle.Slim` |
| `meter_color` | The colour of a meter's reading on the bar: `"accent"`, the colour scheme's accent for the CPU and the GPU and its second colour for the memory; `"text"`, `"dimmed"`, `"second"` or `"alert"`, as [`icons.color`](#the-settings) takes them, for both; or one of your own as `"#rrggbb"`. Anything else is an error. From a widget's `alert` share on, the reading is in the scheme's alert colour whatever this says. | `"accent"` |

| `widgets.capsule` | Values | Default |
|---|---|---|
| `show` | `true` draws a capsule round every widget on the bar: a box faintly tinted in the colour of the bar's text. A widget's own `capsule` draws one round it alone. | `false` |
| `border` | The width of the line round each capsule, in pixels, from 0 to 8. `0` draws none. | `1` |
| `radius` | How round a capsule's corners are, in pixels, from 0 to 40, and no rounder than half its height. | `8` |
| `padding` | The room between a widget and its capsule on every side, in pixels, from 0 to 24, as far as the bar's thickness leaves room: the capsule keeps 2 pixels from the bar's edges. | `6` |

| `net` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's, with a font of its own as shipped, whose figures are each as wide as the others, so that the rates keep their place as they change. | `font = { family = "monospace", weight = 600 }` |
| `histogram` | `true` shows the histogram on the bar: a column for each of the last `seconds`. | `true` |
| `seconds` | How many seconds the histogram shows, from 4 to 30, rounded to a whole number. | `12` |
| `rates` | `true` shows the two rates on the bar, upload above download. | `true` |
| `graph` | How many seconds the graph on the traffic's panel shows as the panel opens, from 20 to 300, rounded to a whole number. [Zooming](#zooming-a-graph) takes it from 30 seconds to an hour. | `60` |
| `sample` | How many seconds pass between two readings of the counters, from 0.25 to 2. The rates change as often. | `0.5` |
| `floor` | The bytes a second from which a second shows as a column, from 0 to 1048576. A rate below it is dimmed. | `512` |
| `ping` | `true` pings `ping_host` and shows how quickly it answers, on the bar, under the traffic and on its panel. `false` pings nothing. | `true` |
| `ping_host` | Whom to ping, by name or address. A blank one is an error. | `"1.1.1.1"` |
| `ping_every` | How many seconds pass between two pings, from 1 to 60. | `5` |
| `ping_style` | How the bar shows the ping: `PingStyle.Below` as a thin bar under the histogram, or on its own without one; `PingStyle.Behind` as an upright bar after the rates; `PingStyle.Bars` as a signal's four bars after them. | `PingStyle.Below` |
| `adapters` | The interfaces counted, by name, such as `{ "enp5s0", "wlan0" }`, with `"bridges"` and `"containers"` for every bridge and every container's link, whose names come and go. `{}` counts every interface with a network card behind it, wired or wireless, which leaves out the loopback, bridges, containers' links and tunnels, such as a VPN's, whose bytes cross a card as well. The traffic's panel picks them too. | `{}` |
| `colors` | Upload's and download's colours, and the ping's, the colour scheme's unless `custom`: see below. | |

| `net.colors` | Values | Default |
|---|---|---|
| `custom` | `false` gives the traffic the [colour scheme's](#the-colours) colours: its accent for upload, its second colour for download, and its good, so-so and bad colours for the ping, which follow the scheme as it changes. `true` gives it the colours below. In the settings, those show only while this is on. | `false` |
| `up` | Upload's colour, on the bar and on the panel, with `custom`: `"scheme"` for the scheme's still; another of the scheme's colours by its word, `"accent"`, `"second"`, `"alert"`, `"good"`, `"bad"` or `"text"`, or one of its backgrounds, `"surface"`, `"raised"`, `"shadow"` or `"outline"`, which follows the scheme as it changes; or one of its own as `"#rrggbb"` or `"#rrggbbaa"`. Anything else is an error. | `"scheme"` |
| `down` | Download's colour. | `"scheme"` |
| `good` | A quick ping's colour, which it has from about 30 ms down, the colour of no packet loss, and the dot of an interface that is up. | `"scheme"` |
| `warn` | A middling ping's colour, around 80 ms, and packet loss under 5 %. | `"scheme"` |
| `bad` | The colour of a ping of 200 ms or slower, of one that goes unanswered, and of packet loss from 5 %. | `"scheme"` |

| `system` | Values | Default |
|---|---|---|
| `cpu` | `true` shows on the bar how much of the CPU was in use since the last reading, all its cores together. | `true` |
| `memory` | `true` shows on the bar how much of the memory is in use: what programs hold, not the cache the kernel gives back as they need it. With neither, the bar shows only the widget's mark, a chip. | `true` |
| `label` | What names each figure on the bar: `Label.Icon`, an [icon](#icons) of what it measures; `Label.Text`, its name in short; or `Label.None`. | `Label.Icon` |
| `meter` | Where each figure's meter is: `Meter.Beside`, after its label; `Meter.Under`, under its number; `Meter.Upright`, upright after its number, which lies after the label as `Meter.Beside` does on a bar down a side; or `Meter.None`. How it looks is [`widgets.meter_style`](#the-bars-widgets)'s; a ring goes round the picture wherever this puts the meter, and `Meter.None` leaves it out too. With no label, no meter and no number, the bar shows only the widget's mark. | `Meter.Beside` |
| `meter_length` | How long a meter beside its label is, in pixels at the shipped text size, from 12 to 80; it grows with the text. | `28` |
| `values` | `true` shows each figure's number on the bar. | `true` |
| `alert` | The share in per cent from which a figure's picture, meter and number, on the bar and on the panel, are in the colour scheme's alert colour, from 50 to 100. | `90` |
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `duration` | How many seconds the panel's graph spans as the panel opens, from 20 to 3600, rounded to a whole number. It holds a reading every `sample` seconds, and where there are more than the graph has room for, each column shows the highest of several. [Zooming](#zooming-a-graph) takes it from 30 seconds out to the last 7200 readings. | `60` |
| `sample` | How many seconds pass between two readings, from 0.5 to 5. | `1` |

| `gpu` | Values | Default |
|---|---|---|
| `usage` | `true` shows on the bar how busy the GPU was, as its driver measures it. | `true` |
| `memory` | `true` shows on the bar how much of the GPU's own memory is in use. | `true` |
| `label`, `meter`, `meter_length`, `values`, `alert`, `capsule`, `look`, `duration`, `sample` | As the system's. | As the system's |
| `device` | Which GPU, by its place among them, from 0 to 7: NVIDIA's first, in the order their driver counts them, then amdgpu's, by their cards' numbers. | `0` |

| `disks` | Values | Default |
|---|---|---|
| `space` | `true` shows on the bar how full the fullest filesystem on a drive is. | `true` |
| `activity` | `true` shows on the bar the share of the last reading the busiest drive was busy. With neither, the bar shows only the widget's mark, a drive. | `true` |
| `label`, `meter`, `meter_length`, `values`, `alert`, `capsule`, `look`, `duration`, `sample` | As the system's. `alert` also turns a filesystem's meter on the panel amber, and a drive's temperature, as a share of the heat it warns from. | As the system's |

| `launcher` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `icon` | `false` leaves the glass off the bar: the launcher takes no room there, and only [`tonish msg launcher open`](running.md#messages), such as from a key binding, opens it. | `true` |
| `width` | How long [the launcher's](#the-launcher) field is, where `room` doesn't make it shorter or longer, and how wide its list, in pixels, from 160 to 800. | `340` |
| `placeholder` | What the empty field says while it finds apps. | `"Search apps"` |
| `descriptions` | `true` shows under each row's name what it is: an app's generic name or comment, or when a command last ran. Every row is taller with it. | `true` |
| `tiles` | `true` puts each app's icon before its name, from your desktop's icon theme, or where the theme has none, a tile with its first letter in a colour of its own. | `true` |
| `border` | The line round the field, in pixels, from 0 to 4, in the mode's colour. `0` draws none. | `0` |
| `fill` | How much of the mode's colour fills the field, from 0, none, to 1. | `0.08` |
| `position` | Where it opens: see below. | `{ horizontal = Position.Bar, vertical = Position.Top }` |
| `room` | How far the field grows along the bar, over the widgets in its way: `Room.Rest`, `Room.Over` or `Room.Part`, as [the launcher](#the-launcher) tells. | `Room.Rest` |
| `suggest` | `true` shows the rest of the row chosen faintly after what is typed, the suggestion, which the keys `accept` turns on take. `false` shows none, and only Ctrl+F takes anything: the row chosen, whole. | `true` |
| `accept` | Which keys take the suggestion: see below. | `{ ctrl_f = true, right = true, tab = false }` |
| `apps`, `run`, `command` | Each of its three modes: see below. | |

| `launcher.position` | Values | Default |
|---|---|---|
| `horizontal` | Where the launcher opens on a bar along the top: `Position.Bar`, its field along the bar with the list hanging from it; `Position.Top`, a card with the field in it that drops from the bar's middle; or `Position.Center`, such a card in the middle of the monitor. Where the bar doesn't hold the launcher, `Position.Bar` counts as `Position.Top`. | `Position.Bar` |
| `vertical` | Where it opens on a bar down a side, which has no room for the field along it: `Position.Top` or `Position.Center`. `Position.Bar` counts as `Position.Top`. | `Position.Top` |

| `launcher.accept` | Values | Default |
|---|---|---|
| `ctrl_f` | `true`: Ctrl+F takes the suggestion. | `true` |
| `right` | `true`: the right arrow takes it, with the caret at the end of the line. | `true` |
| `tab` | `true`: Tab takes it, rather than choosing the next row, which it still does where there is nothing to take. | `false` |

| `launcher.apps`, `.run`, `.command` | Values | Default |
|---|---|---|
| `enabled` | `run` and `command` only: `true` makes a `!` or a `:` typed first start that mode. With `false`, it is only text, and finds apps. | `true` |
| `label` | The tag at the field's end while the mode is on. `""` shows none. | `"APPS"`, `"RUN"`, `"COMMAND"` |
| `color` | The mode's colour, of the field, its tag and the row chosen: `"accent"`, `"second"` or `"alert"`, the colour scheme's, or one of its own as `"#rrggbb"`. | `"accent"`, `"alert"`, `"second"` |
| `results` | The most rows its list shows at once, from 1 to 20, rounded to a whole number. Tab and the arrows go on past them, and the field then says where the row chosen is among every row that matches, such as `3/7`. | `8` |
| `history` | `run` and `command` only: how many of the commands run are kept, from 0 to 1000, rounded to a whole number. `0` keeps none. | `200`, `50` |
| `terminal` | `run` only: what runs a command with Shift+Enter, and an app that wants a terminal, with `-e` and the command after it, such as `"kitty"`. `""` takes `$TERMINAL`, or `xterm` without it. | `""` |
| `frequent` | `apps` only: `true` puts the apps you start most and most lately first among those that match as well, as [Apps](#apps) tells. | `true` |
| `loose` | `apps` only: `true` lets an app match by its name's letters in order too, as `lw` finds LibreOffice Writer. | `true` |

| `sound` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `percent` | `true` shows the output's volume as a figure after the speaker on the bar. | `true` |
| `step` | How far a notch of the wheel over it turns the volume, in per cent, from 1 to 25. | `5` |
| `most` | The most the sliders and the wheel turn a volume to, in per cent, from 100 to 150. Past 100, the sound server amplifies what plays, for a quiet device, and may distort it. | `100` |
| `apps` | `true` shows each playing app's volume on [the sound's](#the-sound) panel. | `true` |
| `input` | `true` shows the input's volume and the inputs to choose from on its panel. | `true` |
| `indicator` | `true` shows [the indicator](#the-indicator) when the volume or the mute of the output or the input in use changes. | `true` |
| `edge` | `true` brings the indicator out while the pointer rests on the monitor's right edge, with `indicator` on. | `true` |
| `indicator_duration` | How long the indicator stays out after the last change, and its line too, in seconds, from 0.5 to 5. | `1.5` |
| `indicator_place` | Where along the monitor's right edge the indicator comes out: `IndicatorPlace.Top`, as high as the bar and the corner above it leave room for; `IndicatorPlace.Middle`; or `IndicatorPlace.Bottom`. Beside the power menu, it hangs from the middle of the menu's side whatever this says. | `IndicatorPlace.Middle` |
| `indicator_scale` | How large the indicator's icons, meters and figures are, from 0.6 to 2 times their size at the bar's text size. `indicator_padding` keeps its pixels. | `1` |
| `indicator_padding` | The room round the indicator's levels and between the two, in pixels, from 0 to 24. | `6` |
| `fullscreen` | What a change shows over a fullscreen window, on Hyprland: `SoundFullscreen.Line`, the line; `SoundFullscreen.Indicator`, the indicator as anywhere else, over the window; or `SoundFullscreen.Nothing`, nothing until the fullscreen ends. | `SoundFullscreen.Line` |
| `line` | How the indicator's line over a fullscreen window looks: `SoundLine.Glow`, a thin line under a soft halo of its colour, which flares while the level moves; `SoundLine.Segments`, a segment for each `step`, lit from the left as it comes; or `SoundLine.Sink`, a thick line that slides out of its edge as it comes, and sinks to half its height while muted. | `SoundLine.Glow` |
| `line_thickness` | How thick the line is, from 0.5 to 3 times its look's own thickness. Glow's halo and the mark at 100 % keep their sizes. | `1` |
| `line_edge` | The edge of the monitor the line runs along: `LineEdge.Bottom` or `LineEdge.Top`. | `LineEdge.Bottom` |
| `line_length` | How long the line is, in per cent of the monitor's width, from 20 to 100, in the middle of its edge. | `100` |
| `level_stiffness` | How fast the indicator's levels move to a change, from 100, slowest, to 800: the stiffness of the spring they move on, which never overshoots, so that it never shows a level that wasn't set. | `300` |
| `output_color`, `input_color` | The colours of the output's level and of the input's on the indicator: `"scheme"` for the colour scheme's accent and its second colour, another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, or one of their own, `"#rrggbb"`. | `"scheme"` |
| `amplified_color` | The colour of a level past 100 % on the indicator's meters: `"scheme"` for the colour scheme's alert, another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, or one of its own, `"#rrggbb"`. | `"scheme"` |
| `line_output_color`, `line_input_color`, `line_amplified_color` | The [line's](#the-indicator) own colours of the output's level, the input's and a level past 100 %: `"scheme"` for the colour scheme's accent, its second colour and its alert, another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, or one of their own, `"#rrggbb"`. | `"scheme"` |
| `line_track_color` | The colour of the track behind the line's level: `"scheme"` for the colour scheme's surface, or another colour as `line_output_color` takes it. | `"scheme"` |
| `line_track_opacity` | How strong the track behind the line's level is, in per cent, from 0, none, to 100. | `60` |
| `line_mark_color` | The colour of the line's mark at 100 %, where `most` is above 100: `"scheme"` for white, or another colour as `line_output_color` takes it, drawn at 70 % of its strength. | `"scheme"` |
| `ceilings` | Each device's [ceiling](#a-ceiling-for-a-loud-device), the volume tonish shows and sets as 100 %, by the sound server's name for the device, as `pactl list short sinks` or `pactl list short sources` gives it, in per cent of the device's own full volume, from 1 to 100, such as `{ ["alsa_output.usb-Soundbar-00.analog-stereo"] = 40 }`. | `{}` |

| `video` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `login` | The browser yt-dlp reads your YouTube login from, as yt-dlp's `--cookies-from-browser` takes it: a browser's name, such as `"brave"`, or one with a profile's folder after a colon, such as `"firefox:~/.zen/<profile>"` for Zen, where `~` is your home folder. With a login, [the video's](#the-video) card shows your YouTube recommendations while nothing plays, and a video that asks for the login plays with it. `""` shows no recommendations. | `""` |
| `quality` | The most a video plays at, by its picture's height: `Quality.P480`, `Quality.P720`, `Quality.P1080`, `Quality.P1440` or `Quality.P2160`; or `Quality.Best`, the best the site has. A video takes it as it starts. | `Quality.P1080` |
| `hardware_decoding` | `true` has mpv decode the video on the GPU where it can safely, as mpv's `hwdec=auto-safe` does, which spares the CPU; `false` decodes it on the CPU. A video takes it as it starts. | `true` |
| `volume` | The volume a video starts at, from 0 to 100, as mpv counts it. | `70` |
| `width` | How wide the card is, from 320 to 960 pixels at the shipped `font.size`, with which it grows. The video fills it at 16:9, but for the room at its sides. | `480` |

| `brightness` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `percent` | `true` shows the level of the monitor the bar is on as a figure after the sun on the bar. | `true` |
| `step` | How far a notch of the wheel over [the brightness](#the-brightness), and `tonish msg brightness up` and `down`, turn a monitor, in per cent of its most, from 1 to 25. | `5` |

| `network`, `bluetooth` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `label` | `true` shows a name after the widget's picture, on a bar along the top: [the network's](#the-network) connection, or [Bluetooth's](#bluetooth) connected device. | `false` |
| `signal` | `network` alone: `true` shows the Wi-Fi network's signal in dBm after [the network's](#the-network) picture, before the name, on a bar along the top or the bottom, such as `-56 dBm`. | `false` |

| `power` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `entries` | The [menu's](#the-power-menu) entries, by name, in the order it lists them: `"lock"`, `"logout"`, `"sleep"`, `"hybrid_sleep"`, `"sleep_then_hibernate"`, `"hibernate"`, `"restart"`, `"firmware"`, which restarts into the firmware's setup, and `"power_off"`. A divider goes between two of different groups: the session's, Lock and Log out, the sleeps, and the rest. A name no entry has, a name twice, or no entry at all, is an error. | every entry, in that order |
| `countdown` | How many seconds every entry counts down once picked before it runs, from 0 to 60. `0` runs them at once. | `5` |
| `idle` | How many seconds the [menu](#the-power-menu) stays open with no key pressed and the pointer off it, from 0 to 60; then it closes. `0` keeps it open until a click outside it, Escape or an entry. | `5` |
| `lock` | A command that locks the screen, which `sh` runs, such as `"hyprlock"`. Empty asks logind to lock the session, which only a locker that listens to logind answers, as hypridle's `lock_cmd` does. | `""` |
| `logout` | A command that logs out, which `sh` runs. Empty ends Hyprland where it runs, and else asks logind to end the session. | `""` |

| `powermode` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `nzxt` | The [NZXT mode](#the-nzxt-modes) the cooler runs in each power mode, in a table of its own: `power_saver`, `balanced` and `performance`, each `NzxtMode.Quiet`, `NzxtMode.Normal` or `NzxtMode.Full`. Any other word is an error, which names the three. Without a Kraken found, or with `nzxt.control` off, the settings leave its rows out. | `{ power_saver = NzxtMode.Quiet, balanced = NzxtMode.Normal, performance = NzxtMode.Full }` |

| `nzxt` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `sample` | How many seconds pass between two readings of the Kraken, from 0.5 to 10, and of the CPU's temperature where a curve follows it. | `2` |
| `pictures` | The pictures the Kraken's [screen](#the-nzxt-modes) can show, up to 64 files, PNGs, JPEGs and GIFs, in the order the settings show them, such as `{ "~/Pictures/cat.gif" }`: `~` is your home folder, and a path that starts at neither `/` nor `~` is from the settings file's folder. More than 64 is an error. | `{}` |
| `orientation` | How far the Kraken is turned clockwise, as it is mounted: `Turn.None`, `Turn.Right` a quarter turn, `Turn.Over` a half turn, or `Turn.Left` three quarters. It turns the liquid's temperature and every picture on the screen, in every mode. | `Turn.None` |
| `control` | `true` has tonish set the Kraken and the RGB Controller by the [NZXT modes](#the-nzxt-modes), whether or not a bar holds the widget. `false` leaves them to another program, such as CoolerControl or liquidctl: tonish writes nothing to them, hands the Kraken back its liquid curves, and only reads them for the widget. | `true` |
| `quiet`, `normal`, `full` | The [NZXT modes](#the-nzxt-modes), each a preset in a table of its own, below. A file written for an older tonish may name them `power_saver`, `balanced` and `performance`, which tonish reads as these. | quieter toward `quiet` |

| `nzxt.normal` | Values | Default |
|---|---|---|
| `pump` | The pump's curves: `liquid`, a curve on the liquid's temperature, from 20 to 59 °C; `cpu`, a curve on the CPU's, from 20 to 100 °C; and `source`, which of them runs, `Source.Liquid` or `Source.Cpu`. A curve is 2 to 8 points, each `{ °C, % }`, their temperatures rising, such as `{ { 20, 40 }, { 45, 80 }, { 55, 100 } }`. A duty under 20 % is an error, since the pump never runs under it. | `{ source = Source.Liquid, liquid = { { 20, 40 }, { 35, 60 }, { 45, 80 }, { 55, 100 } }, cpu = { { 30, 40 }, { 60, 60 }, { 75, 80 }, { 90, 100 } } }` |
| `fan` | The fan's curves, as the pump's, from 0 %. | `{ source = Source.Liquid, liquid = { { 20, 25 }, { 35, 40 }, { 45, 70 }, { 55, 100 } }, cpu = { { 30, 25 }, { 60, 45 }, { 75, 75 }, { 90, 100 } } }` |
| `screen` | What the Kraken's screen shows: `show`, `Screen.Liquid` for the liquid's temperature, `Screen.Black` for nothing, with the backlight off, or `Screen.Picture` for `picture`, one of `pictures` as it is written there, such as `"~/Pictures/cat.gif"`; and `brightness`, from 0 to 100 per cent, which Black leaves aside. | `{ show = Screen.Liquid, picture = "", brightness = 80 }` |
| `lighting` | An RGB Controller's lighting, on all its channels: `effect`, one of `Lighting.Off`, `Lighting.Fixed`, `Lighting.Breathing`, `Lighting.Fading`, `Lighting.Pulse`, `Lighting.Wave`, `Lighting.Rainbow`, `Lighting.Candle` and `Lighting.Stars`; `colors`, 1 to 8 colours, each `"#rrggbb"`, no more than the effect takes: Breathing, Fading and Wave 8, Off and Rainbow none, which keep theirs for the next effect, and the others 1; and `speed`, `Speed.Slowest`, `Speed.Slower`, `Speed.Normal`, `Speed.Faster` or `Speed.Fastest`. | `{ effect = Lighting.Fixed, colors = { "#ffc40b" }, speed = Speed.Normal }` |

`nzxt.quiet` and `nzxt.full` take the same. Quiet ships with curves lower than normal's, its screen at 50 % and its lighting breathing in green, slower; full with curves higher, its screen at 100 % and its lighting a wave of red and amber, faster.

| `gamemode` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `power` | The mode power-profiles-daemon holds for tonish while [the game mode](#the-game-mode) is on: `Hold.PowerSaver`, `Hold.Performance`, or `Hold.Off` for none. power-profiles-daemon holds no balanced, so `"balanced"` is an error. | `Hold.Performance` |
| `nzxt` | The [NZXT mode](#the-nzxt-modes) the cooler runs while it is on, whatever the power mode names: `NzxtMode.Quiet`, `NzxtMode.Normal` or `NzxtMode.Full`. Any other word is an error, which names the three. A file written for an older tonish may set `Preset.PowerSaver`, `Preset.Balanced` or `Preset.Performance`, which tonish reads as these. Without a Kraken found, or with `nzxt.control` off, the settings leave its row out. | `NzxtMode.Full` |
| `dnd` | `true` turns [Do not disturb](#the-notifications) on while it is on. | `true` |
| `awake` | `true` [keeps the machine awake](#staying-awake) while it is on. | `true` |
| `animations` | How tonish's own motion plays while it is on: the panels, the hovers, the notifications, the layout's tab and the sound's indicator. `Animations.AsSet` plays it as the [`animation`](#the-settings) settings set it, `Animations.Faster` plays the same motion `speed` times as fast, with the same bounce, and `Animations.Off` plays none: they come and go at once, without a wobble or a ripple. | `Animations.Off` |
| `speed` | How many times as fast `Animations.Faster` plays the motion, from 1 to 4. | `2` |
| `hyprland` | Which of Hyprland's looks are off while it is on, in a table of its own, below. | |
| `games` | `true` has a game that GameMode runs turn it on, and the end of the last game turn it off again. | `true` |
| `on_command` | A command that `sh` runs as it turns on, such as one that sets window rules of your own. `""` runs none. | `""` |
| `off_command` | A command that `sh` runs as it turns off. `""` runs none. | `""` |

| `gamemode.hyprland` | Values | Default |
|---|---|---|
| `animations` | `true` turns the animations off, `animations:enabled`, with those of a window dragged or resized, `misc:animate_mouse_windowdragging` and `misc:animate_manual_resizes`. | `true` |
| `gaps` | `true` sets the gaps between the windows and round them to 0, `general:gaps_in` and `general:gaps_out`. | `true` |
| `borders` | `true` sets the windows' borders to 0, `general:border_size`. | `true` |
| `rounding` | `true` squares the windows' corners, `decoration:rounding`. | `true` |
| `shadows` | `true` turns the windows' shadows off, `decoration:shadow:enabled`. | `true` |
| `blur` | `true` turns the blur behind the windows off, `decoration:blur:enabled`. | `true` |

| `tray` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `app_icons` | How each app's icon looks: `TrayLook.Logos`, the app's logo drawn as the tray's other [icons](#icons) are, in their style, set and colour, or its first letter on a tile for an app tonish has no logo for; `TrayLook.Own`, the app's own icon, in its own colours; or `TrayLook.Mono`, the app's own icon in the colour of the text. Each is as large as the bar's other icons, times the tray's `look.scale`. | `TrayLook.Logos` |
| `gap` | The room between two icons, in pixels, from 0 to 24. | `8` |
| `padding` | The room at either end of the tray, inside its capsule where it has one, in pixels, from 0 to 24. | `6` |
| `order` | The apps on the bar, by the name their menu shows, in the order they show there, such as `{ "Nextcloud", "Steam" }`. Those it doesn't name come after them, in the order they came. Dragging an icon along the bar sets it. | `{}` |
| `overflow` | The apps that wait under a chevron at the tray's start, and how a click on it opens them, in a table of its own, below. | |
| `spacing` | The room between two entries of an app's menu, in pixels, from -12 to 16: below 0, the entries sit closer than they are high. | `0` |
| `menu_width` | How wide an app's menu is, in pixels, from 200 to 400. | `270` |
| `menu_padding` | The room between a menu's entries and its edges, in pixels, from 0 to 16. | `8` |
| `click` | What a left click on an icon does: `"activate"`, which mostly shows the app's window, or `"menu"`, which opens its menu as a right-click does. An app may ask for its menu either way. | `"activate"` |
| `passive` | `true` shows the icons of apps that rest too, which most trays leave out. | `false` |
| `hide` | The apps whose icons never show, not even under the chevron, by the name their menu shows, apart by commas, such as `"Nextcloud, Steam"`. | `""` |

| `tray.overflow` | Values | Default |
|---|---|---|
| `apps` | The apps under the chevron, by the name their menu shows, in the order they show there, such as `{ "Steam" }`. The switch at the top of each app's menu puts it here or takes it out, as dragging its icon onto the chevron or off it does. With none, there is no chevron. | `{}` |
| `opens` | Where a click on the chevron shows them: `Overflow.Panel`, in a panel hanging from it; or `Overflow.Bar`, on the bar beside it, sliding out and pushing the widgets beside the tray along. | `Overflow.Panel` |
| `chevron_gap` | The room between the chevron and the first icon after it, in pixels, from 0 to 24. | `8` |
| `columns` | How many icons a row of the panel holds before it starts another, from 1 to 8. | `4` |
| `tile` | The room round each icon in the panel, which lights under the pointer, in pixels, from 0 to 16. | `7` |
| `gap` | The room between two of those, in pixels, from 0 to 16. | `4` |
| `padding` | The room between them and the panel's edges, in pixels, from 0 to 24. | `10` |

| `updates` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `count` | How the bar shows how many packages have updates: `CountStyle.Corner`, small on the box's bottom-right corner; `CountStyle.Beside`, after the box, as large as the bar's text; or `CountStyle.Hidden`, not at all, the box in the accent alone saying that some wait. | `CountStyle.Corner` |
| `color` | The count's colour: `"scheme"` for the colour scheme's accent, another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, or one of its own, `"#rrggbb"`. | `"scheme"` |
| `news` | `true` reads Arch's news, which shows as a dot on the box while an item is unread, on a page of the panel and in the hover. `false` fetches none, and the panel shows the packages alone. | `true` |
| `every` | How many minutes pass between two checks, from 5 to 720. | `30` |
| `aur` | `true` checks the AUR's packages too, with paru or yay, whichever is installed. | `true` |

| `updates.colors` | Values | Default |
|---|---|---|
| `custom` | `false` gives the panel's levels the [colour scheme's](#the-colours) colours: its bad colour for Major, its alert colour for Minor, its good colour for Patch, and its text, faint, for Rebuild. `true` gives them the colours below. In the settings, those show only while this is on. | `false` |
| `major` | Major's colour, with `custom`, which the dot of its heading and the part of a new version that changes take, as [`net.colors.up`](#the-settings) takes a colour. | `"scheme"` |
| `minor` | Minor's colour. | `"scheme"` |
| `patch` | Patch's colour. | `"scheme"` |
| `rebuild` | Rebuild's colour. | `"scheme"` |

| `updates.update` | Values | Default |
|---|---|---|
| `command` | What Update runs, with bash, such as `"paru -Syu && flatpak update"`. Blank runs paru's or yay's update, whichever is installed, or else pacman's, and only that one leaves out the packages left out on the panel. | `""` |
| `confirm` | `true` has the blank command ask before it installs anything, as pacman does without `--noconfirm`; you answer in the terminal, which takes what you type. | `false` |
| `run` | Where the update runs: `UpdateRun.Panel`, in a terminal on the panel; or `UpdateRun.Terminal`, in the terminal app that [`launcher.run.terminal`](#the-settings) names, or else `$TERMINAL`, or xterm, which stays open on what the update said until you press Enter. tonish checks for updates again once it closes. | `UpdateRun.Panel` |
| `ended` | What the panel does once the update has ended well on it: `UpdateEnd.Stay`, it stays on the terminal; `UpdateEnd.Back`, it goes back to the packages; or `UpdateEnd.Close`, it closes. An update that failed stays, so that you can read what went wrong. Not for `UpdateRun.Terminal`, whose app shows its own end. | `UpdateEnd.Stay` |
| `notify` | `true` sends a notification once the update has ended on the panel, well or not, to whichever program shows your notifications, tonish or another, such as mako. Not for `UpdateRun.Terminal`, whose app's end says nothing of the update's. | `false` |

| `updates.terminal` | Values | Default |
|---|---|---|
| `font` | The terminal's text: `family`, as fontconfig finds a file for it, and `size`, in pixels, from 7 to 18. Its lines are a third taller than the text. | `{ family = "monospace", size = 10.5 }` |
| `background` | The tile behind the text: `"scheme"` for the colour scheme's raised background, or another colour as [`net.colors.up`](#the-settings) takes it. | `"#000000"` |
| `opacity` | How strong the tile is, in per cent, from 0, none, to 100. | `35` |
| `color` | The text's colour, at 85 %: `"scheme"` for the scheme's text, or another colour as `background` takes it. | `"scheme"` |
| `size` | The panel's size while it shows the terminal: `TerminalSize.Panel`, the size it had when you pressed Update; or `TerminalSize.Own`, `width` by `height`. | `TerminalSize.Panel` |
| `width` | The panel's width with `TerminalSize.Own`, in pixels, from 300 to 1000. The band's figures that would reach past its side are left out. | `620` |
| `height` | Its height, in pixels, from 200 to 800. | `460` |
| `lines` | How many of the last lines the terminal keeps, from 50 to 5000. | `400` |

| `notifications` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `serve` | `true` shows [the notifications](#the-notifications) apps send, out of the bar where `from` says. While another program, such as mako or swaync, shows them, tonish waits for it to stop. `false` leaves them to other programs. | `true` |
| `from` | Where along the bar they come out: `From.Bell`, under the bell, or from the bar's middle where no bar holds it; `From.Middle`; `From.Start`; or `From.End`, as near the bar's end as the column's corners let it come. | `From.Bell` |
| `timeout` | How long a notification shows where its app leaves that to tonish, in seconds, from 1 to 30, where earlier versions of tonish took [milliseconds](#what-counts-as-broken). | `5` |
| `shown` | How many notifications show at once, from 1 to 5. | `3` |
| `history` | How many notifications the bell's panel keeps, the newest, from 0 to 200. | `50` |
| `low` | What a notification of low urgency does: `Rule.Show` shows it as any other; `Rule.Quietly` sends it to the bell's panel and its count alone, as Do not disturb does; and `Rule.Never` closes it at once, as though its time had run out, and keeps it nowhere. | `Rule.Show` |
| `width` | How wide a notification is, in pixels at the shipped `font.size`, with which it grows, from 300 to 520. | `380` |
| `lines` | How many lines of a notification's body show under its summary, from 1 to 6. | `2` |
| `pictures` | `true` shows the picture an app sends, such as a sender's face or an album's cover, beside the text; `false` leaves it out, and the text takes its room. | `true` |
| `sound` | What plays as a notification comes out, or comes into the bell's open panel, unless Do not disturb, a fullscreen window or `low` would hold it back: a sound of the freedesktop sound theme by its name, such as `"message-new-instant"`, `"bell"` or `"complete"`, which tonish looks for in `sounds/freedesktop/stereo/` in `$XDG_DATA_HOME`, in each folder of `$XDG_DATA_DIRS` and in Flatpak's `~/.local/share/flatpak/exports/share` and `/var/lib/flatpak/exports/share`, as an `.oga`, `.ogg` or `.wav`; or a file, from the settings file's folder where the path is relative. While it names a sound that is there, tonish tells apps that it plays sounds, plays an app's own sound in its place where the app sends one, and plays none where the app asks for silence. A burst of notifications plays one sound: none plays within half a second of the last. `""`, or a sound that isn't there, plays nothing, and apps that play their own sound go on doing so. It plays through `pw-play`, or `paplay` without it. | `""` |
| `time_left` | The line along a notification's lower edge that drains with its time; see `notifications.time_left` below. | |
| `dnd` | What Do not disturb holds back, and when: `fullscreen`, `true` to hold notifications back on Hyprland while the monitor shows an app's fullscreen window too, though not while the settings fill it; `critical`, `true` to let critical ones through both; `morning`, when the bell panel's middle button ends it, as `"HH:MM"` on the 24-hour clock; and `hours`, [quiet hours](#the-notifications), which turn it on every day at `from` and off at `to`, both as `"HH:MM"`, past midnight where `to` comes first, while `on` is `true`. | `{ fullscreen = true, critical = true, morning = "08:00", hours = { on = false, from = "22:00", to = "07:00" } }` |

| `notifications.time_left` | Values | Default |
|---|---|---|
| `show` | `true` draws the line along the lower edge of a notification that goes by itself, which drains with its time. A critical one, which stays until you close it, has the line full and still in the [colour scheme's](#the-colours) bad colour, in the same look and thickness, while `show` is `false` too. | `true` |
| `look` | How the line looks: `TimeLeft.Line`, thin, on the edge, in from the sides as far as the text; `TimeLeft.Pill`, a pill lifted off the edge on a faint track, as a notification's progress is drawn; `TimeLeft.Edge`, a band along the whole edge, which fills the notification's corner at the end it drains toward and rounds down onto the edge at the end that moves; `TimeLeft.Soft`, thin, its ends fading; `TimeLeft.Glow`, thin under a soft halo of its colour, as the sound's line glows; or `TimeLeft.Rim`, the notification's own outline, thick, round its lower corners. Above another notification or the `+N more` pill, where the notification has no corners of its own, Edge runs square out to both sides, and Rim is drawn as Edge. | `TimeLeft.Edge` |
| `color` | Its colour: `"scheme"` for the colour scheme's accent; another of the scheme's colours by its word, as [`net.colors`](#the-settings) takes them, which follows the scheme as it changes; or one of its own, `"#rrggbb"`. | `"scheme"` |
| `strength` | How strong its colour is, in per cent, from 10 to 100. A low-urgency notification's is fainter, as the rest of it is. | `45` |
| `thickness` | How thick it is, from 0.5 to 3 times its look's own thickness. | `1` |
| `track` | `true` draws a faint track under the whole of it, where its time has gone. Pill always has one. | `false` |
| `drains` | Where it drains toward: `Drains.Start`, its end moves toward its start; `Drains.Middle`, both its ends move toward its middle; or `Drains.End`, its start moves toward its end. | `Drains.Start` |
| `warn` | `true` turns its colour to the colour scheme's alert as the last 30 % of the notification's time goes. | `false` |

| `workspaces` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `marks` | What marks a workspace: `"dots"`, `"names"` or `"apps"`, each in the look its own setting below picks. | `"names"` |
| `dots` | Dots: `"dots"`, filled where windows are; `"pill"`, the one in use stretched long; `"named"`, each name in a circle; or `"dashes"` along the bar's edge. | `"pill"` |
| `names` | Names: `"plain"` text; `"tiles"`, a rounded tile each; `"segments"` of one capsule; or `"pips"`, a dot under the name for each window. | `"tiles"` |
| `apps` | Apps: `"icons"`, the name and an icon for each window; `"faces"`, the icons stacked in a square; `"map"`, the windows drawn small as they lie; or `"active"`, dots but for the workspace in use, which shows its name and icons. | `"icons"` |
| `monitors` | Which workspaces a bar shows: `"own"`, its monitor's; `"all"`, every one, the other monitors' faint; or `"grouped"`, all by monitor. | `"own"` |
| `special` | How the special workspaces show: `"chips"`, one each after a line; `"badge"`, on the workspace one covers while it shows; `"one"`, a single chip for them all; or `"stage"`, in front of the faded workspaces while one shows. | `"chips"` |
| `tag` | What marks a special workspace: an `"icon"` from its name, its `"apps"`, its `"initial"`, or its `"name"`. | `"icon"` |
| `empty` | `true` shows special workspaces without a window too, faint, where Hyprland's rules name them. | `false` |
| `panel` | What a click on the widget opens: `"tiles"`, a small picture of each workspace, or a `"list"` with the window last used on each. | `"list"` |
| `motion` | How the mark of the workspace in use moves to the next: `"glide"`, `"stretch"`, as a drop reaching over, or `"none"`. | `"stretch"` |

| `layout` | Values | Default |
|---|---|---|
| `capsule` | As the clock's. | `false` |
| `look` | As the clock's. | |
| `label` | `true` shows the layout's name after its picture, such as `master`, on a bar along the top. | `false` |
| `announce` | `true` brings [the layout's](#the-layout) hover out of the bar for a moment when the layout in view changes, from the old layout to the new. | `true` |
| `columns` | `true` hangs a tab with a dash for each column under the picture, on a scrolling workspace with columns out of view. | `true` |

Pixels here are tonish's pixels: logical pixels, as your compositor counts them, times `scale`. At a `scale` of 1, on a monitor at scale 2, a thickness of 44 is 88 physical pixels, and at 1.5, 66; at a `scale` of 1.5 on a monitor at scale 2, it is 66 logical pixels and 132 physical ones.

## The colours

`theme` picks the colours of the bar, every panel and the frame: a colour scheme, in its light or its dark. Every scheme has both sides. tonish's own, Tonish, is a dark grey with a gold accent, or a warm paper with the same gold. Nine more come with tonish, such as Nord and Tokyo Night, which [`theme.scheme`](#the-settings) lists, and tonish reads the palettes on your machine in Noctalia's format too: yours in `~/.config/noctalia/palettes`, where skwd-wall writes one from the wallpaper, and the community's, which Noctalia downloads to `~/.cache/noctalia/community-palettes`. A palette's file gives its colours by Noctalia's names, under `dark` and `light`: in Noctalia's version 2 of the format, which a file names with `"version": 2`, as `surface`, `on_surface`, `primary`, `surface_container`, `outline_variant` and the rest, and in version 1, as every other file is read, as `mSurface`, `mOnSurface`, `mPrimary`, `mSurfaceVariant`, `mOutline` and the rest. A colour it leaves out is tonish's own, but for its raised background, `surface_container` or `mSurfaceVariant`, and its shadow, `shadow` or `mShadow`, which tonish makes from its surface: a tenth of the way to its text, and three quarters of the way to black. Its terminal colours, under `terminal`, colour the terminals among your [other apps](app-colours.md), which also take the colours the bar leaves out. tonish reads the palettes as it starts, and a palette again as its file changes, as skwd-wall's does with each wallpaper; one added while tonish runs shows after a restart. A broken palette is left out, with a warning in the [log](logging.md).

With `mode = Mode.Auto`, as shipped, the side follows your desktop's preference: light where it prefers light, as `gsettings set org.gnome.desktop.interface color-scheme prefer-light` sets it, and GNOME's settings and the settings portal show it; dark otherwise, and without `gsettings`. tonish follows a change of it at once.

Any change of colours, of the scheme, its side or the desktop's preference, crosses over from the old colours to the new in 0.3 seconds. The settings' Appearance area picks the scheme from cards in their own colours; see [Changing settings in tonish](#changing-settings-in-tonish). tonish can colour your other apps in the scheme too, as [App colours](app-colours.md) describes.

## The bar's widgets

The bar holds widgets: [the OS](#the-os), [the launcher](#the-launcher), [the workspaces](#the-workspaces), [the layout](#the-layout), [the traffic](#the-traffic), [the system and the GPU](#the-system-and-the-gpu), [the disks](#the-disks), [the sound](#the-sound), [the video](#the-video), [the brightness](#the-brightness), [the network](#the-network), [Bluetooth](#bluetooth), [the updates](#the-updates), [the notifications](#the-notifications), [the tray](#the-tray), [the clock](#the-clock), [the power menu](#the-power-menu), [the power mode](#the-power-mode), [the NZXT cooler](#the-nzxt-cooler) and [the game mode](#the-game-mode). `widgets` puts them in its three parts: `left` from the bar's start, `center` round its middle, and `right` toward its end, each part in the order its list gives, from left to right, or from top to bottom on a bar down a side. A widget in none of the lists is not on the bar. As shipped, the OS sits at the start, and the clock at the end. The other widgets are on no part, the traffic among them, since it pings a host outside your machine every few seconds; to have one, put it in a part, and since a list replaces the shipped one whole, name the others that part keeps too:

```lua
return { widgets = { right = { "net", "clock" } } }
```

A name the lists don't know is an error, and so is one twice in the same list, but for `"spacer"`: each is room along the bar, `spacer.width` long, with no capsule round it, and the lists may name it as often as you like, so that two make twice the room:

```lua
return { widgets = { left = { "os", "spacer", "spacer", "system", "gpu" } } }
```

The settings' Bar area moves widgets between the parts too; see [Changing settings in tonish](#changing-settings-in-tonish). A spacer it takes off the bar is gone, since off the bar a spacer is nothing. Earlier versions of tonish kept such spacers in the settings, as many as `spacer.unused` counted. A file that still sets it works: tonish leaves it out, and each time it reads the file, as it starts and at every save, the [log](logging.md) warns `a setting tonish no longer has is left out`, with the setting and the file. The settings leave it out of `changes.luau` the next time they write it.

The system's and the GPU's meters take their look from `meter_style` and the colour of their reading from `meter_color`, one look for every meter on the bar, as one style draws every icon; each widget's own `meter` says where its meter goes. A meter is sized from the [icons](#icons) beside it: upright, it is as tall as an icon's drawing rather than its box, and it is as thick as a few of the icons' lines, its outline and its track in their colour. The line is the set's own, or the style's for tonish's icons and for the sets drawn filled or in colour. A ring takes no room beside the picture: the picture's room grows by a pixel on either side, and the picture is drawn at 0.8 of its box inside the ring. In the settings' [Bar area](#changing-settings-in-tonish), the Meters group sets both: Style, one of the five, and Colour, a choice of Accent, Second, Text and Dimmed; the alert colour and colours of your own go in `config.luau`.

With `capsule.show`, each widget sits in a capsule of its own, a rounded box with `padding` between the widget and its sides all round, and a line `border` wide round it; a widget's own `capsule` setting, such as `clock.capsule`, gives one to that widget alone. The capsule fits round the widget, which keeps its size inside it: on a bar too thin for the padding across it, the capsule stops 2 pixels short of the bar's edges.

Every panel starts with the same heading: its icon on a badge, its title beside it, and under the title, where the panel has one, what it is about, such as the clock's time zone or the GPU's name. At the heading's end, a × closes the panel; while the panel is pinned, it is a pin instead, which closes it all the same. The [video's](#the-video) card starts with its video instead, and has its × on the line of the video's title.

Widgets fit the bar. On a bar too thin for one, it shrinks until it fits across the bar, down to a fifth of its size at the least; on a thicker bar, it keeps its size, times its [look's](#a-widgets-own-look) `scale`. Down a side, the clock's text stays upright, so that its line lies across the bar, and it shrinks until it fits the bar's thickness. The traffic there stacks its pieces one under the other, its histogram as wide as the bar has room for, up to 36 pixels, and its rates shrink until they fit.

Earlier versions of tonish had a switch, a button on the bar that ended tonish and started another shell in its place, and a widget of its own for the VPN, `"vpn"`, whose VPN is now [the network's](#the-network). A file that still sets `switch` or `vpn`, or names `"switch"` or `"vpn"` in a part of `widgets`, works: tonish leaves them out, and each time it reads the file, as it starts and at every save, the [log](logging.md) warns `a setting tonish no longer has is left out` for the one, with the setting and the file, and `a widget tonish no longer has is left out` for the other, with the widget, the part of the bar and the file. The settings leave them out of `changes.luau` the next time they write it. A bar that held `"vpn"` and not `"network"` shows no VPN until you put `"network"` on it.

### A widget's own look

Every widget has a `look` of its own, with the same five parts, each the shell's until you set it, which [the clock's](#the-settings) `clock.look` table gives:

- `color` is the colour of the widget's text and of its icons at rest on the bar, in place of the text's and [`icons.color`](#icons). On its hover and its panel it takes the colour scheme's accent's place, while their text keeps the text's colour, which tells the figures from their marks. What a widget draws in a colour of its own to tell something keeps that colour on the bar: a muted speaker, a connected device and the workspace in use, as the traffic keeps its upload's and download's.
- `scale` makes the widget's icons, its text and its room on the bar larger or smaller, from half the shell's size to twice it. On a bar too thin for it, it grows only as far as the bar has room across, as any widget fits the bar. Its hover and its panel keep their size, so that no panel hangs larger than the others.
- `font` sets the widget's text in a family and a weight of its own, on the bar, its hover and its panel, and its room on the bar follows. The traffic ships with one, `"monospace"` at 600, whose figures are each as wide as the others, so that its rates keep their place as they change.
- `icons` draws the widget's icons in a set and a style of their own, on the bar, its hover and its panel.
- `hover` gives the widget's [hover](#hovers) a form of its own, in place of `hover.form`. The tray, the power menu and the workspaces have no hover, and their look has no `hover` in the settings.

A look doesn't reach the sound's [indicator](#the-indicator), the notifications' column, or the layout's tab of columns, which the shell draws apart from the widgets. The spacer has none. In the settings, each widget's part has a Look group, second after On the bar; see [Changing settings in tonish](#changing-settings-in-tonish).

Earlier versions of tonish had settings of this kind for four widgets, which a file may still set: tonish reads each as the part of the look that took its place, and where a file sets both, the look's wins. The layout's `text_size` is its `look.scale`, and its `color` its `look.color`, `"icons"` and `"dimmed"` the shell's. The OS's `color` set to one of the scheme's colours or to one of its own is its `look.color`, and `"distro"` and `"own"` stay its `color`. The traffic's `font.family` and `font.weight` are its `look.font`, and its `font.size`, in pixels, its `look.scale`, as a share of the rates' size, 8.5 pixels at the shipped `font.size` of 13, which grows with the `font.size` the same file sets. The tray's `size`, in pixels, is its `look.scale`, as a share of the `icons.size` the same file sets, or of the `font.size` where that is 0, and its old `look`, one of the `TrayLook` constants, is its `app_icons`. A file that sets neither `font.size` nor `icons.size` takes the shipped ones, a size of 0 is a scale of 1, and a share past the scale's range is its nearest end. The layout's picture and name share one scale and one colour now, so a file that still sets `layout.icon_size` or `layout.label_color` works without them: tonish leaves them out, and each time it reads the file, the [log](logging.md) warns `a setting tonish no longer has is left out`, with the setting and the file. The settings write the new names to `changes.luau` the next time they write it.

### Hovers

Rest the pointer on a widget for half a second, `hover.delay`, and its hover shows, on a small badge that hangs from the bar under the widget, joined to the bar by concave corners so that it reads as part of it. `hover.style` chooses how the badge looks:

- `HoverStyle.Drop`, as shipped, is in the bar's colour, with no line of its own: the bar's [`border`](#the-settings) runs on round it, outside what it holds. It swells out of the bar as a panel does, its corners growing with it, and what it says fades in once it is nearly out.
- `HoverStyle.Underlined` is in the bar's colour too, and slides straight out from behind the bar's edge, with a line along its far side in the colour of the figure it leads with, or with `hover.colors` `false`, its text's.
- `HoverStyle.Outlined` slides out as Underlined does, with a line `hover.border` wide outside it, along its concave corners and round it.

In every style, the badge casts [the shadow](#the-shadow), as strong as `hover.shadow` of it.

The badge hangs as near under its widget as leaves its concave corners on the bar's straight edge, so near the end of a short bar it moves along toward the bar's middle. On a bar shorter than the badge, it hangs from the bar's middle, and its corners shrink to the room the bar leaves beside it.

`hover.form` picks the form every widget's hover takes, and a widget's own [`look.hover`](#a-widgets-own-look) one for that widget alone. Each form names its figures the most important first, each told apart by a small picture, a sign or a dot, in a colour of the [colour scheme](#the-colours):

- `HoverForm.Line` is one line of up to three figures, each its picture, its name, faint, and its value, such as the CPU's use and the memory's.
- `HoverForm.Card`, as shipped, is a heading that names the thing, with a figure at its end, faint, such as the system's threads, and under it up to four rows, each a picture, a name and a value at the right.
- `HoverForm.Pictures` is the card with pictures where they say more than a number, and room for up to eight rows and meters together: a meter under a figure that fills, such as the CPU's use or a filesystem's space, the last minute of a figure, the clock's month, or the layout's columns.

The last minute is drawn as columns on a faint base line, the newest at the right, scaled so that the minute's highest column reaches the top, with its low, mean and high under them; the traffic's hangs its download from a middle line and raises its upload from it, as its panel draws them, with each way's peak under them. There are thirty columns at the most, one for every two seconds, or as many as fit where fewer do, and each is as high as the highest reading of its stretch, so that the system's, the GPU's and the traffic's draw alike whatever pace they read at. Right after tonish starts, the minute fills from the right, and the time before its first reading stays empty.

What each widget's hover shows is under the widget. A widget that has nothing to draw as a picture, such as the sound, shows its card with `HoverForm.Pictures`, and the launcher, which has no picture to show, shows no hover then. The tray, the power menu and the workspaces have no hover in any form.

The hover takes no clicks and shows once each time the pointer comes onto the widget, and after a click on the widget, not until the pointer has left it and come back. It goes back into the bar a moment after the pointer leaves, or as a click on the widget opens the widget's panel, which grows out of the bar over it. The `hover` settings shape them all.

A widget may bring its hover out by itself to tell a change, as [the layout](#the-layout) does when the layout in view changes. Such a hover says what was there before, faint, and an arrow to what is there now: on the line, in place of every other figure, and on the card and in pictures, before the figure at the heading's end. It goes back into the bar after a second and a half, unless the pointer rests on its widget then, which holds it as it holds any hover. It takes the place of another hover, but never comes out over a panel that hangs open from the bar.

Earlier versions of tonish set how much a hover showed with `hover.detail`, and before it with `hover.layout`. A file that still sets either works: `"simple"` and `"row"` are read as `HoverForm.Line`, and `"detailed"` and `"column"` as `HoverForm.Card`. Where one file sets more than one of them, `form` wins over `detail`, and `detail` over `layout`. The settings write `form` in their place to `changes.luau` the next time they write it.

Earlier versions of tonish floated the hover on a card of its own, `hover.gap` under the bar. A file that still sets `hover.gap` works: tonish leaves the setting out, and each time it reads the file, as it starts and at every save, the [log](logging.md) warns `a setting tonish no longer has is left out`, with the setting and the file. The settings leave it out of `changes.luau` the next time they write it.

### Zooming a graph

The graphs on the panels of [the traffic](#the-traffic), [the system and the GPU](#the-system-and-the-gpu) and [the disks](#the-disks) zoom, and so do the two on the settings' [About area](#the-about-area). Hold Shift and turn the wheel over a graph, or move two fingers on a touchpad, and each notch up narrows the while the graph shows 1.35 times, and each notch down widens it as much, round the moment under the pointer, which stays under it; the graph glides to its new while rather than jumping to it. A graph zooms from 30 seconds in to everything its widget keeps out: the traffic's last hour, the last 7200 readings of the others, two hours at a reading a second, and the About area's last 5 minutes; one that opens at fewer than 30 seconds zooms in no further than it opens. On a panel that doesn't have the keyboard, such as one [pinned](#panels) or pulled off the bar, tonish can't tell whether Shift is held, and the wheel alone zooms over its graph; so it does over a graph on the About area while another window has the keyboard.

Zoomed in round a moment in the past, the graph stops following now: its columns stand still as readings come, and a Live button at its top right takes it back to now at the same while. Zooming out until its right edge reaches now follows now again too. While the graph shows another while than the one its panel opened with, a strip in the accent along the top of its frame shows where that while lies in all its widget keeps. The times under the graph count back from now, the line under it tells the while it shows, such as `last 5 min` or `12 min to 7 min ago`, and with the pointer on a column, how long ago that column was. The panel forgets the zoom as it closes: it opens at its `duration`, or the traffic's `graph`, following now, every time. The About area's graphs forget theirs as the settings show another area or what a search found, and as their window closes.

## Icons

Every icon tonish draws comes from one set, `icons.set`, in one style, `icons.style`, but for a widget whose [look](#a-widgets-own-look) gives it its own:
- on the bar, the system's and the GPU's chip, memory and card, the speaker and the microphone, the network's wire and shield, Bluetooth, the updates' package, the notifications' bell and moon, the power symbol, the power mode's leaf, gauge and bolt, the NZXT cooler's droplet, the game mode's gamepad, the video's screen, the launcher's glass, the layout's pictures and the special workspaces' pictures, with the badges on them;
- on the panels, their headings, the marks on the [hovers](#hovers), and the rows and buttons inside them;
- in the settings, the areas in the sidebar, the widgets and their areas in the Bar area, and the search's glass;
- the buttons drawn as an icon: a panel's × and pin, the chevrons, the check mark, the plus, and the settings' arrow back.

The network has the two exceptions. Its Wi-Fi on the bar is a sonar tonish draws in every set, with lines as thick as the icons' beside it, so that its wave can light one arc at a time; the network's panel keeps the set's Wi-Fi. Tailscale's mark, three by three dots, is tonish's own in every set, on the bar and the panel, since no set has one, drawn in `icons.style`.

The controls keep the looks [`controls`](#the-settings) gives them, and the dots that mark a state or a colour stay dots. The apps' icons, in the launcher, the tray and the workspaces, come from the apps and your icon theme, and [the OS's](#the-os) logo from your icon theme.

On the bar, the widgets' icons fit one box, `icons.size` pixels square, as large as the text unless you set it, so that the widgets' icons stand as high as each other and line up with their figures; on a bar too thin for the box, the widgets shrink to fit, as any widget does. At rest, they take `icons.color`, and in a state worth telling, a colour of its own: a muted speaker, a connected device and updates waiting keep theirs, and what is off is fainter. The workspaces' pictures and every other place keep their own size and colour, such as a heading's badge in the accent, so `icons.size` and `icons.color` are the bar's alone. The layout's picture takes them too. A widget's own [look](#a-widgets-own-look) gives its icons a set, a style and a colour of their own, and a size on the bar.

### Badges on the icons

Some icons on the bar carry a badge on a corner, for what the icon alone can't tell:
- on the speaker, each app that plays, and on the microphone, each app that hears you, three at most;
- on Bluetooth's rune, each connected device, by its kind, three at most;
- on the network's picture, a shield while a VPN or Tailscale's exit node carries your traffic, and Tailscale's mark while Tailscale is up;
- on the GPU's card, a bolt while its power limit is a watt or more away from its default, in one colour under the default and another over it;
- on the updates' box, a dot while Arch's news has an item unread;
- on the notifications' bell, how many notifications you haven't seen, widening for `9+`, and fainter while Do not disturb is on;
- on an app in the tray, a dot while it asks for attention;
- on the power symbol, a cup while tonish [stays awake](#staying-awake);
- on the game mode's gamepad, a dot in the colour scheme's second colour while a game that GameMode runs keeps [the game mode](#the-game-mode) on.

Every badge sits on the one corner [`icons.badge_corner`](#the-settings) gives, the bottom right as shipped, `icons.badge_offset` further out or onto the icon. Where an icon carries several, the first lies on top in the corner, and each after it peeks out from under the one before, away from the icon: to the right on a right corner, to the left on a left one. The network's shield comes first, since the way your traffic goes out matters more, with Tailscale's mark peeking out after it. The updates' count, where `updates.count` puts it on the box, holds the bottom right, so on that corner the news dot takes the top right, above it. The sound and Bluetooth keep room for their badges beside the icon, on the corner's side, and the network for two, while one fits in the room it keeps beside its picture anyway; the other badges reach into the room round their icon.

A badge is `icons.badge_size` of its icon across, in the colour [`icons.badge_colors`](#the-settings) gives what it means, in the style `icons.badge_style` gives: a disc in the colour with its symbol cut out of it in the bar's colour; a line in the colour, `icons.badge_outline` thick, round the bar's colour, with its symbol in the colour; or its symbol alone in the colour, as large as the disc. `icons.badge_roundness` takes its corners from square to round. In every style, a ring of the bar's colour, `icons.badge_border` thick, lies round it, where the icon's lines stop short of it. A dot stays a disc in every style, holding nothing to show its colour by. An app keeps its own icon, in its own colours, inside the ring, in every style; an app your icon theme has no icon for has its first letter on a disc of a colour from its name, the colour its tile has in the launcher. The hovers that hang from the bar are another thing, which `hover` sets.

`icons.style` draws tonish's own icons in one of nine styles: Thin, Line, Bold and Square, lines of four weights; Duotone and Accent duotone, a line over a fill; Filled and Soft, solid shapes; and Glow, a thin line over a halo in the colour scheme's accent. The settings' [Icons part](#how-the-icons-look) shows them all.

`icons.set` picks who draws them: tonish itself, in every style, or one of eight open sets, each in a hand of its own:

| Set | Constant | Hand | By | Licence |
|---|---|---|---|---|
| Pixelarticons | `IconSet.Pixelarticons` | Pixel art | Gerrit Halfmann | MIT |
| Pepicons Pencil | `IconSet.Pepicons` | A pencil's line | CyCraft | CC BY 4.0 |
| Game Icons | `IconSet.GameIcons` | Silhouettes | Lorc, Delapouite, Sbed and Skoll, of [game-icons.net](https://game-icons.net) | CC BY 3.0 |
| Fluent Emoji Flat | `IconSet.FluentEmoji` | Emoji, in their own colours | Microsoft | MIT |
| IconPark TwoTone | `IconSet.IconPark` | A line over a fill of the same colour | ByteDance | Apache 2.0 |
| Solar Broken | `IconSet.Solar` | Lines with a break in each | 480 Design | CC BY 4.0 |
| Streamline Kameleon | `IconSet.Kameleon` | Badges, in their own colours | Streamline | CC BY 4.0 |
| Streamline Plump | `IconSet.Plump` | Plump outlines | Streamline | CC BY 4.0 |

A set's drawings are its authors' own, as [Iconify](https://iconify.design) publishes them, built into tonish, which fetches nothing; `assets/icons/` in tonish's source holds them with each set's licence, and its README names each set's source and version. tonish scales each set so that its icons stand as high as its own. Pixelarticons is drawn on whole pixels instead, in a box of 24 pixels or more: scaled by the largest whole number that fits, it keeps every pixel crisp, and may be a little smaller than the box. In a smaller box it is scaled as the others are.

No set draws every icon tonish needs. Where one lacks an icon, tonish makes it the same way in every set: an icon that is off, such as Bluetooth off, is the set's own icon faded, with a line from corner to corner over it; a weaker Wi-Fi or a quieter speaker is the set's strongest, fainter; and where the set has nothing near, tonish's own icon stands in, or a drawing of tonish's in the set's manner where its own would stand out among the set's. Solar Broken draws neither a memory module nor a graphics card, so tonish draws both as Solar would, in a line with round ends and a break in its outline.

A set keeps its own drawing in every style, but for Glow, whose halo lights every set drawn in one colour; tonish's own icons standing in for a set take the style. Fluent Emoji Flat and Streamline Kameleon keep their own colours: neither `icons.color` nor the style changes them, and an icon that is off fades to half.

## The clock

The clock sits where [`widgets`](#the-bars-widgets) puts it, at the bar's end as shipped. Rest the pointer on it, and its [hover](#hovers) shows the day its `hover` writes, such as the date, and the week, as ISO 8601 numbers it: on a line, the two; on its card, the week under the day, then the next public holiday the month marks, by its name and how far off it is, such as `tomorrow` or `in 12 days`, and the time zone; and in pictures, the month, titled by its name and year with the week at the heading's end, today circled and its holidays marked as on [the month](#the-month), with the next holiday under it. With `hover` blank, it shows none. A left click on the clock opens its panel, over its hover if it shows, which hangs from the bar below it, as every [panel](#panels) does. At its top, as on the [system's](#the-system-and-the-gpu), are the clock's picture on a chip in the accent and its title, with the time zone under it, and beside them two figures large: the time, the first of its `panel`'s lines, with the second under it, the date as shipped; and the week, as ISO 8601 numbers it, such as `48`, with the day of the year under it, such as `day 333 of 365`. Under them come the rest of its `panel`'s lines, small, and a [month](#the-month). Another click on the clock closes it, and the panel pulls off the bar, docks and pins as [any panel](#panels) does. `tonish msg clock` prints the time it shows, and `tonish msg clock toggle` opens or closes its panel; see [Messages](running.md#messages).

A broken `format`, `panel` or `hover`, such as one with a brace left open or a lone `%` in its braces, is an error, as any wrong value is. So is a `format` or a `panel` without a time in braces, such as `"%H:%M"`, the form of earlier versions of tonish, which would show itself rather than the time.

### The month

The panel opens on today's month, today marked. The arrows beside its name go to others, a single one a month back or on and a double one a year, and so does the wheel over the month, a month a notch. A click on the name goes back to today's month, and so does closing the panel.

With [`holidays`](#the-settings) set, the month's public holidays are in the accent with a dot under them, and the one under the pointer is named in the place of the month's name. They are the days the states' holiday laws, the Feiertagsgesetze, make holidays in a whole state, one-off ones such as Berlin's 8 May 2025 among them. A holiday in a part of a state alone, such as Mariä Himmelfahrt in most of Bavaria's municipalities, isn't marked. Years before 1995 show the holidays of the later laws.

## The OS

The OS, `"os"` in [`widgets`](#the-bars-widgets), shows your operating system's logo on the bar: the icon `logo` names, or the one your distribution names in `/etc/os-release`, such as Arch's `archlinux-logo`, looked up in your icon theme as the launcher's icons are. As shipped, `color` is `"distro"`: the logo takes the colour your distribution gives in `/etc/os-release`, Arch's blue on Arch, in its own shape; with `"own"`, it keeps its own colours. With a colour of its [look's](#a-widgets-own-look) own, it takes that one, on the bar and on its panel, and follows the scheme where it is one of the scheme's. Where no theme has the icon, a ring and a dot stand in its place. The logo comes from your icon theme rather than from the [icon set](#icons), but it is as large as the set's icons beside it: [`icons.size`](#the-settings) sets its box too. Its [hover](#hovers) names your system and the time since boot: on a line, the two; on its card, under the system's name, the time since boot, the kernel's release without your distribution's build, such as `6.12.4`, and the packages installed; and in pictures, with the compositor at the heading's end, the time since boot with when it started, the kernel's whole release, the packages and your shell.

A left click on it opens its panel, which hangs from the bar as the clock's does, and another click closes it. At its top, as on the clock's, are the logo on a chip in its colour and the system's name, with your user and machine under it, and beside them two figures large: the time since boot, in the logo's colour, with when the machine started under it, its time on the same day, its weekday and time within six days, such as `since Sat 23:28`, or its date before that; and the packages installed, in the colour scheme's second colour, as pacman or dpkg counts them, with what manages them under them, pacman and the AUR's helpers yay and paru where they are installed. Under them, it has two tiles:
- the system, two to a line: the kernel; your shell; the compositor, which is the display server under Wayland, by the socket it gives the programs it starts, such as Hyprland's, or else as `XDG_CURRENT_DESKTOP` says; the session's type, the protocol its programs speak to the display server, `Wayland` or `X11`, as logind gives it in `XDG_SESSION_TYPE`, with `+ XWayland` after it where X11's programs have XWayland to show in; the display manager, the login screen systemd starts, which starts the session, such as sddm, or `none` for a session started from a console; and the init system;
- the hardware: the machine, as its firmware names it, the CPU with its threads, the GPU, the memory in use of all of it, with a meter in the logo's colour, and a line for each monitor with its pixels, its scale and its refresh rate, such as `3840×2160 · 1.5× · 144 Hz`, as the compositor told them when the monitor appeared.

Rest the pointer on the time since boot, and both tiles make way for one with the last two weeks, in its middle: a graph drawn as the [traffic's](#the-traffic) is, in a faint frame, with `0`, `12h` and `24h` at its left and a faint line across at each, and a column for each day, as high as the hours the machine was up that day, today the last, with the day's weekday under it, today's bright; under the letters, a line that tells the two weeks and the share of them the machine was up, such as `last 14 days` and `79% up`; and under it, large, how long a boot lasted on average, the longest uptime, with the day it started, and how many boots the journal lists, since when. Only the time since boot brings the tile up; once up, it stays while the pointer is on it, and a quarter of a second after the pointer leaves both, so that the pointer can cross from one to the other. With the pointer on a day's column, the column lights and the others dim, its letter brightens, and the line under the graph tells the day's date and how long the machine was up that day, or `off`. They come from `journalctl --list-boots`, which tonish runs on a thread of its own, at most every ten minutes while the tile shows, since it can take seconds; where the journal lists no boots, or you may not read it, the tile says so.

Where nothing gives a value, a dash stands in its place. The panel reads what it shows from `/etc`, `/proc` and `/sys` every five seconds at most while it is open, and the GPU's name from the [GPU](#the-system-and-the-gpu) on a bar, NVIDIA's driver, or what tonish draws on, in that order. `tonish msg os` prints the system's name, such as `Arch Linux`, and `tonish msg os toggle` opens or closes its panel; see [Messages](running.md#messages).

## The traffic

The traffic, `"net"` in [`widgets`](#the-bars-widgets), shows what goes through your network cards. On the bar, with `histogram`, it has a histogram of the last `seconds`, a column for each, upload rising from its middle line and download hanging from it, which scrolls left as each second passes. A column's height is the square root of its share of the busiest second shown, either way, but never of less than 1 Mbit/s, so that a trickle of a few kilobytes a second shows beside a download of many megabytes and still tells from it, and an idle line's chatter doesn't fill the bar as a busy one would; a second below `floor` shows none. With `rates`, the two rates come after it, upload level with its upper half and download with its lower one, each in its colour, in four characters, such as `2.3M` or `512B`, and dimmed below `floor`. With `ping`, the bar also shows how quickly `ping_host` answers, in the `ping_style`: the fuller the bar, or the more of the signal's bars lit, the quicker the answer, in a colour from `colors.bad` through `colors.warn` to `colors.good`; while a ping goes unanswered, what is unlit turns a faint `colors.bad`. With `PingStyle.Bars`, each answer also sends a bright sweep up the lit bars from the left, so that you see the ping come back even when it lights as many bars as the one before, and a ping that goes unanswered blinks the unlit bars red before they settle to the faint red. The bar is drawn ten times a second while it holds the traffic, so that its columns scroll smoothly, and at every frame your monitor shows, up to `animation.max_fps`, for the half second a sweep or a blink lasts.

Its [hover](#hovers) names the download and the upload, each in its colour, and with `ping`, the ping's time, green under 50 ms, amber under 100 and red above, `…` before the first answer, or `lost` while one goes unanswered: on a line, each by its picture alone; on its card, titled Traffic, with what has gone each way since boot under them, `In all`; and in pictures, under the last minute both ways. A left click on it opens its panel, which hangs from the bar as the clock's does, and another click closes it. The panel has:
- at its top, its title, Network, with the names of the interfaces counted that are up under it, or `no adapter`, and beside them upload and download, large, in the traffic's own font, its `look.font`, each with its average over the graph's seconds, as the [system's](#the-system-and-the-gpu) panel has its two figures;
- a graph of the last `graph` seconds as the panel opens, which [zooms](#zooming-a-graph), upload above its middle line and download below on the same scale as the bar's, which the busiest second shown fills, with the rates it stands for at its left and its seconds under it, marked at most six times, and a column for each second, sliding left as each second passes. Where `graph` holds more seconds than the graph has room for at a column each, each column stands for several and shows the fastest of them, and glides left once over the seconds it holds, as the [system's](#the-system-and-the-gpu) do. Under it, the most upload and download reached in those seconds; with the pointer on the graph, the column under it lights and the others dim, and the line under it tells how long ago that second was and its rates, or for a column of several seconds, how long ago the newest of them was and the fastest;
- under a faint rule, two to a line: with `ping`, the ping's time with a rating, `excellent` under 20 ms, `good` under 50, `fair` under 100 and `poor` above, or `lost`, and the packet loss, the share of the last 60 pings that went unanswered; then the bytes received and sent since boot.

A click on the names under the title opens a list over the panel, to pick which interfaces the traffic counts: `Every card` first, which is the default, then each card, tunnel and other interface on a line of its own, the bridges and the containers' links on a line each, and the loopback last. Each line has a box, filled while what it stands for is counted and with a dash while only some of it is, and its name; all but `Every card` have an icon of their kind before the name, and after it a dot in `colors.good` while they are up, or a ring while they are down. With the pointer on a line, a card by it shows what the line stands for: an interface's state, with its speed or a wireless card's signal, its addresses, its MAC address, MTU and driver, and what it has received and sent; for the bridges or the containers' links, the first four with their addresses, and their totals. A click on a line counts it, or stops counting it, and the panel keeps the choice in `changes.luau` as `net.adapters`, as it keeps a setting set in [the settings](#changing-settings-in-tonish); a click that would leave nothing counted changes nothing, and `Every card` counts every card again. A click beside the list, or on the names again, closes it, and so does closing the panel.

`tonish msg net` prints the rates on the bar, and `tonish msg net toggle` opens or closes its panel; see [Messages](running.md#messages).

The rates come from the counters in `/proc/net/dev`. The ping runs `ping`, from iputils, once every `ping_every` seconds; without it, the traffic shows no ping, and tonish logs a warning. The addresses in the list come from `ip`, from iproute2, which runs while the list is open, every two seconds at most; without it, the list shows none. tonish reads the counters and pings only while a bar holds the traffic, or a [message](running.md#messages) has opened its panel without one, from when one first does. With the traffic on several monitors' bars, how often they read, whom they ping and how often, and which interfaces they count follow the `net` settings of the first of those monitors, in the order the compositor numbers them.

## The system and the GPU

The system, `"system"` in [`widgets`](#the-bars-widgets), shows how much of the CPU and of the memory is in use, and the GPU, `"gpu"`, how busy your GPU is and how much of its memory is in use. On the bar, each figure is an [icon](#icons) of what it measures, a chip, a memory module or a graphics card, then a meter, then its share as a number. While the GPU's power limit is a watt or more under or over its default, a bolt on its card's corner says so, a [badge](#badges-on-the-icons) in `icons.badge_colors.power_under` or `power_over`; tonish reads the limit for it once a minute. The meter looks as [`widgets.meter_style`](#the-bars-widgets) says, and reads in the colour `widgets.meter_color` gives, as shipped the colour scheme's accent for the CPU and the GPU and its second colour for memory; from `alert` per cent on, the picture, the meter and the number are in the scheme's alert colour. `label` puts the figure's name in short there instead, `CPU` and `MEM`, or `GPU` and `VRAM`, or nothing; `meter` moves the meter under the number or upright after it, or leaves it out; `meter_length` sets how long it is; and `values` leaves out the numbers. Down a side, the figures stand one under the other. The system's [hover](#hovers) names the CPU's use and the memory's: on a line, the two; on its card, titled System with the CPU's threads at the heading's end, the two and the load averages; and in pictures, each with a meter, the CPU's last minute at the pace `sample` reads it, and once tonish has read the processes, the busiest with its share of the CPU. The GPU's names its use and its memory's: on a line, the two; on its card, titled by the GPU's name, the two, its temperature, green, amber from 65 °C and red from 80 °C, and its power of its limit; and in pictures, with its temperature at the heading's end, a meter each for its use, with its last minute, its memory and its power, and the program that holds the most of its memory. Until the widget has read its figures twice, each form says `reading…`, and a GPU without figures has no hover.

A left click on one opens its panel, which hangs from the bar as the traffic's does, and another click closes it. It is laid out as the traffic's is, so that the three read alike:
- at its top, the widget's picture on a chip in the accent and its title, System or GPU, with the CPU's model or the GPU's name under it, on two lines at most; beside them its two figures large, each with its name and a dot in its colour, and a line under it: for the system the CPU's use, with the load averages over 1, 5 and 15 minutes, and the memory's, with how much of how much; for the GPU its use, with the cores' clock, and its memory's, with how much of how much. The button that closes the panel is level with the title;
- one graph of the last `duration` seconds as the panel opens, which [zooms](#zooming-a-graph), the CPU's or the GPU's use above its middle line and the memory below it, on one scale, as the traffic's upload and download are: in a faint frame, with `0`, `50%` and `100%` at its left on both halves and a faint line across at each, its seconds under it, marked at most six times, and a column for each reading. Where there are more readings than the graph has room for, each column stands for an equal stretch of the while and shows the highest reading in it, so that the CPU's and the GPU's graphs have the same columns, whatever their `sample`. A column keeps its readings as new ones come, and the columns glide left as the next reading comes in; right after tonish starts, they fill from the right, and the while before the first reading stays empty. Under the graph, as under the traffic's, the line tells its while and the most each half reached, such as `last 60 s` and `peak 14% 41%`; with the pointer on the graph, the column under it lights and the others dim, and the line tells how long ago that column's newest reading was and the highest of its readings, such as `12 s ago`, while the figures above stay the ones now;
- under a faint rule, rows two to a line. The system's first is a bar for each core, how busy it was since the last reading, on two lines where one would make them too thin; then the swap in use, or `none`, the CPU's temperature, from AMD's k10temp or Intel's coretemp, and its clock, averaged over its cores. The swap and the temperature are green, amber from `alert` per cent of the swap or of 100 °C, and red once the swap is full or at 100 °C; the clock is in the colour scheme's second colour.

The GPU's panel has the same top and graph, its use above the line and its memory below; then, two to a line, its temperature, its power with its limit, such as `95 of 320 W`, its cores' and its memory's clocks in MHz, and its fan, the temperature and the power coloured as the swap is, amber from `alert` per cent of 100 °C or of the limit; under them its power limit; and the programs with the most of its memory, four at most, two to a line, each by its name with how much of it it holds, or `None listed`. Where nothing gives a figure, such as a clock or a temperature, a dash stands in its place.

The power limit is on a track from the least the GPU takes to a tenth over its default, the most tonish sets, though the driver may allow more: past that, a card draws more than its cooling and its power connector were made for. A mark on the track shows the default, and the stretch past it is red, as is the limit, its value and the button that sets it once they reach into it. A press on the track, or a drag along it, picks a limit, in steps of 5 W, which a handle shows; nothing changes until a press on Set, and Cancel forgets it. Set runs `nvidia-smi -i` with the GPU's `device` and `-pl` with the limit, once, as root: itself where tonish runs as root, through `sudo -n` where a rule in sudoers lets you run nvidia-smi without a password, or else through `pkexec` where a polkit agent runs to ask for yours. While it runs, the line over the track says so, and then for a few seconds that the limit is set, or what nvidia-smi, sudo or pkexec said against it; the log has it too. The limit lasts until the machine starts again, as nvidia-smi sets it. The track is grey, and the line over it says why, where the limit cannot be set here: without nvidia-smi, where it gives none of the four limits it needs, the limit, the least, the most and the default, or without a way to run it as root. tonish reads the limits again every ten seconds while the panel shows, as another program may set them.

The figures come from the files the kernel keeps in `/proc` and `/sys`, and for the GPU, from NVIDIA's NVML, and the power limit from `nvidia-smi`, `libnvidia-ml.so.1`, which the driver installs and tonish loads as the widget first needs it, or else from amdgpu's files in `/sys/class/drm`; amdgpu lists no programs. Without either, the GPU's panel says so, and tonish logs a warning. tonish reads them on a thread of its own every `sample` seconds, only while a bar holds the widget, or a message has opened its panel without one, from when one first does, and the clocks, the temperatures and the programs only while a panel shows them. With either widget on several monitors' bars, they follow the settings of the first of those monitors, in the order the compositor numbers them.

`tonish msg system` prints its figures, such as `cpu 12% mem 40%`, and `tonish msg gpu` its own, such as `gpu 45% vram 33%`, or `no figures` where none come; `toggle`, `open` and `close` work on their panels, as on the clock's; see [Messages](running.md#messages).

## The disks

The disks, `"disks"` in [`widgets`](#the-bars-widgets), show how full the fullest filesystem is and how busy the busiest drive was, as the system shows the CPU and the memory. On the bar, the space is an [icon](#icons) of a drive, then its meter and its share, and the activity a pulse, then its own; `label` puts `DISK` and `I/O` there instead, and the rest of the settings work as the system's, from `alert` per cent on in the scheme's alert colour too. The space is the share used of the fullest filesystem, of what is used and what is left to use, as `df` counts it, so that a full ext4 reads 100% though the blocks it keeps for root are left. The activity is the share of the last reading that the busiest drive was busy at all, as iostat's `%util` is: not the drives' sum, which passes 100%, nor their mean, which hides the one drive a copy keeps busy. Its [hover](#hovers) names the filesystems by their mount points, in the order the panel lists them, each with how much of it is free: on a line, the first two; on its card, titled Disks, the first three, each free of how much, green, amber from `alert` and red when full, and what the drives read and wrote together; and in pictures, with what they read and wrote at the heading's end, a meter for each filesystem, coloured so, and the program that reads or writes the most. Until it has read twice, each form says `reading…`, or `no disks` where it found none.

A left click on it opens its panel, as the system's: the title, Disks, with how many drives there are and how much they hold together under it, beside its two figures large, the space with how much of how much on which filesystem, and the activity with what the drives read and wrote over the last reading. Under them, one graph of the last `duration` seconds as the panel opens, as the traffic's, which [zooms](#zooming-a-graph) too: every drive's reads together above the middle line and their writes below, on one square-root scale, which the busiest reading shown fills, either way, but never less than 1 MiB/s, so that a drive's few KB/s of writes at rest, such as a journal's, don't fill it as a copy would. Under the rule, a line for each drive, the one that holds `/` first: its model, or where it gives none, its kernel name, such as `nvme0n1`, and at the right its temperature by a thermometer and what it read and wrote over the last reading; and under it a line for each of its filesystems, in the order they lie on the drive, with its mount point, a meter of its space and how much of how much. A drive's temperature is a share of the heat it warns from, its own limit where it gives a real one and else 70 °C, green, amber from `alert` per cent of it and red at it; a drive without a sensor, as a stick behind some USB bridges, shows a dash. The panel is as tall as its lines, and grows as a stick is plugged in or mounted while it shows; on a machine with many drives, it is tall.

A drive with a filesystem mounted has a chevron after its model, and with the pointer on its line or its filesystems' they light on a tile together. A click there slides the drives out and what the drive holds in, under the same figures and graph: a row with a round button back, the drive's model and at the right how much of how much its filesystems use; a pie at the left, clockwise from twelve o'clock, of the six largest entries of the drive, files too, each in a colour of its own, then Other, the rest, then Not counted, then Free; and beside it a line for each, with its colour, its name and its size. With the pointer on a slice or its line, the two light up together, the slice standing a little out of the pie, and the others fade. A folder of 1 MiB or more has a chevron at the end of its line, and a click on its slice or its line goes into it: the row then shows its path, cut at its start where it is long, and its size, and the pie its own six largest and Other. A folder keeps its colour for as long as it stays among the largest. The button back goes up a folder, and from the drive back to the drives. Not counted is the space used, as `df` counts it, less what was counted: the folders only root may read, snapshots, and files deleted while a program still holds them open. It reads `counting…` until the count ends, and `none` where the count comes to more than is used, as btrfs's shared extents do.

tonish counts what a drive holds only from that click on, on a thread of its own, and the pie fills in as it counts, ten times a second; a folder can be gone into once it is counted. It counts as `du` does: what each file takes on the drive, so that a file with holes counts for less than its length, a file with several hard links once, and no link followed. The drive's filesystems count as one tree, so `/home` on the same drive is a folder of `/`, while another drive's filesystems, any other mount and a second mount of what another shows already, as a bind mount, are never entered, nor even looked at, since a look would mount an automount and hang on a network filesystem whose server is gone; btrfs's subvolumes side by side, as `/@` at `/` and `/@home` at `/home`, both count. A folder it may not read is left out. Going back to the drives or closing the panel ends the count and lets go of what it found, and the next click counts again: what it found would soon be out of date.

The Activity figure has a chevron after its name, and with the pointer on it, its name, its figure and the line under it light on a tile. A click there turns the page under the rule to Programs: the six programs that read and wrote the most over the last reading, all their processes together, each with its name, a bar of how much beside the busiest, its reads in the graph's upper colour and then its writes in its lower, and its rates at the right. The bar is as long as the square root of its bytes over the busiest's, as the graph's scale is, so that a program that does a little still shows. The page reads `reading…` before two readings and `None reading or writing` where none did, and keeps the room of all six, so that it doesn't grow and shrink as programs start and stop. Only your own programs are listed, as the kernel keeps the others', root's and the system's services', to those who may trace them. Its button back turns back to the drives, and a click on Activity from a drive's pie turns to the programs and ends the count. With the pointer on a column of the graph, the line under it names after the time, past a dot, the program that read and wrote the most over that column, with its rates in the graph's colours, as far back as the graph keeps: the program busiest at each reading is kept with it, and of a column of several readings, the one whose rates at the readings it was busiest at add up to the most, with its highest rates among them. A program second at every reading of a column is never named.

As one page slides in for another, the panel grows or shrinks to it, and it opens on the drives again once it has closed.

It counts the filesystems on drives alone: a drive is a block device with hardware behind it and a size, in `/sys/block`, and a filesystem counts on the drive under its partition, or under the device mapper or the RAID array it is on, as LUKS and LVM put one. Loop devices, such as snaps', zram, an empty card reader, network filesystems, FUSE filesystems, ntfs-3g's on a partition too, overlays, tmpfs and swap are left out, and so are partitions with nothing mounted. tonish never asks a network filesystem for its space, since one whose server is gone would hold the thread that reads the system's, the GPU's and the disks' figures. A filesystem mounted twice, as a bind mount or a second btrfs subvolume is, shows once, by its shortest mount point. It shows no SMART health, wear or hours of use, which need root, and it mounts and unmounts nothing.

The figures come from the files the kernel keeps: `/proc/self/mountinfo` for the mounts, `/proc/diskstats` for what each drive read, wrote and was busy, `statvfs` for each filesystem's space, and each drive's model and size, once, from `/sys/block`. tonish reads them every `sample` seconds, on the thread that reads the system's, only while a bar holds the widget, or a message has opened its panel without one, and with them the programs' reads and writes, from each process's `/proc/<pid>/io`, so that the graph can name the program of a moment before the panel opened. On a desktop with 664 processes, 115 of them the user's, that took a few milliseconds a reading. The temperatures, from each drive's hwmon, it reads only while the panel shows and for a few seconds after: NVMe answers every read of a temperature with a command to the drive, and drivetemp's reads reset some drives' timers to spin down, so that reading one every second could keep a drive from resting. A filesystem whose space can't be read, such as one under a folder only root may enter, is left out of that reading, and logged once at debug.

`tonish msg disks` prints its figures, such as `disk 92% i/o 6%`, `reading` before it has read them twice, or `no disks` where it found no filesystem on a drive; `toggle`, `open` and `close` work on its panel, as on the clock's; see [Messages](running.md#messages).

## The launcher

The launcher, `"launcher"` in [`widgets`](#the-bars-widgets), is a magnifying glass on the bar, an [icon](#icons) as large as the others. A click on it opens a field to type into, and what you type finds what to start, in a list under the field, on a panel under the heading every panel has, which shows only while something matches. It has three modes, by what you type first:
- **Apps**, without a `!` or a `:`: the apps on your machine, by their names.
- **Run**, after a `!`: a command for bash.
- **The command line**, after a `:`: commands for tonish itself, such as `:theme light`.

Its [hover](#hovers) says what its three modes find: on a line, `Find an app` and the signs that start the others; on its card, titled Launcher, a row for each mode, by its sign for the two after one. It has no picture to show, so it shows no hover with `HoverForm.Pictures`.

Each mode has a colour and a tag at the field's end, which [`launcher.apps`, `.run` and `.command`](#the-settings) set, and the `!` or the `:` stays in the field in the mode's colour. On a bar along the top, the field opens along the bar from the glass, toward the bar's middle, or both ways from a widget in its middle part, and the list hangs from the field's middle below the bar. Nothing on the bar moves for it: the field grows over the widgets in its way, on the monitor it opens on, and they fade out under it as it opens and back in as it closes. While it is open, a click on the field is the launcher's, and a click on a widget it covers does nothing. How far it grows, [`room`](#the-settings) says:
- **`Room.Rest`**, as shipped: over the rest of its own part, at most [`width`](#the-settings) long, and stopping short of the next part, which keeps all its widgets.
- **`Room.Over`**: its full `width`, over whatever is in its way, the next part's widgets too.
- **`Room.Part`**: over the whole of its part, from the part's start to the next part, however long `width` is.

The start part starts at the bar's start, and the end part ends at its end. Where the next part leaves the field no room at all, it opens no longer than the glass. Without its glass, with [`icon`](#the-settings) set to `false`, the launcher takes no room on the bar, and its field opens the same way from where the launcher is; a card that holds the field keeps the glass in it. On a bar down a side, on one along the top with [`position`](#the-settings) set to `Position.Top` or `Position.Center`, or opened by a [message](running.md#messages) where the bar doesn't hold the launcher, a card holds the field and the list: it drops from the top of the monitor, in its middle, from the bar where the bar runs along the top, or floats in the middle of the monitor, its top three tenths of the way down, so that it grows downwards with the list. A bar shorter than the card that drops from it becomes the card, as it becomes any [panel](#panels), and grows with the list. The glass takes the mode's colour while it is open.

| Key | What it does |
|---|---|
| Typing, Backspace, Delete, Left, Right, Home, End | Edit what is typed, as in any field. |
| Ctrl+V, Ctrl+C, Ctrl+X, Ctrl+A | Paste, copy, cut and select all, as in the settings' [text fields](#changing-settings-in-tonish). |
| Up, Down, Ctrl+P, Ctrl+N | Choose a row, on past the rows the list shows, which moves along to show it. Typing chooses the first. |
| Ctrl+F, Right at the end of the line | Takes the suggestion: what is typed goes on to the end of the row chosen. On the command line, a command that takes another word takes a space with it, and the list moves on to that word. Where no suggestion shows, as for a row found by a word inside it or with [`suggest`](#the-settings) off, Ctrl+F takes the row chosen whole, and Right does nothing. |
| Tab, Shift+Tab | Chooses the next row, or the one before, round from the last to the first and on past the rows the list shows, and leaves what is typed as it is, so that typing on still narrows what you typed: Ctrl+F then takes the row chosen, and Enter runs it. With [`accept.tab`](#the-settings), Tab takes the suggestion instead, where there is one. |
| Enter | Starts the app chosen, or runs the command. A command that still lacks a word, such as `set` alone, is completed instead, for the next word. |
| Shift+Enter | Runs a command after a `!` in a terminal. |
| Escape | Closes the launcher. |

The suggestion is the rest of the row chosen, faint after the caret, where the caret is at the end and the row goes on from what is typed; a row found by another of its words has none. [`suggest`](#the-settings) turns it off, and [`accept`](#the-settings) says which keys take it. The list shows at most the mode's [`results`](#the-settings) rows at once, and while more rows match, the field says where the row chosen is among them, before its tag, such as `3/7`.

A click on a row does what Enter does, and runs a command from before as it ran last, in a terminal or not. A click beside the launcher, or on the glass again, closes it.

### Apps

The apps are those your desktop files describe, in the `applications` folder of `$XDG_DATA_HOME`, `~/.local/share` by default, and of each folder in `$XDG_DATA_DIRS`, or without it, of Flatpak's, `/usr/local/share` and `/usr/share`; yours hide the system's of the same name. An app that asks not to be shown, or to be shown only on other desktops than `$XDG_CURRENT_DESKTOP`'s, is left out. tonish reads them as the launcher first opens, and again only once a folder they are in has changed, as installing or removing an app changes it.

An app matches by the start of its name, then by a word in its name that starts with what you type, then anywhere in its name, then by a word of its generic name, its comment, its keywords or its command, and last, with [`apps.loose`](#the-settings), by its letters in order, each at the start of a word or right after the one before, as `lw` finds LibreOffice Writer. The best come first, and among those as good, with [`apps.frequent`](#the-settings), the one you start most and most lately, then the shorter name. How much you use an app never puts it before a better match, so that typing an app's name still finds that app first. tonish keeps how much each app is used in `$XDG_STATE_HOME/tonish/apps`, `~/.local/state/tonish/apps` by default, the 500 most used: a start counts 1, and a start counts half as much for every 30 days since, so that an app used every day last year gives way to one used this week. With `tiles`, each has its icon, from your desktop's icon theme, as `gsettings get org.gnome.desktop.interface icon-theme` names it, the themes that theme inherits from, hicolor, and `/usr/share/pixmaps`. tonish draws an icon in the background the first time a row shows it, a faint tile standing in meanwhile, and keeps the last 128 drawn; an app whose icon no theme has gets a tile with its first letter. An icon theme changed while tonish runs shows after a restart.

Enter starts the app with bash, on its own: from your home folder, its output gone, and apart from tonish, so that it goes on after tonish ends. An app that wants a terminal starts in [`run.terminal`](#the-settings).

### Commands after a `!`

After a `!`, the list holds the command typed, then those run before that hold it, those that start with it first, the newest first; a `!` alone lists them all. Enter runs the command with bash on its own, as an app starts. Shift+Enter runs it in [`run.terminal`](#the-settings), where a shell stays open once the command ends, to read what it said. tonish keeps the commands run in `$XDG_STATE_HOME/tonish/commands`, `~/.local/state/tonish/commands` by default, a line each with when it ran and whether in a terminal, as many as `run.history` keeps; one run again moves to the end.

### The command line after a `:`

After a `:`, the list holds the commands for tonish itself, a word at a time: after a word that takes another, such as `set`, the list holds the words that can follow it, and so on to the end of the line. A command typed whole comes first, even one that takes another word, so that `:set` and Enter go on to the settings rather than open the window, as `settings` would.

| Command | What it does |
|---|---|
| `set SETTING VALUE` | Sets a setting as the [settings](#changing-settings-in-tonish) set it, such as `set bar.thickness 30`, `set sound.indicator off` or `set hover.style outlined`. `SETTING=VALUE` reads the same, as vim's `:set` takes it. |
| `toggle SETTING` | Turns an on-or-off setting over. |
| `reset SETTING` | Drops what the settings or the command line set, so that `config.luau` decides again. |
| `widget NAME PART` | Puts a widget at the end of the bar's `left`, `center` or `right` part, or takes it `off` the bar, as Part of the Bar does in the settings. |
| `profile NAME`, for each profile but the active one | Switches to that [profile](#profiles). |
| `profile new`, `profile rename NAME`, `profile delete NAME` | Makes a copy of the active profile and switches to it, gives the active profile another name, or deletes another profile. |
| `theme light`, `theme dark`, `theme auto` | Sets [`theme.mode`](#the-colours). |
| `scheme NAME`, for each scheme | Sets `theme.scheme`. |
| `bar top`, `bar left` | Puts the bar along the top or down the left. |
| `launcher bar`, `launcher top`, `launcher center` | Sets where the launcher opens on the bar as it runs now: `launcher.position.horizontal` on a bar along the top, `launcher.position.vertical` on one down a side, which has no `launcher bar`. |
| `fps N` | Sets `animation.max_fps` to N, from 0 to 1000. |
| `scale N` | Sets `scale` to N, from 0.5 to 3. |
| `hud` | Hides or shows the figures in the corner, as `tonish msg hud` does. |
| `draw always`, `cpu only` | Turns drawing always, or drawing on the CPU alone, on or off, as the [About area's](#the-about-area) toggles do. |
| `settings`, `about` | Opens the [settings](#changing-settings-in-tonish), or shows their [About area](#the-about-area), opening them where they are closed. |
| `q` | Closes the settings' window, as `settings close` does, as vim's `:q` closes a window; `quit` ends tonish. |
| `brightness` | Opens [the brightness's](#the-brightness) panel on the launcher's monitor, from the widget on its bar, or from the bar's middle without one. |
| `youtube`, `youtube LINK` | Opens [the video's](#the-video) card, or plays LINK in it, as `video play` does: a link that starts with `http://` or `https://`, or a file that is there, by its full path or from `~`. |
| A message | Every [message](running.md#messages) that does something, as `tonish msg` sends it, such as `clock toggle`, `power sleep`, `notifications dnd`, `awake on`, `brightness up` or `quit`. |

`set`, `toggle` and `reset` take every setting the settings have a value to type for, by its name in `config.luau`. Each row says the setting's label, where it is in the settings, and its value now. A setting is found by a word of its name, a part of it between dots, underscores and dashes too, as `thick` finds `bar.thickness`, or by a word of its label, as `used` finds `launcher.apps.frequent`, Most Used First. After a setting, the list holds the values it takes:
- a number, within the range of its slider in the settings, which the row before anything is typed gives, with the value now;
- a time of day as `config.luau` writes it, such as `set notifications.dnd.morning 07:30`;
- `on` or `off`;
- the words of its choices, as `config.luau` writes them, such as `outlined`;
- a text, the rest of the line, spaces and all, such as `set clock.format {:%H:%M}`;
- a colour, `scheme`, a role of the scheme such as `accent`, or one of its own as `#rrggbb`;
- a font, a family fontconfig has; the scheme, a scheme's name.

A number out of its range, or on its way into it, as the 3 of a 30, shows the setting's value now and its range, such as `Now · From 10 to 64 px`, and Enter sets it as it is; so does a time on its way to `HH:MM`. Any other value the setting doesn't take has no row, and Enter does nothing. `toggle` lists only the on-or-off settings, and `reset` only those the settings or the command line set, with everything a row sets, as all of a preset's springs. The Bar area's widgets, which are dragged, and the About area's figures have no value to type, and are left out. A message that only prints, such as `clock` alone or `power show`, is left out too, and so are `vim` and `launcher`, which are the command line itself: the launcher closes as a command runs, and has nowhere to show an answer. So are `video play`, `video seek`, `video volume` and `video speed`, which need a word after them: `youtube` plays a link. So are the power modes' words to the NZXT cooler, `nzxt power-saver`, `nzxt balanced` and `nzxt performance`, which `powermode` has. A message's row that can't do what it says now is crossed out, faint and struck through, with why in place of what it does, and Enter or a click on it runs nothing and leaves the line open: the power mode's switches that would set no mode, such as `Locked: GameMode holds performance` or `This machine has no performance mode`; the NZXT's `next`, `quiet`, `normal` and `full` while the game mode runs its own NZXT mode, `The game mode runs full until it is off`; the power menu's entries logind says the machine can't do, `This machine can't do it, logind says`; `q` and `settings close` while the settings' window is closed, `The settings window isn't open`; `notifications test` while tonish shows no notifications, such as `Another program shows notifications`; and `layout` outside Hyprland, `Hyprland isn't running`. The rows say so as of the line's opening. A message that fails all the same logs a warning.

A setting that a command sets is kept in `changes.luau`, as one set in the settings is. The commands you used come first, the newest first, with how long ago, then those that start with what you type, then those with a word that starts with each word you type, as `sch cat` finds `scheme Catppuccin`; a word starts after a dot, an underscore or a dash too, as `saver` finds `powermode power-saver`. A number after `fps` or `scale` makes a command of its own, such as `:fps 75`. tonish keeps the commands used in `~/.local/state/tonish/command-line`, as many as `command.history` keeps.

### From a key

`tonish msg launcher toggle` opens the launcher, whether a bar holds it or not, or closes it, and `tonish msg vim` opens it on the command line, a `:` typed, as `:` starts a command in vim; see [Messages](running.md#messages). Bound to keys in your compositor:

```text
# sway
bindsym $mod+space exec tonish msg launcher toggle
bindsym $mod+Shift+semicolon exec tonish msg vim

# Hyprland
bind = SUPER, space, exec, tonish msg launcher toggle
bind = SUPER SHIFT, semicolon, exec, tonish msg vim
```

A compositor started outside your login shell may not have `~/.local/bin` in its `PATH`: give tonish's full path there. Opened from a key, the launcher has the keyboard but takes no grab, so a click beside it doesn't close it; Escape does, and so does `tonish msg launcher close`.

## The sound

The sound, `"sound"` in [`widgets`](#the-bars-widgets), shows a speaker on the bar, an [icon](#icons) with as many waves as the volume of the output in use is loud, muted in the alert colour, and with `percent`, the volume after it. While apps play, their icons are [badges](#badges-on-the-icons) on its corner, stacked; while one records, a microphone shows too, with the icons of the apps that hear you on its corner. The wheel over it turns the volume by `step` per cent a notch, up to `most`. Its [hover](#hovers) leads with the output's volume, or `muted`, then the input's, and the apps that play or hear you, as far as it has room.

A left click on it opens its panel, which hangs from the bar as the clock's does. At its top, as on the clock's, are its picture and its title, with the output in use under it, and beside them its figures large: the output's volume, with the output's name under it, and with `input`, the input's, with the input's name; a muted one's says `Muted`, as its volume would tell of a sound nobody hears. Under them, it has the output's volume, a slider with a button that mutes it, and after its figure the button that sets the output's [ceiling](#a-ceiling-for-a-loud-device); with `input`, the input's the same way, without that button; with `apps`, a slider for each app that plays; and the output and the input in use, each a field that unrolls the others to choose from. The wheel over a slider turns it as over the bar.

The sound comes from `pactl`, which speaks to PipeWire through pipewire-pulse as to PulseAudio, and which tonish follows with `pactl subscribe`, reading everything again after each burst of changes; the apps' levels come from a `parec` for each stream that plays. Without `pactl`, or without a sound server for it, the widget says that there is no sound, its panel says which under its title, the indicator never shows, and tonish logs a warning, then tries again every ten seconds without another until it reads the sound. tonish follows the sound only while a bar holds the widget, a message has opened its panel without one, or `indicator` is on, from when one first does, and runs the `parec`s only while a bar holds the widget or its panel shows, whose icons show what plays. `tonish msg sound` prints the output's and the input's volume, such as `output 40% input 80%`, and `tonish msg sound toggle` opens or closes its panel; see [Messages](running.md#messages).

### A ceiling for a loud device

Some devices are loud even at their lowest volumes, such as a soundbar whose own amplifier starts high, which leaves most of a slider too loud to use. A ceiling makes a volume of the device's own tonish's 100 %, and everything tonish shows and sets for that device then runs from 0 to 100 % of the ceiling: the panel's slider and figures, the figure on the bar and its hover, the wheel, the indicator and `tonish msg sound`. With a ceiling of 40 %, tonish's 50 % is the device's own 20 %, and a notch of the wheel of 5 % is 2 % of the device's own. Other programs, such as pavucontrol and `wpctl`, still show the device's own volume, and the sound server turns it into decibels as it always does; an app's volume, a share of its device's, takes no ceiling.

Beside the output's volume on the panel, a button reads Set as 100%: a click on it makes the output's volume as it is now its ceiling, which tonish then shows as 100 %. Once the output has a ceiling, the button reads Reset, which gives the device its whole range back at the volume it has, and tonish then shows that volume as a share of the device's full one. The button keeps the ceiling in `changes.luau` as `sound.ceilings`, by the device's name, as it keeps what the [settings](#changing-settings-in-tonish) set, beside any other device's, and Reset writes 100 there, since `changes.luau` can't take out a name that `config.luau` sets. A ceiling for an input, which the panel has no button for, can be set in `ceilings` in `config.luau`. A device another program or its own buttons raise past its ceiling shows over 100 % in tonish, and the indicator's meters stop at `most`.

### The indicator

With `indicator`, a change of the volume or the mute of the output or the input in use brings the indicator out, whether it comes from the keys, the wheel, the panel or another program, such as pavucontrol or `wpctl`. It comes out of the right edge of the monitor in focus on Hyprland, or elsewhere of the monitor the pointer was last on, at its `indicator_place` between the bar and the monitor's bottom corner, at the top, in the middle as shipped, or at the bottom, and at one with the frame where a frame runs down that side. It holds the output's level above the input's, each an icon, an upright meter and its figure, in `output_color` and `input_color`, the colour scheme's accent and second colour as shipped; the level that changed is at full strength and the other faint. Every meter runs up to `most`, with a mark at 100 % where `most` is higher, and in `amplified_color` past the mark, the alert colour as shipped; a muted level keeps its meter, faint, and its icon is struck through. A meter moves to each change from the level before it, on a spring as stiff as `level_stiffness`, rather than jumping: a key held down moves it in one motion, and its figure counts along with it to the new volume and ends on the volume set. A mute fades the meter to faint and keeps its length, while the figure says muted at once. It goes back into the edge `indicator_duration` seconds after the last change, 1.5 as shipped. Its corners are as round as `hover.radius`, and those that join it to the edge as `hover.inverse_radius`, so that it hangs from the edge as a [hover](#hovers) hangs from the bar. With [`border`](#the-settings), a line as wide as the bar's, in [`border_color`](#the-settings), runs round it, and on into the frame's line, or beside the power menu the menu's, at its concave corners. `indicator_scale` sizes its icons, meters, figures and the gaps between them, as a share of the bar's text size, while `indicator_padding` is the room round its levels and between them, in pixels at any size, and the indicator is as deep as they need with that room. Beside the [power menu](#the-power-menu), it hangs from the middle of the menu's side, wherever `indicator_place` puts it otherwise, since that side is short and grows as the menu opens.

With `edge`, resting the pointer on the monitor's right edge for 150 ms, below the bar and above the corner, brings the indicator out there, with both levels at full strength. It stays while the pointer is on it, and goes 0.6 seconds after the pointer leaves it. While it goes back in, the pointer brings it out again only over what still shows of it, and does nothing where it has already gone. The wheel over a level turns it by `step` per cent a notch, up to `most`, and a click on a level's icon mutes it or unmutes it. A press on a level's meter, or beside it across the level's column, sets the level to where the press is along the meter, up to `most` at its top. Held, the meter and its figure follow the pointer at once, without easing, wherever the pointer goes, until the button goes up, and the indicator stays out meanwhile. The edge is a strip 2 pixels wide, under fullscreen windows, so that a game or a video never catches the pointer there.

Over a fullscreen window on Hyprland, a change shows what `fullscreen` says instead: as shipped, a line along the monitor's edge, out of the way of a game or a video; the indicator as anywhere else, out of the right edge over the window; or nothing until the fullscreen ends. The line runs along the edge `line_edge` gives, the bottom as shipped or the top, `line_length` per cent of the monitor's width long, in the middle of the edge. At its whole length it runs under the monitor's corners, where [`corners.over_fullscreen`](#the-settings) keeps them, and shorter, its ends are round. It shows the level that changed, in colours of its own, `line_output_color` or `line_input_color`, the scheme's accent and second colour as shipped, over a track behind it in `line_track_color` as strong as `line_track_opacity`, the scheme's surface at 60 % as shipped. It moves as the meters do and fades to faint as it is muted, with a mark at 100 % in `line_mark_color`, white as shipped, at 70 %, and `line_amplified_color` past it, the scheme's alert as shipped. `line` sets its look:

- Glow, a thin line under a soft halo of its colour, `line_amplified_color` past the mark as the line is, which flares while the level moves and settles to a faint glow;
- Segments, a segment for each `step`, the one the level is in filled partly, which light one after another from the left as the line comes, and go from the right as it goes; on a short line, fewer segments, each more than a step, so that none is narrower than 6 pixels;
- Sink, a thick line that slides out of its edge as it comes, and back as it goes, and sinks to half its height while muted.

`line_thickness` makes each look thicker or thinner, from half to three times its own, and Sink's slide as long; Glow's halo and the mark at 100 % keep their sizes. A line already out keeps its look, thickness, edge and length until it goes. The line takes no clicks, and the monitor has no edge to catch the pointer until the fullscreen ends. Outside Hyprland, tonish can't tell which monitor shows a fullscreen window, so the levels always come out of the right edge, over a fullscreen window too, whatever `fullscreen` says.

A change of the settings reaches the indicator while it is out: a new `most` eases its meters to their new share, new colours show at once, and a new `level_stiffness` moves the next change. A new `indicator_duration` counts from the next change, rather than sending the indicator back the moment it is set shorter. Only its place, its size and the size of its box, and the line's look, thickness, edge and length, wait until it comes out again.

A change of the device in use, such as headphones plugged in, shows nothing, though an indicator already out moves to the new device's level, and neither does a change of an app's own volume.

## The video

The video, `"video"` in [`widgets`](#the-bars-widgets), plays a video in its card, with mpv: a page of any site yt-dlp knows, such as a YouTube video's, or a file. It is on no part of the bar as shipped, and its card opens without it too, from a [message](running.md#messages) or the launcher's [`:youtube`](#the-command-line-after-a-). On the bar, it is a screen with a play mark on it, an [icon](#icons) as large as the others, in the colour scheme's accent while a video plays, and faint while none does or it is paused. Its [hover](#hovers) leads with the title of what plays, with its time, or says `nothing playing`.

A left click on it opens its card, [`width`](#the-settings) wide, with the video at its top, at 16:9. `tonish msg video play LINK` plays a link or a file, by its full path, in place of what played, and opens the card; see [Messages](running.md#messages). Under the video, while one plays or is paused, are its controls:

- the timeline, which a press seeks to, which follows a drag until you let go, and which the wheel seeks 5 seconds a notch;
- four buttons: a check mark, which marks the video [finished](#where-a-video-was-left) and stops it; play and pause, which plays the video again from its start once it has ended; stop; and fullscreen, which [fills the monitor](#fullscreen) with it;
- the speaker, which mutes the video and unmutes it, and its volume, which a press or a drag sets, and the wheel turns by 5 a notch.

Under them are the video's title, as the site or the file names it, and its time, such as `1:42 / 6:05`, with its speed after it where it isn't 1×, and `paused` or `ended`. A click on the video pauses it or plays it on. With nothing playing, the card says how to play something, or shows your [recommendations](#the-recommendations). While the card has the keyboard, these keys control the video:

| Key | What it does |
|---|---|
| Space | Pauses it, or plays it on. |
| Left, Right | Seeks 5 seconds back or on. |
| Up, Down | Turns the volume up or down by 5. |
| m | Mutes it, or unmutes it. |
| `<`, `>` | Plays it a step slower or faster: 0.25×, 0.5×, 0.75×, 1×, 1.25×, 1.5×, 1.75×, 2×, 2.5× and 3×. |
| f | Fills the monitor with it, or takes it back to the card. |
| Escape | Takes it back to the card from the whole monitor, or else closes the card. |

Closing the last card that shows the video pauses it, sound and all, and opening the card again plays it on, unless you paused it. While no card shows it, mpv keeps it loaded for an hour, so that it carries on at once; after that it lets it go, and the next opening loads it again where it was. `tonish msg video stop` stops it and forgets it.

The video needs libmpv, mpv's library, from mpv 0.38 or later, which tonish loads as a video starts, and yt-dlp for a page; see [Installing](installing.md#from-a-release). Without libmpv, the card says `needs mpv (libmpv)`. mpv draws the video with OpenGL ES, on the [GPU](running.md#the-gpu), into a surface of its own under the card, which the card leaves a hole in, so that it never waits for the bar or the cards, nor they for it. Without the GPU, as with `--disable-gpu`, the sound plays alone, and the card says `needs the GPU, playing the sound only`. A link that fails, such as one yt-dlp can't find a video in, leaves `could not play the link` on the card, and mpv's reason in place of its time. While the card grows, folds or moves, a dark box stands in for the video, which shows once the card is fully open.

### The recommendations

With [`login`](#the-settings) naming the browser that holds your YouTube login, the card shows your YouTube recommendations while nothing plays, under the heading Recommended, with how many there are and when they loaded: a row for each video, with its thumbnail, its length or `LIVE` on it, its title on two lines at the most, and its channel. The wheel scrolls them. A click on a row plays its video in the card. A right-click marks it [finished](#where-a-video-was-left), and it goes from the list; so do the videos you finished. A row you started has a line along its thumbnail's bottom, as long as the share you watched.

They load as the card opens, once the last load is more than 10 minutes old, and at the refresh button beside the card's × or `tonish msg video refresh`. tonish asks yt-dlp for the first 50 of YouTube's `:ytrec` feed, with `--cookies-from-browser` and your login, on a thread of its own, and ends it after 30 seconds without an answer; curl then fetches the thumbnails tonish doesn't have into `$XDG_CACHE_HOME/tonish/video`, `~/.cache/tonish/video` by default, which keeps those of the last load alone. Without yt-dlp the card says `needs yt-dlp`, and where the browser holds no YouTube login, `no recommendations: log in to YouTube in that browser`. mpv plays with the same login, for a video that asks for it.

### Where a video was left

tonish keeps how far you watched each video in `$XDG_STATE_HOME/tonish/video-watched`, `~/.local/state/tonish/video-watched` by default: the 500 watched last, a YouTube video by its id, whatever form its link takes, and anything else by its link or its path. A video played again starts where you left it, unless you left it within its first 10 seconds, or finished it. A video counts as finished once it plays into its last 5 %, as many end with credits, or to its end, or when you mark it so with the check mark or a right-click on its row. A live video keeps no place.

The video in the card is kept apart, in `$XDG_STATE_HOME/tonish/video-current`: where it is, whether it is paused, its volume, its mute and its speed. tonish started again, as after an [install](running.md#a-new-build), loads it as it was at the card's first opening. Stopping it, or marking it finished, forgets it. Both files are written as the video stops or the card closes, as tonish ends, and every 30 seconds while a video plays, so that a crash loses no more than that.

### Fullscreen

The fullscreen button, f, a double click on the video, or `tonish msg video fullscreen` fills the card's monitor with the video, over every window and the bar, from the same player, so that nothing loads again. The controls show over its bottom while the pointer moves, and fade 2 seconds after it stops. A click anywhere on that monitor is the video's: on the controls while they show, or else on the video, which pauses it or plays it on. The card stays open under it while the pointer is on another monitor, as you would watch a video there, and a click on another card takes the video back to its card. The same keys, the button, a double click or the message take the video back to its card, and so does Escape. A video whose sound plays alone, without the GPU, doesn't fill the monitor.

### How a video loads

A YouTube video loads without your login first, which yt-dlp is faster without, and loads again with it only where yt-dlp says the video asks for it, such as one for adults. Where YouTube asks this machine to prove it is no bot, every YouTube video loads with the login from the start for an hour. With the login, yt-dlp asks one of YouTube's clients for the video rather than two, which is faster, and leaves out the formats only YouTube Premium has.

So that a recommendation starts at once, tonish has yt-dlp resolve the first three rows as the card opens, and a row the pointer rests on, two at a time, before you click, so that the click doesn't wait seconds for yt-dlp. tonish keeps an answer for an hour, in its memory alone, since an answer made with the login holds the browser's cookies, and hands it to mpv's yt-dlp hook through a script and a named pipe that only you can read, in `$XDG_RUNTIME_DIR/tonish/video`, which go once mpv is done with them, and as tonish ends.

## The brightness

The brightness, `"brightness"` in [`widgets`](#the-bars-widgets), sets each monitor's brightness on its own. It is on no part of the bar as shipped, and its panel opens without it too. On the bar, it shows a sun, an [icon](#icons), and with `percent`, on a bar along the top or the bottom, the level of the monitor the bar is on after it; the sun is faint, and a dash stands for the level, while that monitor has no level tonish can set. The wheel over it turns that monitor by `step` per cent a notch, to the nearest whole step, so that its figure reads round. Its [hover](#hovers) leads with that monitor's level, by the monitor's name, then the others', or `none` for a monitor without one.

A left click on it opens its panel, which hangs from the bar as the clock's does. At its top are the sun, its title and how many monitors there are, and beside them the first two monitors' levels, large, each under the monitor's name and over its model, or a dash over why it has none. Under them is a row for each monitor, in the order of their names: a monitor's picture, its name, such as `DP-1`, and its model, such as `PG27UQR`, after it, fainter, over a slider, and its level at the right. A press on a slider sets that monitor there, and a drag moves it as you go; the wheel over a row turns that monitor as over the bar. A set took about 72 ms on the monitors tonish was tried on, so during a drag the monitor trails the slider a little. The panel is as deep as the monitors need, whether their levels have come or not.

The monitors are those the compositor has, so one that it has turned off has no row. tonish sets an external monitor's brightness over DDC/CI, which the monitor speaks on its I²C bus, the bus that also carries its EDID, without `ddcutil` or any other program. It finds which bus is which monitor's from the link to its bus that amdgpu's and i915's connectors have in `/sys/class/drm`, or, as NVIDIA's have none, by the EDID each bus carries, read only on the buses of a display controller, never on another bus, such as the SMBus, which holds the memory's chips. A monitor on USB, as Apple's are, takes no DDC/CI over I²C. tonish needs two things for it:

- the `i2c-dev` module, which makes a file for each bus, `/dev/i2c-N`: `sudo modprobe i2c-dev` loads it until the machine starts again, and a line `i2c-dev` in a file in `/etc/modules-load.d/` loads it at every start;
- access to those files, which only root has unless a udev rule gives it: ddcutil's rule, `60-ddcutil-i2c.rules`, gives it to the user at the seat for the buses of display controllers, and i2c-tools' gives it to the `i2c` group, which you can join.

ddcutil's package brings both, the rule and a file in `/usr/lib/modules-load.d/` that loads `i2c-dev`, though tonish runs nothing of ddcutil's.

On a laptop, the built-in screen, whose connector is `eDP`, `LVDS` or `DSI`, goes by its backlight in `/sys/class/backlight` instead, which tonish sets through logind, as logind lets the user of a session do without root. Where there are several, it takes the firmware's, then the platform's, then a raw one, as the kernel's documentation asks. A backlight goes no lower than 1 % of its most, since on many laptops 0 turns it off and leaves the screen black. This has been tried in tonish's tests only, on no laptop.

A monitor whose level tonish can't set keeps its row, greyed, without a slider, and says why where the slider would be:

| The row says | Why |
|---|---|
| Finding… | tonish has yet to find how to reach it. |
| No DDC/CI | No bus is the monitor's, as none is for sway's headless monitors, or the monitor doesn't answer DDC/CI, as one with DDC/CI turned off in its own menu doesn't. |
| No access to I²C | The bus's file refuses you; see above. The [log](logging.md) warns once. |
| i2c-dev isn't loaded | There are no `/dev/i2c-*` files to try. The log warns once. |
| No logind to set its backlight | A laptop's built-in screen, without logind to set its backlight. The log warns once. |

A set that fails leaves a warning in the log, and the slider stays where you left it until tonish next reads the levels.

tonish reads the levels as it finds the monitors and as the panel opens, and polls nothing: a change made with a monitor's own buttons shows the next time the panel opens. It does this on a thread of its own, from the first time a bar holds the widget, a message needs the levels or the command line opens its panel, which waits between jobs with no bus open; it finds the monitors again whenever one comes or goes. [`tonish msg brightness`](running.md#messages) prints every monitor's level, such as `DP-1 80% DP-3 75%`, waiting up to a second for the monitors to be found; `open`, `close` and `toggle` open and close its panel on the monitor in focus, which outside Hyprland is the one the pointer was last on, below the widget on its bar or below the bar's middle without one; and `up` and `down` turn the monitor in focus by `step` per cent, for the keys that set the brightness:

```text
# sway
bindsym XF86MonBrightnessUp exec tonish msg brightness up
bindsym XF86MonBrightnessDown exec tonish msg brightness down

# Hyprland
bindel = , XF86MonBrightnessUp, exec, tonish msg brightness up
bindel = , XF86MonBrightnessDown, exec, tonish msg brightness down
```

`:brightness` on the launcher's [command line](#the-command-line-after-a-) opens the panel too, on the launcher's monitor.

## The network

The network, `"network"` in [`widgets`](#the-bars-widgets), shows the connection in use on the bar, its VPN and Tailscale. Its picture is a wire for a wired connection, a sonar for Wi-Fi, a dot under three arcs lit as strong as its signal, or a mark of its own offline, with two [badges](#badges-on-the-icons) on its corner: a shield while a VPN, or Tailscale's exit node, carries your traffic, and Tailscale's mark, three by three dots, while Tailscale is up, peeking out from under the shield where both show. The country of a Proton server that carries the traffic is in the hover and on the panel. On a bar along the top or the bottom, more follows the picture:

- with `signal`, the Wi-Fi network's signal in dBm, such as `-56 dBm`: the nearer 0, the stronger;
- with `label`, the connection's name, or the Wi-Fi network's.

As tonish connects to Wi-Fi, and as the signal gains or loses an arc, a wave runs out from the sonar's dot through its arcs, lighting each toward the colour scheme's accent, or toward the text where the accent is too near the icons' own colour to show, as in a scheme whose accent is a grey; at no other time does the sonar move. Its [hover](#hovers) leads with the connection's name, under whether it is wired or Wi-Fi, then the VPN, by where its Proton server is, such as `Frankfurt, Germany`, by its connection's name for another VPN, or `off`, then how many of your other machines are on in Tailscale, then Wi-Fi's signal and the address, as far as it has room.

A left click on it opens its panel. At its top, as on the clock's, are its picture and its title, with the route your internet traffic takes under it, on two lines where it needs them, in the system's names: the device it leaves your machine by, then the VPN's server or connection, or Tailscale's exit node, where one carries it, then the internet, such as `eno2 → DE#775 → internet`, `wlan0 → internet` without a VPN, or `eno2 → laptop → internet` through an exit node; offline, it says `Offline`. Beside them are two figures large: the connection's signal, on Wi-Fi in dBm, or as a percentage where the kernel gives no dBm, with the network's name under it, or on a wire the link's speed, such as `1 Gb/s`, with the interface under it; and the ping, with its rating under it, as the [traffic's](#the-traffic) panel rates it. The ping is the traffic's: the network starts no ping of its own, so it shows only while a bar holds the traffic with `ping` on, and else says `the traffic's ping is off`. Under them are three tiles, the connection, the VPN and Tailscale, each in the accent while it is up, with its state in a few words, such as `Wired connection 1`, `Germany` or `9 of 11 on`. A click on a tile opens its page under them, sliding in from the side of its tile, and changes nothing else. The panel opens on the page that was open last, and the first time on the VPN's. The three pages are one height, so the panel keeps its size as you change between them, and each page's list scrolls with the wheel; each goes back to its top as the panel closes. What you type goes to the field of the page open, the Wi-Fi password on the connection's and the search on the VPN's; Escape empties the field first, and a second Escape closes the panel. Both edit as the settings' [text fields](#changing-settings-in-tonish) do: Left, Right, Home and End move the caret, Ctrl+V pastes, and Ctrl+A selects the whole text, which typing, a paste, Backspace or Delete then replace. Ctrl+C copies the search, and Ctrl+X cuts it once it is selected; from the password they copy nothing, as from any password's field.

### The connection

The connection's page has the wired and wireless devices, each with its state and address, which a click brings up or down. A VPN's device, Tailscale's among them, is on the VPN's or Tailscale's page instead. Where there is a Wi-Fi card, its radio follows, with a switch, and the eight strongest networks in reach, which the card looks for again as the panel opens while its radio is on. A click on one joins it. For a secured one that NetworkManager keeps no connection for, a click opens a field under its row instead, which takes the keyboard and shows a dot for each character typed: Enter joins with the password, and Escape, or another click on the row, leaves the field. tonish makes a connection for the network, and hands the password to NetworkManager in a file only you can read, in `$XDG_RUNTIME_DIR/tonish`, never on a command line, where other programs could read it; the file goes as soon as NetworkManager has it. Where the password is wrong, tonish deletes the connection it made, and the row says `refused`.

### The VPN

The VPN's page is one tile, `VPN`, with a switch on its title that brings the VPN up or down. Beside the switch is where the VPN that is up goes out: its Proton server's city and how busy the server is, such as `Frankfurt · load 41%`, or the country where Proton gives no city, or the VPN's name where it is no server of Proton's. Where the last change was refused, it says what refused it instead, even while a VPN is still up, and with no VPN up, how many countries Proton offers, such as `Proton · 149 countries`; a note too long for the room is cut short.

Under the title come Proton VPN's countries, three and a half rows of them at a time, which scroll, each with the fastest server it has, by Proton's own score, which a click joins. Each country shows its flag, the one Proton's app shows, or its code where the app isn't installed. While nothing is typed, `Fastest`, the fastest server of all, leads them; under it `Recent`, the three countries you joined most, by how often and how lately: each join counts half as much for every 30 days since; and then `Other VPNs`, the VPNs NetworkManager keeps besides Proton's, WireGuard's and its plugins', each of which a click brings up or down. A join counts once tonish sees the connection up on a server of that country, so a join that fails counts nothing. Every country follows, by its name. Typing finds a country, by its name or its code, in a field over the list, which takes the keyboard and hides `Fastest`, `Recent` and `Other VPNs`; Enter joins the first country found, or the fastest server with nothing typed. Without Proton's list of servers, the other VPNs are rows under the title instead, and with no VPN at all, the tile says `No VPN set up`.

Without a connection to Proton, Proton's WireGuard files in your downloads, from your Proton account's page, show under the title to import; a server is joined by putting it in the peer of such a WireGuard connection, whose key NetworkManager keeps and tonish never reads. Without a file to import either, the page says where to get one.

### Tailscale

Tailscale's page has a switch, which runs `tailscale up` or `tailscale down`, and your tailnet's name, with this machine's name and address. Under it is the exit node, the machine your internet traffic goes out through, or `none`. A click on it lists the machines that offer to be one, and `None`: a click on a machine sends your traffic out through it, with `tailscale set --exit-node`, and `None` sends it straight out again. Where none of your machines offers to be one, the row says so. Then come your other machines, those online first, then by name, each with its system, its address, and `online` or how long ago it was last seen. Tailscale lets you change it only once you are its operator: where it refuses, the page says to run `sudo tailscale set --operator=$USER` once. Without Tailscale, the page says it is not installed.

### Where it comes from

The network comes from NetworkManager, through `nmcli`, which tonish follows with `nmcli monitor`, reading everything again at each change, and from `ip` for the route the traffic takes. NetworkManager gives the signal only as a percentage, which lights the arcs; the dBm come from the kernel's `/proc/net/wireless`, which tonish reads every 5 seconds while it is on Wi-Fi with `signal` on. A kernel without that file, or a card whose driver doesn't tell its signal, shows no dBm.

The VPNs come from NetworkManager too, through a second `nmcli monitor`; Proton's servers from the list Proton's app keeps in `$XDG_CACHE_HOME/Proton/VPN/serverlist.json`, `~/.cache/Proton/VPN` by default; and a Proton connection the app made goes up through Proton's own Python library, with the session the app keeps, where it is installed. The countries' flags are the app's own pictures, in the folder Python finds the app in, so tonish ships none. Tailscale's state comes from `tailscale status --json`, read along with the VPNs: at each change NetworkManager tells of, as the panel opens, and every ten minutes. The countries you joined are kept in `$XDG_STATE_HOME/tonish/countries-used`, `~/.local/state/tonish` by default.

Without NetworkManager, the widget says so. tonish follows the network, the VPNs and Tailscale only while a bar holds the widget. The network has no message.

## Bluetooth

Bluetooth, `"bluetooth"` in [`widgets`](#the-bars-widgets), shows its rune on the bar, in the accent while a device is connected and struck through while the adapter is off, with a [badge](#badges-on-the-icons) of each connected device's kind on its corner, and with `label`, the device's name after it. Its [hover](#hovers) leads with the first device connected, with its battery where it tells one, then the others, as far as it has room; with none, it says whether Bluetooth is on.

A left click on it opens its panel. At its top, as on the clock's, are its rune and its title, with the adapter and whether it is on under it, and beside them two figures large: how many devices are connected, with their names under it, or how many are paired while none is, and the lowest battery among them, with whose it is under it, or `none reported`; while the adapter is off, both say so. Under them are a switch that turns Bluetooth on or off, the paired devices, which a click connects or disconnects, and under a switch that looks for devices, those in reach, which a click pairs. Bluetooth comes from BlueZ, on the system bus. Without it, the widget says so, its panel under its title; tonish tries to reach the bus again as a bar takes the widget, and at each change of the settings or the monitors while one holds it. tonish follows BlueZ only while a bar holds the widget. Bluetooth has no message.

## The power menu

The power menu, `"power"` in [`widgets`](#the-bars-widgets), shows the power symbol on the bar. A left click on it, or [`tonish msg power toggle`](running.md#messages), such as from a key, opens the menu out of the monitor's right edge, halfway between the bar and the bottom corner, or out of the bar where that edge is too short for it, and it stays where it opens, as a menu does. While it is out, the sound's [indicator](#the-indicator) comes out of its left side. One already out as the menu opens stays where it is until the menu's side reaches it, then moves out with it, and goes back into the edge with the menu as it folds. Under a line that says how long the machine has been up, such as `up 2 d 4 h`, the figure in the accent, with a tick at its right for each day of the first week, filled in the accent, the day under way from the bottom as far as it has gone, and `7+` before them past a week, it shows the switch that [keeps the machine awake](#staying-awake), and under that it lists `power.entries`, each its name, its letter on a cap and its symbol, but those logind says the machine can't do at all, such as Hibernate without swap.

A letter picks its entry; the arrows or J and K move the mark, round from either end and over the switch's line too, and Enter picks the entry marked; a click picks the one under the pointer, which marks the row it moves onto. A picked entry counts `countdown` seconds down before it runs: its row turns to the scheme's alert colour, a line under it fills as the seconds pass, its cap shows the seconds left, each rolling over the one before, and the line at the top says what runs in how many seconds, with a Stop button at its right. Its letter or Enter again runs it at once; a click on its row, the Stop button or Escape stops it; and the arrows, J and K leave the mark on it. Escape with no countdown closes the menu, and a menu closed some other way, as by `tonish msg power close`, stops its countdown. Once an entry runs, the menu folds, with that row still lit and its line full. As the menu opens, the line at the top and then each row rise into place one after another, the mark fades in where it is, and nothing overshoots.

A click outside the menu closes it, however it opened, from a key too, and as with [any panel](#panels), the click doesn't reach the window under it. The menu also closes once it has been idle for [`power.idle`](#the-settings) seconds, with no key pressed and the pointer off it: each key starts the time again, and so does the pointer leaving the menu. While the pointer rests on the menu, or an entry counts down, it stays, so that an entry never goes from under the pointer, and Escape can stop a countdown; the pointer on the power symbol on the bar doesn't hold it. [`panel.close_after`](#the-settings) leaves the menu alone.

Lock and Log out run the commands `lock` and `logout` where they are set; Log out ends Hyprland where it runs; the rest, and Lock and Log out without a command, go to logind, on the system bus, where polkit may ask for your password first. Firmware has logind restart into the firmware's setup.

`tonish msg power` prints the entries the machine can do, by name, and `tonish msg power ENTRY`, such as `tonish msg power sleep`, runs one at once, without the menu or a countdown; `toggle`, `open` and `close` work on the menu; see [Messages](running.md#messages).

### Staying awake

The line at the top of the menu, Stay awake, with a switch, A on a cap and a cup, keeps the machine awake while it is on: nothing that waits for you to be idle acts, so the screens don't dim, lock, blank or power down, and the machine doesn't sleep for want of input. A click on the line, A, or Enter on its line turns it on or off at once; it never counts down, as it ends nothing, and an entry counting down goes on. While it is on, the power symbol on the bar wears a cup on its corner, a [badge](#badges-on-the-icons) in `icons.badge_colors.awake`. [`tonish msg awake`](running.md#messages) prints whether it is on, and turns it on, off or over, without the menu, for a key or a script, and with no power widget on any bar.

It holds two locks, because an idle daemon, such as hypridle or swayidle, may listen to either. tonish puts an idle inhibitor on each of its surfaces, which keeps the compositor from telling the daemon you are idle, but only while the surface shows; and it takes logind's inhibitor of `idle`, which `systemd-inhibit --list` lists as tonish's, `Stay awake`, and which holds whatever covers the screens, for a daemon that honours it, as hypridle does unless its `ignore_systemd_inhibit` is set, and for logind's own `IdleAction`, even while a fullscreen window covers every surface of tonish's. Without logind, or on a compositor without idle inhibitors, the other lock holds alone, and tonish logs a warning.

It stops nothing you ask for: the menu's entries, a lid, the power key and a command still do what they do, Sleep included. It stays on when tonish restarts, as after a new build, since tonish keeps a file, `tonish/awake` in `$XDG_RUNTIME_DIR`, while it is on, and a new session, where it would be easy to forget, starts with it off.

## The power mode

The power mode, `"powermode"` in [`widgets`](#the-bars-widgets), shows which of power-profiles-daemon's modes the machine runs in: a leaf for the power saver, a gauge for balanced, or a bolt for performance, [icons](#icons) all three. Without power-profiles-daemon, the gauge is struck through and faint. The wheel over it steps to the next mode that can be set now, up toward performance and down toward the power saver, no further than either, skipping those its panel crosses out. Its [hover](#hovers) leads with the mode, then why performance is held back, and each program that holds a mode. It is on no part of the bar as shipped. The power mode is not the [power menu](#the-power-menu), which locks, sleeps and powers off.

A left click on it, or [`tonish msg powermode toggle`](running.md#messages) with or without it on a bar, opens its panel, 300 pixels wide at the shipped text size. At its top are the mode's symbol, which pops as the mode changes, the title, and a line under it, which names the mode, or in the scheme's alert colour, the first of these that holds:

- `Locked:` and why no mode but the one in use can be set, such as `Locked: GameMode holds performance`;
- `Not switched:` and why power-profiles-daemon refused the last switch, until the next one or until the panel closes, such as `Not switched: governor is performance`, or `session not allowed` from a session that isn't the active one;
- `Held back:` and why performance, while it is in use, runs slower than it could, such as `on your lap` or `running hot`, or the reason as power-profiles-daemon names it where tonish doesn't know it;
- the first program that holds a mode, by the last part of its name, such as `Steam holds Performance`.

Under it, a slider has a stop for each of the three modes, Saver, Balanced and Performance, each with its symbol over the track and its name under it. The stop nearest the knob takes its mode's colour, the scheme's good colour for the power saver, its accent for balanced and its bad colour for performance, as the meters take them for low, middle and high, and the track fills up to the knob in those colours. A press anywhere on the slider puts the knob there, a drag moves it, and at the release it snaps to the nearest mode and switches to it; the wheel over the slider steps one mode. The knob waits at the mode asked for until power-profiles-daemon answers, and where it refuses, the knob springs back and the slider shakes. On a machine that runs on a battery, with power-profiles-daemon 0.20 or later, a switch under the slider, Follow the battery, has balanced save more power while it does, as power-profiles-daemon's `BatteryAware` has it. While the [NZXT cooler](#the-nzxt-cooler) has found a Kraken, a row at the panel's foot, NZXT presets, opens the settings at its part, where each [NZXT mode's](#the-nzxt-modes) preset is set. Which NZXT mode each power mode runs is set in the settings' Power Mode part, under Power.

A mode that can't be set now is crossed out, its symbol faint and struck through and a line through its name, and the slider skips it: where power-profiles-daemon doesn't offer it; where the CPU's governor is `performance` and the CPU takes no other energy preference, as intel_pstate and amd-pstate refuse any other while the governor is `performance`, which GameMode sets while a game runs; or where power-profiles-daemon refused a switch to it since the panel opened, for a reason other than the session. Once the game quits and GameMode sets the governor back, the modes come back in. With no mode but the one in use to set, the slider is locked: a press, a drag and the wheel do nothing. tonish reads the governor from `/sys/devices/system/cpu/cpu0/cpufreq` as the panel opens, after a refusal and at each notch of the wheel on the bar, and follows GameMode on the session bus while the panel shows, while [`gamemode.games`](#the-settings) has its games turn [the game mode](#the-game-mode) on, by the first monitor's settings, while the [NZXT devices](#the-nzxt-cooler) run a mode picked by hand, and while the game mode's hold waits for the governor to go back; the mode GameMode leaves the governor at is yours to change in its `gamemode.ini`.

`tonish msg powermode` prints the mode in use, such as `balanced`; `next` switches to the next mode that can be set, round from performance to the power saver; and `power-saver`, `balanced` and `performance` switch to that mode, each printing the mode set, or why none was, such as `error: this machine has no performance mode`; see [Messages](running.md#messages). A key can switch the mode:

```text
# sway
bindsym $mod+p exec tonish msg powermode next

# Hyprland
bind = SUPER, P, exec, tonish msg powermode next
```

The modes are power-profiles-daemon's, on the system bus, which writes them to the CPU and the platform; tonish writes nothing there itself. tuned-ppd, which stands in for it on Fedora, answers the same. Your session switches modes without a password, as power-profiles-daemon's polkit rules allow the active session. tonish follows power-profiles-daemon while a bar holds the widget or its panel shows, while a bar holds the [NZXT cooler](#the-nzxt-cooler) or its panel shows, and while it has found NZXT devices, which run the NZXT mode the power mode names, and asks it afresh for a message otherwise. Without it, the panel says so under its title.

## The NZXT cooler

The NZXT cooler, `"nzxt"` in [`widgets`](#the-bars-widgets), shows an NZXT Kraken liquid cooler with a screen, a Kraken Z, 2023, 2023 Elite, 2024 Elite RGB or 2024 Plus, and has it and an NZXT RGB Controller run one of three [NZXT modes](#the-nzxt-modes), Quiet, Normal and Full, each a preset of your own: the pump's and the fan's curves, what the Kraken's screen shows, and the lighting. On the bar it is a droplet, an [icon](#icons), in the colour of the NZXT mode that runs: the scheme's good colour for Quiet, its accent for Normal and its bad colour for Full, as the [power mode's](#the-power-mode) slider has them for the power saver, balanced and performance, gliding to a new mode's as the mode changes. After it comes the liquid's temperature, such as `34°`, in the scheme's alert colour from 47.2 °C and its bad colour from 59 °C, where the Kraken runs its pump and fan at full whatever their curves say. Without power-profiles-daemon, the droplet is in the bar's colour, tinted by the liquid as the temperature is. Before a Kraken is read, and without one, the droplet is faint and a dash stands for the temperature. Down a side, it is the droplet alone. Its [hover](#hovers), titled by the Kraken's model, leads with the liquid's temperature, then the pump's and the fan's speeds, such as `1800 rpm · 62 %`, and the NZXT mode that runs, such as `Normal`, or `Full · game mode` while [the game mode](#the-game-mode) runs it, or `Off` with `nzxt.control` off, when the droplet is in the bar's colour. It is on no part of the bar as shipped, and the NZXT modes run without it.

A left click on it, or [`tonish msg nzxt toggle`](running.md#messages) with or without it on a bar, opens its panel, 440 pixels wide at the shipped text size. At its top is the Kraken's model, with `and the RGB Controller` under it where tonish found one too, and beside it two figures: the liquid's temperature to a tenth of a degree, in the scheme's accent, or its alert or bad colour as on the bar, with the CPU's under it, and the pump's and the fan's duties, such as `62 · 40 %`, with their speeds under them. Under them, a chip for each NZXT mode, Quiet, Normal and Full, each with a dot in its colour, marks the one that runs, or Normal before tonish knows. A press on another runs it until the power mode switches or the game mode turns on or off, and the power mode stays as it is. While the game mode runs its own NZXT mode, the other chips are crossed out, faint with a line through their names, and a press on them does nothing, since the game mode's end would end the pick anyway; with `nzxt.control` off, every chip is crossed out and none is marked. A tile under the chips sums up the NZXT mode that runs in two lines. The first names it and why it runs: `Quiet, as balanced runs it` where the power mode names it, `Full for the game mode`, `Full until the power mode switches` where it was picked by hand, or `Normal without a power mode` without power-profiles-daemon. The second says what the pump and the fan follow, such as `Pump and fan follow the liquid`. Before tonish knows which mode runs, the tile says what the pump and the fan follow, then what the screen shows and the lighting, such as `Screen shows the liquid · Wave lighting`. With `nzxt.control` off, the tile says `Presets off` and `The devices keep what they were last set`. Settings…, beside them, opens the [settings](#changing-settings-in-tonish) at the NZXT part, under System, on the panel's monitor. Until tonish has looked for the devices, the panel is its title, NZXT, alone, with `Looking for NZXT devices…` under it, and then `No NZXT cooler found` where there is none. With an RGB Controller and no Kraken, it is titled RGB Controller, has no figures, and sums up the lighting alone.

### The NZXT modes

The cooler has three modes of its own, `nzxt.quiet`, `nzxt.normal` and `nzxt.full`, each a preset of the pump's and the fan's curves, what the Kraken's screen shows and the lighting. Each power mode names the one the devices run while power-profiles-daemon is in it, in [`powermode.nzxt`](#the-settings): the power saver runs Quiet, balanced Normal and performance Full as shipped, and any of them can run any NZXT mode, so that balanced can run Quiet, for example. The devices run it from tonish's start, whether or not a bar holds the widget, and switch as power-profiles-daemon does. While the game mode is on, they run the NZXT mode [`gamemode.nzxt`](#the-settings) names, Full as shipped, whatever the power mode names. A mode picked on the panel's chips or with `tonish msg nzxt` runs until the power mode switches, the game mode turns on or off, or GameMode puts the CPU's governor back after a game. After a game, while [the game mode's](#the-game-mode) hold on the power mode waits for GameMode to put the governor back, power-profiles-daemon still reports the mode held, so the devices run the NZXT mode that the mode it goes back to names instead, until tonish switches the power mode, after which they run the one the mode switched to names. Without power-profiles-daemon, they run the one balanced names. tonish writes nothing until it has first heard from power-profiles-daemon, or found it missing, so that a start never shows balanced's choice a moment before the active mode's. It writes only what differs from what it wrote last, so a change of the settings reaches the devices at once and moves nothing else. After the machine wakes from a sleep, since the Kraken comes back without its curves, and once a device is found again, after it was unplugged or a write to it failed, tonish writes the whole preset again. [The settings](#the-settings) list what each ships with.

A file written for an older tonish, which named the modes after the power modes, still reads as it did. `nzxt.power_saver`, `nzxt.balanced` and `nzxt.performance` are read as `nzxt.quiet`, `nzxt.normal` and `nzxt.full`; where a file sets both names, the new one's settings win, and the old one fills in only what the new one leaves out. `gamemode.nzxt`'s `Preset.PowerSaver`, `Preset.Balanced` and `Preset.Performance` are read as `NzxtMode.Quiet`, `NzxtMode.Normal` and `NzxtMode.Full`. The settings write the new names to `changes.luau` the next time they write it.

Each preset holds two curves for the pump and two for the fan, one on the liquid's temperature and one on the CPU's, and `source` picks the one that runs, so that switching the source loses neither. A curve is 2 to 8 points, each a temperature and a duty in per cent; between them the duty runs straight from one to the next, and flat before the first and past the last. A liquid curve runs from 20 to 59 °C, and the Kraken follows it by itself, a table of a duty for each whole degree that tonish hands it, with full at 59 °C. A CPU curve runs from 20 to 100 °C, from the CPU's temperature as AMD's k10temp, zenpower or Intel's coretemp give it, averaged over the last three readings so that the fans don't jump at every spike; tonish sets the duty at every reading, every `sample` seconds, and writes it only where it comes out at another whole per cent. The pump never runs under 20 %, which the Kraken holds it to anyway. As tonish ends, or restarts into a new build, it hands the Kraken back its liquid curves, so that the cooling never rests on tonish; a tonish that crashes, or is killed, leaves the Kraken at the last duty a CPU curve set, whatever the temperature, until tonish next starts.

The screen shows the liquid's temperature, as the Kraken draws it, black, or one of the pictures `nzxt.pictures` lists: a PNG, a JPEG or a GIF, cut to the screen's square from its middle and turned as `nzxt.orientation` says, a GIF with every frame and its timing, over black where it is transparent. The list names the files where they are, and tonish copies none of them: a file moved away is missing. Black sends a black picture and turns the backlight off, whatever the brightness, since a black picture alone glows grey; leaving it, tonish turns the backlight up again once the next picture or the liquid shows. tonish sends a picture as it becomes the one shown, and again whenever it finds the Kraken, since the screen may forget it when the Kraken loses power. A GIF larger than the screen's memory, 24,320 kB once made to its size, is refused, and so is a picture to the Kraken 2023 on its firmware 2, which takes pictures in a way tonish doesn't know; the settings say why under the pictures, and the [log](logging.md) warns of it. The lighting is the same on all the RGB Controller's channels: one of its effects in up to as many colours as the effect takes, at one of five speeds. Wave moves its colours along the strips, each covering the one before.

The settings' NZXT part, under System, edits every NZXT mode's preset. Its Kraken group has Screen Turned. Its Presets group has Run the Presets, `nzxt.control`, then a switch of the three NZXT modes, which picks the preset the rows under it show, not the mode that runs, with `Running now` under the one the devices run, or `Running now: game mode`, while the presets run. The switch moves to the mode that runs whenever that changes, by the power mode, the game mode or a pick, and keeps a mode you pick until it next does. Beside it, `Needs access to the devices: see the book` says, in the scheme's alert colour, that tonish can't write to them, and `No NZXT device found` that there are none. The settings' Power Mode part, under Power, has an NZXT group of the power modes' choices, Power Saver Runs, Balanced Runs and Performance Runs, each a choice of Quiet, Normal and Full; like the Game Mode part's NZXT Mode, they show only with a Kraken found and Run the Presets on.

- **Cooling** has Pump Follows, a choice of Liquid and CPU, with the pump's curve under it, and Fan Follows with the fan's. A curve is drawn on a grid of its temperatures across and the duty up, with a handle at each point. Drag a handle to move its point, between its neighbours' temperatures; press the line to add a point there, up to 8; and right-click a handle to take its point away, down to 2. The curve is written as you let go. A line across each curve marks the temperature of its source now, with a dot where the curve meets it: filled on a curve that runs, with the duty the Kraken reports beside the temperature, such as `33° · runs at 57 %`, and hollow on the others.
- **Screen** has a cell for the liquid's temperature, one for black, then one for each of the pictures, in the list's order, each shown small, a GIF's first frame marked GIF, and last a +; a click on a cell shows it on the screen, and the one shown is ringed in the accent. The + opens your desktop's file chooser, as a [path field's](#changing-settings-in-tonish) Choose… does, for PNGs, JPEGs and GIFs, as many at once as you choose, and adds those the list doesn't hold yet after it. The picture under the pointer has an × at its top right, red with the pointer on it, which takes the picture off the list, and turns the presets that showed it to the liquid. With the pointer on a GIF's cell, a preview 160 pixels square beside it plays the GIF, with its file's name, while the cell keeps its first frame. The line under them says how the picture goes on its way, such as `Sending 1.2 of 4.8 MB to the screen`, why the last one wasn't sent, that the chooser is open or why it failed, that the picture set isn't one of the list's, that the screen is black, its backlight off, or how many pictures there are. Brightness sets the screen's brightness, from 0 to 100 %, and isn't there while the screen is black.
- **Lighting**, which the settings leave out once tonish has looked and found no RGB Controller, has a chip for each effect; Colours, for an effect that takes colours, with the preset's colours, the one a swatch sets ringed, a + that adds one after them, up to as many as the effect takes, then a swatch of the scheme's accent and one of each of [your colours](#the-settings), and a strip of hues; a click on a colour picks it, and a right-click takes it away, down to one; and Speed, from Slowest to Fastest, for any effect but Off.

The Readings group has Read Every, `nzxt.sample`. The [power mode's](#the-power-mode) panel has a row more while a Kraken is found, NZXT presets, which opens the settings there too.

tonish speaks to the devices itself, over their hidraw and USB nodes in `/dev`, rather than through liquidctl, whose protocol it follows. It reads the Kraken's status from the kernel's `nzxt-kraken3` driver in `/sys/class/hwmon`, which needs no access to the devices, and over the Kraken's hidraw node where the driver isn't bound. Writing needs access to the nodes, which your session has through a udev rule that tags them `uaccess`. liquidctl's `71-liquidctl.rules`, which many distributions install with liquidctl, has one for every NZXT device; without it, put these in `/etc/udev/rules.d/71-nzxt.rules`, whose name must sort before `73-seat-late.rules` for `uaccess` to apply:

```text
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="3008", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="300c", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="300e", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="3012", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="3014", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="2012", TAG+="uaccess"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="2021", TAG+="uaccess"
```

Then `sudo udevadm control --reload && sudo udevadm trigger`, or plug the devices in again. Without access, the readings still show where the kernel's driver is bound, and none show where it isn't, since tonish then asks the Kraken's hidraw node for them; the panel's summary and the settings say `Needs access to the devices: see the book`, and the log warns of each device once. Another program that writes to the devices, such as liquidctl, changes what tonish set until tonish next writes it; with `nzxt.control` off, tonish leaves the devices to it.

tonish runs the NZXT modes on a thread of its own, from its start, by the `nzxt` and `powermode.nzxt` settings of the first monitor, in the order the compositor numbers them. It looks for the devices as it starts, as those settings, the power mode or the game mode change, and after a sleep once it has found one, so that a device plugged in while tonish runs is found at the next of these. Without the widget, it reads the Kraken and the CPU's temperature every `sample` seconds only where a curve follows the CPU, or while the settings show the NZXT part: a liquid curve runs on the Kraken by itself, so with presets on the liquid, as shipped, tonish writes the preset once and waits for the next change. While a bar holds the widget, or a message has opened its panel without one, it reads the Kraken every `sample` seconds, by the settings of the first monitor whose bar holds it, and looks for the devices at each reading while none is found; it reads the CPU's temperature then where a curve follows it, or the panel or the settings' NZXT part shows.

With `nzxt.control` off, or Run the Presets off in the settings, tonish leaves the devices to another program, such as CoolerControl or liquidctl. It writes nothing to them, and hands the Kraken back its liquid curves, as it does when it ends, so that a CPU curve never stays at its last duty; the devices keep what they were last set. Without the widget, it then doesn't look for them at all; with it, it reads them for the bar and the panel.

`tonish msg nzxt` prints the liquid's temperature, such as `34.5 °C`, or `none` before a Kraken is read; `toggle`, `open` and `close` work on its panel, as on the clock's; and `quiet`, `normal` and `full` run that NZXT mode, as a press on its chip does, until the power mode switches or the game mode turns on or off, the power mode staying as it is, and answer such as `quiet for the cooler until the power mode switches`; `next` runs the mode after the one that runs, round from Full to Quiet; see [Messages](running.md#messages). While the game mode runs its own NZXT mode, they change nothing and answer `error: The game mode runs full until it is off`; without NZXT devices, `error: No NZXT cooler found`; and with `nzxt.control` off, `error: The presets are off, as nzxt.control has them`. A key can step through the modes:

```text
# sway
bindsym $mod+n exec tonish msg nzxt next

# Hyprland
bind = SUPER, N, exec, tonish msg nzxt next
```

The power modes' words, `power-saver`, `balanced` and `performance`, which `tonish msg nzxt` took before the cooler had modes of its own, work as they did, so that a key bound to them keeps working, though neither the help nor the command line lists them: they switch the power mode, as [`tonish msg powermode`](#the-power-mode) does, with its answers and refusals, and the devices run the NZXT mode it names. Where the CPU's governor locks the power mode out of a mode, as GameMode's does during a game, a switch to that mode runs the NZXT mode it names on the devices alone, and the power mode stays as it is: `tonish msg nzxt balanced` answers `normal for the cooler; the CPU stays at performance while GameMode holds it`, and the mode runs until tonish next switches the power mode, or GameMode puts the governor back. While the game mode runs its own NZXT mode then, they answer `error: The game mode runs full until it is off`. Without NZXT devices that run the presets, they switch the power mode alone, and a mode locked out is refused as `tonish msg powermode` refuses it.

On the launcher's [command line](#the-command-line-after-a-), the rows of `nzxt quiet`, `nzxt normal` and `nzxt full` say what each NZXT mode runs the pump and the fan at, at the liquid's temperature now, such as `Normal: pump 76% · fan 64% at 43 °C`, with the CPU's temperature after it where a curve follows the CPU. While the game mode runs its own NZXT mode, the rows of `nzxt next`, `nzxt quiet`, `nzxt normal` and `nzxt full` are crossed out, with `The game mode runs full until it is off`.

## The game mode

The game mode, `"gamemode"` in [`widgets`](#the-bars-widgets), sets the machine up for a game while it is on, as the `gamemode` settings say. On the bar it is a gamepad, faint while the game mode is off and in the accent while it is on, with a dot in the scheme's second colour on its corner while a game that GameMode runs is what keeps it on. A left click on it turns the game mode on or off, and a right click opens the [settings](#changing-settings-in-tonish) at its part, under Power, Game Mode, which holds everything it does: it has no panel. At the top of that part, a switch turns it on or off too, and a line under it says why it is on, such as `On until it is turned off`. Its [hover](#hovers) says whether it is on, and while a game keeps it on, the game's program, by the name the kernel keeps for it, cut to 15 characters. It is on no part of the bar as shipped, and it works without it: from a key, the settings, or a game.

While it is on:

- power-profiles-daemon holds the mode `power` names, performance as shipped, for tonish, which the [power mode's](#the-power-mode) panel names as the program that holds it. A switch of the mode by hand ends the hold, and the game mode stays on for the rest;
- [the NZXT devices](#the-nzxt-modes) run the NZXT mode `nzxt` names, Full as shipped, whatever the power mode names. A mode picked by hand on the NZXT panel or with `tonish msg nzxt` ends as the game mode turns on or off;
- [Do not disturb](#the-notifications) is on, with `dnd`;
- the machine [stays awake](#staying-awake), with `awake`;
- tonish's own motion plays as `animations` says: the panels, the hovers, the notifications, the layout's tab and the sound's indicator come and go at once as shipped, or `speed` times as fast with `Animations.Faster`. The widgets' own small motions, such as the workspaces' pill, the sound's menu and the graphs' zoom, play as always, and so do the settings, which show your own springs;
- under Hyprland, the looks `hyprland` names are off: the animations, the gaps, the borders, the rounded corners, the shadows and the blur;
- `on_command` runs as it turns on, and `off_command` as it turns off, each once Hyprland's looks are set, so that a command that reads them reads the game mode's.

As it turns off, the hold ends, but for one turned off during a game on a CPU whose driver, intel_pstate or amd-pstate in its EPP mode, refuses any other mode while GameMode has its governor at performance: that hold stays until no game runs and GameMode has put the governor back, since power-profiles-daemon can't go back to the mode before it until then, and doesn't try again later. tonish follows GameMode for it meanwhile, even with `games` off, and power-profiles-daemon still reports the mode held, so [the NZXT devices](#the-nzxt-cooler) run the NZXT mode that the mode it goes back to names until tonish switches the power mode. Do not disturb and staying awake turn off, even where you had turned them on before, tonish's motion goes back to its `animation` settings, and Hyprland's looks go back to what they were. A motion under way as it turns, or as its settings change, finishes as it began, and the next one plays the new way. A change of its settings while it is on applies at once. It follows the first monitor's settings, whether or not a bar holds it, and is off at every start of tonish, a restart into a new build included.

tonish reads each of Hyprland's options before it changes it, and writes the value back as the game mode ends, rather than have Hyprland read its whole configuration again. A reload of Hyprland's settings while it is on, which sets the looks back to what the configuration says, takes those as the values to put back, and sets the game mode's over them again. A change Hyprland tells nothing of, such as a script that sets a look with `hyprctl`, needs `tonish msg gamemode reapply` after it. An option Hyprland refuses stays as it was, the [log](logging.md) warns of it, and the settings' Game Mode part says `Hyprland refused` and the option; the others change all the same. tonish sets them with `hl.config` on a Lua configuration and with `keyword` on a classic one. tonish ends the game mode as it ends, or restarts into a new build, which starts with it off: Hyprland's looks go back, `off_command` runs, and power-profiles-daemon lets the hold go as tonish's connection to it closes. A tonish that crashes, or is killed, leaves Hyprland's looks off, and a reload of Hyprland's settings puts them back. Staying awake stays on across a restart, as it always does, until `tonish msg gamemode off`. Outside Hyprland, the game mode changes none of its looks, and the settings leave out their Hyprland group.

With `games`, a game that Feral's GameMode runs, as `gamemoderun` starts one, turns the game mode on, and the end of the last game turns it off again, unless you turned it on yourself, before the game or during it. A game that starts while another runs changes nothing, so the game mode you turn off during a game stays off until no game runs. tonish follows GameMode on the session bus while `games` is on, and never starts it.

`tonish msg gamemode` prints whether it is on; `on`, `off` and `toggle` turn it, and `reapply` sets Hyprland's looks again; see [Messages](running.md#messages). A key can turn it:

```text
# sway
bindsym $mod+F1 exec tonish msg gamemode toggle

# Hyprland
bind = SUPER, F1, exec, tonish msg gamemode toggle
```

## The tray

The tray, `"tray"` in [`widgets`](#the-bars-widgets), shows the icons apps leave on the bar, in the look `app_icons` picks, `gap` apart; an app that asks for attention, as a chat with a new message does, has a [badge](#badges-on-the-icons) at its icon's corner. With none, it takes no room. The apps `overflow.apps` names wait under a chevron at the tray's start, and a click on it shows them: in a panel of tiles hanging from it, `overflow.columns` to a row, or with `overflow.opens` set to `Overflow.Bar`, on the bar beside it, sliding out and pushing the widgets beside the tray along. Dragging an icon along the bar moves it there, which `order` keeps; dragging it onto the chevron, or onto the panel under it, puts its app there, and dragging it back onto the bar takes it out. tonish keeps both in `changes.luau`, as it keeps what the [settings](#changing-settings-in-tonish) set.

A left click on an icon does what `click` says, as an app may ask too: with `"activate"`, it shows the app's window, on Hyprland by going to the workspace the window is on; with `"menu"`, it opens the app's menu. A right-click opens the menu, a panel that hangs under the icon: at its top, a switch that keeps the app on the bar or puts it under the chevron; then the menu's entries, checks and submenus, which a click picks or opens, a submenu in the menu's place, with a heading that leads back. A middle click does the app's second action. The menu shows at once as tonish last read it, or `Asking the app…`, and fills in as the app answers, so that an app that is slow to answer never holds the bar up.

Apps publish their icons as StatusNotifierItems, on the session's D-Bus bus, with one watcher on the session they register with. Where no other bar is that watcher, tonish is, and where one is, tonish asks it which apps there are. While no bar holds the tray, tonish lets the watcher's name go, so that another bar can take it; some apps register again only as they start. tonish serves the tray only while a bar holds the widget, and without a session bus, it logs a warning. The tray has no message.

## The updates

The updates, `"updates"` in [`widgets`](#the-bars-widgets), are for Arch Linux. On the bar, a box shows, in the accent while packages have updates, with how many on its bottom-right corner, small and in the accent, and a dot, a [badge](#badges-on-the-icons), on its corner while Arch's news has an item unread, or on its top-right corner where the count holds the badges' corner. [`updates.count`](#the-settings) puts the count after the box instead, as large as the bar's text, or leaves it out, and `updates.color` gives it another colour. Its [hover](#hovers) says how many packages have updates, or `up to date`, or `not checked yet`: on a line, with as many of their names as fit, the AUR's marked, and how many more there are; on its card, with when tonish last checked at the heading's end, the first four, each with its old and its new version without their epoch and pkgrel, the AUR's marked, and while Arch's news has items unread, how many, in the fourth's place; and in pictures, the first five, with their whole versions, and the news unread, or `nothing unread`.

A left click on it opens its panel, whose top is laid out as the [system's](#the-system-and-the-gpu) is: the title, with when tonish last checked under it, or `checking…`; beside it, how many packages wait for the update, large, or `Up to date` where none do, or a dash before tonish has checked, with how many of them are the AUR's and how many are left out under it; and how many packages were upgraded over the last 90 days, with in how many runs. Under them, a strip of those 90 days, a column for each, as high as the packages upgraded on it, from pacman's log, which every way of updating writes to; with the pointer on a day, its column lights and the others dim, and the figure tells that day's packages, with the runs that began on it. Under the strip, two tabs turn between the panel's pages, the packages and Arch's news, the new page sliding in from its tab's side, and at their right are a button that checks again, and Update, in the choice's look [`controls`](#how-the-controls-look) picks, faded while no package waits. The panel opens on the news while an item is unread, and a dot after News says so. With `updates.news` off, there are no tabs, and the panel shows the packages alone. Past the height the panel grows to, each page scrolls with the wheel, and keeps its place until the panel closes.

The packages page lists every package with an update, in groups by how much the update changes it, read from Arch's `[epoch:]pkgver-pkgrel`, whose pkgver dots, `+`, `_` and `~` split into parts: Major, where the epoch or the pkgver's first part changes; Minor, where its second part does; Patch, where a later part does, and every new commit of a package built from version control, whose pkgver starts with `r` and its count of commits; and Rebuild, where only the pkgrel does. Each group has a heading with a dot in its colour, the colour scheme's bad, alert and good colours and the text's, or with [`updates.colors`](#the-settings) colours of your own, and how many it holds; those left out come last. Each package shows its old version and its new one, the new one in its group's colour from the part that changed on. With the pointer on a package, its versions give way to Leave out, or on one left out, to Take back. A click on it moves the package among those left out, or back to its group, and the count at the top follows at once. tonish keeps those left out in `$XDG_STATE_HOME/tonish/updates-ignored`.

A click on a news item unfolds it under its title, and a button opens it in your browser. Update updates every package but those left out: `paru -Syu --noconfirm`, or yay's, where one of them is installed, or else `sudo pacman -Syu --noconfirm`, with `--ignore` for those left out, or without `--noconfirm` with [`updates.update.confirm`](#the-settings), or else the command `updates.update.command` gives, as it is written. It runs in a terminal on the panel, which takes the keys while it runs, so that you can type sudo's password; Escape still closes the panel. The panel keeps its band, with Updating for its title, then Updated or The update failed, the command under it, and the figures beside them, which follow the check after the update; under the band, the update's last lines, in the font, colours and size [`updates.terminal`](#the-settings) gives, and a button that stops it, or once it has ended, goes back to the packages. As shipped, the panel stays on the terminal at the end; `updates.update.ended` sends it back to the packages, or closes it, once the update has ended well, and `updates.update.notify` sends a [notification](#the-notifications) of the end. With `updates.update.run` set to `UpdateRun.Terminal`, the update runs in a terminal app instead, and Update is faded until the app closes, as it is while one runs on the panel. A [restart into a new build](running.md#a-new-build) waits until the update ends, on the panel or in a terminal app; quitting tonish stops one on the panel, and leaves one in a terminal app running.

The updates come from `checkupdates`, from pacman-contrib, which reads a copy of the package databases rather than the system's, the AUR's from `paru -Qua` or `yay -Qua` with `updates.aur`, the news from Arch's feed, through `curl`, with `updates.news`, and the upgrades of the last 90 days from pacman's log, `/var/log/pacman.log`, read at each check, without which the figure says `no pacman log`; the terminal on the panel runs under `script`, from util-linux. tonish checks as a bar first takes the widget, `updates.every` minutes after each check, after an update and when asked, only while a bar holds the widget: a check that came due meanwhile runs as soon as one does. Turning `updates.aur` or `updates.news` on or off checks again at once, and a new `updates.every` moves the next check without one. The news read are kept in `$XDG_STATE_HOME/tonish/news-read`. The updates have no message.

## The notifications

The notifications, `"notifications"` in [`widgets`](#the-bars-widgets), show a bell on the bar, with how many notifications you haven't seen on its corner, a [badge](#badges-on-the-icons), or a moon while Do not disturb is on, with the count faint. Its [hover](#hovers) says how many are new and how many of them are critical, or while Do not disturb is on, until when and how many it held back.

With `serve`, tonish shows the notifications apps send. Each comes out of the bar under the bell, on the monitor in focus on Hyprland, or elsewhere on the monitor the pointer was last on, where that monitor's bar holds the bell; else under the first bar that holds it; and where no bar holds it, from the middle of the bar on the monitor in focus. `from` moves them along that bar, to its middle, its start or its end. They hang from the bar as one column, the newest at the top, joined to the bar as a [hover](#hovers) is, with its corners as round as `hover.radius` and those that join it to the bar as `hover.inverse_radius`, and the bar's [`border`](#the-settings) running on round it: a new one swells in at the top and pushes the others down. Each says its app, with the app's icon, how long ago it came, and a × that dismisses it; its summary; its body in `lines` lines; a bar for its progress where the app tells one; with `pictures`, the picture it sends, such as a sender's face or an album's cover, beside the text; and its actions as buttons. Each is `width` wide. A low-urgency one is fainter. Along its lower edge, one that goes by itself has a line that drains with its time, in one of six looks, as [`time_left`](#the-settings) says, and a critical one has that line full and still in the colour scheme's bad colour. At most `shown` show at once; past them, a `+N more` pill under the column opens the bell's panel.

A notification goes back into the bar after the time its app asks for, or after `timeout` where the app leaves that to tonish, and stays on the bell's panel. A critical one, and one whose app asks for it to stay, stays out until you close it. The pointer on the column holds every notification in it, and once the pointer leaves, each stays a second more at least. A click on a notification does what its app does at a click on it, mostly showing its window, and dismisses it; a button does its action, which dismisses it too, unless the app keeps it; and × dismisses it. A notification that replaces an earlier one, as a player's does at each track or a download's as it goes, changes in place.

A left click on the bell opens its panel, which marks every notification seen and folds the column away. At its top, as on the clock's, are the bell, or the moon while Do not disturb is on, and its title, with how many notifications the history keeps and from how many apps under it, and beside them two figures large: Waiting, how many notifications ask for an answer, those with buttons of their own and the critical ones, in the alert colour, with their apps under it, or a faint `0` where none do; and Last, how long since the newest came, such as `4 min` or `now`, in the accent, with its app under it. Under them, the Do not disturb tile starts it with one of three buttons: For 1 hour, Until 08:00, whose time `dnd.morning` sets, and Until I stop. While it is on, the tile is tinted in the colour scheme's second colour, with the moon, and says until when, such as `Quiet until 21:47`, or `Quiet hours until 07:00` where quiet hours turned it on, and under it the time left and how many notifications it held back that you hadn't seen as the panel opened, such as `47 min left · 3 held back`, those over a fullscreen window among them; at its right, +1 hour moves its end an hour later, and End ends it. Until I stop has End alone, since it has no end to move. The History tile under it lists the last `history` notifications by app, the app with the newest first and its newest at the top, each with how long ago it came, its summary, its body up to four lines and its actions as buttons, and a dot on those you hadn't seen as the panel opened. With the pointer on one, × dismisses it, and a click on it does what its app does at a click and closes the panel. Each app has a Clear, and the tile a Clear all. Past the height the panel grows to, the history scrolls. Its buttons take the choice's look that [`controls`](#how-the-controls-look) picks.

While Do not disturb is on, and on Hyprland while the monitor shows an app's fullscreen window, only critical notifications come out; the others go straight to the panel and the bell's count. The settings filling the monitor hold none back, so that their Send a Test shows. With `dnd.fullscreen` off, a fullscreen window holds none back, and with `dnd.critical` off, critical ones are held back with the others. With `low` at `Rule.Quietly`, low-urgency ones go straight to the panel too, Do not disturb or not. `low` and `dnd` are those of the monitor the notifications come out on, and while no monitor is left, `low` is that of the last one there was.

With `dnd.hours.on`, quiet hours turn Do not disturb on every day at `dnd.hours.from` and end it at `dnd.hours.to`, by the first monitor's settings. Ended during them, on the panel, in the settings or with `tonish msg notifications dnd-off`, it stays off until they next start. Started before them, as For 1 hour starts it, it keeps its own end, and quiet hours turn it on again at that end where they still hold. tonish keeps the notifications and Do not disturb in memory alone: they go when tonish ends.

The [settings](#changing-settings-in-tonish) have an area of their own for the notifications, with the bell's settings in its Notifications part, and in its Do Not Disturb part, a switch that turns Do not disturb on until you end it, or off, as `tonish msg notifications dnd` does, with the rules under `dnd`, and the quiet hours, whose From and To show while they are on. Across the top of the Notifications part, while `serve` is on, a preview shows tonish's test notification as it comes out, at its real size, from a stretch of the bar under the bell, or where `from` says, in the look the settings give it: it plays it coming out as the part opens, at each change of what it shows, and at a click on it, its time draining a while, and then rests. Its Sound group sets `sound`: Message, Bell and Complete pick the sound theme's, each where the theme on your machine has it, and from a theme installed while tonish runs after a restart; Off picks none; a path field under them takes another name or a file, with Choose…; and while a sound is set, Play plays it. In the Notifications part, under the switch for `serve`, Send a Test sends a notification of tonish's own, as `tonish msg notifications test` does: it comes out as an app's would, with the settings as they are, so that Do not disturb, and an app's fullscreen window with `dnd.fullscreen`, hold it back as they would an app's. It is of normal urgency, so `low` leaves it as it is. Under the switch for `time_left.show`, Time Left, its Look and Thickness show while `serve` is on, since a critical notification's line takes them with Time Left off too, and its Colour, Strength, Track, Drains Toward and Warns at the End only while Time Left is on as well.

Apps send their notifications on the session's D-Bus bus to whichever program owns `org.freedesktop.Notifications`, as the [Desktop Notifications Specification](https://specifications.freedesktop.org/notification/latest/) 1.3 has it. tonish takes the name where no other program has it; where one has, such as mako or swaync, tonish waits for it to let the name go, and the bell says that another program shows them meanwhile. It takes the name from no program. A body's markup shows as plain text, bold and links included, and its images and an action's activation token are left out; an app's sound plays only while `sound` names a sound that is there. tonish serves the notifications from its start while `serve` is on, by the first monitor's settings, whether or not a bar holds the bell; without a session bus, it logs a warning, and the bell says that notifications are unavailable. `tonish msg notifications` prints how many are new, and its actions open, close or toggle the bell's panel, clear the notifications, set Do not disturb and send a test; see [Messages](running.md#messages).

## The workspaces

The workspaces, `"workspaces"` in [`widgets`](#the-bars-widgets), are Hyprland's: a mark for each workspace, in the look `marks` and its own setting pick, the one in use lit, and the special workspaces after them, as `special` and `tag` say. `monitors` picks which monitors' workspaces a bar shows, and `motion` how the mark of the one in use moves to the next. A left click goes to a workspace, or shows or hides a special one; the wheel steps through the monitor's workspaces; a middle click opens the panel, which shows every workspace on every monitor with the windows on it, and the special ones, as `"tiles"` or as a `"list"`, each of which a click goes to or shows.

tonish reads them from Hyprland's sockets, as `HYPRLAND_INSTANCE_SIGNATURE` names them, which tell at once when anything changes. Outside Hyprland, the widget takes no room on the bar. tonish follows Hyprland from its start, whatever the bar holds, since the monitor in focus and the tray's windows need it too. The workspaces have no message.

## The layout

The layout, `"layout"` in [`widgets`](#the-bars-widgets), shows how Hyprland tiles the workspace in view on the bar's monitor, or the special workspace shown over it, by a picture of its layout: a main window beside the rest for `master`, columns on a strip wider than the monitor for `scrolling`, each window split from the last for `dwindle`, one window over the others for `monocle`, and two windows apart for a layout from Lua or a plugin. With `label`, the layout's name follows the picture, as Hyprland names it. The picture takes the bar's icon box and colour, and the name the text's colour, faint, at the bar's text size, both in the layout's own [look](#a-widgets-own-look) where it has one. Its [hover](#hovers) names the workspace, by the layout's picture, and how many windows it tiles: on a line, the two; on its card and in pictures, titled by the workspace, with the layout's name at the heading's end. It has no panel: a click on it opens nothing.

When the layout in view changes, at a key that changes it or on a switch to a workspace that tiles another way, its hover comes out of the bar under it for a second and a half and says the change: on a line, the old layout faint, an arrow, and the new one, such as `scrolling → master`, and on its card and in pictures, the same at the heading's end. A bar on each monitor tells its own monitor's change, except on Hyprland while the monitor shows a window in fullscreen, whose workspace may tile another way, and which the hover would come over; one still out from a switch just before goes at once. `announce = false` leaves the hover in, and the picture alone changes.

On a scrolling workspace with columns out of view, a low tab hangs from the bar under the picture, with a dash for each column, the columns in view in the accent and the others faint, so that you see whether the view is at the start of the row, in the middle or at the end. The tab grows longer for more columns, as long as the picture for three or fewer, and past seven it shows the seven round the view, the dash at an end shorter and fainter where more columns lie beyond it. The hover then says which columns are in view too: on a line and on its card, such as `Columns 2–3 of 5`, and in pictures as a strip of the columns, those in view in the accent, twelve at the most, round those in view. The tab goes back into the bar once every column is in view, on another layout, over a fullscreen window, and with `columns = false`. tonish finds the columns from where Hyprland places the tiled windows, which it does past the monitor's edges for the columns out of view, and reads them again at each change of the focus. A scroll that only slides the view, without moving the focus, shows at Hyprland's next event.

Hyprland tells nothing when a workspace's layout changes, so the widget learns of it at Hyprland's next event, such as a window opening or the focus moving. A key that changes the layout can run [`tonish msg layout`](running.md#messages), which reads Hyprland again at once, so that the picture and the hover follow at once. In a Lua config, dispatch it after the rule that changes the layout:

```lua
hl.dispatch(hl.dsp.exec_cmd("tonish msg layout"))
```

tonish reads the layouts from Hyprland's sockets, as it reads the workspaces. Outside Hyprland, or where Hyprland names no workspace's layout, the widget takes no room on the bar.

## Panels

A click on a widget on the bar opens its panel, such as the clock's. It grows out of the bar's inner edge like a drop, centred on the widget, though no nearer the bar's ends than its straight edge allows, and within [`detaching.distance`](#the-settings) of a corner where the bar meets the frame's side, in that corner, against the side too, as a panel let go there settles, where a bar with an `inverse_radius` runs on along its edge to the side, so that no gap is left between the bar, the frame and the panel; below a bar along the top, to the right of one down the left, shaped by the `panel` settings. As it lands, its far side hangs a few pixels lower and springs back, and it shakes for a moment, as a drop coming to rest; what it holds fades in a fifth of a second after it began to grow, once it is out, rather than with it. Escape, a click outside it, a left click on the bar, or the pointer away from it and the bar for [`panel.close_after`](#the-settings) folds it back into the bar: what it holds goes at once, and the panel leaves waves on the bar's edge where it went in, as on water after a drop falls in, which run apart along the edge and die away within two thirds of a second. A click outside tonish only closes it and doesn't reach the window you clicked: sway and Hyprland keep it from the window while a panel is open.

With a panel open, a click on another widget on the same bar, or a [message](running.md#messages) that opens its panel, such as `tonish msg gpu open`, moves the open panel there rather than folding it: it slides along the bar to the other widget and grows or shrinks to that widget's panel, in about a third of a second and without overshooting, one with the bar all the way. What it held fades out as it starts to move, and the other panel fades in as it settles, so that the two never show at once. A panel pinned or pulled off the bar stays where it is, and the other opens beside it; one already folding folds on. The [power menu](#the-power-menu) out of the monitor's right edge, the [launcher](#the-launcher) and the [settings](#changing-settings-in-tonish) fold and grow as before, and so does a panel on another monitor.

A message opens the panel of a widget that no bar holds as well, such as `tonish msg net open` with the shipped `widgets`: it hangs from the middle of the bar of the monitor in focus, which outside Hyprland is the one the pointer was last on, and is a panel like any other, which a click elsewhere folds and which you can pull off the bar. What it shows is gathered only while it shows, from when it opens until it has folded back into the bar. The power menu comes out of the monitor's right edge all the same, and the launcher opens where its `position` puts it.

On a bar too short for the panel, with room for its curves at either end, the panel hangs from the bar's middle instead. A bar shorter than the panel becomes it: one shape with one line round it, which grows from the bar's own shape to the panel's, along the bar and away from it, in the bar's place rather than below it. With a [`gap`](#the-settings), it floats where the bar floats. What the bar holds is gone from the start, and comes back as the panel folds into the bar again. Another widget's panel resizes it, as it moves any open panel. Take it by its grip, and it lets go into the bar, with what the bar holds, and a panel hanging below it, which you can pull off as any other. Until you do, the bar is the panel's top: its ends run on, in the bar's own shape, until its sides are the panel's, and its rounded corners on the panel's side square off, so that the two read as one. So it is above the list of a [launcher](#the-launcher) whose field is on the bar, which folds into the bar in its own way. A panel a little shorter than the bar squares off only as much of the bar's corners as its curves need.

The short bar along the middle of its top is its grip, whatever edge the panel hangs from. Pull the panel off the bar by it, and it comes away as a drop of glass does: its side at the bar stays in the bar at first, the panel stretching to it, then peels out, while the bar swells toward it under its middle and a short neck of goo joins the two, wide at first and thinning as you pull. The bar holds the panel back as much as `detaching.pull` says, not at all as shipped. Just before you have pulled it `detaching.distance` out, 50 pixels as shipped, the neck breaks: the bar springs back, a small round drop stays on it where the neck hung and shrinks away, two crests run off along the bar, the panel's side springs back into shape, and the panel shakes. Off the bar, the panel stays where you let it go, and no longer takes the keyboard or closes on a click elsewhere.

Bring it back near the bar and the neck reaches out to it again, growing out of both, from anywhere under the bar's straight edge but close to its ends. Let go while a neck joins the two, and the bar pulls the panel in, and it docks where it is along the bar, sliding in as far as it must to stay clear of the bar's ends. Dragged along the bar past where it can dock, the panel follows more slowly and sags off the bar's end, until the neck breaks.

The bar is not the only edge it docks to. With a [`frame`](#the-settings), it docks to each of the frame's straight inside edges, along the sides and the bottom, and beside a shorter bar; a bar no thicker than the frame runs on into the frame's edge, and the panel docks along all of it. Without a frame, it docks to the monitor's own edges, beside the bar and clear of the round [`corners`](#the-settings). Off the bar, the panel belongs to the edge it comes nearest, or is headed for when you let it go: the neck reaches out to it from there, it docks there, and closed, it folds back into that edge. It docks only where it fits, with room for its curves at either end.

Where two edges meet in a corner, such as the frame's side and its bottom, or the bar and the frame's side, both pull the panel in. While you hold the panel near a corner, a neck reaches out to it from the edge across too, and it melts into that edge as it gets close, as into the one it hangs from; resting near a corner, it hangs from its own edge alone. Let it go within `detaching.distance` of the corner, 50 pixels as shipped, and it docks in the corner, against both edges, curving into each at its free sides; while you drag it there, the edge across pulls it in as the edge it hangs from does. Pulled off one of the two edges, it stays on the other.

Moved by its grip and docked anywhere, under the bar too, to the frame, to the monitor's edges, or to another pinned panel, the panel is pinned there: the × at its top right turns into a pin, and as off the bar, it doesn't take the keyboard or close on a click elsewhere or on Escape. Other panels open from the bar beside it as ever, so any number of panels can be pinned at once, and one more open as usual, which a click elsewhere folds, a click on a pinned panel too. A click on its pin closes a pinned panel, and so does a click on the widget whose panel it is, of which there is only one. It folds back into the edge it hangs from. A panel stays pinned until it closes: only one just opened, which you haven't moved, isn't, and one let go free of every edge shows its × as before, staying where it is all the same.

A pinned panel's free sides are edges too, which another panel docks to as to any edge: let go against one, it melts into the panel, shows a pin, and moves with it when you move that panel. Closing the panel folds those docked to it into it first, and then the panel. A panel docks to another's side only where it fits along it, with room for its curves at either end, and across it, on the monitor.

Panels never overlap, but they may meet, side by side without a gap. Let go over another panel, a panel slides along the edge it docks to, to the nearest place clear of every other panel, and where that edge has no room left, it stays free, moved the shortest way off the others. A panel opening from the bar where a pinned one is in the way hangs from the bar beside it. While you drag a panel, the others hold it off: it stops against them and slides along them, with the panels docked to it, and docks to their sides.

### The shadow

The bar and every panel that opens from it, the launcher and the power menu too, cast a soft shadow onto what lies under them, the windows and the wallpaper, and so do the [hovers](#hovers), the [notifications](#the-notifications), the sound's [indicator](#the-indicator) and the [layout's](#the-layout) tab. One [`shadow`](#the-settings) section shapes it for all of them, so that a panel's matches the bar it opens from. It is a fade rather than a blur: black at its `strength` from half its `softness` inside the edge of what casts it, half that at the edge, and gone half its `softness` past it, moved `distance` pixels the way `direction` says.

The bar casts its shadow on its own surface, which reaches past the bar by as far as the shadow does: half its `softness`, and as far again as it falls that way, which at the shipped settings is 11 pixels below a bar along the top, and 7 past the ends of one shorter than its edge. That band takes no clicks, which go to the window under it, and keeps no room: windows keep the room the bar keeps without it. No shadow falls past the edge the bar lies against, or past the ends of a bar that spans its edge, and a bar with a `gap` casts into the gap only as far as the gap reaches. While the [frame](#the-settings) shows, the bar is part of it and casts none. A panel's shadow stops at the edge it hangs from, so that none of it falls on the bar, and where it lies over the bar's, in a panel's concave corners at the bar, the shade is deeper. The shadow of what hangs from the bar or the monitor's edge stops there too: a hover's, a notification's and the layout's tab's fall on no part of the bar, and the indicator's none past the edge it comes out of, the monitor's or the frame's, nor on the power menu it comes out beside. A notification that hangs free of the bar, under an open panel, casts its shadow all round. The notifications, the indicator and the layout's tab cast theirs on their own surfaces, each in a band like the bar's, which takes no clicks and keeps no room either. The hovers cast theirs at [`hover.shadow`](#the-settings) of its strength, and the hovers, the indicator and the layout's tab fade theirs in as they come out. On a panel, the list of devices a field of the [sound's](#the-sound) panel unrolls, and the [traffic's](#the-traffic) list of interfaces with the card beside it, cast the shadow onto the panel, cut at the panel's edge, so that none of it hangs in the air beside the panel. The [figures in the corner](running.md#the-figures-in-the-corner) and the line over a fullscreen window cast none. The settings show the four in Appearance's Colours & Text part, in the group Shadow, and `hover.shadow` in Panels & Motion's Hovers part.

A Hyprland layer rule that blurs what lies under tonish's surfaces, by their namespaces, such as `tonish-panel` for the bar and `tonish-popup` for the panels and the hovers, blurs under their shadows too, and under the bands where the shadows lie round the bar and round `tonish-notifications`, `tonish-indicator` and `tonish-layout-tab`, the surfaces of the notifications, the indicator and the layout's tab. Give it an `ignore_alpha` above `shadow.strength`, such as 0.5: Hyprland then leaves out of the blur every pixel with an opacity at or below that, the shadow's too, and a bar or panel as transparent as that with it.

```lua
hl.layer_rule({
    match = { namespace = "^tonish-(panel|popup)$" },
    blur = true,
    ignore_alpha = 0.5,
})
```

## Changing settings in tonish

Right-click the bar, or type `:settings` on the launcher's [command line](#the-command-line-after-a-), to open the settings. They open in a window of their own, titled `tonish settings`, which [`settings.window`](#the-settings) says how to show. `SettingsWindow.Maximized`, as shipped, asks your compositor to maximise it on the workspace you are on: on Hyprland it fills the room below the bar and inside the outer gaps, with the window's border, and the bar and its panels stay in view beside it, so that a change shows on them as you make it. sway has no maximise, and places the window as any other. `SettingsWindow.Fullscreen` fills the monitor, over the bar; the panels and the notifications still show over it. On Hyprland the settings then open on a special workspace of their own, `special:tonish`, shown over the workspace you are on, so that nothing tiles round them, and hiding that workspace hides them. With `SettingsWindow.Normal`, the window is one your compositor places, tiles, floats and maximises as any other. `tonish msg settings toggle` opens and closes them too, for a key in your compositor, bound as the [launcher's](#from-a-key) is; see [Messages](running.md#messages). On Hyprland, opening them while they are open brings them back: it shows their special workspace where you hid it, and otherwise focuses them. Elsewhere it changes nothing, since only the compositor brings a window to the front.

The window closes as any window does, by your compositor's key for that or by the button of the title bar it draws, and by `tonish msg settings close`. tonish asks for the compositor's title bar, and where the compositor draws none, the window has none. The settings' own first line, with the area's name, has an ✕ at its right end, which closes the window too, and so does `:q`: a `:` typed in the window while you type into no field opens the launcher's [command line](#the-command-line-after-a-), as `tonish msg vim` does, and its `q` closes the window, as vim's `:q` closes one. Closing the window leaves tonish running. Escape closes what is open in the settings, one at a time: it leaves the field you type into as it was, closes a list or a sheet, puts the sidebar back where it is folded out, and empties the find bar and puts it away. Once nothing is open, it closes the settings while they fill the monitor, with `SettingsWindow.Fullscreen`; maximised or as a normal window they stay open, since a window is no dialog. Opened again, the settings show the area they showed last, scrolled as it was.

A window can't ask to float, so with `SettingsWindow.Normal`, and on sway as shipped, a tiling compositor tiles the settings until a rule of yours floats them, by their class, `tonish-settings`. In sway:

```text
for_window [app_id="tonish-settings"] floating enable
```

In Hyprland, in a Lua configuration:

```lua
hl.window_rule({
    name = "tonish-settings",
    match = { class = "^tonish-settings$" },
    float = true,
})
```

Where the compositor leaves the size to the window, as it may for a floating one, the window is 980 pixels wide and 700 high, in tonish's pixels, which [`scale`](#the-settings) sets. The settings lay out again for every size the compositor gives the window, down to 420 by 360: in a smaller window, as a tiling compositor may make it, they are drawn that large and cut off. They show the settings of the monitor the window is on, at its `scale`, since the settings may [differ by monitor](#settings-for-each-monitor).

The settings sort every setting by what it is about, in fourteen areas, which the sidebar on the left lists, each with an [icon](#icons). An area shows its parts on one page, one after another, each under a heading with its name and a faint line after it, and a tab for each in a strip over the page. An area of one part has its heading and its tab too, so that every area starts alike:

| Area | Its parts |
|---|---|
| Appearance | Colours & Text, Icons, Controls |
| [App Colours](app-colours.md) | App Colours |
| Bar | Bar |
| Screens | Scale & Brightness, Frame & Corners |
| Panels & Motion | Panels, Hovers, Motion |
| Sound | Sound, Indicator, Fullscreen Line, Video |
| Network | Connection, Bluetooth, Traffic |
| System | CPU & Memory, GPU, Disks, NZXT, Updates, OS Logo |
| Workspaces | Workspaces, Layout |
| Apps | Launcher, Tray |
| Notifications | Notifications, Do Not Disturb |
| Clock | Clock |
| Power | Power Menu, Power Mode, Game Mode |
| [About](#the-about-area) | About |

Scroll the page with the wheel, a touchpad, or the scrollbar beside it, which you can drag. Where the window has the room for the card described below, the scrollbar runs down the page before its column instead, with a tick where each part starts along the page and the part's name before the tick, the name of the part whose tab is marked in the accent; a click on a name glides the page to that part, as its tab does. The strip stays over the page however far it scrolls, and marks the tab of the part at the page's top, or at the page's end, the last tab. A click on a tab glides the page to its part's heading, right under the strip, or as near as the page's end lets it, and marks that tab until you scroll the page yourself. The heading of a part that is all one widget's, such as GPU, says after its name, smaller and fainter, where the bar holds the widget: `On the bar, left`, `On the bar, center`, `On the bar, right` or `Not on the bar`. Where the tabs are more than the window has room for, their strip slides to keep the marked one in sight, and fades where it runs on. Each area keeps its place while another shows. In a window too short for all thirteen, the areas scroll too.

Above the areas, the sidebar holds what reaches across all of them, the [profile](#profiles), a button described below. To find a setting, press Ctrl+F anywhere in the window: a find bar comes down from the window's top over the page, as a browser's does, and rests on the title's line, ready to type into, casting the panels' [shadow](#the-shadow). It reads Find a setting while it is empty, and Esc at its end while you type into it. What you were typing into another field is set first, as a click elsewhere sets it, and what lies over the page closes: a list, a sheet, or the sidebar folded out. Type, and while the bar holds text, the window shows every setting whose name, group, part or area holds that text, or whose path in the settings file does, such as `bar.thickness`, whatever its case, in place of the area's page. Each group found is titled by where it is, such as `Panels & Motion › Hovers › Hovers`, and a row found works as it does in its place. A row that doesn't apply is not found, as it doesn't show in its part either. Enter, or a click elsewhere, leaves the bar with what it found still showing, and a click on the bar or Ctrl+F types into it again; Escape, or a click on an area, empties it and shows the area's page again, with its tabs. The bar goes back up once it holds nothing and you no longer type into it.

In a window narrower than 640 of tonish's pixels, the sidebar folds away, and a button with three bars before the area's name brings it out over the page. A click on an area, a click beside the sidebar, or Escape puts it back. A part's groups run in one column, one under another, 760 pixels wide at the most at the shipped `font.size`, in the middle of the room past the sidebar, so that in a wide window a setting's control stays near its name. Where the window has the room beside the column for the parts' names before it and the card described below after it, which at the shipped `font.size` takes a window 1538 pixels wide, the column moves left of the middle as far as the card needs, though never into the parts' names.

A part holds its settings in groups, each under its title, with a row for each setting: its name, and its control at the end of the row. With the pointer on the name, its path in the settings file shows faintly after it, such as `bar.thickness`, where that leaves the control room; among what the search found, every row shows its path. A row says what it does only where its name can't, in a line under the name, a little lighter, which runs across the row, under the control too. Where the window has the room for the card, a row shows its name and its control alone, and the card beside the column describes the row the pointer is on, level with it: its name, its path in the settings file where it has one, what it does, and for a setting with a value to type, Shipped, the value tonish ships it with, `nothing` where that is empty, and Takes, what it takes, both in the words of the launcher's [command line](#the-command-line-after-a-); and Reset, where the settings have set it. The card stays on its row while the pointer rests between the rows or crosses to the card, and goes once the pointer leaves the window or the row scrolls out of sight. A row without a name, such as a preview, keeps its words and has no card. A row that hangs on another setting shows only while that one makes it apply, set in under it: the ping's host, style and pace show while Ping is on, and the traffic's own colours while Own Colours is. The controls are these:

- **A slider** for a number, with its value beside it. Drag it, or press anywhere along it, and the value under the pointer shows, on the setting's step, with as many decimals as the step has, such as `0.75 s` on a step of a quarter; it applies when you let go, so that the bar isn't built again at every step of the drag. A time of day, such as Do not disturb's Morning, steps in half hours and shows as the settings file writes it, such as `08:00`.
- **Corners** before the bar's radius slider: a small bar whose round corners are marked in the accent. A click on one of its corners rounds that corner of the bar, with the radius the round ones have, or squares it; the slider then sets the radius of the round corners, or of all four while none is round. The settings write the four corners to `changes.luau` as a [`radius` table](#the-settings).
- **A toggle** for a setting that is on or off, which applies as you press it.
- **A choice** between a few values, such as Horizontal and Vertical, which applies as you press one. The notifications' Sound offers a few sounds this way for a setting that its own field sets too: none of them is lit while the field holds another.
- **Presets**, which set several settings at once as you press one. The Preset row at the top of the Motion part, in Panels & Motion, sets every spring in [`animation`](#the-settings), all of them but `max_fps`: Snappy settles at once without overshooting, with no wobble and no ripples; Calm moves softly and barely overshoots; Default is the shipped settings; Jelly overshoots, wobbles and ripples the most. The preset your settings match is lit, and none is once you change any of them. Its arrow shows while the settings have set any of those springs, and drops all of them.
- **A list of fonts** for a family, the font's, Font in Appearance's Colours & Text part, a widget's own, Font in its Look group, or the updates' terminal's: a click on the family's name, shown in the family itself, opens every family fontconfig has that tonish can draw, after `sans-serif`, `serif` and `monospace`, with the one set marked, below the name. A widget's Look list starts with The shell's, which sets its family back to `""`, and its row reads The shell's while it has none of its own; the terminal's family is never blank, and its list has no such entry. Above the list, a line is set in the family under the pointer, which loads while the line keeps the family it showed before, so that sweeping the pointer down the list never holds the settings up. Scroll it with the wheel or its scrollbar; a click on a family sets it, and a click beside the list closes it. Bitmap fonts, which tonish can't draw, are left out, and fonts installed while tonish runs show after a restart.
- **A text field** for a text, such as the clock's formats in the Clock area. Click it, type, and press Enter, or click anywhere else on the settings, to set it; Escape leaves the field as it was. The Clock area lists the codes its texts take, in a group of their own, Codes, each with what it shows now; a click on one, such as `%a`, which shows `Wed` beside it on a Wednesday, puts it at the caret of the field you are typing into, or else at the end of the one you typed into last, in braces of its own unless the caret is already inside braces. The arrow keys, Home, End, Backspace and Delete edit as in any field, and a line break shows as `\n`. Ctrl+A selects the whole text, which typing, a paste, Backspace or Delete then replace, and an arrow, Home, End or a click drops. Ctrl+V pastes the clipboard's text at the caret, or over the text selected, as one line: trimmed at both ends, its line breaks as `\n`, its tabs as spaces, and cut to 1,024 characters. Ctrl+C copies the field's whole text, and Ctrl+X cuts it once it is selected. These keys edit every field the settings have, the find bar, a colour's hex and a profile's name too. The clipboard needs `wl-paste` and `wl-copy`, from wl-clipboard: without them, nothing pastes or copies, and the [log](logging.md) warns once. Under the field, a line says what the text shows now, such as `Shows 14:05 Wed, 04. Nov`, or what is wrong with it, which Enter then leaves the field open to mend. A text longer than its field shows its end, after `…`, and while you type into it, the part round the caret. Typing needs the keyboard, which the window has while your compositor gives it the focus.
- **A command field** for a command, such as the [game mode's](#the-game-mode): a text field on a line of its own under the setting's name, as wide as its group, so that a long command shows as much as it can, with what the setting does under it. An empty one says `no command` in the field, faintly.
- **A path field** for a file, [`theme.wallpaper`](#the-settings) or the notifications' `sound`, whose line says what plays rather than what shows: a text field with a button beside it, Choose…, which opens your desktop's file chooser through xdg-desktop-portal, over the settings' window where the compositor lets it, in the folder the field names, or the nearest folder above it that is there. The button reads Choosing… while the chooser is open. What you choose is set as though you had typed it, from `~` where it is in your home folder, and cancelling sets nothing. The [NZXT screen's](#the-nzxt-modes) + opens the same chooser, in the folder of the picture added last. Without the portal, or without a portal that has a file chooser, the [log](logging.md) warns of it, the field and the NZXT pictures say so under them, and the field still takes a path typed, as `nzxt.pictures` does in `config.luau`.
- **A button** with what it does on it, such as Send a Test in the Notifications area, which does that as you press it and sets nothing.
- **Scheme cards** for the [colour scheme](#the-colours), Scheme in Appearance's Colours & Text part: a click on the scheme's button, which shows its name and a few of its colours, opens a card for every scheme over the page, each drawn in its own colours on the side the settings show, your palettes first, then the rest, two in a row, or three where there are many, shrunk to fit rather than scrolled. A click on one sets it, and a click beside them closes them.
- **The profiles**, at the top of the sidebar: a button with the active [profile's](#profiles) name, and a click on it opens the profiles under it, over the window, the active one first, its dot in the accent and marked active. A click on another switches to it and closes them, and a click on the active one does nothing. New, under them, makes a copy of the active profile, named Profile 2, or the next number no profile has, and switches to it, so that what you change next is the copy. With the pointer on a profile, Rename shows at the end of its line, and Delete too on any but the active one, whose changes are those the settings show. Rename opens a field in place of the name, as a text field, which Enter or a click elsewhere sets; a name another profile has, or that breaks the rules for names, Enter leaves in the field, saying why under it, and Escape leaves the name as it was. Delete deletes the profile and its file at once, without asking. A click beside them closes them. With the built-in settings, which have no file and so no profiles, the button isn't there.
- **Swatches** for a colour, such as the one outside the monitor's round corners, each a colour to press; the chosen one is ringed in the accent. Other colours, with their opacity too, go in `config.luau`.
- **A colour of the scheme's or of its own**, for each of the [traffic's](#the-traffic) colours and [the updates'](#the-updates) levels, which show while their Own Colours is on, for the updates' count and its terminal's tile and text, for the sound's indicator's levels and its colour past 100 %, and for its line's levels, its colour past 100 %, its track and its mark at 100 %: first a swatch of the colour scheme's colour, the surface for the line's track, the raised background for the terminal's tile and white for the line's mark, ringed in the accent while the setting follows the scheme, which a click goes back to; then a button in the colour the setting has instead, another of the scheme's or its own, ringed while it has one, or empty while it has none. A click on the button opens a sheet of colours below it, over the part, or above it where there is more room, in four parts, or five for what lies behind, the line's track and the terminal's tile, the one set ringed:
  - Scheme, the scheme's accent, second, alert, good and bad colours, which the setting then follows as the scheme changes;
  - Backgrounds, for what lies behind alone, the scheme's surface, raised background, shadow and outline, which it follows too;
  - Stronger, the same five more saturated;
  - At the accent's lightness, twelve hues at the accent's lightness and twelve deeper, which change with the scheme;
  - Yours, your own colours, [`theme.palette`](#the-settings).

  A click on a colour sets it and closes the sheet, and a click beside the sheet closes it. The + at the end of Yours's line opens a picker under it: a square of saturation across and brightness up, and a strip of the hues beside it, each with a knob that follows the pointer while you hold it and sets the colour where you let go. Under them is the colour's hex, which you can type into, as into a text field: Enter sets it, a hex that is no colour says so under the field, and Escape leaves it. Keep among yours adds the colour to `theme.palette`, up to 12: once yours are 12, it reads Yours is full and adds nothing until you remove one. A click on one of yours while the picker is open sets it and loads it into the picker, where the button then reads Remove from yours and takes it out.
- **A badge's colour**, for each of the [badges on the icons](#badges-on-the-icons): a tile before the label, in the bar's colour, with the badge's icon and the badge on it, drawn as the bar draws it, in its colour, on the corner and in the style, roundness and size the icons have; the label names the badge, and the line under it says where it sits and when it shows. At the row's end, a button with a swatch of the colour names it: tonish's, where it is the colour the badge ships in; one of the scheme's, such as Good, the scheme's; Yours, where it is one of your own colours; or else its hex. A click on the button opens the same sheet of colours, with a part before the others, tonish's, the colour the badge ships in, which a click sets back.
- **A preview** of the sound's [indicator](#the-indicator), at the top of the Sound area's Indicator part, and of its line, in its Fullscreen Line part, each drawn by the indicator's own drawing from made-up levels, the output at 65 % and the input at 80 %, rather than your sound, so that it shows the same on every machine. The indicator's hangs from a stretch of the monitor's right edge, with the frame down it where there is one, at the size it comes out at and at its place along the edge, so that it grows with Size and Padding: as wide as the frame and the box, with 160 pixels beside them, and as high as the box with 24 over and under it. The line's runs along a picture of a monitor under a fullscreen window, at most 320 pixels wide, on its edge and at its length, its thickness, halo and segments at the size they are on the monitor though the picture is smaller. Both lie on [your wallpaper](#the-wallpaper-in-the-pictures), or without it, the indicator's on a plain colour and the line's on a still of a film. Each plays the indicator coming out and the output's level moving up from 40 % the first time it shows after its area opens, again at a change of what it shows, which for a slider is as you let go, and at a click on it; then it rests out and still. The indicator's shows while the indicator is on, and the line's while `fullscreen` shows the line too. The Notifications area's Notifications part opens with a preview of tonish's test notification, drawn by the notifications' own drawing, as [The notifications](#the-notifications) describes.

What you set there applies to every monitor at once, and tonish keeps it in `changes.luau` beside `config.luau`, as the active [profile's](#profiles) changes, which it reads after `config.luau`: a setting in `changes.luau` goes over the same setting in `config.luau`. That way a setting your file works out, such as a length from `monitor.width`, stays your file's until you set it in the settings, and your file is never written to. An arrow back just before a setting's control, drawn as an [icon](#icons) of the set, shows that the settings have set it. A click on the arrow drops what the settings set, so that `config.luau` decides that setting again, as deleting its line from `changes.luau` does. Where the card shows, a dot in the accent takes the arrow's place, and the card's Reset drops the change. There is no button that drops everything at once. tonish follows edits to `changes.luau` as it does to `config.luau`, and a broken `changes.luau` is left out with a warning, rather than keeping tonish from starting.

What the settings hold grows with [`font.size`](#the-settings), as a whole, as all of tonish grows with `scale`: at 26 it is twice as large as at the shipped 13. Only their controls and the animation described below keep their size.

The Bar area is one part, Bar. Under that part's heading, the editor holds the [bar's widgets](#the-bars-widgets): Left, Center and Right, the bar's three parts, each a list as tall as what it holds, and Add a widget, a palette of every widget. A part's heading has a small bar with that part lit, the part's name, what it holds, such as `6 widgets · 2 spacers`, and a +. A widget in a part is a row with its icon on a tile and its title, and while the pointer is on it, a handle and an arrow to its settings; a spacer is a dimension line with its width in the middle, and an empty part says Drop a widget here. The palette lists every widget under the area its settings are in, the areas in the sidebar's order, each widget a chip with its icon and its title; a widget on the bar shows there dimmed, with the letter of its part, L, C or R. Pointing at a widget lights it in both places. At the shipped `font.size`, the parts stand side by side where each has 180 pixels, with the palette under them; in a narrower window each part goes under the one before, and the palette under them.

Drag a widget to another place in its part, to another part, or onto the palette, which takes it off the bar, and drag one from the palette onto a part to put it there, from wherever it was. Over what can be dragged the pointer is an open hand, and a closed one while it drags. The part under the pointer is ringed in the accent, as the palette is for a widget on the bar, a line that glides from gap to gap marks where the widget would go, and letting go sets `widgets.left`, `widgets.center` and `widgets.right` as they are then, which the bar beside the window shows at once. A click on a widget, in a part or in the palette, without dragging it, opens its area at that widget's part's heading. A part's + opens a picker under it, such as Add to Left, with every widget as the palette has them: a click on one puts it at the end of that part, moving it from another, and leaves one already in that part where it is; Spacer adds a spacer there. The Spacer at the end of the palette's heading is dragged onto a part, for a new spacer there. A spacer has a × while the pointer is on it, which removes it, and one dragged onto the palette is gone. A click on a spacer opens a sheet under it, with Spacer Width, which sets how long every spacer is, and Remove, which removes that spacer. A click beside the picker or the sheet, or Escape, closes it. The arrow at the end of the line over the editor drops what the settings set of all three parts at once.

Under the editor come Capsules and Meters, which every widget shares, and then the bar's own Size and position, with Orientation, Thickness, Length and Gap, and Corners, with Radius and Inverse Radius.

Every widget's part has the same groups, by the same names and in the same order, those it has of them: On the bar, Look, Panel, what is the widget's own, such as the traffic's Ping, then Readings, and Wheel and clicks. On the bar starts the same way in each: Part of the Bar, then Capsule, then what the widget shows there. Part of the Bar is a choice of Off, Left, Center and Right, which puts the widget at the end of that part of the bar, moves it there from another, or takes it off the bar. It sets the same three lists as the Bar area's editor does, so it has no arrow of its own. Look sets the widget's [own look](#a-widgets-own-look), with the same rows in every widget's part: Colour, a colour of the scheme's or of its own, as the traffic's colours have; Scale, a slider from 0.5 to 2; Font, a list of fonts, with Weight under it once the family is its own, which reads The shell's at its start; Icons, a picker of sets, with Style under it once the set is tonish's own, each picker starting with The shell's, drawn as the shell's icons are; and Hover, a choice of The shell's, Line, Card and Pictures, which the tray, the power menu and the workspaces, having no hover, leave out. The brightness has its three groups in the Scale & Brightness part of Screens, after the `scale`, as Brightness on the bar, Brightness: Look and Brightness: Wheel and clicks. The settings draw no widget themselves: the bar beside the window shows every change.

Of the motions, in the Motion part of Panels & Motion, the Preset, Wobble, Distance, Hold and Ripples rows have an animation, at the top of the part, above its rows. It shows the motion the pointer was last on, which that row is lit for, with its name, what it is set to and whether the settings or `config.luau` set it. Every motion's animation is the same journey of a panel, on a picture of a monitor: it grows out of the bar and lands, what it holds fades in, the pointer pulls it off, held back by the bar as Hold has it, until the neck of goo between them breaks and waves run along the bar's edge, it stretches as it speeds and wobbles as it stops, and it folds away. A line under the pictures says what the setting does on the way, and Distance marks with dashes where the neck breaks. The Preset row shows every preset at once, two to a row, each picture named after its preset, and before them your settings, where they match none; the one your settings match is named yours. Any other motion shows itself as it is set, Now, and while you drag its slider, as it is set, Before, beside the value under the pointer, After, each with its value; let go, it goes on comparing what it was with what it is, until you drop the change with its arrow or the pointer goes to another motion. The pictures compared show at one size, each with room for the farthest any of them pulls its panel, over the part of the monitor that room holds, with [your wallpaper](#the-wallpaper-in-the-pictures) on it, or a plain colour without one. They show the setting as your other settings have it, such as the bar as thick as you set it, run at most at 60 frames a second while nothing else on the settings moves, and stop while another part shows or they are scrolled out of sight.

### The wallpaper in the pictures

The previews of the sound's indicator, of its line and of a notification, and the motions' animations, show your wallpaper behind what they draw, as your monitor shows it: the indicator's preview the stretch of the monitor's right side behind the box, at its size on the monitor; the line's the whole monitor, scaled down, as the fullscreen window the line lies over; the notification's the stretch in the middle of the monitor's top, at its size on the monitor, behind the bar and the notification; and each motion's picture the part of the monitor it holds, under the bar and the panel. The picture is the one [`theme.wallpaper`](#the-settings) names, or where it is blank, as shipped, the one your wallpaper program shows on the monitor the settings are on, which tonish asks of the first of these that runs:

| Program | What tonish reads |
|---|---|
| skwd | `skwd-wall-v2/outputs.json` in `$XDG_CACHE_HOME`, which skwd keeps for each monitor: a still's picture, or a scene's thumbnail |
| awww, swww | what `awww query` or `swww query` prints |
| hyprpaper | what `hyprctl hyprpaper listactive` prints, which hyprpaper 0.7 does, and 0.8.4 and later with Hyprland 0.54 or later |
| swaybg | its command line, which sway starts it with again at each change |

The picture covers the monitor, cut to its proportions from the middle, whatever fill the program is set to. tonish reads JPEG and PNG. A video or a colour, a picture in another format or one that can't be read, a program that names no picture for the monitor, such as swww 0.7 and earlier, which name the file without its folder, or hyprpaper between 0.8.0 and 0.8.3, which answers nothing, and no program at all, leave the pictures in their plain colours. The Wallpaper row, under Colours in Appearance's Colours & Text part, says under its field what the pictures show: the picture, with the program it comes from, plain colours, and why, or that tonish is still looking. A picture `theme.wallpaper` names that tonish can't read logs a [warning](logging.md) too.

tonish finds the wallpaper, reads it and keeps a copy at half the monitor's resolution on a thread of its own, the first time the settings show it or the Wallpaper row after they open, so that the window never waits for it: the pictures show their plain colours for that moment, and the wallpaper appears in them as it arrives. It lets the copy go as the settings close, and finds the wallpaper again as they next open, or move to another monitor, so that one changed while they are open shows then.

### How the controls look

Appearance's Controls part has two groups. This window holds Opens As, [`settings.window`](#the-settings), a choice of Maximized, Fullscreen and Normal, which the open window takes at once; on Hyprland, Fullscreen moves the settings onto their special workspace at their next opening. This window's controls picks how the settings' sliders, toggles and choices look, in eighteen families: Soft, Bold, Material, Square, Line, Field, Dots, Labels, Glow, Hardware, Outline, Brutal, Retro, Terminal, Neumorph, Bars, Capsule and Minimal. Each family has a slider, a toggle and a choice of its own, so picking the same family for all three gives one design: Bold is a thick accent bar with a white knob, a white knob on an accent track and a solid accent pill; Hardware a fader cap, a rocker cap with a lamp and a raised key in a groove. Family sets all three at once, and reads Mixed when they differ; Slider, Toggle and Choice each set one. Each row shows its control as it looks now. A press on it opens a picker below the row, across the page, with every family drawn as it looks and the chosen one ringed in the accent; a press on one picks it, and a press beside the picker closes it. The pick is kept in `changes.luau`, as the settings `controls.slider`, `controls.toggle` and `controls.choice`.

### How the icons look

Appearance's Icons part sets how the [icons](#icons) look, in two groups, one under the other: Icons, with Set, Style, Size and Colour; and Badges, with Corner, Style, Outline, Roundness, Badge Scale, Ring and Offset, and the colours of the [badges on the icons](#badges-on-the-icons), VPN Shield, Tailscale Mark, Device, News Dot, Unseen Count, Power Limit Lowered, Power Limit Raised and Staying Awake. Set and Style each show the name of their choice and five of its icons, a chip, a speaker, Bluetooth, Wi-Fi and a shield. A press on either opens a picker below the row, as wide as its boxes need: each box is a set's or a style's name over those five icons, in the icons' colour, and the chosen one is ringed in the accent; a press on one picks it, and a press beside the picker closes it. Style's picker always shows tonish's own icons, whatever the set, since a set keeps its own drawing in every style but Glow; Set's shows each set in the style chosen, so that Glow shows on the sets it lights. A widget's [Look](#a-widgets-own-look) group has an Icons and a Style row of its own, which open the same pickers for its `look.icons`, with The shell's first, drawn in the shell's set and style; its Style shows once its set is tonish's own. Size is a slider from 0 to 24 pixels in steps of half a pixel, which reads Text at 0, where the box is as large as the text; a larger box, up to 48 pixels, goes in `config.luau`. Colour is a choice of Text, Dimmed, Accent and Second; the alert colour and colours of your own go in `config.luau`. Corner is a choice of Top Left, Top Right, Bottom Left and Bottom Right, and Style one of Filled, Outlined and Symbol; Outline, under Style while the badges are outlined, is a slider from 0.5 to 3 pixels in steps of a tenth. Roundness is a slider from 0 to 1 in steps of 0.05, Badge Scale one from 0.3 to 0.7 of the icon in steps of 0.05, Ring, the bar's colour round each badge, one from 0 to 3 pixels in steps of a tenth, and Offset one from -3 to 6 pixels in steps of a half. The pick is kept in `changes.luau`, as the settings `icons.set`, `icons.style`, `icons.size`, `icons.color`, `icons.badge_corner`, `icons.badge_style`, `icons.badge_outline`, `icons.badge_roundness`, `icons.badge_size`, `icons.badge_border`, `icons.badge_offset` and `icons.badge_colors`.

### The About area

About, the last area in the sidebar, which `:about` on the [command line](#the-command-line-after-a-) opens the settings on, shows how this tonish runs, updated twice a second while it shows:
- **Build**: tonish's version, whether a release or a debug build, how long it has run and on how many monitors; the commit it was built from, after a mark of a branch, marked where the code had changes on top of it; when it was built; and, where the line has room, the repository, `github.com/tonigineer/tonish`.
- **Now**: two tiles, side by side, or one under the other in a narrow window: frames a second, with whether the GPU or the CPU draws, and which GPU; and the time a frame takes, with the longest of the last second. Under each figure is a graph of its last minute, drawn as the [system's](#the-system-and-the-gpu) is: in a faint frame, with a scale at its left, which ends at the next of 1, 2 and 5 times a power of ten over the most the graph shows, and at 50 frames a second or 1 ms at the least; a column for each stretch of the minute, as high as the most in it, which glides left as time passes; its seconds under it; and a line that tells its while and its peak, such as `last 60 s` and `peak 144 fps`. With the pointer on a graph, the column under it lights and the others dim, and the line tells how long ago that column's newest sample was and the most of its samples, while the figure above stays the one now. Each graph [zooms](#zooming-a-graph) on its own, out to the 5 minutes tonish keeps, and the wheel without Shift scrolls the area. tonish samples the figures only while they show, twice a second, so a graph has columns for that while alone.
- **Memory**: what tonish holds in memory, as a bar of its parts, the heap and stacks, the files and libraries, and the shared buffers, the GPU's among them, against the most it has held. A click on a part opens a list of what makes it up, by name, the largest first, five at a time, which the wheel scrolls; another click closes it.
- **Drawing**: Draw Always and CPU Only turn on, until tonish ends, what [`--draw-always` and `--disable-gpu`](running.md) do from its start: CPU Only stops the GPU and gives back the memory its driver held. Turned off again, it starts the GPU. The settings' window goes and comes back as the GPU stops, since a surface the GPU has drawn into can't be drawn on the CPU again. A GPU widget on the bar still reads its figures, from NVIDIA's NVML where there is one, and lets go of NVML once no bar holds one. Frames a Second, in the Motion part of Panels & Motion, sets [`animation.max_fps`](#the-settings), which caps drawing always too.

## Profiles

A profile is a set of what the settings change, kept over the one `config.luau` you write: one for work and one for home, say, each with its own colour scheme and bar. One profile is active at a time, and a switch applies at once, without a restart, as a change in the settings does: the colours cross over, and the bar and the panels change in place.

The active profile's changes are `changes.luau`, where the settings write and where an edit by hand applies at once, as [Changing settings in tonish](#changing-settings-in-tonish) describes. The others wait in `profiles/` beside it, a file each, named after the profile, such as `profiles/Work.luau`, in the same form as `changes.luau`: a switch keeps the active profile's changes there, and brings the new one's into `changes.luau`. The changes the settings made before there were profiles are the first one, Default. tonish keeps which profile is active in `$XDG_STATE_HOME/tonish/profile`, `~/.local/state/tonish/profile` by default, for each folder of settings, and starts in the one it ran last. Without a state folder, it stays in Default, and a switch says it has nowhere to keep the name.

`config.luau` runs in each profile with its name as `profile`, beside [`monitor`](#settings-for-each-monitor), so that a file written by hand can differ by profile too, and a switch runs it again:

```lua
return {
    bar = { thickness = if profile == "Work" then 30 else 44 },
}
```

Switch profiles in any of three places:

- **The settings**: the profile's button at the top of the sidebar, which also makes, renames and deletes them, as [its control](#changing-settings-in-tonish) describes.
- **A message**: `tonish msg profile NAME` switches to NAME, and `tonish msg profile` prints the active profile and the others; see [Messages](running.md#messages).
- **The command line**: `:profile NAME` for each profile but the active one, which Tab chooses and Ctrl+F takes, and `:profile new`, `:profile rename NAME` and `:profile delete NAME`; see [the command line](#the-command-line-after-a-).

A profile's name is its file's name, so it has 1 to 32 characters, letters, digits, spaces, `-` and `_`, starts and ends with a letter or a digit, has one space between its words, and is unique, ignoring case: `work` finds `Work`, and can't name a second profile. A file in `profiles/` whose name breaks these rules is no profile. A profile whose changes are broken, as a broken `changes.luau` is, becomes the active one without them, with a warning, and they wait in `changes.luau` to be mended. tonish with the built-in settings, which have no file, has no profiles.

## Changes apply when you save

tonish watches the file and applies a change as soon as you save it, without a restart: it runs the file again for every monitor, and the bar changes in place, without disappearing in between. Editors that save by writing a new file and renaming it over the old one work too. A save that changes nothing leaves the bar alone.

A broken file doesn't stop tonish. If the file fails for any monitor, tonish keeps the settings it had on all of them, says what's wrong in its [log](logging.md), and applies the file again at the next save. An error names the setting, or the line for an error in the script itself:

```text
   0.022064184s  WARN tonish::shell::reload: keeping the settings from before: ~/.config/tonish/config.luau: bar.thickness: thickness 0 is less than 1 pixel
   0.042260033s  WARN tonish::shell::reload: keeping the settings from before: ~/.config/tonish/config.luau:2: attempt to perform arithmetic (sub) on nil and number
```

A monitor that appears while tonish runs, and that the file fails for, gets the default settings, with a warning.

## What counts as broken

- **A script that doesn't run**, such as one with a brace left open or one that does arithmetic on `nil`, is an error, which names the line. So is one that runs for longer than 500 ms or uses more than 64 MiB of memory.
- **A script that returns anything but a table** is an error.
- **A misspelt setting** is an error, not ignored without a word. The error names the settings the section has.
- **A misspelt constant**, such as `Orientation.Horizonal`, is an error, which names the line and the constants there are.
- **A setting outside its section**, such as `thickness` outside `bar`, is an error, which names the sections.
- **A value of the wrong kind** is an error, such as `orientation = 2`, `thickness = "wide"`, or a `radius` with a corner `top`.
- **A thickness under 1, or a length between 0 and 1,** is an error. The compositor would end tonish's connection for a bar 0 pixels thick or long.
- **A negative gap, width, radius, inverse radius, border, `max_fps`, `kick`, `amount`, `height` or `duration`, or a negative `detaching.thickness`,** is an error.
- **A `scale` outside 0.5 to 3** is an error.
- **An empty `font.family`, a `font.size` under 1, or a `font.weight` outside 1 to 1000** is an error.
- **A widget's `look.scale` outside 0.5 to 2, a `look.font.weight` that is neither 0 nor from 100 to 900, or a `look.icons.set`, `look.icons.style` or `look.hover` that is none of the constants or `Shell`** is an error, and so is `IconSet.Shell` or `IconStyle.Shell` in `icons`, or `HoverForm.Shell` in `hover.form`, which have no other to follow.
- **A colour that isn't `#rrggbb` or `#rrggbbaa`**, such as `"red"`, is an error.
- **A time of day that isn't `"HH:MM"` on the 24-hour clock**, such as a `notifications.dnd.morning` of `"8 am"` or `"24:00"`, is an error, which says the form it takes. An hour before ten may leave out its 0, as `"8:00"` does.
- **A widget the `widgets` lists don't know**, or one but `"spacer"` twice in the same list, is an error, which names the widgets there are.
- **A number of `panel`, `hover`, `icons`, `spacer`, `widgets.capsule`, `net`, `system`, `gpu`, `disks`, `launcher`, `sound`, `brightness`, `tray`, `updates`, `notifications`, `power`, `nzxt` or `gamemode` outside the range its table gives**, such as `net.seconds = 2`, is an error. So is a blank `net.ping_host`, a launcher mode's `color` that is none of `"accent"`, `"second"` and `"alert"`, nor `"#rrggbb"`, an `os.color` that is neither `"distro"` nor `"own"`, nor a colour its `look.color` takes, and a word of `tray.click`, `hover.form`, its old names `hover.detail` and `hover.layout`, `hover.style`, or `workspaces` that its table doesn't list.
- **A time past its range, as one in milliseconds is**: `panel.close_after`, `hover.delay` and `notifications.timeout` are in seconds, where earlier versions of tonish took milliseconds, and the error for a value past the range says so, such as `panel.close_after: close_after 1000 is outside 0 to 10: it is in seconds now, not in milliseconds`. In `changes.luau`, where the settings wrote those times, tonish takes a value past the range for milliseconds instead, and writes it in seconds the next time it writes the file.
- **A spring that would never move or never stop**, with a `stiffness` under 1 or a `damping` under 0.05, is an error. So is a `detaching.distance` under 20 pixels, where the neck starts, or a `pull` outside 0 to 0.9: at 1 the bar would hold the panel for good.

At start, a broken file is an error that ends tonish: it prints what's wrong and exits with 1.

## Another file

`tonish --config FILE` reads FILE instead, and watches it the same way, with `changes.luau` and the [profiles](#profiles) beside it, and an active profile of their own. FILE has to exist. Quietly falling back to the defaults would hide a typo in its name.
