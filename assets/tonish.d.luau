-- Types of tonish's settings, for luau-lsp, which then completes the
-- settings and their values in config.luau and marks a misspelt one.
--
-- tonish writes this file beside config.luau on every start, so that it
-- always matches the tonish that runs; changes to it don't last. Load it in
-- luau-lsp's "definitions" setting, or on its command line:
--
--     luau-lsp analyze --definitions @tonish=tonish.d.luau config.luau

export type Orientation = "horizontal" | "vertical"
export type PingStyle = "below" | "behind" | "bars"
export type CountStyle = "corner" | "beside" | "hidden"
export type SoundLine = "glow" | "segments" | "sink"
export type TrayLook = "logos" | "own" | "mono"
export type Overflow = "panel" | "bar"
export type Label = "icon" | "text" | "none"
export type Meter = "beside" | "under" | "upright" | "none"
export type MeterStyle = "slim" | "rail" | "duotone" | "broken" | "ring"
export type Mode = "auto" | "light" | "dark"
export type Position = "bar" | "top" | "center"
export type Room = "over" | "rest" | "part"
export type HoverStyle = "drop" | "underlined" | "outlined"
export type Look =
    "soft"
    | "bold"
    | "material"
    | "square"
    | "line"
    | "field"
    | "dots"
    | "labels"
    | "glow"
    | "hardware"
    | "outline"
    | "brutal"
    | "retro"
    | "terminal"
    | "neumorph"
    | "bars"
    | "capsule"
    | "minimal"

export type IconStyle =
    "thin"
    | "line"
    | "bold"
    | "square"
    | "duotone"
    | "accent_duotone"
    | "filled"
    | "soft"
    | "glow"

export type IconSet =
    "tonish"
    | "pixelarticons"
    | "pepicons"
    | "game_icons"
    | "fluent_emoji"
    | "icon_park"
    | "solar"
    | "kameleon"
    | "plump"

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

export type Settings = {
    scale: number?,
    border: number?,
    font: {
        family: string?,
        size: number?,
        weight: number?,
    }?,
    theme: {
        scheme: string?,
        mode: Mode?,
        palette: { string }?,
    }?,
    bar: {
        orientation: Orientation?,
        thickness: number?,
        length: number?,
        gap: number?,
        radius: Radius?,
        inverse_radius: number?,
    }?,
    panel: {
        radius: Radius?,
        inverse_radius: number?,
        close_after: number?,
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
        wobble: {
            amount: number?,
            stiffness: number?,
            damping: number?,
        }?,
        ripples: {
            height: number?,
            duration: number?,
            stiffness: number?,
            damping: number?,
        }?,
    }?,
    hud: {
        show: boolean?,
    }?,
    hover: {
        delay: number?,
        detail: ("simple" | "detailed")?,
        -- detail's old name, "column" for "detailed" and "row" for "simple".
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
    clock: {
        capsule: boolean?,
        format: string?,
        panel: string?,
        hover: string?,
    }?,
    os: {
        capsule: boolean?,
        logo: string?,
        color: string?,
    }?,
    tray: {
        capsule: boolean?,
        look: TrayLook?,
        size: number?,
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
        label: boolean?,
        signal: boolean?,
    }?,
    bluetooth: {
        capsule: boolean?,
        label: boolean?,
    }?,
    power: {
        capsule: boolean?,
        entries: { string }?,
        countdown: number?,
        idle: number?,
        lock: string?,
        logout: string?,
    }?,
    updates: {
        capsule: boolean?,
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
    }?,
    notifications: {
        capsule: boolean?,
        serve: boolean?,
        timeout: number?,
        shown: number?,
        history: number?,
    }?,
    workspaces: {
        capsule: boolean?,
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
        label: boolean?,
        announce: boolean?,
        columns: boolean?,
        icon_size: number?,
        text_size: number?,
        color: string?,
        label_color: string?,
    }?,
    sound: {
        capsule: boolean?,
        percent: boolean?,
        step: number?,
        most: number?,
        apps: boolean?,
        input: boolean?,
        indicator: boolean?,
        edge: boolean?,
        indicator_padding: number?,
        line: SoundLine?,
        level_stiffness: number?,
        amplified_color: string?,
        ceilings: { [string]: number }?,
    }?,
    brightness: {
        capsule: boolean?,
        percent: boolean?,
        step: number?,
    }?,
    spacer: {
        width: number?,
        unused: number?,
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
        font: {
            family: string?,
            size: number?,
            weight: number?,
        }?,
    }?,
    system: {
        capsule: boolean?,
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
        badge_size: number?,
        badge_border: number?,
        badge_colors: {
            vpn: string?,
            tailnet: string?,
            device: string?,
            news: string?,
            unseen: string?,
            power_under: string?,
            power_over: string?,
            awake: string?,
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
    Bold: Look,
    Material: Look,
    Square: Look,
    Line: Look,
    Field: Look,
    Dots: Look,
    Labels: Look,
    Glow: Look,
    Hardware: Look,
    Outline: Look,
    Brutal: Look,
    Retro: Look,
    Terminal: Look,
    Neumorph: Look,
    Bars: Look,
    Capsule: Look,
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
    Soft: IconStyle,
    Glow: IconStyle,
}

declare IconSet: {
    Tonish: IconSet,
    Pixelarticons: IconSet,
    Pepicons: IconSet,
    GameIcons: IconSet,
    FluentEmoji: IconSet,
    IconPark: IconSet,
    Solar: IconSet,
    Kameleon: IconSet,
    Plump: IconSet,
}

declare HoverStyle: {
    Drop: HoverStyle,
    Underlined: HoverStyle,
    Outlined: HoverStyle,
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

declare SoundLine: {
    Glow: SoundLine,
    Segments: SoundLine,
    Sink: SoundLine,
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
