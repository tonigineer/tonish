-- tonish settings
--
-- tonish wrote this file on its first start. Edit it, and tonish applies the
-- changes as soon as you save.
-- Delete it to get the defaults back on the next start. A setting you leave
-- out takes its default.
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
-- itself reads them in pixels as your compositor counts them.
--
-- tonish writes tonish.d.luau beside this file: load it in luau-lsp, and
-- your editor completes the settings and marks a misspelt one.

local settings: Settings = {
    -- How large tonish draws everything, on top of your monitor's own
    -- scale: 1.5 makes the bar, the panels, the frame and their text half
    -- as large again. From 0.5 to 3.
    scale = 1,

    -- The width of the line around the bar and every panel, in pixels. 0
    -- draws none. One width for all of them, so that the bar's line runs on
    -- round the panels that open from it.
    border = 0,

    -- The text on the bar and on every panel.
    font = {
        -- A family by the name fontconfig knows it by, such as "Inter", or
        -- sans-serif, serif or monospace, which fontconfig picks a font for.
        -- fc-list : family lists them.
        family = "sans-serif",

        -- How large the text is, such as the clock's, in pixels. The clock's
        -- panel, its hover and the settings panel grow with it.
        size = 13,

        -- How heavy, from 100, thin, to 900, black: 400 is regular and 700
        -- bold. What describes a setting on the settings panel is 200
        -- lighter. A family without that weight shows the nearest it has.
        weight = 400,
    },

    -- The colours of the bar, the panels and the frame.
    theme = {
        -- "Tonish", tonish's own, one of Noctalia's: "Ayu", "Catppuccin",
        -- "Dracula", "Eldritch", "Gruvbox", "Kanagawa", "Noctalia", "Nord",
        -- "Rosé Pine" or "Tokyo Night", or a palette in Noctalia's format
        -- by its file's name, from ~/.config/noctalia/palettes or
        -- ~/.cache/noctalia/community-palettes. The settings panel's
        -- Appearance page shows them all. A name there is none of gives
        -- tonish's own.
        scheme = "Tonish",

        -- Mode.Light or Mode.Dark, or Mode.Auto, as your desktop prefers
        -- (its color-scheme, as the settings portal tells apps), following
        -- it when it changes.
        mode = Mode.Auto,
    },

    -- The bar along an edge of every monitor.
    bar = {
        -- Orientation.Horizontal puts the bar along the top of every
        -- monitor, Orientation.Vertical down the left.
        orientation = Orientation.Horizontal,

        -- How thick the bar is, in pixels.
        thickness = 44,

        -- How long the bar is along its edge, in pixels. 0 spans the whole
        -- monitor, and so does a length as long as the monitor along the
        -- bar, or longer; a shorter bar sits in the middle of the edge, and
        -- is never shorter than a twentieth of the monitor along it. A panel
        -- longer than the bar hangs from its middle, and the bar stretches
        -- to it while it is open.
        length = 0,

        -- How far the bar keeps from its edge, in pixels.
        gap = 0,

        -- How round the bar's corners are, in pixels, up to half its
        -- thickness. One number, such as radius = 12, rounds every corner
        -- alike. A corner left out of the table is square.
        radius = {
            top_left = 0,
            top_right = 0,
            bottom_right = 0,
            bottom_left = 0,
        },

        -- Only for a bar shorter than the monitor, with a gap of 0: it curves
        -- out into its edge at its corners there, with this radius in
        -- pixels, up to its thickness less the radius of its far corners or
        -- the border, whichever is larger. 0 rounds those corners like the
        -- others instead.
        inverse_radius = 0,
    },

    -- Every panel that opens from the bar, such as the settings, which open
    -- on a right-click on the bar.
    panel = {
        -- How round a panel's corners away from the bar are, in pixels, as
        -- for the bar. The corners at the bar follow inverse_radius instead.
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
    },

    -- How panels move, such as the settings as they open, close and are
    -- pulled off the bar. Most motions are springs: stiffness sets how fast
    -- one moves, at least 1, and damping how it comes to rest: 1 without
    -- overshooting, lower overshoots and wobbles for longer, at least 0.05.
    animation = {
        -- The most frames a second an animation draws, such as 60 to spare
        -- the GPU on a fast monitor. 0 draws every frame the monitor shows.
        max_fps = 0,

        -- A panel growing out of the bar.
        popout = { stiffness = 260, damping = 0.5 },

        -- A panel folding back into the bar.
        fold = { stiffness = 420, damping = 0.85 },

        -- A panel following the pointer while its grip is held.
        drag = { stiffness = 420, damping = 0.6 },

        -- Pulling a panel off the bar by its grip.
        detaching = {
            -- How far out, in pixels, the neck between them breaks, at
            -- least 20.
            distance = 140,
            -- How much the bar holds the panel back while the neck holds:
            -- from 0, not at all, to 0.9.
            pull = 0.35,
            -- How thick the neck is: 1 as shipped, 2 twice as thick.
            thickness = 1,
            -- How hard the bar's edge springs back as the neck breaks, in
            -- pixels a second.
            kick = 260,
        },

        -- A panel let go while a neck joins it to the bar, or to the frame
        -- or the monitor's edge, docking there, and how hard that edge
        -- springs out as it arrives.
        attaching = { stiffness = 320, damping = 0.45, kick = 200 },

        -- How much a panel squashes and stretches as it moves, 0 not at
        -- all, and how it wobbles once it stops.
        wobble = { amount = 1, stiffness = 220, damping = 0.22 },

        -- The waves on the bar's edge where a panel leaves or joins it: how
        -- high they rise in pixels and how many seconds they run. The
        -- spring is the bar's edge ringing when kicked.
        ripples = { height = 7, duration = 1.5, stiffness = 400, damping = 0.25 },
    },

    -- A frame along every edge of the monitor, which the bar is part of.
    -- Where the frame meets the bar, the two curve into each other. Both
    -- width and inverse_radius at 0 leave the frame out.
    frame = {
        -- How wide the frame is along every edge, in pixels. A bar with no
        -- gap takes the frame's place along its edge; with a gap, it sits
        -- inside the frame. 0 leaves out the frame's sides, and only its
        -- curved corners show.
        width = 0,

        -- How round the frame's inside corners are, in pixels: where two of
        -- its sides meet, and where it meets a bar that spans the monitor.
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
        -- opacity: black, as the screen's edge is.
        color = "#000000",
    },

    -- The clock at the end of the bar. A left click on it opens its panel,
    -- with the time, the date and the month; `tonish msg clock` prints the
    -- time. Each of its texts puts times in braces, each as strftime writes
    -- one: {:%H:%M} is 14:05, {:%-I:%M %p} is 2:05 PM, and
    -- {:%H:%M %a, %d. %b} is 14:05 Wed, 04. Nov. With seconds, as
    -- {:%H:%M:%S}, it changes every second rather than every minute. {{ and
    -- }} stand for the braces themselves.
    clock = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- On the bar.
        format = "{:%H:%M}",

        -- In its panel, a line after each \n: the first large, the others
        -- under it, above the month.
        panel = "{:%H:%M}\n{:%A, %-d %B %Y}",

        -- In a small card under the clock while the pointer rests on it. ""
        -- shows none.
        hover = "{:%A, %-d %B %Y}",
    },

    -- A button on the bar, beside the clock, that ends tonish and starts
    -- something in its place at a left click, such as another shell, so that
    -- you can switch between them.
    switch = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- What it runs, as sh runs a line, such as "noctalia". tonish ends
        -- once it has started, and stays when it fails at once, as a
        -- misspelt name does. "" leaves the button out.
        command = "",

        -- What the button shows, in the bar's font.
        label = "⇄",
    },

    -- The widgets on the bar, in order, by name: "logo", "net" (network
    -- traffic), "switch" and "clock". `left` holds those at the bar's start,
    -- its top on a bar down a side, `center` those round its middle, and
    -- `right` those toward its end. A widget in none of them is not on the
    -- bar. On a bar too thin for them, they shrink to fit. The panel's Bar
    -- page drags them between the parts.
    widgets = {
        left = { "logo" },
        center = {},
        right = { "switch", "clock" },

        -- A rounded box round each widget, with a line of `border` pixels
        -- round it, `radius` round at its corners, and `padding` pixels
        -- between it and the widget on every side, as far as the bar's
        -- thickness leaves room. A widget's own `capsule` gives one to it
        -- alone.
        capsule = {
            show = false,
            border = 1,
            radius = 8,
            padding = 6,
        },
    },

    -- The traffic widget, "net" in `widgets`: how fast the network cards
    -- send and receive, and how quickly a host answers a ping. It reads
    -- and pings only while a bar holds it.
    net = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- On the bar, a histogram of the last `seconds`, 4 to 30, upload
        -- above its middle line and download below, and the two rates.
        histogram = true,
        seconds = 12,
        rates = true,

        -- On its panel, a graph of the last `graph` seconds, 20 to 300.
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

        -- Upload's and download's colours, as #rrggbb or #rrggbbaa, and a
        -- ping's from good through so-so to bad.
        colors = {
            up = "#c9a96e",
            down = "#7fa7d9",
            good = "#8fbf7f",
            warn = "#d9b45a",
            bad = "#d9665a",
        },

        -- The font of the rates on the bar and of the figures on the
        -- panel, whose large ones are twice `size`.
        font = {
            family = "monospace",
            size = 8.5,
            weight = 600,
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
        -- a thin line under the number; Meter.Upright, an upright bar
        -- after the number; or Meter.None. `meter_length` is how long a
        -- meter beside is, 12 to 80, and grows with the text.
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

        -- How many seconds the panel's graphs span, 20 to 3600, and how
        -- many seconds apart the readings are, 0.5 to 5.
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
        duration = 60,
        sample = 1,

        -- Which GPU, by its place among them, NVIDIA's first: 0 for the
        -- first, up to 7.
        device = 0,
    },

    -- The launcher, "launcher" in `widgets`: a click on it opens a field to
    -- type into, and what matches shows in a list under it. Enter, or a
    -- click on one, takes it. It has three modes, by what is typed first:
    -- apps by their names; after a !, a command for bash, which Enter runs
    -- on its own and Shift+Enter in a terminal; and after a :, the shell's
    -- command line, such as :theme light, which `tonish msg vim` opens.
    -- Tab completes what is typed to the row chosen.
    launcher = {
        -- A capsule round it on the bar, shaped as `widgets.capsule` says,
        -- whose `show` gives one to every widget.
        capsule = false,

        -- How long the field is, and how wide the list, in pixels, 160 to
        -- 800.
        width = 340,

        -- What the empty field says.
        placeholder = "Search apps",

        -- Whether each row shows what it is under its name, and an app its
        -- icon before it, from the desktop's icon theme, or where the theme
        -- has none, a tile with its first letter.
        descriptions = true,
        tiles = true,

        -- The line round the field, in pixels: 0 draws none. And how much
        -- of the mode's colour fills the field, from 0, none, to 1.
        border = 0,
        fill = 0.08,

        -- Where it opens, on a bar along the top and on one down a side:
        -- Position.Bar, its field along the bar and the list hanging from
        -- it; Position.Top, a card that drops from the top of the monitor;
        -- or Position.Center, a card in its middle. A bar down a side has
        -- no room along it, and takes Position.Top for Position.Bar.
        position = { horizontal = Position.Bar, vertical = Position.Top },

        -- Each mode: what the field's tag says ("" for none), its colour,
        -- "accent", "second" or "alert", the scheme's, or one as #rrggbb,
        -- and the most rows its list shows, 1 to 20. A mode turned off
        -- takes its ! or : as text. `history` keeps that many commands, up
        -- to 1000, shown newest first; `terminal` runs what wants one, with
        -- -e and its command, "" for $TERMINAL.
        apps = { label = "APPS", color = "accent", results = 8 },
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
    },

    -- How the settings panel's sliders, toggles and choices look, each in
    -- one of eighteen families, the same for all three giving one design:
    -- Look.Soft, Bold, Material, Square, Line, Field, Dots, Labels, Glow,
    -- Hardware, Outline, Brutal, Retro, Terminal, Neumorph, Bars, Capsule
    -- or Minimal. The Controls section of the panel's Appearance page shows
    -- them all.
    controls = {
        slider = Look.Soft,
        toggle = Look.Soft,
        choice = Look.Soft,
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
