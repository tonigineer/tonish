-- Types of tonish's settings, for luau-lsp, which then completes the
-- settings and their values in config.luau and marks a misspelt one.
--
-- tonish writes this file beside config.luau on every start, so that it
-- always matches the tonish that runs; changes to it don't last. Load it in
-- luau-lsp's "definitions" setting, or on its command line:
--
--     luau-lsp analyze --definitions @tonish=tonish.d.luau config.luau

export type Orientation = "horizontal" | "vertical"
export type Hide = "never" | "maximised"
export type Opens = "auto" | "widget" | "top" | "right" | "bottom" | "left"
export type Along = "start" | "middle" | "end"
export type PingStyle = "below" | "behind" | "bars"
export type Holidays = ""
    | "de"
    | "de-bw"
    | "de-by"
    | "de-be"
    | "de-bb"
    | "de-hb"
    | "de-hh"
    | "de-he"
    | "de-mv"
    | "de-ni"
    | "de-nw"
    | "de-rp"
    | "de-sl"
    | "de-sn"
    | "de-st"
    | "de-sh"
    | "de-th"
export type CountStyle = "corner" | "beside" | "hidden"
export type UpdateRun = "panel" | "terminal"
export type UpdateEnd = "stay" | "back" | "close"
export type TerminalSize = "panel" | "own"
export type IndicatorPlace = "top" | "middle" | "bottom"
export type SoundFullscreen = "line" | "indicator" | "nothing"
export type SoundLine = "glow" | "segments" | "sink"
export type LineEdge = "bottom" | "top"
export type TrayLook = "logos" | "own" | "mono"
export type Overflow = "panel" | "bar"
export type Label = "icon" | "text" | "none"
export type Meter = "beside" | "under" | "upright" | "none"
export type MeterStyle = "slim" | "rail" | "duotone" | "broken" | "ring"
export type Mode = "auto" | "light" | "dark"
export type Position = "bar" | "top" | "center"
export type Room = "over" | "rest" | "part"
export type WindowList = "mixed" | "grouped" | "under" | "sign"
export type WindowMark = "workspace" | "badge" | "both"
export type WindowLine = "title" | "app"
export type SumShow = "row" | "large" | "field"
export type Decimals = "typed" | "comma" | "point"
export type Source = "liquid" | "cpu"
export type Turn = "none" | "right" | "over" | "left"
export type Screen = "liquid" | "black" | "picture"
export type Lighting =
    "off"
    | "fixed"
    | "breathing"
    | "fading"
    | "pulse"
    | "wave"
    | "rainbow"
    | "candle"
    | "stars"
export type Speed = "slowest" | "slower" | "normal" | "faster" | "fastest"
export type Hold = "off" | "power-saver" | "performance"
export type NzxtMode = "quiet" | "normal" | "full"
-- What gamemode.nzxt took before the NZXT modes had names of their own,
-- still read: "power-saver" as "quiet", "balanced" as "normal" and
-- "performance" as "full". NzxtMode takes its place.
export type Preset = "power-saver" | "balanced" | "performance"
export type Animations = "as-set" | "faster" | "off"
export type Edge = "bar" | "top" | "right" | "bottom" | "left"
export type From = "bell" | "middle" | "start" | "end"
export type Rule = "show" | "quietly" | "never"
export type TimeLeft = "line" | "pill" | "edge" | "soft" | "glow" | "rim"
export type Drains = "start" | "middle" | "end"
export type SettingsWindow = "maximized" | "fullscreen" | "normal"
export type Quality = "480p" | "720p" | "1080p" | "1440p" | "2160p" | "best"
export type NzxtCurves = {
    source: Source?,
    liquid: { { number } }?,
    cpu: { { number } }?,
}
export type NzxtPreset = {
    pump: NzxtCurves?,
    fan: NzxtCurves?,
    screen: {
        show: Screen?,
        picture: string?,
        brightness: number?,
    }?,
    lighting: {
        effect: Lighting?,
        colors: { string }?,
        speed: Speed?,
    }?,
}
export type HoverForm = "line" | "card" | "pictures"
export type PanelShape = "drop" | "round" | "bell" | "waist" | "arch"
export type HoverStyle = "drop" | "underlined" | "outlined"
export type BadgeCorner = "top_left" | "top_right" | "bottom_left" | "bottom_right"
export type BadgeStyle = "filled" | "outlined" | "symbol"
export type Look =
    "soft"
    | "wave"
    | "glass"
    | "line"
    | "tuner"
    | "field"
    | "hardware"
    | "brutal"
    | "retro"
    | "pixel"
    | "matrix"
    | "terminal"

export type IconStyle =
    "thin"
    | "line"
    | "bold"
    | "square"
    | "duotone"
    | "accent_duotone"
    | "filled"
    | "glow"

export type IconSet =
    "tonish"
    | "lucide"
    | "phosphor_thin"
    | "phosphor_fill"
    | "picon"
    | "solar_duotone"
    | "pixelarticons"
    | "glyphs_poly"

export type Radius = number | {
    top_left: number?,
    top_right: number?,
    bottom_right: number?,
    bottom_left: number?,
}

export type Motion = {
    stiffness: number?,
    damping: number?,
}

-- One side's colours over every scheme's, each "scheme" for the scheme's
-- own, another of its colours by its word, or "#rrggbb".
export type SideOverrides = {
    accent: string?,
    second: string?,
    alert: string?,
    good: string?,
    bad: string?,
    text: string?,
    surface: string?,
    raised: string?,
    shadow: string?,
    outline: string?,
}

-- A widget's own look, each part the shell's until it is set: "scheme",
-- "", 0, IconSet.Shell, IconStyle.Shell and HoverForm.Shell keep the
-- shell's.
export type WidgetLook = {
    color: string?,
    scale: number?,
    font: {
        family: string?,
        weight: number?,
    }?,
    icons: {
        set: (IconSet | "shell")?,
        style: (IconStyle | "shell")?,
    }?,
    hover: (HoverForm | "shell")?,
}

export type Settings = {
    scale: number?,
    border: number?,
    border_color: string?,
    border_glow: {
        width: number?,
        strength: number?,
        color: string?,
    }?,
    border_gradient: {
        on: boolean?,
        to: string?,
        angle: number?,
    }?,
    border_pulse: {
        notification: boolean?,
        urgent: boolean?,
        color: string?,
        duration: number?,
        width: number?,
    }?,
    border_light: {
        count: number?,
        color: string?,
        length: number?,
        speed: number?,
        clockwise: boolean?,
        width: number?,
        glow: number?,
        fps: number?,
        on_battery: boolean?,
    }?,
    shadow: {
        strength: number?,
        softness: number?,
        direction: number?,
        distance: number?,
    }?,
    font: {
        family: string?,
        size: number?,
        weight: number?,
    }?,
    theme: {
        scheme: string?,
        mode: Mode?,
        palette: ({ string } | { [string]: { string } })?,
        wallpaper: string?,
        apps: {
            gtk: boolean?,
            qt: boolean?,
            hyprland: boolean?,
            kitty: boolean?,
            btop: boolean?,
            cava: boolean?,
            yazi: boolean?,
            neovim: boolean?,
            lazygit: boolean?,
            vesktop: boolean?,
            zed: boolean?,
            code: boolean?,
            zen: boolean?,
            spicetify: boolean?,
            libreoffice: boolean?,
            luciole: boolean?,
        }?,
        overrides: {
            dark: SideOverrides?,
            light: SideOverrides?,
        }?,
    }?,
    bar: {
        orientation: Orientation?,
        thickness: number?,
        length: number?,
        gap: number?,
        hide: Hide?,
        radius: Radius?,
        inverse_radius: number?,
    }?,
    panel: {
        radius: Radius?,
        inverse_radius: number?,
        close_after: number?,
        opens: Opens?,
        unheld: Opens?,
        along: Along?,
    }?,
    animation: {
        max_fps: number?,
        popout: Motion?,
        fold: Motion?,
        drag: Motion?,
        detaching: {
            distance: number?,
            pull: number?,
            thickness: number?,
            kick: number?,
        }?,
        attaching: {
            stiffness: number?,
            damping: number?,
            kick: number?,
        }?,
        liquid: {
            viscosity: number?,
            spread: number?,
            roundness: number?,
        }?,
        wobble: {
            amount: number?,
            deform: number?,
            shape: PanelShape?,
            stiffness: number?,
            damping: number?,
        }?,
        ripples: {
            height: number?,
            duration: number?,
            reach: number?,
            stiffness: number?,
            damping: number?,
        }?,
    }?,
    hud: {
        show: boolean?,
    }?,
    hover: {
        delay: number?,
        form: HoverForm?,
        -- form's old names, still read: "simple" for HoverForm.Line and
        -- "detailed" for HoverForm.Card.
        detail: ("simple" | "detailed")?,
        -- And before detail: "row" for HoverForm.Line and "column" for
        -- HoverForm.Card.
        layout: ("row" | "column")?,
        style: HoverStyle?,
        size: number?,
        radius: number?,
        inverse_radius: number?,
        border: number?,
        shadow: number?,
        colors: boolean?,
    }?,
    frame: {
        width: number?,
        inverse_radius: number?,
        color: string?,
    }?,
    corners: {
        radius: number?,
        color: string?,
        over_fullscreen: boolean?,
    }?,
    hyprland: {
        apply: boolean?,
        border_size: number?,
        rounding: number?,
        gaps_in: number?,
        gaps_out: number?,
        active_border: string?,
        inactive_border: string?,
        follow_frame: boolean?,
    }?,
    clock: {
        capsule: boolean?,
        look: WidgetLook?,
        format: string?,
        panel: string?,
        hover: string?,
        holidays: Holidays?,
    }?,
    os: {
        capsule: boolean?,
        look: WidgetLook?,
        logo: string?,
        color: string?,
    }?,
    tray: {
        capsule: boolean?,
        look: WidgetLook?,
        app_icons: TrayLook?,
        gap: number?,
        padding: number?,
        order: { string }?,
        overflow: {
            apps: { string }?,
            opens: Overflow?,
            chevron_gap: number?,
            columns: number?,
            tile: number?,
            gap: number?,
            padding: number?,
        }?,
        spacing: number?,
        menu_width: number?,
        menu_padding: number?,
        click: string?,
        passive: boolean?,
        hide: string?,
    }?,
    network: {
        capsule: boolean?,
        look: WidgetLook?,
        label: boolean?,
        signal: boolean?,
    }?,
    bluetooth: {
        capsule: boolean?,
        look: WidgetLook?,
        label: boolean?,
    }?,
    power: {
        capsule: boolean?,
        look: WidgetLook?,
        entries: { string }?,
        countdown: number?,
        idle: number?,
        lock: string?,
        logout: string?,
    }?,
    battery: {
        capsule: boolean?,
        look: WidgetLook?,
        alert: number?,
        level: boolean?,
        time: boolean?,
    }?,
    powermode: {
        capsule: boolean?,
        look: WidgetLook?,
        nzxt: {
            power_saver: NzxtMode?,
            balanced: NzxtMode?,
            performance: NzxtMode?,
        }?,
    }?,
    nzxt: {
        capsule: boolean?,
        look: WidgetLook?,
        sample: number?,
        pictures: { string }?,
        orientation: Turn?,
        control: boolean?,
        quiet: NzxtPreset?,
        normal: NzxtPreset?,
        full: NzxtPreset?,
        -- The modes' old names, still read: power_saver for quiet, balanced
        -- for normal and performance for full.
        power_saver: NzxtPreset?,
        balanced: NzxtPreset?,
        performance: NzxtPreset?,
    }?,
    gamemode: {
        capsule: boolean?,
        look: WidgetLook?,
        power: Hold?,
        nzxt: (NzxtMode | Preset)?,
        dnd: boolean?,
        awake: boolean?,
        animations: Animations?,
        speed: number?,
        hyprland: {
            animations: boolean?,
            gaps: boolean?,
            borders: boolean?,
            rounding: boolean?,
            shadows: boolean?,
            blur: boolean?,
        }?,
        games: boolean?,
        on_command: string?,
        off_command: string?,
    }?,
    video: {
        capsule: boolean?,
        look: WidgetLook?,
        login: string?,
        quality: Quality?,
        hardware_decoding: boolean?,
        volume: number?,
        width: number?,
    }?,
    player: {
        capsule: boolean?,
        look: WidgetLook?,
    }?,
    updates: {
        capsule: boolean?,
        look: WidgetLook?,
        count: CountStyle?,
        color: string?,
        news: boolean?,
        every: number?,
        aur: boolean?,
        colors: {
            custom: boolean?,
            major: string?,
            minor: string?,
            patch: string?,
            rebuild: string?,
        }?,
        update: {
            command: string?,
            confirm: boolean?,
            run: UpdateRun?,
            ended: UpdateEnd?,
            notify: boolean?,
        }?,
        terminal: {
            font: {
                family: string?,
                size: number?,
            }?,
            background: string?,
            opacity: number?,
            color: string?,
            size: TerminalSize?,
            width: number?,
            height: number?,
            lines: number?,
        }?,
    }?,
    notifications: {
        capsule: boolean?,
        look: WidgetLook?,
        serve: boolean?,
        edge: Edge?,
        from: From?,
        timeout: number?,
        shown: number?,
        history: number?,
        low: Rule?,
        width: number?,
        lines: number?,
        pictures: boolean?,
        sound: string?,
        time_left: {
            show: boolean?,
            look: TimeLeft?,
            color: string?,
            strength: number?,
            thickness: number?,
            track: boolean?,
            drains: Drains?,
            warn: boolean?,
        }?,
        dnd: {
            fullscreen: boolean?,
            critical: boolean?,
            morning: string?,
            hours: {
                on: boolean?,
                from: string?,
                to: string?,
            }?,
        }?,
    }?,
    workspaces: {
        capsule: boolean?,
        look: WidgetLook?,
        marks: string?,
        dots: string?,
        names: string?,
        apps: string?,
        monitors: string?,
        special: string?,
        tag: string?,
        empty: boolean?,
        panel: string?,
        motion: string?,
    }?,
    layout: {
        capsule: boolean?,
        look: WidgetLook?,
        label: boolean?,
        announce: boolean?,
        columns: boolean?,
    }?,
    sound: {
        capsule: boolean?,
        look: WidgetLook?,
        percent: boolean?,
        step: number?,
        most: number?,
        apps: boolean?,
        input: boolean?,
        indicator: boolean?,
        edge: boolean?,
        edge_delay: number?,
        indicator_duration: number?,
        indicator_place: IndicatorPlace?,
        indicator_scale: number?,
        indicator_padding: number?,
        indicator_output: boolean?,
        indicator_input: boolean?,
        indicator_brightness: boolean?,
        fullscreen: SoundFullscreen?,
        line: SoundLine?,
        line_thickness: number?,
        line_edge: LineEdge?,
        line_length: number?,
        level_stiffness: number?,
        output_color: string?,
        input_color: string?,
        brightness_color: string?,
        amplified_color: string?,
        line_output_color: string?,
        line_input_color: string?,
        line_brightness_color: string?,
        line_amplified_color: string?,
        line_track_color: string?,
        line_track_opacity: number?,
        line_mark_color: string?,
        ceilings: { [string]: number }?,
    }?,
    brightness: {
        capsule: boolean?,
        look: WidgetLook?,
        percent: boolean?,
        step: number?,
    }?,
    spacer: {
        width: number?,
    }?,
    spacer2: {
        width: number?,
    }?,
    spacer3: {
        width: number?,
    }?,
    widgets: {
        left: { string }?,
        center: { string }?,
        right: { string }?,
        capsule: {
            show: boolean?,
            border: number?,
            radius: number?,
            padding: number?,
        }?,
        meter_style: MeterStyle?,
        meter_color: string?,
    }?,
    net: {
        capsule: boolean?,
        look: WidgetLook?,
        histogram: boolean?,
        seconds: number?,
        rates: boolean?,
        graph: number?,
        sample: number?,
        floor: number?,
        ping: boolean?,
        ping_host: string?,
        ping_every: number?,
        ping_style: PingStyle?,
        adapters: { string }?,
        colors: {
            custom: boolean?,
            up: string?,
            down: string?,
            good: string?,
            warn: string?,
            bad: string?,
        }?,
    }?,
    system: {
        capsule: boolean?,
        look: WidgetLook?,
        cpu: boolean?,
        memory: boolean?,
        label: Label?,
        meter: Meter?,
        meter_length: number?,
        values: boolean?,
        alert: number?,
        sample: number?,
        duration: number?,
    }?,
    gpu: {
        capsule: boolean?,
        look: WidgetLook?,
        usage: boolean?,
        memory: boolean?,
        label: Label?,
        meter: Meter?,
        meter_length: number?,
        values: boolean?,
        alert: number?,
        sample: number?,
        duration: number?,
        device: number?,
    }?,
    disks: {
        capsule: boolean?,
        look: WidgetLook?,
        space: boolean?,
        activity: boolean?,
        label: Label?,
        meter: Meter?,
        meter_length: number?,
        values: boolean?,
        alert: number?,
        sample: number?,
        duration: number?,
    }?,
    launcher: {
        capsule: boolean?,
        look: WidgetLook?,
        icon: boolean?,
        width: number?,
        placeholder: string?,
        descriptions: boolean?,
        tiles: boolean?,
        border: number?,
        fill: number?,
        position: {
            horizontal: Position?,
            vertical: Position?,
        }?,
        room: Room?,
        suggest: boolean?,
        accept: {
            ctrl_f: boolean?,
            right: boolean?,
            tab: boolean?,
        }?,
        apps: {
            label: string?,
            color: string?,
            results: number?,
            frequent: boolean?,
            loose: boolean?,
        }?,
        run: {
            enabled: boolean?,
            label: string?,
            color: string?,
            results: number?,
            history: number?,
            terminal: string?,
        }?,
        command: {
            enabled: boolean?,
            label: string?,
            color: string?,
            results: number?,
            history: number?,
        }?,
        windows: {
            enabled: boolean?,
            list: WindowList?,
            first: boolean?,
            recent: boolean?,
            mark: WindowMark?,
            line: WindowLine?,
            current: boolean?,
            another: boolean?,
            label: string?,
            color: string?,
        }?,
        sums: {
            enabled: boolean?,
            show: SumShow?,
            sign: boolean?,
            decimals: Decimals?,
            close: boolean?,
            label: string?,
            color: string?,
        }?,
    }?,
    settings: {
        window: SettingsWindow?,
    }?,
    controls: {
        slider: Look?,
        toggle: Look?,
        choice: Look?,
    }?,
    icons: {
        set: IconSet?,
        style: IconStyle?,
        size: number?,
        color: string?,
        badge_corner: BadgeCorner?,
        badge_style: BadgeStyle?,
        badge_roundness: number?,
        badge_outline: number?,
        badge_size: number?,
        badge_border: number?,
        badge_offset: number?,
        badge_colors: {
            vpn: string?,
            tailnet: string?,
            device: string?,
            news: string?,
            unseen: string?,
            power_under: string?,
            power_over: string?,
            awake: string?,
            battery_charging: string?,
            battery_low: string?,
            battery_full: string?,
            battery_held: string?,
            synced: string?,
            syncing: string?,
            sync_held: string?,
            sync_warning: string?,
            sync_error: string?,
        }?,
    }?,
}

declare monitor: {
    name: string?,
    width: number,
    height: number,
    scale: number,
}

declare profile: string

declare Look: {
    Soft: Look,
    Wave: Look,
    Glass: Look,
    Line: Look,
    Tuner: Look,
    Field: Look,
    Hardware: Look,
    Brutal: Look,
    Retro: Look,
    Pixel: Look,
    Matrix: Look,
    Terminal: Look,
    -- Old names, of families that went. Each reads as the nearest family
    -- that stays: Bold, Capsule and Labels as Soft, Material and Outline as
    -- Wave, Neumorph as Glass, Glow as Hardware, Square as Pixel, Dots and
    -- Bars as Matrix, and Minimal as Line.
    Bold: Look,
    Capsule: Look,
    Labels: Look,
    Material: Look,
    Outline: Look,
    Neumorph: Look,
    Glow: Look,
    Square: Look,
    Dots: Look,
    Bars: Look,
    Minimal: Look,
}

declare IconStyle: {
    Thin: IconStyle,
    Line: IconStyle,
    Bold: IconStyle,
    Square: IconStyle,
    Duotone: IconStyle,
    AccentDuotone: IconStyle,
    Filled: IconStyle,
    Glow: IconStyle,
    Shell: "shell",
}

declare IconSet: {
    Tonish: IconSet,
    Lucide: IconSet,
    PhosphorThin: IconSet,
    PhosphorFill: IconSet,
    Picon: IconSet,
    SolarDuotone: IconSet,
    Pixelarticons: IconSet,
    GlyphsPoly: IconSet,
    -- Old names, of sets that went. Each reads as the nearest set that
    -- stays: Tabler, Phosphor, MaterialSymbols, Solar, Plump, IconPark and
    -- Pepicons as Lucide, Freehand as PhosphorThin, GameIcons as Picon, and
    -- FluentEmoji and Kameleon as GlyphsPoly.
    Tabler: IconSet,
    Phosphor: IconSet,
    MaterialSymbols: IconSet,
    Solar: IconSet,
    Plump: IconSet,
    IconPark: IconSet,
    Pepicons: IconSet,
    Freehand: IconSet,
    GameIcons: IconSet,
    FluentEmoji: IconSet,
    Kameleon: IconSet,
    Shell: "shell",
}

declare HoverForm: {
    Line: HoverForm,
    Card: HoverForm,
    Pictures: HoverForm,
    Shell: "shell",
}

declare PanelShape: {
    Drop: PanelShape,
    Round: PanelShape,
    Bell: PanelShape,
    Waist: PanelShape,
    Arch: PanelShape,
}

declare HoverStyle: {
    Drop: HoverStyle,
    Underlined: HoverStyle,
    Outlined: HoverStyle,
}

declare BadgeCorner: {
    TopLeft: BadgeCorner,
    TopRight: BadgeCorner,
    BottomLeft: BadgeCorner,
    BottomRight: BadgeCorner,
}

declare BadgeStyle: {
    Filled: BadgeStyle,
    Outlined: BadgeStyle,
    Symbol: BadgeStyle,
}

declare Position: {
    Bar: Position,
    Top: Position,
    Center: Position,
}

declare Room: {
    Over: Room,
    Rest: Room,
    Part: Room,
}

declare WindowList: {
    Mixed: WindowList,
    Grouped: WindowList,
    Under: WindowList,
    Sign: WindowList,
}

declare WindowMark: {
    Workspace: WindowMark,
    Badge: WindowMark,
    Both: WindowMark,
}

declare WindowLine: {
    Title: WindowLine,
    App: WindowLine,
}

declare SumShow: {
    Row: SumShow,
    Large: SumShow,
    Field: SumShow,
}

declare Decimals: {
    Typed: Decimals,
    Comma: Decimals,
    Point: Decimals,
}

declare Source: {
    Liquid: Source,
    Cpu: Source,
}

declare Turn: {
    None: Turn,
    Right: Turn,
    Over: Turn,
    Left: Turn,
}

declare Screen: {
    Liquid: Screen,
    Black: Screen,
    Picture: Screen,
}

declare Lighting: {
    Off: Lighting,
    Fixed: Lighting,
    Breathing: Lighting,
    Fading: Lighting,
    Pulse: Lighting,
    Wave: Lighting,
    Rainbow: Lighting,
    Candle: Lighting,
    Stars: Lighting,
}

declare Speed: {
    Slowest: Speed,
    Slower: Speed,
    Normal: Speed,
    Faster: Speed,
    Fastest: Speed,
}

declare Hold: {
    Off: Hold,
    PowerSaver: Hold,
    Performance: Hold,
}

declare NzxtMode: {
    Quiet: NzxtMode,
    Normal: NzxtMode,
    Full: NzxtMode,
}

declare Preset: {
    PowerSaver: Preset,
    Balanced: Preset,
    Performance: Preset,
}

declare Animations: {
    AsSet: Animations,
    Faster: Animations,
    Off: Animations,
}

declare Edge: {
    Bar: Edge,
    Top: Edge,
    Right: Edge,
    Bottom: Edge,
    Left: Edge,
}

declare From: {
    Bell: From,
    Middle: From,
    Start: From,
    End: From,
}

declare Rule: {
    Show: Rule,
    Quietly: Rule,
    Never: Rule,
}

declare TimeLeft: {
    Line: TimeLeft,
    Pill: TimeLeft,
    Edge: TimeLeft,
    Soft: TimeLeft,
    Glow: TimeLeft,
    Rim: TimeLeft,
}

declare Drains: {
    Start: Drains,
    Middle: Drains,
    End: Drains,
}

declare SettingsWindow: {
    Maximized: SettingsWindow,
    Fullscreen: SettingsWindow,
    Normal: SettingsWindow,
}

declare Quality: {
    P480: Quality,
    P720: Quality,
    P1080: Quality,
    P1440: Quality,
    P2160: Quality,
    Best: Quality,
}

declare Mode: {
    Auto: Mode,
    Light: Mode,
    Dark: Mode,
}

declare PingStyle: {
    Below: PingStyle,
    Behind: PingStyle,
    Bars: PingStyle,
}

declare CountStyle: {
    Corner: CountStyle,
    Beside: CountStyle,
    Hidden: CountStyle,
}

declare UpdateRun: {
    Panel: UpdateRun,
    Terminal: UpdateRun,
}

declare UpdateEnd: {
    Stay: UpdateEnd,
    Back: UpdateEnd,
    Close: UpdateEnd,
}

declare TerminalSize: {
    Panel: TerminalSize,
    Own: TerminalSize,
}

declare IndicatorPlace: {
    Top: IndicatorPlace,
    Middle: IndicatorPlace,
    Bottom: IndicatorPlace,
}

declare SoundFullscreen: {
    Line: SoundFullscreen,
    Indicator: SoundFullscreen,
    Nothing: SoundFullscreen,
}

declare SoundLine: {
    Glow: SoundLine,
    Segments: SoundLine,
    Sink: SoundLine,
}

declare LineEdge: {
    Bottom: LineEdge,
    Top: LineEdge,
}

declare TrayLook: {
    Logos: TrayLook,
    Own: TrayLook,
    Mono: TrayLook,
}

declare Overflow: {
    Panel: Overflow,
    Bar: Overflow,
}

declare Label: {
    Icon: Label,
    Text: Label,
    None: Label,
}

declare Meter: {
    Beside: Meter,
    Under: Meter,
    Upright: Meter,
    None: Meter,
}

declare MeterStyle: {
    Slim: MeterStyle,
    Rail: MeterStyle,
    Duotone: MeterStyle,
    Broken: MeterStyle,
    Ring: MeterStyle,
}

declare Orientation: {
    Horizontal: Orientation,
    Vertical: Orientation,
}

declare Hide: {
    Never: Hide,
    Maximised: Hide,
}

declare Opens: {
    Auto: Opens,
    Widget: Opens,
    Top: Opens,
    Right: Opens,
    Bottom: Opens,
    Left: Opens,
}

declare Along: {
    Start: Along,
    Middle: Along,
    End: Along,
}
