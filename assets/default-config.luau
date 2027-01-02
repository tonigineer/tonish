-- tonish settings
--
-- tonish wrote this file on its first start. Edit it, and tonish applies the
-- changes as soon as you save.
-- Delete it to get the defaults back on the next start. A setting you leave
-- out takes its default. A list, such as the bar's widgets, and a radius
-- given corner by corner replace the default whole.
--
-- The file is Luau. It runs once for every monitor, and returns that
-- monitor's settings. `monitor` describes it: its name, such as "DP-1", its
-- width and height, and its scale as your compositor has it. Its width and
-- height are in tonish's pixels, as every size in this file, which `scale`
-- below sets: at a scale of 2, a monitor 1920 pixels wide is 960 wide. A
-- setting can follow them, such as
--
--     length = monitor.width - 600,
--
-- for a bar 300 pixels short of either end of every monitor. Only `scale`
-- itself reads them in pixels as your compositor counts them. The name is nil
-- on a compositor that gives none, and while tonish checks this file as it
-- starts. tonish runs the file again when a monitor's mode or scale changes.
--
-- It runs in the active profile too, a set of what the settings' window
-- changes, whose name is `profile`, such as "Default". A setting can follow
-- it as it follows the monitor.
--
-- tonish writes tonish.d.luau beside this file: load it in luau-lsp, and
-- your editor completes the settings and marks a misspelt one.

local settings: Settings = {
    -- How large tonish draws everything, on top of your monitor's own
    -- scale: 1.5 makes the bar, the panels, the frame and their text half
    -- as large again. From 0.5 to 3.
    scale = 1,

    -- The width of the line around the bar, the frame and every panel, in
    -- pixels. 0 draws none. It lies outside them, and adds to their size: a
    -- bar 22 pixels thick with a border of 4 is 26 pixels deep with its
    -- line, and windows keep clear of the line. One width for all of them,
    -- so that the bar's line runs on round the panels that open from it.
    border = 0,

    -- The colour of that line: the colour scheme's outline, "scheme";
    -- another of the scheme's by its word, which follows the scheme as it
    -- changes: "accent", "second", "alert", "good", "bad", "text",
    -- "surface", "raised" or "shadow"; or one of its own, "#rrggbb", or
    -- "#rrggbbaa" with its opacity.
    border_color = "scheme",

    -- A glow round that line: a band of colour that fades out from the line
    -- over what lies beside it. Without a line, a border of 0, there is
    -- nothing to glow.
    border_glow = {
        -- How far out from the line it fades to nothing, in pixels, from 0,
        -- which draws none, to 32.
        width = 0,

        -- How strong it is at the line, from 0, none, to 1.
        strength = 0.6,

        -- Its colour: the line's own, "scheme", its gradient too; or as
        -- border_color takes them, one of the scheme's by its word, or one
        -- of its own.
        color = "scheme",
    },

    -- A second colour for that line, which then runs from border_color to
    -- it across the monitor, the same on everything the line goes round.
    border_gradient = {
        -- true draws the line in both colours.
        on = false,

        -- The colour it runs to, as border_color takes them: the colour
        -- scheme's accent, "scheme"; another of the scheme's by its word;
        -- or one of its own.
        to = "alert",

        -- The way it runs, in degrees: 0 down the monitor, 90 to the right,
        -- -90 to the left and 180 up, from -180 to 180, as
        -- shadow.direction counts them.
        angle = 30,
    },

    -- A pulse of that line: when something happens, every line takes the
    -- pulse's colour, with a glow that swells and fades. More that happens
    -- meanwhile keeps it lit. Without a line, a border of 0, there is
    -- nothing to pulse.
    border_pulse = {
        -- true pulses when a notification shows. One that do-not-disturb
        -- holds back pulses nothing.
        notification = false,

        -- true pulses when a window asks for attention, which only
        -- Hyprland tells of.
        urgent = false,

        -- Its colour, as border_color takes them: the colour scheme's
        -- alert, "scheme"; another of the scheme's by its word; or one of
        -- its own.
        color = "alert",

        -- How long it lasts, in seconds, from 0.2 to 5.
        duration = 1.2,

        -- How far out from the line its glow fades to nothing at its
        -- widest, in pixels, from 0, which colours the line alone, to 32.
        width = 12,
    },

    -- Lights that run round that line: streaks with fading tails, along
    -- the frame, round the bar and round an open panel. They stand still
    -- on a monitor with a fullscreen window and in the game mode. Without
    -- a line, a border of 0, there is nothing to run round.
    border_light = {
        -- How many run, evenly apart, from 0, none, to 4.
        count = 0,

        -- Their colour, as border_color takes them: the colour scheme's
        -- text, "scheme"; another of the scheme's by its word; or one of
        -- its own.
        color = "text",

        -- From a light's head to the end of its tail, in pixels, from 20
        -- to 600.
        length = 120,

        -- How fast they run, in pixels a second, from 50 to 3000.
        speed = 600,

        -- true runs them clockwise round the monitor, false the other way.
        clockwise = true,

        -- How wide a light is, in pixels, from 0, the border's own width,
        -- to 8.
        width = 0,

        -- How far out from a light its glow fades to nothing, in pixels,
        -- from 0, which draws none, to 32.
        glow = 8,

        -- The most frames a second they are drawn at, from 10 to 160. They
        -- draw for as long as they run, so fewer frames cost less.
        fps = 30,

        -- true runs them on battery too, where they stand still otherwise.
        on_battery = false,
    },

    -- The shadow under the bar, every panel and the menus on them, the
    -- hovers, the notifications, the sound's indicator and the layout's
    -- tab, one for all of them, so that a panel's matches the bar it opens
    -- from. While the frame shows, the bar is part of it and casts none.
    shadow = {
        -- How dark it is at its darkest, from 0, none, to 1. If you blur
        -- tonish's surfaces with a layer rule of Hyprland's, give the rule an
        -- ignore_alpha above this, so that the shadow isn't blurred too.
        strength = 0.35,

        -- How wide its edge fades, in pixels, from 0, a sharp edge, to 32.
        softness = 14,

        -- The way it falls, in degrees: 0 straight down, 90 to the right,
        -- -90 to the left and 180 up, from -180 to 180. One way for all of
        -- them, as one light would cast them.
        direction = 0,

        -- How far it falls that way, in pixels, from 0 to 16.
        distance = 4,
    },

    -- The text on the bar and on every panel.
    font = {
        -- A family by the name fontconfig knows it by, such as "Inter", or
        -- sans-serif, serif or monospace, which fontconfig picks a font for.
        -- fc-list : family lists them.
        family = "sans-serif",

        -- How large the text is, such as the clock's, in pixels. The clock's
        -- panel, its hover and the settings grow with it.
        size = 13,

        -- How heavy, from 100, thin, to 900, black: 400 is regular and 700
        -- bold. What describes a setting in the settings is 200 lighter,
        -- down to 300, light, and as heavy as the text below that. A family
        -- without that weight shows the nearest it has.
        weight = 400,
    },

    -- The colours of the bar, the panels and the frame.
    theme = {
        -- "Tonish", tonish's own, or one it brings: "Ayu", "Catppuccin",
        -- "Dracula", "Eldritch", "Gruvbox", "Kanagawa", "Nord", "Rosé Pine"
        -- or "Tokyo Night". Or a palette of yours in Noctalia's format, by
        -- its file's name, from ~/.config/tonish/palettes, or "skwd-wall",
        -- the colours skwd-wall makes from your wallpaper. The settings'
        -- Colours area shows them all, under Scheme. A name there is none of
        -- gives tonish's own. A palette you add while tonish runs shows once
        -- you restart it.
        scheme = "Tonish",

        -- Mode.Light or Mode.Dark, or Mode.Auto, as your desktop prefers
        -- (its color-scheme, as the settings portal tells apps), following
        -- it when it changes.
        mode = Mode.Auto,

        -- Colours of your own for each scheme, by the scheme's name, up to
        -- 12 each, such as { Nord = { "#d9665a", "#8fbf7f" } }, which the
        -- settings offer beside that scheme's when you pick a colour, as
        -- one of the traffic's. The settings keep a colour among yours, and
        -- take it out again. One list, such as { "#d9665a" }, is the
        -- colours of whichever scheme is set.
        palette = {},

        -- The picture the settings' pictures of the desktop show, such as
        -- "~/Pictures/wall.jpg", a JPEG or a PNG: their previews of the
        -- sound's indicator, its line and a notification, and the
        -- animations of the panels' motions. A path that doesn't start at /
        -- or ~ is from this file's folder.
        -- "" shows the picture your wallpaper program shows on the
        -- settings' monitor, where it is skwd, awww, swww, hyprpaper or
        -- swaybg, which the settings read again each time they open.
        wallpaper = "",

        -- The other apps tonish writes these colours into and keeps in step
        -- with every change of them, a switch each. Most get them in a file of
        -- tonish's own, which the app's own config gets a line for, once: GTK 3
        -- and 4 an @import in gtk.css, Qt the colours picked in qt5ct and
        -- qt6ct, Hyprland its borders, groups, background and shadow, from
        -- ~/.config/hypr/tonish.lua or tonish.conf, kitty an include, and btop,
        -- cava and yazi the theme picked. GTK also sets your desktop's light or
        -- dark preference (its color-scheme) to the side tonish shows, which
        -- GTK 4 apps, the browsers, Zed and Code follow. lazygit gets its theme
        -- in config.yml, which tonish writes over. Vesktop gets the theme
        -- tonish.theme.css, Discord in these colours and tonish's font, which
        -- tonish enables in its settings while Vesktop is closed, and Zen two
        -- stylesheets in each profile's chrome folder, which userChrome.css and
        -- userContent.css import, in place of Noctalia's.
        --
        -- Neovim, Zed and Code get colours of tonish's that you pick yourself,
        -- as tonish leaves their settings alone. Neovim gets the colour scheme
        -- colors/tonish.lua: pick it with :colorscheme tonish. Zed gets the
        -- themes "tonish", "tonish Transparent" and "tonish Modern", each as
        -- "… Dark" and "… Light": name a dark and a light one as the theme in
        -- Zed's settings.json, with "mode": "system". Code - OSS and VSCodium
        -- get the extension tonish.tonish, which tonish installs once through
        -- code-oss or codium, with the themes "tonish" and "tonish Modern",
        -- each as "… Dark" and "… Light": name a dark and a light one in Code's
        -- settings.json, as in
        -- `"workbench.preferredDarkColorTheme": "tonish Dark"` and
        -- `"workbench.preferredLightColorTheme": "tonish Light"`, with
        -- `"window.autoDetectColorScheme": true`. Zed and Code follow the side
        -- GTK's switch sets. Their Modern themes give every part of the window
        -- the editor's background, with no lines between the parts and a faint
        -- tint for a hovered row, and Zed's Transparent ones are for a
        -- compositor that blurs what is behind the window.
        --
        -- Spicetify gets the colour scheme tonish in its current theme's
        -- color.ini, which config-xpui.ini picks, and the extension tonish.js,
        -- which config-xpui.ini lists: tonish runs spicetify refresh, and apply
        -- where the list changed, both without restarting Spotify, which runs
        -- the extension from its next start on. LibreOffice gets the colour
        -- scheme tonish for its menus, toolbars and dialogs, which tonish
        -- selects in registrymodifications.xcu, with LibreOffice's own theme
        -- on, all while LibreOffice is closed; the page keeps LibreOffice's
        -- colours. Luciole gets its palette in its own colors.toml, which
        -- tonish writes over.
        --
        -- Running kitty, btop, cava, yazi, Hyprland, Vesktop, Zed, Code and
        -- Luciole take a change at once, and so do a Neovim that shows tonish's
        -- scheme and a Spotify that runs tonish's extension; the rest take it
        -- as they start.
        -- Zen takes a change of light or dark at once, while its theme is
        -- "System theme — auto". Vesktop takes font.family too, and so does
        -- kitty, where the family is monospaced. Switched off, an app loses
        -- tonish's files and lines again and takes its own colours; GTK's
        -- switch sets the light or dark preference back to default, and Code,
        -- where it showed one of tonish's themes, writes its own default theme
        -- into its settings.json. `tonish msg colours apply` writes them all
        -- again.
        apps = {
            gtk = false,
            qt = false,
            hyprland = false,
            kitty = false,
            btop = false,
            cava = false,
            yazi = false,
            neovim = false,
            lazygit = false,
            vesktop = false,
            zed = false,
            code = false,
            zen = false,
            spicetify = false,
            libreoffice = false,
            luciole = false,
        },

        -- Colours of your own over every scheme's, a set for the dark side
        -- and one for the light, so that a background meant for the dark
        -- side never lies under the light side's dark text. Each of the
        -- scheme's ten colours is "scheme", the scheme's own; another of
        -- them by its word, as in outline = "accent", which is always the
        -- scheme's own colour, never your override of it; or one of your
        -- own, "#rrggbb". The surface is the background of the bar, the
        -- frame and every panel. An override changes its own colour alone:
        -- a surface of your own leaves the scheme's raised background as it
        -- is. The apps above take the overrides too, all but good, as they
        -- take the terminal's green for it, and the terminal takes its
        -- background from the surface and its text from the text. The
        -- settings' Colours area shows the ones you set under Scheme, where
        -- Add override adds another and the scheme picker shows every scheme
        -- with them.
        overrides = {
            dark = {
                accent = "scheme",
                second = "scheme",
                alert = "scheme",
                good = "scheme",
                bad = "scheme",
                text = "scheme",
                surface = "scheme",
                raised = "scheme",
                shadow = "scheme",
                outline = "scheme",
            },
            light = {
                accent = "scheme",
                second = "scheme",
                alert = "scheme",
                good = "scheme",
                bad = "scheme",
                text = "scheme",
                surface = "scheme",
                raised = "scheme",
                shadow = "scheme",
                outline = "scheme",
            },
        },
    },

    -- The bar along an edge of every monitor.
    bar = {
        -- Orientation.Horizontal puts the bar along the top of every
        -- monitor, Orientation.Vertical down the left.
        orientation = Orientation.Horizontal,

        -- How thick the bar is, in pixels, inside its line.
        thickness = 44,

        -- How long the bar is along its edge, in pixels, inside its line. 0
        -- spans the whole monitor, and so does a length as long as the
        -- monitor along the bar, or longer, or within half a pixel of it; a
        -- shorter bar sits in the middle of the edge, and is never shorter
        -- than a twentieth of the monitor along it. The bar becomes a panel
        -- longer than it while that is open.
        length = 0,

        -- How far the outside of the bar's line keeps from its edge, in
        -- pixels. Windows keep clear of the gap too.
        gap = 0,

        -- Hide.Maximised hides the bar over a tiled window that fills the
        -- monitor on Hyprland, up to its gaps: a lone window, a column as
        -- wide as the monitor, or one you maximise. A floating window never
        -- does. The bar folds into its edge and keeps no room, so the window
        -- takes the whole edge. Rest the pointer on the monitor's edge where
        -- the bar was, or click there, and the bar comes out over the
        -- window; it hides again once the pointer has left it. Hide.Never
        -- keeps the bar as it is. Only Hyprland says where windows are;
        -- `tonish msg bar hide`, `reveal` and `toggle` hide it and bring it
        -- back on any compositor.
        hide = Hide.Never,

        -- How round the bar's corners are inside its line, in pixels, up to
        -- half its thickness; the line round them is rounder by the border.
        -- One number, such as radius = 12, rounds every corner alike. A
        -- corner left out of the table is square.
        radius = {
            top_left = 0,
            top_right = 0,
            bottom_right = 0,
            bottom_left = 0,
        },

        -- Only for a bar shorter than the monitor, with a gap of 0: it curves
        -- out into its edge at its corners there, with this radius in
        -- pixels, up to its thickness less the radius of its far corners;
        -- its line curves round it, tighter by the border. 0 rounds those
        -- corners like the others instead. Such a bar runs on along its edge
        -- to a panel in the corner past its end, leaving no gap between
        -- them.
        inverse_radius = 0,
    },

    -- Every panel that opens from the bar, such as the clock's, which opens
    -- at a click on the clock.
    panel = {
        -- How round a panel's corners away from the bar are inside its line,
        -- in pixels, as for the bar. The corners at the bar follow
        -- inverse_radius instead. What a panel holds keeps its size, and its
        -- line lies outside it.
        radius = {
            top_left = 14,
            top_right = 14,
            bottom_right = 14,
            bottom_left = 14,
        },

        -- A panel is part of the bar it opens from, and curves out of it at
        -- its corners there, with this radius in pixels. 0 meets the bar in a
        -- sharp corner. No line runs between a panel and the bar: the bar's
        -- line turns into the panel's where they meet.
        inverse_radius = 14,

        -- How long a panel stays where it opened once the pointer has gone
        -- from it without a click, and from the bar where it hangs from the
        -- bar, in seconds, from 0 to 10; then it closes. 0 keeps it open
        -- until a click elsewhere. A panel pulled off its edge, or opened
        -- from a key, stays either way, and the power menu closes after its
        -- own `power.idle` instead.
        close_after = 1,

        -- Where a widget's panel opens: Opens.Widget, at its widget on the
        -- bar; or Opens.Top, Opens.Right, Opens.Bottom or Opens.Left, docked
        -- to the frame's inside edge on that side, or the monitor's own
        -- without a frame, as a panel pulled there. Opens.Auto is
        -- Opens.Widget for a bar along the top or the bottom, and for a bar
        -- down a side the top edge, at its end away from the bar. On the
        -- side the bar lies along, and where a panel is too long for the
        -- edge, it opens at its widget. The launcher, the power menu and a
        -- menu from a tray icon on the bar open where they always do, and
        -- a panel opened from the launcher's command line opens in the
        -- monitor's top left corner.
        opens = Opens.Auto,

        -- Where the panel of a widget the monitor's bar doesn't hold opens,
        -- as `tonish msg brightness open` opens the brightness without its
        -- widget: Opens.Widget, from the middle of the bar; or Opens.Top,
        -- Opens.Right, Opens.Bottom or Opens.Left, docked to that edge.
        -- Opens.Auto has it open where `opens` has every panel open.
        unheld = Opens.Auto,

        -- Where along that edge it opens: Along.Start, Along.Middle or
        -- Along.End. At the start or the end it sits in the corner, against
        -- the edge across too, for `opens` and for `unheld`. Opens.Auto
        -- leaves it aside.
        along = Along.End,
    },

    -- How panels move as they open, close and are pulled off the bar. The
    -- settings zoom in and out on a motion of their own, which never
    -- overshoots. Most motions are springs: stiffness sets how fast one
    -- moves, at least 1, and damping how it comes to rest: 1 without
    -- overshooting, lower overshoots and wobbles for longer, at least 0.05.
    -- While the game mode is on, `gamemode.animations` says how they play.
    animation = {
        -- The most frames a second an animation draws, such as 60 to spare
        -- the GPU on a fast monitor. 0 draws every frame the monitor shows.
        max_fps = 0,

        -- A panel growing out of the bar.
        popout = { stiffness = 170, damping = 0.69 },

        -- A panel folding back into the bar.
        fold = { stiffness = 170, damping = 0.69 },

        -- A panel following the pointer while its grip is held.
        drag = { stiffness = 300, damping = 0.58 },

        -- Pulling a panel off the bar by its grip.
        detaching = {
            -- How far out, in pixels, the liquid between them lets go, at
            -- least 20.
            distance = 50,
            -- How much the bar holds the panel back until then: from 0, not
            -- at all, to 0.9.
            pull = 0,
            -- How long the liquid stays thick as you pull: 1 as shipped,
            -- above 1 it thins later, below 1 sooner.
            thickness = 1,
            -- How hard the bar's edge springs back as the liquid lets go, in
            -- pixels a second.
            kick = 280,
        },

        -- A panel let go while liquid joins it to the bar, or to the frame
        -- or the monitor's edge, docking there, and how hard that edge
        -- springs back as it arrives, in pixels a second. Liquid reaching
        -- out to a panel again pulls the edge out toward it with 0.4 of
        -- that.
        attaching = { stiffness = 300, damping = 0.58, kick = 200 },

        -- What the liquid between a panel and the bar is like, each 1 as
        -- shipped.
        liquid = {
            -- How thick it is, from 0.2, thin as water, to 4, thick as
            -- honey: at 2 it takes twice as long to narrow, to part and to
            -- sink back, and at 0.5 half as long.
            viscosity = 1,
            -- How far it spreads along the bar and the panel as it is drawn
            -- out, from 0, no further than inverse_radius, to 2.
            spread = 1,
            -- How round the drops are that it parts into, from 0.4, pointed,
            -- to 2, a wide swell.
            roundness = 1,
        },

        -- How much a panel squashes and stretches as it moves, sags as it
        -- lands and shakes as it breaks off and docks, 0 not at all; how
        -- much its shape gives as the liquid pulls at it and as it moves,
        -- from 0, not at all, to 2; and how it wobbles once it stops.
        wobble = {
            amount = 1,
            deform = 1,
            -- What its shape gives into: PanelShape.Drop, pointed toward the
            -- bar and full away from it; PanelShape.Round, swollen on every
            -- side; PanelShape.Bell, narrow toward the bar and wide away from
            -- it; PanelShape.Waist, drawn long and narrow in the middle; or
            -- PanelShape.Arch, bent toward the bar.
            shape = PanelShape.Drop,
            stiffness = 420,
            damping = 0.32,
        },

        -- The waves on the bar's edge where a panel leaves or joins it: how
        -- high they rise in pixels, how many seconds they run where a panel
        -- breaks off, 0.55 of that where it docks or folds away, and how far
        -- they run to either side in pixels. The spring is the bar's edge
        -- ringing when kicked.
        ripples = {
            height = 17,
            duration = 1.1,
            reach = 102,
            stiffness = 420,
            damping = 0.32,
        },
    },

    -- A frame along every edge of the monitor, which the bar is part of.
    -- Where the frame meets the bar, the two curve into each other. Both
    -- width and inverse_radius at 0 leave the frame out.
    frame = {
        -- How wide the frame is along every edge, in pixels, inside its
        -- line, which lies on the windows' side of it. A bar with no gap
        -- takes the frame's place along its edge; with a gap, it sits inside
        -- the frame. 0 leaves out the frame's sides, and only its curved
        -- corners show.
        width = 0,

        -- How round the frame's inside corners are inside its line, in
        -- pixels, its line curving round them tighter by the border: where
        -- two of its sides meet, and where it meets a bar that spans the
        -- monitor.
        -- Beside a bar with a gap, at most half the gap. A shorter bar
        -- curves into the frame with the bar's own inverse_radius.
        inverse_radius = 0,

        -- The frame's colour, as #rrggbb, or #rrggbbaa with its opacity.
        -- "#111318", as shipped, takes the colour scheme's surface, the
        -- bar's.
        color = "#111318",
    },

    -- The monitor's own corners, rounded over everything on it, the frame
    -- and the bar too, as on a screen whose glass is round there.
    corners = {
        -- How round, in pixels. 0 leaves them square.
        radius = 0,

        -- What shows outside the curve, as #rrggbb, or #rrggbbaa with its
        -- opacity: black, as the screen's edge is. "#111318" takes the
        -- colour scheme's surface, the bar's.
        color = "#000000",

        -- Whether they stay over a window that is fullscreen on the
        -- monitor, such as a game or a video. false leaves the whole
        -- picture to it, as it does the frame and the bar: the compositor
        -- puts them under the window, and Hyprland can then pass it
        -- straight to the monitor.
        over_fullscreen = false,
    },

    -- Hyprland's window looks, which tonish sets while apply is on, so that
    -- each profile has its own: they change at once with the settings, and
    -- are set again after Hyprland reads its own. With apply off, Hyprland's
    -- config decides them, and takes them back from tonish. The game mode
    -- still turns off the ones its hyprland table names while it is on.
    -- Outside Hyprland it changes nothing. The sizes are in Hyprland's own
    -- pixels, which scale above leaves as they are.
    hyprland = {
        apply = false,

        -- How wide the windows' borders are, in pixels, from 0 to 10.
        border_size = 2,

        -- How round the windows' corners are, in pixels, from 0 to 40.
        rounding = 10,

        -- The gap between the windows, in pixels, from 0 to 40.
        gaps_in = 4,

        -- The gap between the windows and the monitor's edges, or the bar
        -- and the frame along them, in pixels, from 0 to 60.
        gaps_out = 10,

        -- The border of the window in focus and of every other: "scheme"
        -- for the colour scheme's accent and its surface, another of the
        -- scheme's colours by its word, as border_color takes them, or one
        -- of its own, as #rrggbb, or #rrggbbaa with its opacity.
        active_border = "accent",
        inactive_border = "surface",

        -- With a frame, the windows' corners run parallel to the frame's
        -- inside corners, whatever rounding says: as round as those, less
        -- gaps_out and border_size.
        follow_frame = true,
    },

    -- The clock at the end of the bar. A left click on it opens its panel,
    -- with the time, the date, the week and the month, which its arrows go
    -- through, its holidays marked as `holidays` says; `tonish msg clock`
    -- prints the time. Each of its texts puts times in braces, each as
    -- strftime writes one: {:%H:%M} is 14:05, {:%-I:%M %p} is 2:05 PM, and
    -- {:%H:%M %a, %d. %b} is 14:05 Wed, 04. Nov. With seconds, as
    -- {:%H:%M:%S}, it changes every second rather than every minute. {{ and
    -- }} stand for the braces themselves.
    clock = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as every widget has one, each part of it the
        -- shell's until it is set. `color` is its icons' and its text's
        -- colour on the bar, and the accent's on its hover and its panel:
        -- "scheme" keeps the shell's, "accent", "second", "alert", "good",
        -- "bad" or "text" take the colour scheme's by its word, which
        -- follows the scheme as it changes, and "#rrggbb" is one of your
        -- own. `scale` makes its icons, its text and its room on the bar
        -- larger or smaller, from 0.5 to 2, as far as the bar has room;
        -- its hover and its panel keep their size. `font` sets its text in
        -- a family and a weight of its own, on the bar, its hover and its
        -- panel, as `font` above does for all: "" and 0 keep the shell's.
        -- `icons` draws its icons in a set and a style of their own, as
        -- `icons` below does for all: IconSet.Shell and IconStyle.Shell
        -- keep the shell's. `hover` gives its hover a form of its own, as
        -- `hover.form` below does for all: HoverForm.Shell keeps the
        -- shell's.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- On the bar, a line after each \n: the first large and the others
        -- small under it, or, on a bar down a side, all one size with the
        -- first in the accent, as "{:%H}\n{:%M}" puts the hours over the
        -- minutes.
        format = "{:%H:%M}",

        -- In its panel, a line after each \n: the first large at its top,
        -- beside the week, with the second under it, and the others under
        -- them, above the month.
        panel = "{:%H:%M}\n{:%A, %-d %B %Y}",

        -- On the badge that hangs from the bar under the clock while the
        -- pointer rests on it. "" shows none.
        hover = "{:%A, %-d %B %Y}",

        -- Whose public holidays its panel's month marks, by their German
        -- names: "" none, "de" Germany's, or Germany's and a state's own
        -- with "de-" and its code: "de-bw" Baden-Württemberg, "de-by"
        -- Bayern, "de-be" Berlin, "de-bb" Brandenburg, "de-hb" Bremen,
        -- "de-hh" Hamburg, "de-he" Hessen, "de-mv" Mecklenburg-Vorpommern,
        -- "de-ni" Niedersachsen, "de-nw" Nordrhein-Westfalen, "de-rp"
        -- Rheinland-Pfalz, "de-sl" Saarland, "de-sn" Sachsen, "de-st"
        -- Sachsen-Anhalt, "de-sh" Schleswig-Holstein, "de-th" Thüringen.
        holidays = "",
    },

    -- The operating system's logo on the bar, whose panel tells of the
    -- system, its hardware and tonish.
    os = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- An icon's name in your icon theme, such as "archlinux-logo", or ""
        -- for the logo your distribution names in /etc/os-release.
        logo = "",

        -- What colour the logo and the marks on its panel take while its
        -- `look.color` is "scheme": "distro" for the one your distribution
        -- gives in /etc/os-release, such as Arch's blue, or the colour
        -- scheme's accent where it gives none, or "own" for the
        -- logo's own colours, with the distribution's on the panel. A
        -- colour of its look's own goes over both.
        color = "distro",
    },

    -- The sound, "sound" in `widgets`: a speaker and the volume on the bar,
    -- which the wheel over it turns, and on its panel the output's and the
    -- input's volume, each app's, and the devices to choose from. It reads
    -- and sets them with pactl, which PipeWire and PulseAudio both answer.
    sound = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The volume as a figure after the speaker on the bar.
        percent = true,

        -- How far a notch of the wheel over it turns the volume, in per
        -- cent, from 1 to 25.
        step = 5,

        -- The most the sliders and the wheel turn a volume to, in per cent,
        -- from 100 to 150: past 100, the sound server amplifies what plays,
        -- for a quiet device, and may distort it.
        most = 100,

        -- Each playing app's volume on the panel, and the input's volume and
        -- the inputs to choose from.
        apps = true,
        input = true,

        -- The indicator: when the volume or the mute of the output or the
        -- input changes, from the keys, the wheel or another app, or a
        -- monitor's brightness changes through tonish, it comes out of the
        -- right edge of the focused monitor, or of the monitor whose
        -- brightness changed, the output's level above the input's and the
        -- brightness below them, and goes back `indicator_duration` later.
        -- The wheel over a level turns it, and a click on a volume's icon
        -- mutes it. Over a fullscreen window, on Hyprland, it shows what
        -- `fullscreen` says instead.
        indicator = true,

        -- With the indicator, resting the pointer on the monitor's right edge
        -- brings it out too, for as long as the pointer stays on it.
        edge = true,

        -- With the edge, how long the pointer rests on it before the
        -- indicator comes out, in seconds, from 0.05 to 2: long enough that
        -- a pointer passing to another monitor brings nothing.
        edge_delay = 0.15,

        -- How long the indicator stays out after the last change, its line
        -- too, in seconds, from 0.5 to 5.
        indicator_duration = 1.5,

        -- Where along the right edge it comes out: IndicatorPlace.Top, as
        -- high as the bar and the corner above it leave room for;
        -- IndicatorPlace.Middle; or IndicatorPlace.Bottom. Beside the power
        -- menu, it hangs from the middle of the menu's side, wherever this
        -- says.
        indicator_place = IndicatorPlace.Middle,

        -- How large the whole indicator is, its icons, meters, figures and
        -- padding, from 0.6 to 2 times its size at the bar's text size.
        indicator_scale = 1,

        -- The room round the indicator's levels, and between them, in pixels
        -- at a scale of 1, from 0 to 24. The indicator is as deep as its
        -- levels and this room need.
        indicator_padding = 6,

        -- The levels the indicator holds, whose changes bring it out: the
        -- output's volume, the input's, and the monitor's brightness, where
        -- tonish can set it. With none, it never comes out.
        indicator_output = true,
        indicator_input = true,
        indicator_brightness = true,

        -- What a change shows over a fullscreen window, on Hyprland, which
        -- alone tells tonish of one: SoundFullscreen.Line, the line below,
        -- out of the way of a game or a video; SoundFullscreen.Indicator, the
        -- indicator as anywhere else, over the window; or
        -- SoundFullscreen.Nothing, nothing until the fullscreen ends.
        fullscreen = SoundFullscreen.Line,

        -- How the line over a fullscreen window looks: SoundLine.Glow, a
        -- thin line under a soft halo of its colour, which flares while the
        -- level moves; SoundLine.Segments, a segment for each `step`, lit
        -- from the left as it comes; or SoundLine.Sink, a thick line that
        -- slides out of its edge, and sinks to half its height when muted.
        line = SoundLine.Glow,

        -- How thick the line is, from 0.5 to 3 times its look's own
        -- thickness. Glow's halo and the mark at 100 % keep their sizes.
        line_thickness = 1,

        -- The edge it runs along: LineEdge.Bottom or LineEdge.Top.
        line_edge = LineEdge.Bottom,

        -- How long it is, in per cent of the monitor's width, from 20 to
        -- 100, in the middle of its edge. Shorter than the whole, its ends
        -- are round.
        line_length = 100,

        -- How fast the indicator's levels move to a change, from 100 to 800:
        -- the stiffness of the spring they move on, which never overshoots,
        -- so that it never shows a level that wasn't set.
        level_stiffness = 300,

        -- The colours of the output's level, the input's and the
        -- brightness's on the indicator: the colour scheme's accent, its
        -- second colour and its good one, "scheme"; another of the scheme's
        -- by its word, which follows the scheme as it changes: "accent",
        -- "second", "alert", "good", "bad" or "text"; or one of their own,
        -- "#rrggbb".
        output_color = "scheme",
        input_color = "scheme",
        brightness_color = "scheme",

        -- The colour of a level past 100 % on the indicator: the colour
        -- scheme's alert, "scheme"; another of the scheme's by its word,
        -- which follows the scheme as it changes: "accent", "second",
        -- "good", "bad" or "text"; or one of its own, "#rrggbb".
        amplified_color = "scheme",

        -- The line's own colours, over a fullscreen window, as the
        -- indicator's above: the output's level, the input's, the brightness
        -- and a level past 100 %, the colour scheme's accent, its second
        -- colour, its good one and its alert for "scheme".
        line_output_color = "scheme",
        line_input_color = "scheme",
        line_brightness_color = "scheme",
        line_amplified_color = "scheme",

        -- The track behind the line's level: the colour scheme's surface,
        -- "scheme"; another colour as above, or one of the scheme's
        -- backgrounds by its word, "surface", "raised", "shadow" or
        -- "outline"; and how strong it is, in per cent, from 0, none, to
        -- 100.
        line_track_color = "scheme",
        line_track_opacity = 60,

        -- The line's mark at 100 %, where `most` is above 100: white,
        -- "scheme", or another colour as above, drawn at 70 % of its
        -- strength.
        line_mark_color = "scheme",

        -- Each device's loudest, which tonish shows and sets as 100 %, in
        -- per cent of the device's own full volume, from 1 to 100, by the
        -- sound server's name for it, as `pactl list short sinks` gives it,
        -- or `pactl list short sources` for an input:
        -- for a device that is loud at its lowest settings, so that the
        -- whole of every slider and the wheel's every step is for volumes
        -- that are of use. Every figure in tonish, the indicator's too, is a
        -- share of it, while other apps show the device's own. The sound
        -- panel's "Set as 100%" by the output sets the output's to its
        -- volume now, and Reset gives it back its full range. For example:
        -- ceilings = { ["alsa_output.usb-Soundbar-00.analog-stereo"] = 40 },
        ceilings = {},
    },

    -- The monitors' brightness, "brightness" in `widgets`: a sun and its
    -- monitor's level on the bar, which the wheel over it turns, and on its
    -- panel a slider for each monitor. A click on the sun opens the panel,
    -- and so does `tonish msg brightness toggle`, with the sun on the bar
    -- or not. `tonish msg brightness up` and `down` turn the focused
    -- monitor, for the brightness keys. tonish sets an external monitor's
    -- over DDC/CI on its I²C bus, which needs the i2c-dev module and access
    -- to the bus: ddcutil's package brings both, or the i2c group gives the
    -- access. A laptop's own screen's goes through logind.
    brightness = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- Its monitor's level as a figure after the sun on the bar.
        percent = true,

        -- How far a notch of the wheel, and `tonish msg brightness up` and
        -- `down`, turn a monitor, in per cent, from 1 to 25.
        step = 5,
    },

    -- The system tray, "tray" in `widgets`: the icons apps leave on the bar,
    -- such as a chat's or a cloud's, and their menus, which a right-click
    -- opens under the icon.
    tray = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- How each app's icon looks: TrayLook.Logos, the app's logo drawn in
        -- the style, the set and the colour of the tray's other icons, or
        -- its first letter on a tile for an app tonish has no logo for,
        -- with the state of Nextcloud's sync as a badge on its logo;
        -- TrayLook.Own, the app's own icon, in its own colours; or
        -- TrayLook.Mono, the app's own icon in the colour of the text. Each
        -- is as large as the bar's other icons, times the tray's
        -- `look.scale`.
        app_icons = TrayLook.Logos,

        -- The room between two icons, from 0 to 24 pixels.
        gap = 8,

        -- The room at either end of the tray, from 0 to 24 pixels, inside
        -- its capsule where it has one.
        padding = 6,

        -- The apps on the bar, by the name their menu shows, in the order
        -- they show there, such as { "Nextcloud", "Steam" }. Dragging an
        -- icon along the bar sets it. Those it doesn't name come after
        -- them, in the order they came.
        order = {},

        -- The apps that wait under a chevron at the tray's start, and the
        -- panel a click on the chevron opens them in. With no app here,
        -- there is no chevron.
        overflow = {
            -- The apps under the chevron, by the name their menu shows, in
            -- the order they show there, such as { "Steam" }. The switch
            -- at the top of each app's menu puts it here or takes it out,
            -- as dragging its icon onto the chevron or off it does. An app
            -- named nowhere shows on the bar.
            apps = {},

            -- Where a click on the chevron shows them: Overflow.Panel, in a
            -- panel hanging from it; or Overflow.Bar, on the bar beside it,
            -- sliding out and pushing the widgets beside the tray along.
            opens = Overflow.Panel,

            -- The room between the chevron and the first icon after it,
            -- from 0 to 24 pixels.
            chevron_gap = 8,

            -- How many icons a row of the panel holds before it starts
            -- another, from 1 to 8.
            columns = 4,

            -- The room round each icon in the panel, which lights under
            -- the pointer, from 0 to 16 pixels; between two of those, from
            -- 0 to 16; and between them and the panel's edges, from 0 to
            -- 24.
            tile = 7,
            gap = 4,
            padding = 10,
        },

        -- The room between two entries of an app's menu, from -12 to 16
        -- pixels: below 0, the entries sit closer than they are high.
        spacing = 0,

        -- How wide an app's menu is, from 200 to 400 pixels, and the room
        -- between its entries and its edges, from 0 to 16.
        menu_width = 270,
        menu_padding = 8,

        -- What a click on an icon does: "activate", which mostly shows the
        -- app's window, or "menu", which opens its menu as a right-click
        -- does. An app may ask for its menu either way.
        click = "activate",

        -- The icons of apps that rest, which most trays leave out.
        passive = false,

        -- The apps whose icons never show, not even under the chevron, by
        -- the name their menu shows, apart by commas, such as
        -- "Nextcloud, Steam".
        hide = "",
    },

    -- The network, "network" in `widgets`: the connection in use on the
    -- bar, wired or wireless, with a shield on its corner while a VPN
    -- carries your traffic, and Tailscale's mark on another while Tailscale
    -- is up. On its panel, the route your traffic takes, and three tiles,
    -- the connection, the VPN and Tailscale, each of which opens its page:
    -- the connections and the Wi-Fi networks in reach, which a click joins;
    -- the VPNs NetworkManager keeps and Proton's countries, from the server
    -- list Proton's app keeps, which a click joins the fastest server of;
    -- and the tailnet's machines and its exit node. It needs
    -- NetworkManager.
    network = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The connection's name after its picture, on a bar along the top
        -- or the bottom.
        label = false,

        -- The Wi-Fi network's signal in dBm, such as -56 dBm, after the
        -- picture, on a bar along the top or the bottom: the nearer 0, the
        -- stronger. tonish reads it from the kernel every 5 seconds while
        -- on Wi-Fi.
        signal = false,
    },

    -- Updates, "updates" in `widgets`: a box on the bar with how many
    -- packages have updates, from the repositories and, with paru or yay,
    -- the AUR; on its panel, the packages, Arch's news, and a button that
    -- updates them all, in a terminal on the panel or in a terminal app.
    -- It needs checkupdates, from pacman-contrib.
    updates = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- How the bar shows how many packages have updates:
        -- CountStyle.Corner, small on the box's corner; CountStyle.Beside,
        -- after the box, as large as the bar's text; or CountStyle.Hidden,
        -- not at all, the box in the accent alone saying that some wait.
        count = CountStyle.Corner,

        -- The count's colour: the colour scheme's accent, "scheme"; another
        -- of the scheme's by its word, which follows the scheme as it
        -- changes: "second", "alert", "good", "bad" or "text"; or one of
        -- its own, "#rrggbb".
        color = "scheme",

        -- Whether it reads Arch's news, which shows as a dot on the box
        -- and on a page of the panel of its own. It needs curl.
        news = true,

        -- Every how many minutes it checks, 5 to 720.
        every = 30,

        -- Whether it checks the AUR too, with paru or yay, whichever is
        -- installed.
        aur = true,

        -- The panel's colours for how much an update changes: a major
        -- version, a minor one, a patch, or a rebuild of the same version.
        -- They follow the colour scheme: its bad, so-so and good colours,
        -- and its text, faint, for a rebuild. With custom = true, each is
        -- its own, "#rrggbb"; another of the scheme's by its word, as for
        -- `color` above, or "accent"; or the scheme's still, "scheme".
        colors = {
            custom = false,
            major = "scheme",
            minor = "scheme",
            patch = "scheme",
            rebuild = "scheme",
        },

        -- The update that the panel's Update button runs.
        update = {
            -- What it runs, with bash, such as
            -- "paru -Syu && flatpak update". Blank runs paru's or yay's
            -- update, whichever is installed, or else pacman's, and only
            -- that leaves out the packages left out on the panel.
            command = "",

            -- Whether the blank command asks before it installs anything,
            -- as pacman does on its own. You answer in the terminal, which
            -- takes what you type.
            confirm = false,

            -- Where it runs: UpdateRun.Panel, in a terminal on the panel;
            -- or UpdateRun.Terminal, in the terminal app that the
            -- launcher's `run.terminal` names, or else $TERMINAL, or
            -- xterm, which stays open until you press Enter. tonish checks
            -- for updates again once it closes.
            run = UpdateRun.Panel,

            -- What the panel does once the update has ended well on it:
            -- UpdateEnd.Stay, it stays on the terminal; UpdateEnd.Back, it
            -- goes back to the packages; or UpdateEnd.Close, it closes. An
            -- update that failed stays, so that you can read what went
            -- wrong. Not for UpdateRun.Terminal, whose app shows its own
            -- end.
            ended = UpdateEnd.Stay,

            -- A notification once the update has ended on the panel, well
            -- or not, from whichever program shows your notifications:
            -- tonish, or another, such as mako.
            notify = false,
        },

        -- The terminal on the panel that the update runs in.
        terminal = {
            -- Its text's family and size, 7 to 18. The lines are a third
            -- taller than the text.
            font = { family = "monospace", size = 10.5 },

            -- The tile behind the text: one of its own, "#rrggbb"; one of
            -- the colour scheme's by its word, which follows the scheme as
            -- it changes: its backgrounds, "surface", "raised", "shadow"
            -- or "outline", or "accent", "second", "alert", "good", "bad"
            -- or "text"; or the scheme's raised background, "scheme".
            background = "#000000",

            -- How strong the tile is, 0 to 100 per cent.
            opacity = 35,

            -- The text's colour, as for `background`: the scheme's text is
            -- "scheme".
            color = "scheme",

            -- The panel's size while it shows the terminal:
            -- TerminalSize.Panel keeps the size it had when you pressed
            -- Update; TerminalSize.Own is `width` by `height`, 300 to 1000
            -- by 200 to 800.
            size = TerminalSize.Panel,
            width = 620,
            height = 460,

            -- How many of the last lines it keeps, 50 to 5000.
            lines = 400,
        },
    },

    -- Notifications, "notifications" in `widgets`: a bell on the bar with
    -- how many notifications you haven't seen, or a moon while Do not
    -- disturb is on; on its panel, the last ones by app, and Do not
    -- disturb. The notifications apps send come out of the bar, where
    -- `from` says.
    notifications = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- tonish shows the desktop's notifications. While another program,
        -- such as mako or swaync, shows them, tonish waits for it to stop.
        -- Off, tonish leaves them to other programs.
        serve = true,

        -- The edge of the monitor they come out of: Edge.Bar, the bar's; or
        -- Edge.Top, Edge.Right, Edge.Bottom or Edge.Left, the frame's inside
        -- edge on that side, or the monitor's own without a frame. On the
        -- side the bar lies along, they come out of the bar.
        edge = Edge.Bar,

        -- Where along that edge they come out: From.Bell, under the bell, or
        -- from the middle where the edge holds no bell; From.Middle;
        -- From.Start; or From.End. At the start or the end of the top or the
        -- bottom edge, they sit in the monitor's corner.
        from = From.Bell,

        -- How long a notification shows, from 1 to 30 seconds, where its
        -- app leaves that to tonish. A critical one stays until you close
        -- it, and the pointer on them holds them all.
        timeout = 5,

        -- How many show at once, from 1 to 5: past them, "+N more" opens
        -- the bell's panel.
        shown = 3,

        -- How many the bell's panel keeps, from 0 to 200, the newest.
        history = 50,

        -- What a notification of low urgency does: Rule.Show, it shows as
        -- any other; Rule.Quietly, it goes to the bell's panel and count
        -- alone, as under Do not disturb; or Rule.Never, it is closed at
        -- once, as though its time had run out, and not kept.
        low = Rule.Show,

        -- How wide a notification is, from 300 to 520 pixels at the bar's
        -- shipped text size, with which it grows.
        width = 380,

        -- How many lines of a notification's text show under its summary,
        -- from 1 to 6.
        lines = 2,

        -- The picture an app sends, such as a face or an album's cover,
        -- beside the text.
        pictures = true,

        -- What plays as a notification comes out, or comes into the bell's
        -- open panel, unless Do not disturb, a fullscreen window or `low`
        -- would hold it back: a sound of the sound theme by its name, such
        -- as "message-new-instant", "bell" or "complete", or a file by its
        -- path, which starts at /, at ~ or in this file's folder. An
        -- app's own sound plays in its place, and none where the app asks
        -- for silence. A burst of notifications plays one sound. Empty, or
        -- naming a sound that isn't there, nothing plays, and apps that play
        -- their own sound go on doing so. It needs pw-play or paplay.
        sound = "",

        -- The line along a notification's lower edge that drains as its
        -- time goes. A critical one, which stays until you close it, has it
        -- full and still in the colour scheme's bad colour, even with `show`
        -- off.
        time_left = {
            show = true,

            -- TimeLeft.Line, thin, on the edge; TimeLeft.Pill, lifted off
            -- the edge on a faint track; TimeLeft.Edge, a band along the
            -- whole edge, filling the corner at the end it drains toward
            -- and rounding down onto the edge at the end that moves;
            -- TimeLeft.Soft, thin, its ends fading; TimeLeft.Glow, thin
            -- under a soft halo of its colour; or TimeLeft.Rim, the
            -- notification's own outline, thick round its lower corners.
            look = TimeLeft.Edge,

            -- Its colour: the colour scheme's accent, "scheme"; another of
            -- the scheme's by its word, which follows the scheme as it
            -- changes: "accent", "second", "alert", "good", "bad" or
            -- "text"; or one of its own, "#rrggbb".
            color = "scheme",

            -- How strong its colour is, in per cent, from 10 to 100.
            strength = 45,

            -- How thick it is, from 0.5 to 3 times its look's own
            -- thickness.
            thickness = 1,

            -- A faint track under the whole of it, where its time has gone.
            -- TimeLeft.Pill always has one.
            track = false,

            -- Where it drains toward: Drains.Start, its end moves toward
            -- its start; Drains.Middle, both ends move toward its middle;
            -- or Drains.End, its start moves toward its end.
            drains = Drains.Start,

            -- Its colour turns to the colour scheme's alert as the last 30 %
            -- of its time goes.
            warn = false,
        },

        -- Do not disturb, which the bell's panel, the settings and
        -- `tonish msg notifications dnd` turn on, holds back every
        -- notification but a critical one: it goes to the bell's panel and
        -- count alone.
        dnd = {
            -- On Hyprland, an app's fullscreen window on the monitor holds
            -- them back too, though tonish's own settings filling it don't.
            fullscreen = true,

            -- A critical one comes through all the same. Off, it is held
            -- back with the others.
            critical = true,

            -- When the bell panel's morning button ends it, as "HH:MM".
            morning = "08:00",

            -- Quiet hours: Do not disturb turns on at `from` and off at `to`
            -- every day, as "HH:MM", across midnight where `to` comes first.
            -- Turned off during them, it stays off until they next start.
            hours = { on = false, from = "22:00", to = "07:00" },
        },
    },

    -- Bluetooth, "bluetooth" in `widgets`: its rune on the bar, in the
    -- accent while a device is connected; on its panel, the paired devices,
    -- which a click connects, and those in reach, which a click pairs. It
    -- needs BlueZ.
    bluetooth = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The connected device's name after the rune, on a bar along the
        -- top or the bottom.
        label = false,
    },

    -- The power menu, "power" in `widgets`: its symbol on the bar, which a
    -- click opens the menu at, out of the monitor's right edge, as
    -- `tonish msg power toggle` does from a key. In the menu, each entry's
    -- letter picks it, the arrows or J and K move to one and Enter picks
    -- it, as a click does, and Escape closes it. The entries logind says
    -- the machine can't do, such as Hibernate without swap, are left out.
    -- Over them, Stay awake keeps the screens from dimming, locking or
    -- blanking and the machine from sleeping while you are away, until it
    -- is turned off: A or a click turns it on or off, as
    -- `tonish msg awake toggle` does, and a cup on the power symbol shows
    -- it is on.
    power = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The menu's entries, in the order it lists them: "lock",
        -- "logout", "sleep", "hybrid_sleep", "sleep_then_hibernate",
        -- "hibernate", "restart", "firmware" (restart into the firmware's
        -- setup) and "power_off". A divider goes between two of different
        -- groups: the session's, the sleeps and the rest.
        entries = {
            "lock",
            "logout",
            "sleep",
            "hybrid_sleep",
            "sleep_then_hibernate",
            "hibernate",
            "restart",
            "firmware",
            "power_off",
        },

        -- How many seconds every entry counts down once picked before it
        -- runs, from 0 to 60, a line under its row filling and its letter's
        -- cap showing the seconds left. Its letter or Enter again runs it
        -- at once; a click on its row, the Stop button or Escape stops it.
        -- 0 runs them at once.
        countdown = 5,

        -- How many seconds the menu stays open without a key and with the
        -- pointer off it, from 0 to 60; then it closes. The time starts
        -- again at each key and as the pointer leaves the menu, and the menu
        -- stays while the pointer rests on it or an entry counts down. 0
        -- keeps it open until a click outside it, Escape or an entry. The
        -- panels' `panel.close_after` leaves the menu alone.
        idle = 5,

        -- A command that locks the screen, which sh runs, such as
        -- "hyprlock". Empty asks logind to lock the session, which only a
        -- locker that listens to logind does, as hypridle's lock_cmd does.
        lock = "",

        -- A command that logs out, which sh runs. Empty ends Hyprland where
        -- it runs, and else asks logind to end the session.
        logout = "",
    },

    -- The battery, "battery" in `widgets`: on the bar, a battery filled
    -- to its level, with a badge on its corner for its state, a bolt while
    -- it charges, an exclamation mark while it is low, a tick when it is
    -- full on the mains and a shield while the charge limit holds it, each
    -- in its colour of `icons.badge_colors`, and the level, the time left
    -- or to full, or both beside it, as `level` and `time` say; on its
    -- panel, the level with the limit marked, the last day as
    -- a graph, the state, the power drawn, the battery's health and its
    -- limit, the power mode, and the batteries of other devices, such as a
    -- mouse. It needs UPower, and shows a battery struck through without
    -- it or a battery.
    -- `tonish msg battery` prints the level and the time.
    battery = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The level in percent, from 5 to 50, below which the battery, its
        -- fill and the text turn the scheme's bad colour while the machine
        -- runs on the battery.
        alert = 15,

        -- The level beside the battery, as 79%, before the time where both
        -- are on.
        level = false,

        -- The time left, or to full while it charges, beside the battery, as
        -- 3:42. With `level` off, the level stands in where there is no
        -- time to tell, as while the charge limit holds it. With both off,
        -- the battery stands alone.
        time = true,
    },

    -- The power mode, "powermode" in `widgets`: on the bar, a leaf for
    -- the power saver, a gauge for balanced or a bolt for performance,
    -- which the wheel steps through; on its panel, a slider with a stop for
    -- each mode, which a click or a drag switches to, those the machine
    -- can't switch to now crossed out, a line on why performance is held
    -- back or which program holds a mode, and on a laptop, whether
    -- balanced saves more on battery. `tonish msg powermode next` steps to
    -- the next mode from a key. It needs power-profiles-daemon, or
    -- tuned-ppd, which answers as it does.
    powermode = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The NZXT mode the cooler runs in each power mode, NzxtMode.Quiet,
        -- NzxtMode.Normal or NzxtMode.Full, as `nzxt` describes them: the
        -- cooler switches as the power mode does. The game mode's
        -- `gamemode.nzxt` goes over it while it is on, and so does a mode
        -- picked on the NZXT panel or with `tonish msg nzxt`, until the
        -- power mode switches or the game mode turns on or off.
        nzxt = {
            power_saver = NzxtMode.Quiet,
            balanced = NzxtMode.Normal,
            performance = NzxtMode.Full,
        },
    },

    -- The NZXT cooler, "nzxt" in `widgets`: on the bar, a drop in the
    -- colour of the NZXT mode that runs (the theme's good, accent or bad,
    -- from quiet up) and the Kraken's liquid temperature, warmer as it
    -- nears 59 °C, where the Kraken runs at full; on its panel, the pump's
    -- and the fan's speeds, a chip for each NZXT mode, which runs it until
    -- the power mode switches or the game mode turns on or off, and what
    -- the running mode does. The cooler has three modes of its own, quiet,
    -- normal and full, each a preset of the pump's and the fan's curves,
    -- what the Kraken's screen shows and the lighting on an NZXT RGB
    -- Controller. Each power mode names the one it runs, in
    -- `powermode.nzxt`, which applies as power-profiles-daemon switches to
    -- it; the game mode names one in `gamemode.nzxt`, and without the
    -- daemon, the one balanced names runs. `tonish msg nzxt quiet`, normal
    -- or full runs one from a key, and `tonish msg nzxt next` the one after
    -- it. The settings' window edits every mode's, under System, NZXT, which
    -- the panel's Settings… button opens, and writes what it sets beside
    -- this file. tonish speaks to the devices itself, which needs write
    -- access to their nodes, as liquidctl's udev rules give.
    nzxt = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- Seconds between two readings of the Kraken, from 0.5 to 10, and of
        -- the CPU where a curve follows it.
        sample = 2,

        -- The pictures the screen can show, up to 64 PNGs, JPEGs and GIFs,
        -- which the settings' window shows small, in this order: the + after
        -- them adds files, and a picture's × takes it off. `~` is the home
        -- folder, and a path that doesn't start at / or ~ is from this
        -- file's folder.
        pictures = {},

        -- How far the Kraken is turned clockwise, as it is mounted: Turn.None,
        -- Turn.Right a quarter turn, Turn.Over a half turn, or Turn.Left
        -- three quarters. It turns the liquid's temperature and every
        -- picture, the same in every mode.
        orientation = Turn.None,

        -- Whether tonish sets the Kraken and the RGB Controller by the
        -- modes below, whether or not a bar holds the widget. false leaves
        -- them to another program, such as CoolerControl or liquidctl: the
        -- widget only reads them, and the Kraken gets its liquid curves back.
        control = true,

        -- The NZXT modes: quiet, normal and full, which a file written for an
        -- older tonish names power_saver, balanced and performance, and which
        -- still read by those names. `pump` and `fan` each have a curve of
        -- (°C, %) points, 2 to 8 with the temperatures rising, for the
        -- liquid, from 20 to 59 °C, and for the CPU, from 20 to 100 °C;
        -- `source` picks the one that runs. The Kraken follows a liquid curve
        -- by itself; a CPU curve, tonish sets the speed from at every reading
        -- while it runs, and hands the Kraken the liquid curve as it quits.
        -- The pump never runs under 20 %. `screen` shows the liquid's
        -- temperature, Screen.Liquid, nothing, Screen.Black, or one of
        -- `pictures`, Screen.Picture, as it is written there, at a brightness
        -- in per cent: Black turns the backlight off, whatever the
        -- brightness. `lighting` sets every channel of an RGB Controller to
        -- an effect, Lighting.Off, Fixed, Breathing, Fading, Pulse, Wave,
        -- Rainbow, Candle or Stars, in up to as many colours as it takes
        -- (Breathing, Fading and Wave 8, the others 1, and Off and Rainbow
        -- none, which make their own), at a Speed from Slowest to Fastest.
        -- Wave moves its colours along the strips, each covering the one
        -- before.
        quiet = {
            pump = {
                source = Source.Liquid,
                liquid = { { 20, 30 }, { 40, 45 }, { 50, 70 }, { 55, 100 } },
                cpu = { { 40, 30 }, { 70, 50 }, { 85, 80 }, { 95, 100 } },
            },
            fan = {
                source = Source.Liquid,
                liquid = { { 20, 20 }, { 40, 30 }, { 50, 60 }, { 55, 100 } },
                cpu = { { 40, 20 }, { 70, 40 }, { 85, 70 }, { 95, 100 } },
            },
            screen = { show = Screen.Liquid, picture = "", brightness = 50 },
            lighting = { effect = Lighting.Breathing, colors = { "#3f8f5f" }, speed = Speed.Slower },
        },
        normal = {
            pump = {
                source = Source.Liquid,
                liquid = { { 20, 40 }, { 35, 60 }, { 45, 80 }, { 55, 100 } },
                cpu = { { 30, 40 }, { 60, 60 }, { 75, 80 }, { 90, 100 } },
            },
            fan = {
                source = Source.Liquid,
                liquid = { { 20, 25 }, { 35, 40 }, { 45, 70 }, { 55, 100 } },
                cpu = { { 30, 25 }, { 60, 45 }, { 75, 75 }, { 90, 100 } },
            },
            screen = { show = Screen.Liquid, picture = "", brightness = 80 },
            lighting = { effect = Lighting.Fixed, colors = { "#ffc40b" }, speed = Speed.Normal },
        },
        full = {
            pump = {
                source = Source.Liquid,
                liquid = { { 20, 60 }, { 30, 75 }, { 40, 90 }, { 50, 100 } },
                cpu = { { 30, 60 }, { 50, 75 }, { 70, 90 }, { 85, 100 } },
            },
            fan = {
                source = Source.Liquid,
                liquid = { { 20, 40 }, { 30, 55 }, { 40, 80 }, { 50, 100 } },
                cpu = { { 30, 40 }, { 50, 60 }, { 70, 85 }, { 85, 100 } },
            },
            screen = { show = Screen.Liquid, picture = "", brightness = 100 },
            lighting = { effect = Lighting.Wave, colors = { "#e0362c", "#ff9f1c" }, speed = Speed.Faster },
        },
    },

    -- The game mode, "gamemode" in `widgets`: a gamepad on the bar, faint
    -- while it is off and in the accent while it is on, with a dot while
    -- a game GameMode runs keeps it on. A click turns it on or off, and a
    -- right click opens its part of the settings' window, under Power, Game
    -- Mode. `tonish msg gamemode toggle` turns it on or off from a key, and
    -- `tonish msg gamemode reapply` reads Hyprland's looks again and turns
    -- those `hyprland` names off once more, after a change of them while it
    -- is on that Hyprland tells nothing of. It is off at every start.
    gamemode = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The power mode power-profiles-daemon holds while it is on:
        -- Hold.PowerSaver, Hold.Performance, or Hold.Off for none. The
        -- daemon holds no balanced. A switch of the mode by hand ends the
        -- hold, and the game mode stays on.
        power = Hold.Performance,

        -- The NZXT mode the cooler runs while it is on, whatever the power
        -- mode names: NzxtMode.Quiet, NzxtMode.Normal or NzxtMode.Full. The
        -- Preset.PowerSaver, Preset.Balanced and Preset.Performance an older
        -- tonish took read as these.
        nzxt = NzxtMode.Full,

        -- Do not disturb while it is on, turned off again as it ends.
        dnd = true,

        -- tonish keeps the machine awake while it is on, as the power menu's
        -- cup does.
        awake = true,

        -- How tonish's own motion plays while it is on: the panels, the
        -- hovers, the notifications, the layout's tab and the sound's
        -- indicator. Animations.AsSet plays it as `animation` sets it,
        -- Animations.Faster `speed` times as fast with the same bounce, and
        -- Animations.Off not at all: they come and go at once. The widgets'
        -- own small motions play as always.
        animations = Animations.Off,

        -- How many times as fast Animations.Faster plays it, from 1 to 4.
        speed = 2,

        -- Which of Hyprland's looks are off while it is on: the animations
        -- (with those of a window dragged or resized), the gaps between and
        -- round the windows, their borders, their rounded corners, their
        -- shadows and the blur behind them. Each goes back to what it was as
        -- the game mode ends, and a reload of Hyprland's settings while it is
        -- on keeps them off. Outside Hyprland it changes none of them.
        hyprland = {
            animations = true,
            gaps = true,
            borders = true,
            rounding = true,
            shadows = true,
            blur = true,
        },

        -- A game GameMode runs (`gamemoderun`) turns it on, and the game's
        -- end turns it off again, unless you turned it on yourself. Turned off
        -- during a game, it stays off until no game runs.
        games = true,

        -- Commands that sh runs as it turns on and as it turns off, such as
        -- one that sets window rules of your own; empty for none.
        on_command = "",
        off_command = "",
    },

    -- The video, "video" in `widgets`: a screen on the bar, lit while a
    -- video plays, which a click opens its card from. The card plays a link
    -- with mpv, which `tonish msg video play <link>` starts, as does
    -- `:youtube <link>` in the launcher: a page of any site yt-dlp knows,
    -- such as YouTube, or a file. A video played again starts where it was
    -- left. Under the video are its controls: the timeline, which a press,
    -- a drag or the wheel seeks; buttons that mark it finished, pause it,
    -- stop it and fill the monitor with it; and the volume, with the
    -- speaker, which mutes. Then its title, and its time, with its speed
    -- where it isn't 1×. A click on the video pauses or resumes it, and a
    -- double-click fills the monitor with it. While the card has the
    -- keyboard, Space pauses or resumes it, the arrows seek 5 s and turn
    -- the volume, m mutes, < and > play it slower and faster, from 0.25×
    -- to 3×, and f fills the monitor with it, which Escape leaves.
    -- Closing the card pauses the video, and opening it again plays on; the
    -- video in the card comes back at its first opening after tonish starts
    -- again, unless it was stopped or marked finished.
    -- It needs mpv's library, libmpv 0.38 or later, and yt-dlp for pages,
    -- and the GPU to show the video: without it, the sound plays alone.
    video = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The browser yt-dlp reads your YouTube login from, as yt-dlp's
        -- `--cookies-from-browser` takes it: "brave", say, or "firefox:" and
        -- a profile's folder, as "firefox:~/.zen/<profile>" for Zen. With
        -- nothing playing, the card then shows your recommendations, which
        -- load as it opens if they are older than 10 minutes, and at its
        -- refresh button or `tonish msg video refresh`. A right-click marks
        -- one finished, which hides it, as does watching it to its last
        -- 5 %. mpv plays with the login too, for a video that needs one.
        -- Empty shows no recommendations.
        login = "",

        -- The most a video plays at, by its picture's height: Quality.P480,
        -- Quality.P720, Quality.P1080, Quality.P1440 or Quality.P2160; or
        -- Quality.Best, the best the site has. A video takes it as it
        -- starts.
        quality = Quality.P1080,

        -- Whether mpv decodes the video on the GPU, where it can safely,
        -- which spares the CPU; false decodes it on the CPU. A video takes
        -- it as it starts.
        hardware_decoding = true,

        -- The volume a video starts at, from 0 to 100.
        volume = 70,

        -- How wide the card is, from 320 to 960 pixels at the bar's shipped
        -- text size, with which it grows. The video fills it at 16:9, but
        -- for the room at its sides.
        width = 480,
    },

    -- The player, "player" in `widgets`: what any program plays, such as a
    -- browser, Spotify or mpv with its MPRIS script: the song's cover on
    -- the bar, and under it a line for how far along the song is. A click
    -- opens its panel, with a timeline to jump along the song, buttons, and
    -- every other player in a row; a middle click pauses, and the wheel
    -- goes to the next song or the one before, as `tonish msg player
    -- play-pause`, `next` and `previous` do from a key. With nothing
    -- playing or paused, it takes no room. Covers from the web need curl.
    player = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },
    },

    -- Hyprland's workspaces, "workspaces" in `widgets`: a mark for each,
    -- which a click goes to and the wheel steps through, and its special
    -- workspaces, which a click shows or hides. Outside Hyprland it shows
    -- nothing.
    workspaces = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- What marks a workspace: "dots", "names" or "apps", each in the
        -- look its own setting below picks.
        marks = "names",

        -- Dots: "dots", filled where windows are; "pill", the one in use
        -- stretched long; "named", each name in a circle; or "dashes" along
        -- the bar's edge.
        dots = "pill",

        -- Names: "plain" text; "tiles", a rounded tile each; "segments" of
        -- one capsule; or "pips", a dot under the name for each window.
        names = "tiles",

        -- Apps: "icons", the name and an icon for each window; "faces", the
        -- icons stacked in a square; "map", the windows drawn small as they
        -- lie; or "active", dots but for the workspace in use, which shows
        -- its name and icons.
        apps = "icons",

        -- Which workspaces a bar shows: "own", its monitor's; "all", every
        -- one, the other monitors' faint; or "grouped", all by monitor.
        monitors = "own",

        -- How the special workspaces show: "chips", one each after a line;
        -- "badge", on the workspace one covers while it shows; "one", a
        -- single chip for them all; or "stage", in front of the faded
        -- workspaces while one shows.
        special = "chips",

        -- What marks a special workspace: an "icon" from its name, its
        -- "apps", its "initial", or its "name".
        tag = "icon",

        -- Special workspaces without a window, faint, where Hyprland's
        -- rules name them.
        empty = false,

        -- What a click on the widget opens: "tiles", a small picture of
        -- each workspace, or a "list" with the window last used on each.
        panel = "list",

        -- How a switch of workspace moves the widget: "glide", the mark of
        -- the workspace in use slides to the next; "stretch", it reaches
        -- over as a drop; or "none", everything is there at once.
        motion = "stretch",
    },

    -- How Hyprland tiles the workspace in view, "layout" in `widgets`: a
    -- picture of its layout on the bar, master, scrolling, dwindle,
    -- monocle, or two windows apart for a layout from Lua or a plugin, and
    -- in its hover the layout, the workspace and the windows it tiles.
    -- Hyprland says nothing as a layout changes, so a key that changes one
    -- can run `tonish msg layout` for the bar to show it at once. Outside
    -- Hyprland it shows nothing.
    layout = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- The layout's name after its picture, on a bar along the top or
        -- the bottom.
        label = false,

        -- A change of the layout in view, or a switch to a workspace that
        -- tiles another way, brings the hover out of the bar for a moment,
        -- from the old layout to the new.
        announce = true,

        -- On a scrolling workspace with columns out of view, a low tab
        -- hangs from the bar under the picture, with a dash for each
        -- column, those in view in the accent, so that it shows whether
        -- the view is at the start of the row, in the middle or at the end.
        columns = true,
    },

    -- Room on the bar: Spacer 1, "spacer" in `widgets`, which may stand
    -- there as often as you like, each as wide as the others. Spacer 2 and
    -- Spacer 3 are two more, each with a width of its own, so that one
    -- width can stand between widgets and another at a part's ends.
    spacer = {
        -- Along the bar, in pixels, from 1 to 40.
        width = 16,
    },

    -- Spacer 2, "spacer2" in `widgets`, as often as you like.
    spacer2 = {
        -- Along the bar, in pixels, from 1 to 40.
        width = 24,
    },

    -- Spacer 3, "spacer3" in `widgets`, as often as you like.
    spacer3 = {
        -- Along the bar, in pixels, from 1 to 40.
        width = 32,
    },

    -- The widgets on the bar, in order, by name: "os" (the operating
    -- system's logo, with a panel about the system), "launcher" (apps and
    -- commands), "workspaces" (Hyprland's), "layout" (how Hyprland tiles
    -- the workspace in view), "net" (network traffic), "system" (the CPU
    -- and the memory), "gpu", "disks" (the filesystems' space and the
    -- drives' activity), "sound", "video" (a link or a file, played in its
    -- card), "player" (what other programs play), "brightness" (the
    -- monitors'), "network" (the connection, the VPN and Tailscale),
    -- "bluetooth", "updates" (the packages'),
    -- "notifications" (the bell), "tray" (the apps' icons), "clock",
    -- "power" (the menu that locks, logs out, sleeps and powers off),
    -- "battery" (the level and the time left, from UPower),
    -- "powermode" (power saver, balanced or performance), "nzxt" (an NZXT
    -- Kraken's liquid, its curves, its screen and the lighting), "gamemode"
    -- (the game mode, on or off), and "spacer", "spacer2" and "spacer3",
    -- which are room, each as wide as its own section says, and may be
    -- there as often as you like.
    -- `left` holds those at the bar's start, its top on a bar down a side,
    -- `center` those round its middle, and `right` those toward its end. A
    -- widget in none of them is not on the bar. On a bar too thin for them,
    -- they shrink to fit. The settings' Bar area drags them between the
    -- parts.
    widgets = {
        left = { "os" },
        center = {},
        right = { "clock" },

        -- A rounded box round each widget, with a line of `border` pixels
        -- round it, `radius` round at its corners, and `padding` pixels
        -- between it and the widget on every side, as far as the bar's
        -- thickness leaves room: up to 8 for the border, 40 for the radius
        -- and 24 for the padding. A widget's own `capsule` gives one to it
        -- alone.
        capsule = {
            show = false,
            border = 1,
            radius = 8,
            padding = 6,
        },

        -- How the system's, the GPU's and the disks' meters look, sized from
        -- the icons beside them: MeterStyle.Slim, a pill three of the icons'
        -- lines thick; MeterStyle.Rail, a line as thin as the icons' with the
        -- reading over it a little bolder; MeterStyle.Duotone, an outline in
        -- the icons' line, filled faintly as the Duotone icons are, with the
        -- reading inside; MeterStyle.Broken, that outline without its fill,
        -- stopping short at its far end; or
        -- MeterStyle.Ring, an arc round the picture, filled clockwise from
        -- the bottom, which with a label of text is Slim. Each widget's
        -- `meter` says where its meter goes.
        meter_style = MeterStyle.Slim,

        -- The colour of a meter's reading: "accent", the scheme's accent for
        -- the CPU, the GPU and the space, and its second colour for the
        -- memory and the activity; "text", "dimmed", "second" or "alert" as
        -- in `icons.color`; or one of your own as #rrggbb. From a widget's
        -- `alert` share, it is the scheme's alert colour.
        meter_color = "accent",
    },

    -- The traffic widget, "net" in `widgets`: how fast the network cards
    -- send and receive, and how quickly a host answers a ping. It reads
    -- and pings only while a bar holds it.
    net = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes. It ships in a
        -- monospace font, in whose figures every digit is as wide as the
        -- others, so that the rates keep their place as they change.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "monospace", weight = 600 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- On the bar, a histogram of the last `seconds`, 4 to 30, upload
        -- above its middle line and download below, and the two rates.
        histogram = true,
        seconds = 12,
        rates = true,

        -- On its panel, a graph of the last `graph` seconds as it opens,
        -- 20 to 300. Shift and the wheel over the graph zoom it round the
        -- moment under the pointer, from 30 seconds out to the last hour.
        graph = 60,

        -- Seconds between two readings of the counters, 0.25 to 2, and the
        -- bytes a second from which a column shows.
        sample = 0.5,
        floor = 512,

        -- The ping: whether it runs, whom it asks, by name or address, and
        -- every how many seconds, 1 to 60. It needs the ping program.
        ping = true,
        ping_host = "1.1.1.1",
        ping_every = 5,

        -- How the bar shows the ping: PingStyle.Below, a thin bar under the
        -- histogram; PingStyle.Behind, an upright bar behind the rates; or
        -- PingStyle.Bars, a signal's bars after them.
        ping_style = PingStyle.Below,

        -- The interfaces counted, by name, such as { "enp5s0", "wlan0" },
        -- and "bridges" and "containers" for all of those, whose names come
        -- and go. Empty counts every one with a network card behind it,
        -- which leaves out loopback, bridges, containers and VPN tunnels.
        -- The widget's panel picks them at a click on their names.
        adapters = {},

        -- Upload's and download's colours, and a ping's from good through
        -- so-so to bad. They follow the colour scheme: its accent for
        -- upload, its second colour for download, and its good, so-so and
        -- bad colours for the ping. With custom = true, each is its own,
        -- "#rrggbb"; another of the scheme's by its word, which follows the
        -- scheme as it changes: "accent", "second", "alert", "good", "bad"
        -- or "text"; or the scheme's still, "scheme".
        colors = {
            custom = false,
            up = "scheme",
            down = "scheme",
            good = "scheme",
            warn = "scheme",
            bad = "scheme",
        },
    },

    -- The system widget, "system" in `widgets`: how much of the CPU and of
    -- the memory is in use, each with a small picture of what it measures,
    -- a meter and its number. Its panel has both large with a graph of the
    -- last while, a bar for each core, and the swap, the temperature, the
    -- CPU's clock, the time since boot, the tasks and the network's rates.
    -- It reads them only while a bar holds it.
    system = {
        -- Which of the two the bar shows; with neither, only its mark.
        cpu = true,
        memory = true,

        -- What names each on the bar: Label.Icon, a small picture of what
        -- it measures; Label.Text, its name in short, as CPU and MEM; or
        -- Label.None.
        label = Label.Icon,

        -- Where its meter is: Meter.Beside, after the label; Meter.Under,
        -- under the number; Meter.Upright, upright after the number, as
        -- tall as the icon; or Meter.None. `widgets.meter_style` says how
        -- it looks. `meter_length` is how long a meter beside is, 12 to 80,
        -- and grows with the text.
        meter = Meter.Beside,
        meter_length = 28,

        -- Whether the bar shows the numbers, as 42%.
        values = true,

        -- From what share in percent, 50 to 100, a figure's picture, meter
        -- and number show in the scheme's alert colour.
        alert = 90,

        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- How many seconds the panel's graph spans as it opens, 20 to
        -- 3600, and how many seconds apart the readings are, 0.5 to 5.
        -- Shift and the wheel over the graph zoom it round the moment
        -- under the pointer, from 30 seconds out to the last 7200
        -- readings, two hours at a reading a second.
        duration = 60,
        sample = 1,
    },

    -- The GPU widget, "gpu" in `widgets`: how much of the GPU and of its
    -- memory is in use, from NVIDIA's driver or amdgpu, as the system
    -- widget shows the CPU. Its panel adds the GPU's temperature, power,
    -- clocks and fan, and the programs with the most of its memory. The
    -- rest is as the system widget's.
    gpu = {
        usage = true,
        memory = true,
        label = Label.Icon,
        meter = Meter.Beside,
        meter_length = 28,
        values = true,
        alert = 90,
        capsule = false,
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },
        duration = 60,
        sample = 1,

        -- Which GPU, by its place among them, NVIDIA's first: 0 for the
        -- first, up to 7.
        device = 0,
    },

    -- The disks widget, "disks" in `widgets`: how full the fullest
    -- filesystem is and how busy the busiest drive was, as the system
    -- widget shows the CPU and the memory. Its panel has both large, a
    -- graph of what the drives read above its middle line and wrote below,
    -- and a line for each drive, with its temperature and its rates, and
    -- under it one for each of its filesystems, with a meter of its space.
    -- A click on a drive shows a pie of what it holds, which a click on a
    -- folder goes into, and a click on Activity shows the programs that read
    -- and wrote the most. It counts the filesystems on drives alone, never a
    -- network one, and reads the temperatures only while its panel shows.
    -- The rest is as the system widget's.
    disks = {
        -- Which of the two the bar shows: the fullest filesystem's share
        -- used, as df counts it, and the share of the last reading the
        -- busiest drive was busy.
        space = true,
        activity = true,
        label = Label.Icon,
        meter = Meter.Beside,
        meter_length = 28,
        values = true,
        alert = 90,
        capsule = false,
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },
        duration = 60,
        sample = 1,
    },

    -- The launcher, "launcher" in `widgets`: a click on it opens a field to
    -- type into, and what matches shows in a list under it. Enter, or a
    -- click on one, takes it. It has three modes, by what is typed first:
    -- apps by their names, and the open windows with them; after a !, a
    -- command for bash, which Enter runs on its own and Shift+Enter in a
    -- terminal; and after a :, the shell's command line, such as :theme
    -- light, which `tonish msg vim` opens. A sum, such as 12*7,5, shows its
    -- result. Tab chooses the next row, and Shift+Tab the one before, and
    -- what is typed stays as it is; Ctrl+F then takes the row chosen into
    -- the field, and Enter runs it.
    launcher = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- Its own look, as the clock's `look` describes.
        look = {
            color = "scheme",
            scale = 1,
            font = { family = "", weight = 0 },
            icons = { set = IconSet.Shell, style = IconStyle.Shell },
            hover = HoverForm.Shell,
        },

        -- Whether it shows its icon on the bar. Without it, it takes no room
        -- there, and `tonish msg launcher open`, from a key binding, opens
        -- it: on the bar, its field unrolls from the left.
        icon = true,

        -- How long the field is, where `room` doesn't make it shorter or
        -- longer, and how wide the list, in pixels, 160 to 800.
        width = 340,

        -- What the empty field says.
        placeholder = "Search, or work out a sum",

        -- Whether each row shows what it is under its name, and an app its
        -- icon before it, from the desktop's icon theme, or where the theme
        -- has none, a tile with its first letter.
        descriptions = true,
        tiles = true,

        -- The line round the field, in pixels, up to 4: 0 draws none. And
        -- how much of the mode's colour fills the field, from 0, none, to 1.
        border = 0,
        fill = 0.08,

        -- Where it opens, on a bar along the top and on one down a side:
        -- Position.Bar, its field along the bar and the list hanging from
        -- it; Position.Top, a card that drops from the top of the monitor;
        -- or Position.Center, a card in its middle. A bar down a side has
        -- no room along it, and takes Position.Top for Position.Bar. So does
        -- a bar without the launcher, which `tonish msg launcher open` opens
        -- all the same.
        position = { horizontal = Position.Bar, vertical = Position.Top },

        -- How far the field grows as it opens on the bar: rightward from
        -- `left`, leftward from `right`, and both ways from `center`.
        -- Nothing on the bar moves; the widgets it grows over fade out
        -- under it until it closes. Room.Over, its full `width`, over
        -- whatever is in its way, the next part's widgets too; Room.Rest,
        -- over the rest of its own part, stopping short of the next, and
        -- at most `width` long; or Room.Part, over the whole of its part,
        -- up to the next, however long `width` is.
        room = Room.Rest,

        -- Whether the rest of the row chosen shows faint after what is
        -- typed, and the keys that take it: Ctrl+F, the right arrow at the
        -- end of the line, and Tab, which otherwise chooses the next row.
        -- On the command line, a command that takes another word takes a
        -- space with it, and the list moves on to that word. Where none
        -- shows, Ctrl+F takes the row chosen whole.
        suggest = true,
        accept = { ctrl_f = true, right = true, tab = false },

        -- Each mode: what the field's tag says ("" for none), its colour,
        -- "accent", "second" or "alert", the scheme's, or one as #rrggbb,
        -- and the most rows its list shows at once, 1 to 20: Tab and the
        -- arrows go on past them, and the field says where the row chosen
        -- is among all that match, as 3/7. A mode turned off takes its !
        -- or : as text. `history` keeps that many commands, up to 1000,
        -- shown newest first, and 0 keeps none; `terminal` runs what wants
        -- one, with -e and its command, "" for $TERMINAL, or xterm. Among
        -- apps that match alike, `frequent` puts those started most and most
        -- lately first, and `loose` lets an app match by its name's letters
        -- in order too, as "lw" finds LibreOffice Writer.
        apps = {
            label = "APPS",
            color = "accent",
            results = 8,
            frequent = true,
            loose = true,
        },
        run = {
            enabled = true,
            label = "RUN",
            color = "alert",
            results = 8,
            history = 200,
            terminal = "",
        },
        command = {
            enabled = true,
            label = "COMMAND",
            color = "second",
            results = 8,
            history = 50,
        },

        -- The open windows, found by their app and their title, which Enter
        -- goes to; they count among the `results` of `apps`, but for those
        -- listed under their app. Only on Hyprland.
        windows = {
            enabled = true,

            -- How they are listed with the apps: WindowList.Mixed, in one
            -- list, the best match first; WindowList.Grouped, in two groups
            -- under headings; WindowList.Under, each under its app; or
            -- WindowList.Sign, only after an @.
            list = WindowList.Under,

            -- Whether windows come before the apps that match alike. With
            -- WindowList.Under, Enter then goes to the first app's window
            -- rather than starting the app again.
            first = true,

            -- Whether the windows used last show before anything is typed,
            -- so that Enter goes back to the one before.
            recent = true,

            -- What marks a window: WindowMark.Workspace, its workspace at
            -- the row's end; WindowMark.Badge, a badge on its app's icon; or
            -- WindowMark.Both. Under its app, a window has no icon to badge.
            mark = WindowMark.Workspace,

            -- What its row says first, WindowLine.Title or WindowLine.App,
            -- with the other under it. Under its app, only the title shows.
            line = WindowLine.Title,

            -- Whether the window you are on is listed too, as the last.
            current = false,

            -- Whether Shift+Enter on a window opens another of its app.
            another = true,

            -- The field's tag and colour after an @, for WindowList.Sign.
            label = "WINDOWS",
            color = "accent",
        },

        -- A sum, such as 12*7,5, shows its result, which Enter copies, with
        -- wl-clipboard, and Ctrl+F takes into the field. It knows + - * / ^,
        -- brackets and %, a hundredth, so that 240*19% is 45,6, and takes a
        -- comma or a point for decimals.
        sums = {
            enabled = true,

            -- Where the result shows: SumShow.Row, as a row of the list;
            -- SumShow.Large, in large figures; or SumShow.Field, in the
            -- field, after the sum.
            show = SumShow.Row,

            -- Whether only what follows an = is worked out.
            sign = false,

            -- The result's decimals: Decimals.Typed, after the mark you
            -- typed, or a comma where you typed none; Decimals.Comma; or
            -- Decimals.Point.
            decimals = Decimals.Typed,

            -- Whether Enter closes the launcher once it has copied.
            close = true,

            label = "SUM",
            color = "second",
        },
    },

    -- The settings' window, which a right-click on the bar opens.
    settings = {
        -- How it opens: SettingsWindow.Maximized, maximized on the
        -- workspace you are on, which on Hyprland is below the bar, inside
        -- the outer gaps and with the window's border, and on sway, which
        -- has no maximize, a normal window; SettingsWindow.Fullscreen,
        -- filling the monitor, over the bar, and on Hyprland on a special
        -- workspace of its own, special:tonish, shown over the workspace
        -- you are on, so that nothing tiles round it and hiding that
        -- workspace hides it, where Escape closes it once nothing in it is
        -- open; or SettingsWindow.Normal, a window the compositor tiles or
        -- floats, as its window rules say.
        window = SettingsWindow.Maximized,
    },

    -- How the settings' sliders, toggles and choices look, each in one of
    -- twelve families, the same for all three giving one design:
    -- Look.Soft, Wave, Glass, Line, Tuner, Field, Hardware, Brutal, Retro,
    -- Pixel, Matrix or Terminal. The settings' Settings & Drawing area shows
    -- them all, under This Window.
    controls = {
        slider = Look.Soft,
        toggle = Look.Soft,
        choice = Look.Soft,
    },

    -- The icons tonish draws: on the bar, the system's and the GPU's, the
    -- sound's, the network's, Bluetooth's, the updates', the bell, the
    -- launcher's and the workspaces', on the hovers, and on the panels,
    -- their headings, rows and buttons, with the buttons that close and
    -- pin them.
    icons = {
        -- Who draws them all: IconSet.Tonish, tonish itself, or one of seven
        -- open sets, each in a manner of its own: IconSet.Lucide, even
        -- round lines by the Lucide contributors; IconSet.PhosphorThin,
        -- hairlines by Phosphor Icons; IconSet.PhosphorFill, Phosphor's
        -- filled shapes; IconSet.Picon, heavy blocky shapes by the Picon
        -- contributors; IconSet.SolarDuotone, filled shapes in two
        -- strengths of one colour by 480 Design; IconSet.Pixelarticons,
        -- pixel art by Gerrit Halfmann; or IconSet.GlyphsPoly, flat shapes
        -- in their own colours by Goran Spasojevic. Every set draws every
        -- icon: where its authors drew none, tonish made one in the set's
        -- manner.
        set = IconSet.Tonish,

        -- How tonish's own icons are drawn, in one of eight styles:
        -- IconStyle.Thin, Line, Bold or Square, lines of four weights;
        -- IconStyle.Duotone or AccentDuotone, a line over a fill in the
        -- icon's colour or the colour scheme's accent; IconStyle.Filled,
        -- solid shapes; or IconStyle.Glow, a thin line with a halo in the
        -- accent. A set keeps its own drawings in every style, but takes
        -- Glow's halo unless it keeps its own colours. The settings'
        -- Appearance area shows them all, under Icons.
        style = IconStyle.Line,

        -- The box the icons on the bar fit, in pixels, from 0 to 48: 0
        -- makes it as large as the text, `font.size`. The distribution's
        -- logo takes its size too. The workspaces and the panels keep sizes
        -- of their own.
        size = 0,

        -- What colour those on the bar take at rest: "text", the text's,
        -- "dimmed", the text's but fainter, "accent", "second" or "alert"
        -- from the colour scheme, or one of your own as #rrggbb. A muted
        -- speaker, a connected device, updates waiting and the workspaces
        -- keep their own, and IconSet.GlyphsPoly keeps its own colours.
        color = "text",

        -- The badges on the corners of the icons on the bar: the apps that
        -- play on the speaker, the connected devices on Bluetooth's rune,
        -- the VPN and Tailscale on the network, a power limit away from its
        -- default on the GPU's chip, unread news on the updates' box, the
        -- count of unseen notifications on the bell, an app in the tray
        -- that asks for attention and a cup on the power symbol while
        -- tonish keeps the machine awake. Each is in its colour, with a ring
        -- of the bar's colour round it.
        --
        -- The corner every badge sits on: BadgeCorner.BottomRight,
        -- BottomLeft, TopRight or TopLeft. Where an icon has several, as
        -- the speaker has an app for each that plays, the first lies on top
        -- in the corner, and each next one peeks out beside it, away from
        -- the icon. Where the updates' count sits on the box's corner, the
        -- bottom right is the count's, and the news dot takes the top right.
        badge_corner = BadgeCorner.BottomRight,

        -- How a badge shows its colour: BadgeStyle.Filled, a disc in it
        -- with the symbol cut out of it; BadgeStyle.Outlined, a line in it
        -- round the bar's colour, with the symbol in it; or
        -- BadgeStyle.Symbol, the symbol alone in it, larger. An app on the
        -- speaker keeps its own icon in every style.
        badge_style = BadgeStyle.Filled,

        -- How round a badge's corners are, from 0, square, to 1, round.
        -- The count of unseen notifications, a pill, follows it.
        badge_roundness = 1,

        -- How thick the line round an outlined badge is, in pixels, from
        -- 0.5 to 3.
        badge_outline = 1.2,

        -- How large a badge is across, as a share of its icon, from 0.3 to
        -- 0.7.
        badge_size = 0.62,

        -- How thick the ring of the bar's colour round each badge is, in
        -- pixels, from 0 to 3, where the icon's lines stop short of it: 0
        -- leaves it out, and the badge lies straight on its icon.
        badge_border = 1.3,

        -- How far past its icon's corner a badge sits, in pixels, from -3
        -- to 6, along the bar and across it alike; below 0, onto the icon.
        badge_offset = 0,

        -- Each badge's colour: a VPN that carries your traffic, Tailscale
        -- up, a connected device, unread news, unseen notifications, the
        -- GPU's power limit set under its default or over it, the cup on
        -- the power symbol while tonish keeps the machine awake, the
        -- battery's four: the bolt while it charges, the exclamation mark
        -- while it is low, the tick when it is full on the mains and the
        -- shield while the charge limit holds it, and Nextcloud's five,
        -- on its logo in the tray where `tray.app_icons` is
        -- TrayLook.Logos: the tick when it is synced, the arrows while it
        -- syncs, the pause sign while its sync is paused or the slash
        -- while it is offline, which share `sync_held`, the exclamation
        -- mark at a warning and the cross at an error. Each is its own,
        -- "#rrggbb"; one of the scheme's by its word, which follows the
        -- scheme as it changes: "accent", "second", "alert", "good", "bad"
        -- or "text"; or "scheme", the scheme's colour for what it means:
        -- its good colour for the VPN, a full battery and synced, its
        -- second for Tailscale, a held battery and a held sync, its accent
        -- for a device, a charging battery and syncing, its alert colour
        -- for news, a limit under, staying awake and a sync's warning, and
        -- its bad colour for notifications, a limit over, a low battery
        -- and a sync's error. They ship as colours of their own, which
        -- tell apart on a scheme whose colours lie near each other. An app
        -- on the speaker keeps its own icon, or a colour from its name.
        badge_colors = {
            vpn = "#8fbf7f",
            tailnet = "#7fc9c0",
            device = "#7fa7d9",
            news = "#d9b45a",
            unseen = "#d9665a",
            power_under = "#e6c150",
            power_over = "#e0524f",
            awake = "#c99a6e",
            battery_charging = "#e8c268",
            battery_low = "#e0524f",
            battery_full = "#8fbf7f",
            battery_held = "#9aa7b8",
            synced = "#8fbf7f",
            syncing = "#7fa7d9",
            sync_held = "#9aa7b8",
            sync_warning = "#e6c150",
            sync_error = "#e0524f",
        },
    },

    -- What a widget shows while the pointer rests on it: its most important
    -- figure and a few more, each by a picture or a colour, on a small badge
    -- that hangs from the bar under it.
    hover = {
        -- How long the pointer rests on a widget first, in seconds, from
        -- 0 to 3.
        delay = 0.5,

        -- The form every widget's hover takes, unless the widget's own
        -- `look.hover` sets another: HoverForm.Line, one line naming each
        -- figure; HoverForm.Card, a heading that names the thing, with a
        -- few rows of a label and a value under it; or HoverForm.Pictures,
        -- the card with pictures where they say more than a number, such as
        -- meters, the last minute and the month. Its old names are still
        -- read: detail "simple" and layout "row" for HoverForm.Line, detail
        -- "detailed" and layout "column" for HoverForm.Card.
        form = HoverForm.Card,

        -- How the badge looks: HoverStyle.Drop, in the bar's colour,
        -- swelling out of the bar as a panel does; HoverStyle.Underlined,
        -- in the bar's colour, sliding out from behind the bar with a line
        -- in the colour of its lead figure along its far side; or
        -- HoverStyle.Outlined, sliding out with a line round it.
        style = HoverStyle.Drop,

        -- Its text, as a share of the bar's, from 0.6 to 1.5.
        size = 0.9,

        -- How round the badge's far corners are, in pixels, from 0 to 24,
        -- and at most half as round as it is deep.
        radius = 10,

        -- How round the corners are where the badge curves out of the bar,
        -- in pixels, from 0 to 24; 0 meets the bar square.
        inverse_radius = 8,

        -- The width of the line round an outlined badge, from 0 to 3; 0
        -- draws none.
        border = 1,

        -- How strong its shadow is, as a share of shadow.strength, in every
        -- style, from 0, none, to 1.
        shadow = 1,

        -- true shows its figures in the colour scheme's colours, false in
        -- its text's.
        colors = true,
    },

    -- Figures on how tonish runs, in the top left corner below the bar:
    -- frames a second, how long a frame takes, CPU, memory and the GPU.
    hud = {
        -- false hides them. `tonish msg hud` hides or shows them until the
        -- next save that changes this.
        show = true,
    },
}

return settings
