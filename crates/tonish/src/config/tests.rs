use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use mlua::{Table, Value};
use renderer::Rgba;

use super::lua::{retire, retire_widgets, run, state};
use super::*;
use crate::icons::sets::IconSet;
use crate::icons::symbols::IconStyle;
use crate::looks::Look;
use crate::motion::Spring;
use crate::panel::Orientation;
use crate::testing::{Folder, output};
use crate::widgets::power::Entry;
use crate::widgets::powermode::Mode as PowerMode;
use crate::widgets::{KINDS, SPACER, SPACERS, is_spacer};

fn settings(text: &str) -> Result<Config, String> {
    evaluate(text, "=config.luau", &stand_in(), DEFAULT_PROFILE, None)
}

fn on(width: f32, name: &str) -> Output {
    Output {
        size: (width, 1080.0),
        scale: 2,
        ..output(1, name)
    }
}

#[test]
fn the_shipped_settings_are_a_plain_bar_and_rounded_panels() {
    let scheme = SideOverrides {
        accent: Paint::Scheme,
        second: Paint::Scheme,
        alert: Paint::Scheme,
        good: Paint::Scheme,
        bad: Paint::Scheme,
        text: Paint::Scheme,
        surface: Paint::Scheme,
        raised: Paint::Scheme,
        shadow: Paint::Scheme,
        outline: Paint::Scheme,
    };
    let look = WidgetLook {
        color: Paint::Scheme,
        scale: 1.0,
        font: WidgetFont {
            family: String::new(),
            weight: 0,
        },
        icons: WidgetIcons {
            set: None,
            style: None,
        },
        hover: None,
    };
    let want = Config {
        scale: 1.0,
        border: 0.0,
        border_color: Paint::Scheme,
        border_glow: BorderGlow {
            width: 0.0,
            strength: 0.6,
            color: Paint::Scheme,
        },
        border_gradient: BorderGradient {
            on: false,
            to: Paint::Role(Role::Alert),
            angle: 30.0,
        },
        border_pulse: BorderPulse {
            notification: false,
            urgent: false,
            color: Paint::Role(Role::Alert),
            duration: 1.2,
            width: 12.0,
        },
        border_light: BorderLight {
            count: 0.0,
            color: Paint::Role(Role::Text),
            length: 120.0,
            speed: 600.0,
            clockwise: true,
            width: 0.0,
            glow: 8.0,
            fps: 30.0,
            on_battery: false,
        },
        shadow: Shadow {
            strength: 0.35,
            softness: 14.0,
            direction: 0.0,
            distance: 4.0,
        },
        font: Font {
            family: "sans-serif".into(),
            size: 13.0,
            weight: 400,
        },
        bar: Bar {
            orientation: Orientation::Horizontal,
            thickness: 44.0,
            length: 0.0,
            gap: 0.0,
            radius: [0.0; 4],
            inverse_radius: 0.0,
            hide: Hide::Never,
        },
        panel: Panels {
            radius: [14.0; 4],
            inverse_radius: 14.0,
            close_after: 1.0,
            opens: Opens::Auto,
            unheld: Opens::Auto,
            along: Along::End,
        },
        animation: Animation {
            max_fps: 0.0,
            popout: Motion {
                stiffness: 170.0,
                damping: 0.69,
            },
            fold: Motion {
                stiffness: 170.0,
                damping: 0.69,
            },
            drag: Motion {
                stiffness: 300.0,
                damping: 0.58,
            },
            detaching: Detaching {
                distance: 50.0,
                pull: 0.0,
                thickness: 1.0,
                kick: 280.0,
            },
            attaching: Attaching {
                stiffness: 300.0,
                damping: 0.58,
                kick: 200.0,
            },
            liquid: Liquid {
                viscosity: 1.0,
                spread: 1.0,
                roundness: 1.0,
            },
            wobble: Wobble {
                amount: 1.0,
                deform: 1.0,
                shape: PanelShape::Drop,
                stiffness: 420.0,
                damping: 0.32,
            },
            ripples: Ripples {
                height: 17.0,
                duration: 1.1,
                reach: 102.0,
                stiffness: 420.0,
                damping: 0.32,
            },
            pace: 1.0,
        },
        hud: Hud { show: true },
        hover: HoverLook {
            delay: 0.5,
            form: HoverForm::Card,
            style: HoverStyle::Drop,
            size: 0.9,
            radius: 10.0,
            inverse_radius: 8.0,
            border: 1.0,
            shadow: 1.0,
            colors: true,
        },
        theme: ThemeSetting {
            scheme: "Tonish".into(),
            mode: Mode::Auto,
            palette: Palette::Each(BTreeMap::new()),
            wallpaper: String::new(),
            apps: AppColours {
                gtk: false,
                qt: false,
                hyprland: false,
                kitty: false,
                btop: false,
                cava: false,
                yazi: false,
                neovim: false,
                lazygit: false,
                vesktop: false,
                zed: false,
                code: false,
                zen: false,
                spicetify: false,
                libreoffice: false,
                luciole: false,
            },
            overrides: Overrides {
                dark: scheme,
                light: scheme,
            },
        },
        launcher: LauncherSettings {
            capsule: false,
            look: look.clone(),
            icon: true,
            width: 340.0,
            placeholder: "Search, or work out a sum".into(),
            descriptions: true,
            tiles: true,
            border: 0.0,
            fill: 0.08,
            position: Positions {
                horizontal: LauncherPosition::Bar,
                vertical: LauncherPosition::Top,
            },
            room: LauncherRoom::Rest,
            suggest: true,
            accept: Accept {
                ctrl_f: true,
                right: true,
                tab: false,
            },
            apps: AppsMode {
                label: "APPS".into(),
                color: "accent".into(),
                results: 8.0,
                frequent: true,
                loose: true,
            },
            run: RunMode {
                enabled: true,
                label: "RUN".into(),
                color: "alert".into(),
                results: 8.0,
                history: 200.0,
                terminal: String::new(),
            },
            command: CommandMode {
                enabled: true,
                label: "COMMAND".into(),
                color: "second".into(),
                results: 8.0,
                history: 50.0,
            },
            windows: WindowsMode {
                enabled: true,
                list: WindowList::Under,
                first: true,
                recent: true,
                mark: WindowMark::Workspace,
                line: WindowLine::Title,
                current: false,
                another: true,
                label: "WINDOWS".into(),
                color: "accent".into(),
            },
            sums: SumsMode {
                enabled: true,
                show: SumShow::Row,
                sign: false,
                decimals: Decimals::Typed,
                close: true,
                label: "SUM".into(),
                color: "second".into(),
            },
        },
        clock: Clock {
            capsule: false,
            look: look.clone(),
            format: "{:%H:%M}".into(),
            panel: "{:%H:%M}\n{:%A, %-d %B %Y}".into(),
            hover: "{:%A, %-d %B %Y}".into(),
            holidays: String::new(),
        },
        os: Os {
            capsule: false,
            look: look.clone(),
            logo: String::new(),
            color: "distro".into(),
        },
        network: NetworkSettings {
            capsule: false,
            look: look.clone(),
            label: false,
            signal: false,
        },
        bluetooth: BluetoothSettings {
            capsule: false,
            look: look.clone(),
            label: false,
        },
        updates: UpdatesSettings {
            capsule: false,
            look: look.clone(),
            count: CountStyle::Corner,
            color: Paint::Scheme,
            news: true,
            every: 30.0,
            aur: true,
            colors: UpdatesColors {
                custom: false,
                major: Paint::Scheme,
                minor: Paint::Scheme,
                patch: Paint::Scheme,
                rebuild: Paint::Scheme,
            },
            update: UpdateSettings {
                command: String::new(),
                confirm: false,
                run: UpdateRun::Panel,
                ended: UpdateEnd::Stay,
                notify: false,
            },
            terminal: UpdateTerminal {
                font: TerminalFont {
                    family: "monospace".into(),
                    size: 10.5,
                },
                background: Paint::Own(Rgba::from_hex(0x000000, 1.0)),
                opacity: 35.0,
                color: Paint::Scheme,
                size: TerminalSize::Panel,
                width: 620.0,
                height: 460.0,
                lines: 400.0,
            },
        },
        notifications: NotificationsSettings {
            capsule: false,
            look: look.clone(),
            serve: true,
            edge: NotificationsEdge::Bar,
            from: NotificationsFrom::Bell,
            timeout: 5.0,
            shown: 3.0,
            history: 50.0,
            low: Rule::Show,
            width: 380.0,
            lines: 2.0,
            pictures: true,
            time_left: NotificationsTimeLeft {
                show: true,
                look: TimeLeft::Edge,
                color: Paint::Scheme,
                strength: 45.0,
                thickness: 1.0,
                track: false,
                drains: Drains::Start,
                warn: false,
            },
            dnd: NotificationsDnd {
                fullscreen: true,
                critical: true,
                morning: jiff::civil::Time::constant(8, 0, 0, 0),
                hours: QuietHours {
                    on: false,
                    from: jiff::civil::Time::constant(22, 0, 0, 0),
                    to: jiff::civil::Time::constant(7, 0, 0, 0),
                },
            },
            sound: String::new(),
        },
        workspaces: WorkspacesSettings {
            capsule: false,
            look: look.clone(),
            marks: "names".into(),
            dots: "pill".into(),
            names: "tiles".into(),
            apps: "icons".into(),
            monitors: "own".into(),
            special: "chips".into(),
            tag: "icon".into(),
            empty: false,
            panel: "list".into(),
            motion: "stretch".into(),
        },
        layout: LayoutSettings {
            capsule: false,
            look: look.clone(),
            label: false,
            announce: true,
            columns: true,
        },
        tray: TraySettings {
            capsule: false,
            look: look.clone(),
            app_icons: TrayLook::Logos,
            gap: 8.0,
            padding: 6.0,
            order: Vec::new(),
            overflow: TrayOverflow {
                apps: Vec::new(),
                opens: Overflow::Panel,
                chevron_gap: 8.0,
                columns: 4.0,
                tile: 7.0,
                gap: 4.0,
                padding: 10.0,
            },
            spacing: 0.0,
            menu_width: 270.0,
            menu_padding: 8.0,
            click: "activate".into(),
            passive: false,
            hide: String::new(),
        },
        sound: SoundSettings {
            capsule: false,
            look: look.clone(),
            percent: true,
            step: 5.0,
            most: 100.0,
            apps: true,
            input: true,
            indicator: true,
            edge: true,
            edge_delay: 0.15,
            indicator_duration: 1.5,
            indicator_place: IndicatorPlace::Middle,
            indicator_scale: 1.0,
            indicator_padding: 6.0,
            indicator_output: true,
            indicator_input: true,
            indicator_brightness: true,
            fullscreen: SoundFullscreen::Line,
            line: SoundLine::Glow,
            line_thickness: 1.0,
            line_edge: LineEdge::Bottom,
            line_length: 100.0,
            level_stiffness: 300.0,
            output_color: Paint::Scheme,
            input_color: Paint::Scheme,
            brightness_color: Paint::Scheme,
            amplified_color: Paint::Scheme,
            line_output_color: Paint::Scheme,
            line_input_color: Paint::Scheme,
            line_brightness_color: Paint::Scheme,
            line_amplified_color: Paint::Scheme,
            line_track_color: Paint::Scheme,
            line_track_opacity: 60.0,
            line_mark_color: Paint::Scheme,
            ceilings: BTreeMap::new(),
        },
        brightness: BrightnessSettings {
            capsule: false,
            look: look.clone(),
            percent: true,
            step: 5.0,
        },
        spacer: Spacer { width: 16.0 },
        spacer2: Spacer { width: 24.0 },
        spacer3: Spacer { width: 32.0 },
        widgets: Widgets {
            left: vec!["os".into()],
            center: vec![],
            right: vec!["clock".into()],
            capsule: Capsule {
                show: false,
                border: 1.0,
                radius: 8.0,
                padding: 6.0,
            },
            meter_style: MeterStyle::Slim,
            meter_color: "accent".into(),
        },
        net: Net {
            capsule: false,
            look: WidgetLook {
                font: WidgetFont {
                    family: "monospace".into(),
                    weight: 600,
                },
                ..look.clone()
            },
            histogram: true,
            seconds: 12.0,
            rates: true,
            graph: 60.0,
            sample: 0.5,
            floor: 512.0,
            ping: true,
            ping_host: "1.1.1.1".into(),
            ping_every: 5.0,
            ping_style: PingStyle::Below,
            adapters: Vec::new(),
            colors: NetColors {
                custom: false,
                up: Paint::Scheme,
                down: Paint::Scheme,
                good: Paint::Scheme,
                warn: Paint::Scheme,
                bad: Paint::Scheme,
            },
        },
        system: SystemStats {
            capsule: false,
            look: look.clone(),
            cpu: true,
            memory: true,
            label: Label::Icon,
            meter: Meter::Beside,
            values: true,
            meter_length: 28.0,
            alert: 90.0,
            sample: 1.0,
            duration: 60.0,
        },
        gpu: GpuStats {
            capsule: false,
            look: look.clone(),
            usage: true,
            memory: true,
            label: Label::Icon,
            meter: Meter::Beside,
            values: true,
            meter_length: 28.0,
            alert: 90.0,
            sample: 1.0,
            duration: 60.0,
            device: 0.0,
        },
        disks: DiskStats {
            capsule: false,
            look: look.clone(),
            space: true,
            activity: true,
            label: Label::Icon,
            meter: Meter::Beside,
            values: true,
            meter_length: 28.0,
            alert: 90.0,
            sample: 1.0,
            duration: 60.0,
        },
        power: PowerSettings {
            capsule: false,
            look: look.clone(),
            entries: Entry::ALL.to_vec(),
            countdown: 5.0,
            idle: 5.0,
            lock: String::new(),
            logout: String::new(),
        },
        battery: BatterySettings {
            capsule: false,
            look: look.clone(),
            alert: 15.0,
            level: false,
            time: true,
        },
        powermode: PowerModeSettings {
            capsule: false,
            look: look.clone(),
            nzxt: PowerModeNzxt {
                power_saver: NzxtMode::Quiet,
                balanced: NzxtMode::Normal,
                performance: NzxtMode::Full,
            },
        },
        nzxt: NzxtSettings {
            capsule: false,
            look: look.clone(),
            sample: 2.0,
            pictures: Vec::new(),
            orientation: NzxtTurn::None,
            control: true,
            quiet: nzxt_preset(
                [
                    [(20.0, 30.0), (40.0, 45.0), (50.0, 70.0), (55.0, 100.0)],
                    [(40.0, 30.0), (70.0, 50.0), (85.0, 80.0), (95.0, 100.0)],
                ],
                [
                    [(20.0, 20.0), (40.0, 30.0), (50.0, 60.0), (55.0, 100.0)],
                    [(40.0, 20.0), (70.0, 40.0), (85.0, 70.0), (95.0, 100.0)],
                ],
                50.0,
                (NzxtEffect::Breathing, &[0x3f8f5f], NzxtSpeed::Slower),
            ),
            normal: nzxt_preset(
                [
                    [(20.0, 40.0), (35.0, 60.0), (45.0, 80.0), (55.0, 100.0)],
                    [(30.0, 40.0), (60.0, 60.0), (75.0, 80.0), (90.0, 100.0)],
                ],
                [
                    [(20.0, 25.0), (35.0, 40.0), (45.0, 70.0), (55.0, 100.0)],
                    [(30.0, 25.0), (60.0, 45.0), (75.0, 75.0), (90.0, 100.0)],
                ],
                80.0,
                (NzxtEffect::Fixed, &[0xffc40b], NzxtSpeed::Normal),
            ),
            full: nzxt_preset(
                [
                    [(20.0, 60.0), (30.0, 75.0), (40.0, 90.0), (50.0, 100.0)],
                    [(30.0, 60.0), (50.0, 75.0), (70.0, 90.0), (85.0, 100.0)],
                ],
                [
                    [(20.0, 40.0), (30.0, 55.0), (40.0, 80.0), (50.0, 100.0)],
                    [(30.0, 40.0), (50.0, 60.0), (70.0, 85.0), (85.0, 100.0)],
                ],
                100.0,
                (NzxtEffect::Wave, &[0xe0362c, 0xff9f1c], NzxtSpeed::Faster),
            ),
        },
        gamemode: GamemodeSettings {
            capsule: false,
            look: look.clone(),
            power: Some(PowerMode::Performance),
            nzxt: NzxtMode::Full,
            dnd: true,
            awake: true,
            animations: Animations::Off,
            speed: 2.0,
            hyprland: GamemodeHyprland {
                animations: true,
                gaps: true,
                borders: true,
                rounding: true,
                shadows: true,
                blur: true,
            },
            games: true,
            on_command: String::new(),
            off_command: String::new(),
        },
        video: VideoSettings {
            capsule: false,
            look: look.clone(),
            login: String::new(),
            quality: Quality::P1080,
            hardware_decoding: true,
            volume: 70.0,
            width: 480.0,
        },
        player: PlayerSettings {
            capsule: false,
            look: look.clone(),
        },
        settings: SettingsSettings {
            window: SettingsWindow::Maximized,
        },
        controls: Controls {
            slider: Look::Soft,
            toggle: Look::Soft,
            choice: Look::Soft,
        },
        icons: Icons {
            set: IconSet::Tonish,
            style: IconStyle::Line,
            size: 0.0,
            color: "text".into(),
            badge_corner: BadgeCorner::BottomRight,
            badge_style: BadgeStyle::Filled,
            badge_roundness: 1.0,
            badge_outline: 1.2,
            badge_size: 0.62,
            badge_border: 1.3,
            badge_offset: 0.0,
            badge_colors: BadgeColors {
                vpn: Paint::Own(Rgba::from_hex(0x8fbf7f, 1.0)),
                tailnet: Paint::Own(Rgba::from_hex(0x7fc9c0, 1.0)),
                device: Paint::Own(Rgba::from_hex(0x7fa7d9, 1.0)),
                news: Paint::Own(Rgba::from_hex(0xd9b45a, 1.0)),
                unseen: Paint::Own(Rgba::from_hex(0xd9665a, 1.0)),
                power_under: Paint::Own(Rgba::from_hex(0xe6c150, 1.0)),
                power_over: Paint::Own(Rgba::from_hex(0xe0524f, 1.0)),
                awake: Paint::Own(Rgba::from_hex(0xc99a6e, 1.0)),
                battery_charging: Paint::Own(Rgba::from_hex(0xe8c268, 1.0)),
                battery_low: Paint::Own(Rgba::from_hex(0xe0524f, 1.0)),
                battery_full: Paint::Own(Rgba::from_hex(0x8fbf7f, 1.0)),
                battery_held: Paint::Own(Rgba::from_hex(0x9aa7b8, 1.0)),
                synced: Paint::Own(Rgba::from_hex(0x8fbf7f, 1.0)),
                syncing: Paint::Own(Rgba::from_hex(0x7fa7d9, 1.0)),
                sync_held: Paint::Own(Rgba::from_hex(0x9aa7b8, 1.0)),
                sync_warning: Paint::Own(Rgba::from_hex(0xe6c150, 1.0)),
                sync_error: Paint::Own(Rgba::from_hex(0xe0524f, 1.0)),
            },
        },
        frame: Frame {
            width: 0.0,
            inverse_radius: 0.0,
            color: Rgba::from_hex(0x111318, 1.0),
        },
        corners: Corners {
            radius: 0.0,
            color: Rgba::from_hex(0x000000, 1.0),
            over_fullscreen: false,
        },
        hyprland: HyprlandSettings {
            apply: false,
            border_size: 2.0,
            rounding: 10.0,
            gaps_in: 4.0,
            gaps_out: 10.0,
            active_border: Paint::Role(Role::Accent),
            inactive_border: Paint::Role(Role::Surface),
            follow_frame: true,
        },
    };
    assert_eq!(Config::default(), want);
}

/// The defaults of the settings a script leaves out come from the
/// shipped file, so it has to set every one.
#[test]
fn the_shipped_file_sets_every_setting() {
    let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
    let shipped = run(&lua, DEFAULT, "=default-config.luau").unwrap();
    let keys = |table: &Table| -> Vec<String> {
        let mut keys: Vec<String> = table
            .pairs::<String, Value>()
            .map(|p| p.unwrap().0)
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(
        keys(&shipped),
        [
            "animation",
            "bar",
            "battery",
            "bluetooth",
            "border",
            "border_color",
            "border_glow",
            "border_gradient",
            "border_light",
            "border_pulse",
            "brightness",
            "clock",
            "controls",
            "corners",
            "disks",
            "font",
            "frame",
            "gamemode",
            "gpu",
            "hover",
            "hud",
            "hyprland",
            "icons",
            "launcher",
            "layout",
            "net",
            "network",
            "notifications",
            "nzxt",
            "os",
            "panel",
            "player",
            "power",
            "powermode",
            "scale",
            "settings",
            "shadow",
            "sound",
            "spacer",
            "spacer2",
            "spacer3",
            "system",
            "theme",
            "tray",
            "updates",
            "video",
            "widgets",
            "workspaces"
        ]
    );
    let shipped_theme: Table = shipped.get("theme").unwrap();
    let theme = [
        "apps",
        "mode",
        "overrides",
        "palette",
        "scheme",
        "wallpaper",
    ];
    assert_eq!(keys(&shipped_theme), theme);
    let overrides: Table = shipped_theme.get("overrides").unwrap();
    assert_eq!(keys(&overrides), ["dark", "light"]);
    let mut roles: Vec<String> = Role::ALL.map(|r| r.word().to_owned()).to_vec();
    roles.sort();
    for side in ["dark", "light"] {
        assert_eq!(keys(&overrides.get(side).unwrap()), roles, "{side}");
    }
    let apps = [
        "btop",
        "cava",
        "code",
        "gtk",
        "hyprland",
        "kitty",
        "lazygit",
        "libreoffice",
        "luciole",
        "neovim",
        "qt",
        "spicetify",
        "vesktop",
        "yazi",
        "zed",
        "zen",
    ];
    assert_eq!(keys(&shipped_theme.get("apps").unwrap()), apps);
    let os = ["capsule", "color", "logo", "look"];
    assert_eq!(keys(&shipped.get("os").unwrap()), os);
    let network = ["capsule", "label", "look", "signal"];
    assert_eq!(keys(&shipped.get("network").unwrap()), network);
    for spacer in SPACERS {
        assert_eq!(keys(&shipped.get(spacer).unwrap()), ["width"], "{spacer}");
    }
    let shadow = ["direction", "distance", "softness", "strength"];
    assert_eq!(keys(&shipped.get("shadow").unwrap()), shadow);
    let glow = ["color", "strength", "width"];
    assert_eq!(keys(&shipped.get("border_glow").unwrap()), glow);
    let gradient = ["angle", "on", "to"];
    assert_eq!(keys(&shipped.get("border_gradient").unwrap()), gradient);
    let pulse = ["color", "duration", "notification", "urgent", "width"];
    assert_eq!(keys(&shipped.get("border_pulse").unwrap()), pulse);
    let light = [
        "clockwise",
        "color",
        "count",
        "fps",
        "glow",
        "length",
        "on_battery",
        "speed",
        "width",
    ];
    assert_eq!(keys(&shipped.get("border_light").unwrap()), light);
    let hover = [
        "border",
        "colors",
        "delay",
        "form",
        "inverse_radius",
        "radius",
        "shadow",
        "size",
        "style",
    ];
    assert_eq!(keys(&shipped.get("hover").unwrap()), hover);
    let bar = [
        "alert",
        "capsule",
        "label",
        "look",
        "meter",
        "meter_length",
        "values",
    ];
    let mut system = [&bar[..], &["cpu", "duration", "memory", "sample"]].concat();
    system.sort();
    assert_eq!(keys(&shipped.get("system").unwrap()), system);
    let mut gpu = [
        &bar[..],
        &["device", "duration", "memory", "sample", "usage"],
    ]
    .concat();
    gpu.sort();
    assert_eq!(keys(&shipped.get("gpu").unwrap()), gpu);
    let mut disks = [&bar[..], &["activity", "duration", "sample", "space"]].concat();
    disks.sort();
    assert_eq!(keys(&shipped.get("disks").unwrap()), disks);
    let power = [
        "capsule",
        "countdown",
        "entries",
        "idle",
        "lock",
        "logout",
        "look",
    ];
    assert_eq!(keys(&shipped.get("power").unwrap()), power);
    let battery = ["alert", "capsule", "level", "look", "time"];
    assert_eq!(keys(&shipped.get("battery").unwrap()), battery);
    let nzxt = [
        "capsule",
        "control",
        "full",
        "look",
        "normal",
        "orientation",
        "pictures",
        "quiet",
        "sample",
    ];
    assert_eq!(keys(&shipped.get("nzxt").unwrap()), nzxt);
    let gamemode = [
        "animations",
        "awake",
        "capsule",
        "dnd",
        "games",
        "hyprland",
        "look",
        "nzxt",
        "off_command",
        "on_command",
        "power",
        "speed",
    ];
    let shipped_gamemode: Table = shipped.get("gamemode").unwrap();
    assert_eq!(keys(&shipped_gamemode), gamemode);
    let hyprland = [
        "animations",
        "blur",
        "borders",
        "gaps",
        "rounding",
        "shadows",
    ];
    assert_eq!(keys(&shipped_gamemode.get("hyprland").unwrap()), hyprland);
    let launcher: Table = shipped.get("launcher").unwrap();
    let looks = [
        "accept",
        "apps",
        "border",
        "capsule",
        "command",
        "descriptions",
        "fill",
        "icon",
        "look",
        "placeholder",
        "position",
        "room",
        "run",
        "suggest",
        "sums",
        "tiles",
        "width",
        "windows",
    ];
    assert_eq!(keys(&launcher), looks);
    let position = ["horizontal", "vertical"];
    assert_eq!(keys(&launcher.get("position").unwrap()), position);
    let accept = ["ctrl_f", "right", "tab"];
    assert_eq!(keys(&launcher.get("accept").unwrap()), accept);
    let apps = ["color", "frequent", "label", "loose", "results"];
    assert_eq!(keys(&launcher.get("apps").unwrap()), apps);
    let run = [
        "color", "enabled", "history", "label", "results", "terminal",
    ];
    assert_eq!(keys(&launcher.get("run").unwrap()), run);
    let command = ["color", "enabled", "history", "label", "results"];
    assert_eq!(keys(&launcher.get("command").unwrap()), command);
    let windows = [
        "another", "color", "current", "enabled", "first", "label", "line", "list", "mark",
        "recent",
    ];
    assert_eq!(keys(&launcher.get("windows").unwrap()), windows);
    let sums = [
        "close", "color", "decimals", "enabled", "label", "show", "sign",
    ];
    assert_eq!(keys(&launcher.get("sums").unwrap()), sums);
    let widgets: Table = shipped.get("widgets").unwrap();
    let parts = [
        "capsule",
        "center",
        "left",
        "meter_color",
        "meter_style",
        "right",
    ];
    assert_eq!(keys(&widgets), parts);
    let capsule = ["border", "padding", "radius", "show"];
    assert_eq!(keys(&widgets.get("capsule").unwrap()), capsule);
    let net: Table = shipped.get("net").unwrap();
    let figures = [
        "adapters",
        "capsule",
        "colors",
        "floor",
        "graph",
        "histogram",
        "look",
        "ping",
        "ping_every",
        "ping_host",
        "ping_style",
        "rates",
        "sample",
        "seconds",
    ];
    assert_eq!(keys(&net), figures);
    let colors = ["bad", "custom", "down", "good", "up", "warn"];
    assert_eq!(keys(&net.get("colors").unwrap()), colors);
    let updates: Table = shipped.get("updates").unwrap();
    let checks = [
        "aur", "capsule", "color", "colors", "count", "every", "look", "news", "terminal", "update",
    ];
    assert_eq!(keys(&updates), checks);
    let levels = ["custom", "major", "minor", "patch", "rebuild"];
    assert_eq!(keys(&updates.get("colors").unwrap()), levels);
    let update = ["command", "confirm", "ended", "notify", "run"];
    assert_eq!(keys(&updates.get("update").unwrap()), update);
    let terminal: Table = updates.get("terminal").unwrap();
    let look = [
        "background",
        "color",
        "font",
        "height",
        "lines",
        "opacity",
        "size",
        "width",
    ];
    assert_eq!(keys(&terminal), look);
    let font = ["family", "size"];
    assert_eq!(keys(&terminal.get("font").unwrap()), font);
    let sound = [
        "amplified_color",
        "apps",
        "brightness_color",
        "capsule",
        "ceilings",
        "edge",
        "edge_delay",
        "fullscreen",
        "indicator",
        "indicator_brightness",
        "indicator_duration",
        "indicator_input",
        "indicator_output",
        "indicator_padding",
        "indicator_place",
        "indicator_scale",
        "input",
        "input_color",
        "level_stiffness",
        "line",
        "line_amplified_color",
        "line_brightness_color",
        "line_edge",
        "line_input_color",
        "line_length",
        "line_mark_color",
        "line_output_color",
        "line_thickness",
        "line_track_color",
        "line_track_opacity",
        "look",
        "most",
        "output_color",
        "percent",
        "step",
    ];
    assert_eq!(keys(&shipped.get("sound").unwrap()), sound);
    let font = ["family", "size", "weight"];
    assert_eq!(keys(&shipped.get("font").unwrap()), font);
    let notifications: Table = shipped.get("notifications").unwrap();
    let showing = [
        "capsule",
        "dnd",
        "edge",
        "from",
        "history",
        "lines",
        "look",
        "low",
        "pictures",
        "serve",
        "shown",
        "sound",
        "time_left",
        "timeout",
        "width",
    ];
    assert_eq!(keys(&notifications), showing);
    let time_left = [
        "color",
        "drains",
        "look",
        "show",
        "strength",
        "thickness",
        "track",
        "warn",
    ];
    assert_eq!(keys(&notifications.get("time_left").unwrap()), time_left);
    let dnd: Table = notifications.get("dnd").unwrap();
    assert_eq!(keys(&dnd), ["critical", "fullscreen", "hours", "morning"]);
    assert_eq!(keys(&dnd.get("hours").unwrap()), ["from", "on", "to"]);
    for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
        let section: Table = shipped.get(kind.name).unwrap();
        let look: Table = section.get("look").unwrap();
        let parts = ["color", "font", "hover", "icons", "scale"];
        assert_eq!(keys(&look), parts, "{}", kind.name);
        let font = ["family", "weight"];
        assert_eq!(keys(&look.get("font").unwrap()), font, "{}", kind.name);
        let icons = ["set", "style"];
        assert_eq!(keys(&look.get("icons").unwrap()), icons, "{}", kind.name);
    }
    let clock = ["capsule", "format", "holidays", "hover", "look", "panel"];
    assert_eq!(keys(&shipped.get("clock").unwrap()), clock);
    let controls = ["choice", "slider", "toggle"];
    assert_eq!(keys(&shipped.get("controls").unwrap()), controls);
    let icons: Table = shipped.get("icons").unwrap();
    let looks = [
        "badge_border",
        "badge_colors",
        "badge_corner",
        "badge_offset",
        "badge_outline",
        "badge_roundness",
        "badge_size",
        "badge_style",
        "color",
        "set",
        "size",
        "style",
    ];
    assert_eq!(keys(&icons), looks);
    let badges = [
        "awake",
        "battery_charging",
        "battery_full",
        "battery_held",
        "battery_low",
        "device",
        "news",
        "power_over",
        "power_under",
        "sync_error",
        "sync_held",
        "sync_warning",
        "synced",
        "syncing",
        "tailnet",
        "unseen",
        "vpn",
    ];
    assert_eq!(keys(&icons.get("badge_colors").unwrap()), badges);
    assert_eq!(
        keys(&shipped.get("corners").unwrap()),
        ["color", "over_fullscreen", "radius"]
    );
    let frame = ["color", "inverse_radius", "width"];
    assert_eq!(keys(&shipped.get("frame").unwrap()), frame);
    let animation: Table = shipped.get("animation").unwrap();
    let motions = [
        "attaching",
        "detaching",
        "drag",
        "fold",
        "liquid",
        "max_fps",
        "popout",
        "ripples",
        "wobble",
    ];
    assert_eq!(keys(&animation), motions);
    let spring = ["damping", "stiffness"];
    for motion in ["popout", "fold", "drag"] {
        assert_eq!(keys(&animation.get(motion).unwrap()), spring, "{motion}");
    }
    let detaching = ["distance", "kick", "pull", "thickness"];
    assert_eq!(keys(&animation.get("detaching").unwrap()), detaching);
    let attaching = ["damping", "kick", "stiffness"];
    assert_eq!(keys(&animation.get("attaching").unwrap()), attaching);
    let wobble = ["amount", "damping", "deform", "shape", "stiffness"];
    assert_eq!(keys(&animation.get("wobble").unwrap()), wobble);
    let liquid = ["roundness", "spread", "viscosity"];
    assert_eq!(keys(&animation.get("liquid").unwrap()), liquid);
    let ripples = ["damping", "duration", "height", "reach", "stiffness"];
    assert_eq!(keys(&animation.get("ripples").unwrap()), ripples);
    assert_eq!(keys(&shipped.get("hud").unwrap()), ["show"]);
    let bar = [
        "gap",
        "hide",
        "inverse_radius",
        "length",
        "orientation",
        "radius",
        "thickness",
    ];
    assert_eq!(keys(&shipped.get("bar").unwrap()), bar);
    assert_eq!(
        keys(&shipped.get("panel").unwrap()),
        [
            "along",
            "close_after",
            "inverse_radius",
            "opens",
            "radius",
            "unheld"
        ]
    );
}

#[test]
fn the_types_name_every_setting_and_constant() {
    let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
    let shipped = run(&lua, DEFAULT, "=default-config.luau").unwrap();
    fn named(table: &Table) {
        for pair in table.pairs::<String, Value>() {
            let (key, value) = pair.unwrap();
            assert!(TYPES.contains(&format!("{key}: ")), "{key}");
            // A list's entries are values, not settings.
            if let Value::Table(section) = value
                && section.raw_len() == 0
            {
                named(&section);
            }
        }
    }
    named(&shipped);
    for (constant, value) in ORIENTATION {
        assert!(TYPES.contains(&format!("{constant}: Orientation")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in HIDE {
        assert!(TYPES.contains(&format!("{constant}: Hide")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in LOOK {
        assert!(TYPES.contains(&format!("{constant}: Look")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, _) in OLD_LOOK {
        assert!(TYPES.contains(&format!("{constant}: Look")), "{constant}");
    }
    for (constant, value) in ICON_STYLE {
        assert!(TYPES.contains(&format!("{constant}: IconStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in ICON_SET {
        assert!(TYPES.contains(&format!("{constant}: IconSet")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in HOVER_FORM {
        assert!(TYPES.contains(&format!("{constant}: HoverForm")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in PANEL_SHAPE {
        assert!(TYPES.contains(&format!("{constant}: PanelShape")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in HOVER_STYLE {
        assert!(TYPES.contains(&format!("{constant}: HoverStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in BADGE_CORNER {
        assert!(TYPES.contains(&format!("{constant}: BadgeCorner")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in BADGE_STYLE {
        assert!(TYPES.contains(&format!("{constant}: BadgeStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in PING_STYLE {
        assert!(TYPES.contains(&format!("{constant}: PingStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in COUNT_STYLE {
        assert!(TYPES.contains(&format!("{constant}: CountStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in UPDATE_RUN {
        assert!(TYPES.contains(&format!("{constant}: UpdateRun")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in UPDATE_END {
        assert!(TYPES.contains(&format!("{constant}: UpdateEnd")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in TERMINAL_SIZE {
        assert!(TYPES.contains(&format!("{constant}: TerminalSize")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in SOUND_LINE {
        assert!(TYPES.contains(&format!("{constant}: SoundLine")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in INDICATOR_PLACE {
        assert!(TYPES.contains(&format!("{constant}: IndicatorPlace")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in SOUND_FULLSCREEN {
        assert!(TYPES.contains(&format!("{constant}: SoundFullscreen")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in LINE_EDGE {
        assert!(TYPES.contains(&format!("{constant}: LineEdge")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in LABEL {
        assert!(TYPES.contains(&format!("{constant}: Label")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in METER {
        assert!(TYPES.contains(&format!("{constant}: Meter")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in METER_STYLE {
        assert!(TYPES.contains(&format!("{constant}: MeterStyle")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in ROOM {
        assert!(TYPES.contains(&format!("{constant}: Room")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in WINDOW_LIST {
        assert!(TYPES.contains(&format!("{constant}: WindowList")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in WINDOW_MARK {
        assert!(TYPES.contains(&format!("{constant}: WindowMark")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in WINDOW_LINE {
        assert!(TYPES.contains(&format!("{constant}: WindowLine")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in SUM_SHOW {
        assert!(TYPES.contains(&format!("{constant}: SumShow")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in DECIMALS {
        assert!(TYPES.contains(&format!("{constant}: Decimals")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in TURN {
        assert!(TYPES.contains(&format!("{constant}: Turn")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in HOLD {
        assert!(TYPES.contains(&format!("{constant}: Hold")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in NZXT_MODE {
        assert!(TYPES.contains(&format!("{constant}: NzxtMode")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in PRESET {
        assert!(TYPES.contains(&format!("{constant}: Preset")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in ANIMATIONS {
        assert!(TYPES.contains(&format!("{constant}: Animations")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in EDGE {
        assert!(TYPES.contains(&format!("{constant}: Edge")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in FROM {
        assert!(TYPES.contains(&format!("{constant}: From")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in OPENS {
        assert!(TYPES.contains(&format!("{constant}: Opens")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in ALONG {
        assert!(TYPES.contains(&format!("{constant}: Along")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in RULE {
        assert!(TYPES.contains(&format!("{constant}: Rule")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in TIME_LEFT {
        assert!(TYPES.contains(&format!("{constant}: TimeLeft")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in DRAINS {
        assert!(TYPES.contains(&format!("{constant}: Drains")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in SETTINGS_WINDOW {
        assert!(TYPES.contains(&format!("{constant}: SettingsWindow")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    for (constant, value) in QUALITY {
        assert!(TYPES.contains(&format!("{constant}: Quality")));
        assert!(TYPES.contains(&format!("\"{value}\"")));
    }
    // The shell's, which a widget's look takes besides the sets, the
    // styles and the forms.
    let shell = format!("Shell: {SHELL:?}");
    assert_eq!(TYPES.matches(&shell).count(), 3, "{shell}");
    // The globals a script reads beside the settings.
    for global in ["declare monitor: {", "declare profile: string"] {
        assert!(TYPES.contains(global), "{global}");
    }
}

#[test]
fn every_look_has_a_constant() {
    assert_eq!(LOOK.len(), Look::ALL.len());
    for (constant, value) in LOOK {
        let text = format!("return {{ controls = {{ slider = Look.{constant} }} }}");
        let look = settings(&text).unwrap().controls.slider;
        assert_eq!(look.value(), value);
    }
}

/// As its constant and as its string, in the file and in the window's.
#[test]
fn an_old_look_s_name_reads_as_the_family_that_took_its_place() {
    let old = [
        ("Bold", Look::Soft),
        ("Capsule", Look::Soft),
        ("Labels", Look::Soft),
        ("Material", Look::Wave),
        ("Outline", Look::Wave),
        ("Neumorph", Look::Glass),
        ("Glow", Look::Hardware),
        ("Square", Look::Pixel),
        ("Dots", Look::Matrix),
        ("Bars", Look::Matrix),
        ("Minimal", Look::Line),
    ];
    assert_eq!(OLD_LOOK.len(), old.len());
    for (constant, look) in old {
        let string = format!("\"{}\"", constant.to_lowercase());
        for value in [format!("Look.{constant}"), string] {
            let text = format!("return {{ controls = {{ slider = {value} }} }}");
            assert_eq!(settings(&text).unwrap().controls.slider, look, "{value}");
            let window = over("return {}", Some(&text));
            assert_eq!(window.controls.slider, look, "{value} in the window's");
        }
    }
}

#[test]
fn a_misspelt_look_names_the_families_there_are_and_none_that_went() {
    let err = settings("return { controls = { slider = Look.Mixed } }").unwrap_err();
    assert!(err.contains("Look has no Mixed, only Soft, Wave"), "{err}");
    assert!(err.ends_with("Matrix, Terminal"), "{err}");
    let err = settings(r#"return { controls = { slider = "mixed" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: controls.slider: "), "{err}");
    assert!(
        err.contains("`soft`, `wave`") && !err.contains("bold"),
        "{err}"
    );
}

/// As its constant and as its string, in the file and in the window's.
#[test]
fn an_old_set_s_name_reads_as_the_set_that_took_its_place() {
    let old = [
        ("Tabler", "tabler", IconSet::Lucide),
        ("Phosphor", "phosphor", IconSet::Lucide),
        ("MaterialSymbols", "material_symbols", IconSet::Lucide),
        ("Solar", "solar", IconSet::Lucide),
        ("Plump", "plump", IconSet::Lucide),
        ("IconPark", "icon_park", IconSet::Lucide),
        ("Pepicons", "pepicons", IconSet::Lucide),
        ("Freehand", "freehand", IconSet::PhosphorThin),
        ("GameIcons", "game_icons", IconSet::Picon),
        ("FluentEmoji", "fluent_emoji", IconSet::GlyphsPoly),
        ("Kameleon", "kameleon", IconSet::GlyphsPoly),
    ];
    assert_eq!(OLD_ICON_SET.len(), old.len());
    for (constant, string, set) in old {
        for value in [format!("IconSet.{constant}"), format!("\"{string}\"")] {
            let text = format!("return {{ icons = {{ set = {value} }} }}");
            assert_eq!(settings(&text).unwrap().icons.set, set, "{value}");
            let window = over("return {}", Some(&text));
            assert_eq!(window.icons.set, set, "{value} in the window's");
            let text =
                format!("return {{ clock = {{ look = {{ icons = {{ set = {value} }} }} }} }}");
            let own = settings(&text).unwrap().clock.look.icons.set;
            assert_eq!(own, Some(set), "{value} as a widget's own");
        }
    }
}

#[test]
fn a_misspelt_set_names_the_sets_there_are_and_none_that_went() {
    let err = settings("return { icons = { set = IconSet.Mixed } }").unwrap_err();
    assert!(
        err.contains("IconSet has no Mixed, only Tonish, Lucide"),
        "{err}"
    );
    assert!(
        err.contains("Pixelarticons, GlyphsPoly") && !err.contains("Tabler"),
        "{err}"
    );
    let err = settings(r#"return { icons = { set = "mixed" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: icons.set: "), "{err}");
    assert!(
        err.contains("`tonish`, `lucide`") && !err.contains("tabler"),
        "{err}"
    );
}

/// Soft went, and Filled draws the solid shapes it softened.
#[test]
fn an_old_style_s_name_reads_as_filled() {
    assert_eq!(OLD_ICON_STYLE, [("Soft", "filled")]);
    for value in ["IconStyle.Soft", r#""soft""#] {
        let text = format!("return {{ icons = {{ style = {value} }} }}");
        let style = settings(&text).unwrap().icons.style;
        assert_eq!(style, IconStyle::Filled, "{value}");
        let window = over("return {}", Some(&text));
        assert_eq!(
            window.icons.style,
            IconStyle::Filled,
            "{value} in the window's"
        );
        let text = format!("return {{ clock = {{ look = {{ icons = {{ style = {value} }} }} }} }}");
        let own = settings(&text).unwrap().clock.look.icons.style;
        assert_eq!(own, Some(IconStyle::Filled), "{value} as a widget's own");
    }
}

#[test]
fn a_misspelt_style_names_the_styles_there_are() {
    let err = settings("return { icons = { style = IconStyle.Glo } }").unwrap_err();
    assert!(
        err.contains("Filled, Glow") && !err.contains("Soft"),
        "{err}"
    );
    let err = settings(r#"return { icons = { style = "glo" } }"#).unwrap_err();
    assert!(
        err.contains("`thin`, `line`") && !err.contains("soft"),
        "{err}"
    );
}

#[test]
fn every_hide_has_a_constant() {
    let hides = [Hide::Never, Hide::Maximised];
    assert_eq!(HIDE.len(), hides.len());
    for ((constant, _), hide) in HIDE.into_iter().zip(hides) {
        let text = format!("return {{ bar = {{ hide = Hide.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().bar.hide, hide);
    }
    let err = settings("return { bar = { hide = \"always\" } }").unwrap_err();
    assert!(err.contains("bar.hide"), "{err}");
}

#[test]
fn every_edge_a_panel_opens_at_and_place_along_it_has_a_constant() {
    let opens = [
        Opens::Auto,
        Opens::Widget,
        Opens::Top,
        Opens::Right,
        Opens::Bottom,
        Opens::Left,
    ];
    assert_eq!(OPENS.len(), opens.len());
    for ((constant, value), opens) in OPENS.into_iter().zip(opens) {
        let text = format!("return {{ panel = {{ opens = Opens.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().panel.opens, opens);
        let text = format!("return {{ panel = {{ opens = \"{value}\" }} }}");
        assert_eq!(settings(&text).unwrap().panel.opens, opens);
    }
    let places = [Along::Start, Along::Middle, Along::End];
    assert_eq!(ALONG.len(), places.len());
    for ((constant, value), along) in ALONG.into_iter().zip(places) {
        let text = format!("return {{ panel = {{ along = Along.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().panel.along, along);
        let text = format!("return {{ panel = {{ along = \"{value}\" }} }}");
        assert_eq!(settings(&text).unwrap().panel.along, along);
    }
    let err = settings("return { panel = { opens = \"corner\" } }").unwrap_err();
    assert!(err.contains("panel.opens"), "{err}");
    let err = settings("return { panel = { along = \"corner\" } }").unwrap_err();
    assert!(err.contains("panel.along"), "{err}");
}

#[test]
fn every_icon_style_and_set_has_a_constant() {
    assert_eq!(ICON_STYLE.len(), IconStyle::ALL.len());
    for (constant, value) in ICON_STYLE {
        let text = format!("return {{ icons = {{ style = IconStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().icons.style.value(), value);
    }
    assert_eq!(ICON_SET.len(), IconSet::ALL.len());
    for (constant, value) in ICON_SET {
        let text = format!("return {{ icons = {{ set = IconSet.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().icons.set.value(), value);
    }
}

#[test]
fn every_hover_style_has_a_constant() {
    let styles = [
        HoverStyle::Drop,
        HoverStyle::Underlined,
        HoverStyle::Outlined,
    ];
    assert_eq!(HOVER_STYLE.len(), styles.len());
    for ((constant, _), style) in HOVER_STYLE.into_iter().zip(styles) {
        let text = format!("return {{ hover = {{ style = HoverStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().hover.style, style);
    }
}

#[test]
fn every_hover_form_has_a_constant() {
    assert_eq!(HOVER_FORM.len(), HoverForm::ALL.len());
    for ((constant, value), form) in HOVER_FORM.into_iter().zip(HoverForm::ALL) {
        assert_eq!(form.value(), value);
        let text = format!("return {{ hover = {{ form = HoverForm.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().hover.form, form);
        let text = format!("return {{ clock = {{ look = {{ hover = HoverForm.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().clock.look.hover, Some(form));
    }
}

#[test]
fn every_panel_shape_has_a_constant() {
    for ((constant, value), shape) in PANEL_SHAPE.into_iter().zip(PanelShape::ALL) {
        assert_eq!(shape.value(), value);
        let text =
            format!("return {{ animation = {{ wobble = {{ shape = PanelShape.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().animation.wobble.shape, shape);
    }
    let err = settings("return { animation = { wobble = { shape = \"cube\" } } }").unwrap_err();
    let named = "PanelShape.Waist or PanelShape.Arch";
    assert!(err.contains("wobble.shape") && err.contains(named), "{err}");
}

#[test]
fn every_badge_corner_and_style_has_a_constant() {
    let corners = [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
        BadgeCorner::BottomRight,
    ];
    assert_eq!(BADGE_CORNER.len(), corners.len());
    for ((constant, _), corner) in BADGE_CORNER.into_iter().zip(corners) {
        let text = format!("return {{ icons = {{ badge_corner = BadgeCorner.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_corner, corner);
    }
    let styles = [BadgeStyle::Filled, BadgeStyle::Outlined, BadgeStyle::Symbol];
    assert_eq!(BADGE_STYLE.len(), styles.len());
    for ((constant, _), style) in BADGE_STYLE.into_iter().zip(styles) {
        let text = format!("return {{ icons = {{ badge_style = BadgeStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_style, style);
    }
}

#[test]
fn every_ping_style_has_a_constant() {
    let styles = [PingStyle::Below, PingStyle::Behind, PingStyle::Bars];
    for ((constant, _), style) in PING_STYLE.into_iter().zip(styles) {
        let text = format!("return {{ net = {{ ping_style = PingStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().net.ping_style, style);
    }
}

#[test]
fn count_takes_its_constants() {
    let styles = [CountStyle::Corner, CountStyle::Beside, CountStyle::Hidden];
    assert_eq!(COUNT_STYLE.len(), styles.len());
    for ((constant, _), style) in COUNT_STYLE.into_iter().zip(styles) {
        let text = format!("return {{ updates = {{ count = CountStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().updates.count, style);
    }
}

#[test]
fn line_takes_its_constants() {
    let lines = [SoundLine::Glow, SoundLine::Segments, SoundLine::Sink];
    assert_eq!(SOUND_LINE.len(), lines.len());
    for ((constant, _), line) in SOUND_LINE.into_iter().zip(lines) {
        let text = format!("return {{ sound = {{ line = SoundLine.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().sound.line, line);
    }
    let err = settings("return { sound = { line = SoundLine.Glowing } }").unwrap_err();
    assert!(
        err.contains("SoundLine has no Glowing, only Glow, Segments, Sink"),
        "{err}"
    );
}

#[test]
fn every_indicator_place_has_a_constant() {
    let places = [
        IndicatorPlace::Top,
        IndicatorPlace::Middle,
        IndicatorPlace::Bottom,
    ];
    assert_eq!(INDICATOR_PLACE.len(), places.len());
    for ((constant, _), place) in INDICATOR_PLACE.into_iter().zip(places) {
        let text =
            format!("return {{ sound = {{ indicator_place = IndicatorPlace.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().sound.indicator_place, place);
    }
}

#[test]
fn every_fullscreen_choice_and_line_edge_has_a_constant() {
    let shows = [
        SoundFullscreen::Line,
        SoundFullscreen::Indicator,
        SoundFullscreen::Nothing,
    ];
    assert_eq!(SOUND_FULLSCREEN.len(), shows.len());
    for ((constant, _), show) in SOUND_FULLSCREEN.into_iter().zip(shows) {
        let text = format!("return {{ sound = {{ fullscreen = SoundFullscreen.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().sound.fullscreen, show);
    }
    let edges = [LineEdge::Bottom, LineEdge::Top];
    assert_eq!(LINE_EDGE.len(), edges.len());
    for ((constant, _), edge) in LINE_EDGE.into_iter().zip(edges) {
        let text = format!("return {{ sound = {{ line_edge = LineEdge.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().sound.line_edge, edge);
    }
}

#[test]
fn every_settings_window_has_a_constant() {
    let windows = [
        SettingsWindow::Maximized,
        SettingsWindow::Fullscreen,
        SettingsWindow::Normal,
    ];
    assert_eq!(SETTINGS_WINDOW.len(), windows.len());
    for ((constant, _), window) in SETTINGS_WINDOW.into_iter().zip(windows) {
        let text = format!("return {{ settings = {{ window = SettingsWindow.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().settings.window, window);
    }
}

#[test]
fn every_quality_has_a_constant() {
    assert_eq!(QUALITY.len(), Quality::ALL.len());
    for ((constant, value), quality) in QUALITY.into_iter().zip(Quality::ALL) {
        assert_eq!(quality.value(), value);
        let text = format!("return {{ video = {{ quality = Quality.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().video.quality, quality);
    }
    let err = settings("return { video = { quality = Quality.P4320 } }").unwrap_err();
    assert!(err.contains("Quality has no P4320, only "), "{err}");
}

#[test]
fn a_volume_past_100_names_the_setting() {
    for volume in ["-1", "101"] {
        let err = settings(&format!("return {{ video = {{ volume = {volume} }} }}")).unwrap_err();
        assert!(err.starts_with("config.luau: video.volume: "), "{err}");
        assert!(
            err.contains(&format!("volume {volume} is outside 0 to 100")),
            "{err}"
        );
    }
    for volume in [0.0, 100.0] {
        let text = format!("return {{ video = {{ volume = {volume} }} }}");
        assert_eq!(settings(&text).unwrap().video.volume, volume);
    }
}

#[test]
fn a_card_width_outside_320_to_960_names_the_setting() {
    for width in ["319", "961"] {
        let err = settings(&format!("return {{ video = {{ width = {width} }} }}")).unwrap_err();
        assert!(err.starts_with("config.luau: video.width: "), "{err}");
        assert!(
            err.contains(&format!("width {width} is outside 320 to 960")),
            "{err}"
        );
    }
    for width in [320.0, 960.0] {
        let text = format!("return {{ video = {{ width = {width} }} }}");
        assert_eq!(settings(&text).unwrap().video.width, width);
    }
}

/// Each of the sound's settings `name` at the ends of its range `inside`
/// takes the value, and each just past them in `outside` is an error that
/// names it and the range written `range`.
fn checked(name: &str, inside: [f32; 2], outside: [&str; 2], range: &str) {
    let read = |value: &str| {
        let text = format!("return {{ sound = {{ {name} = {value} }} }}");
        settings(&text)
    };
    for value in inside {
        let sound = read(&value.to_string()).unwrap().sound;
        let got = match name {
            "edge_delay" => sound.edge_delay,
            "indicator_duration" => sound.indicator_duration,
            "indicator_scale" => sound.indicator_scale,
            "line_thickness" => sound.line_thickness,
            "line_length" => sound.line_length,
            "line_track_opacity" => sound.line_track_opacity,
            _ => unreachable!("{name} is none of the ranges tested"),
        };
        assert_eq!(got, value, "{name}");
    }
    for value in outside {
        let err = read(value).unwrap_err();
        assert!(
            err.starts_with(&format!("config.luau: sound.{name}: ")),
            "{err}"
        );
        let outside = format!("{name} {value} is outside {range}");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn the_edge_s_delay_is_checked_from_0_05_to_2() {
    checked("edge_delay", [0.05, 2.0], ["0.04", "2.1"], "0.05 to 2");
}

#[test]
fn the_indicator_s_duration_and_size_are_checked_against_their_ranges() {
    checked("indicator_duration", [0.5, 5.0], ["0.4", "5.5"], "0.5 to 5");
    checked("indicator_scale", [0.6, 2.0], ["0.5", "2.1"], "0.6 to 2");
}

#[test]
fn the_line_s_thickness_and_length_are_checked_against_their_ranges() {
    checked("line_thickness", [0.5, 3.0], ["0.4", "3.1"], "0.5 to 3");
    checked("line_length", [20.0, 100.0], ["19", "101"], "20 to 100");
}

#[test]
fn the_line_s_track_opacity_is_checked_against_its_range() {
    checked(
        "line_track_opacity",
        [0.0, 100.0],
        ["-1", "101"],
        "0 to 100",
    );
}

/// By the sound server's name for a device, which has dots and dashes in
/// it; and a ceiling outside its range is an error naming the device.
#[test]
fn a_ceiling_runs_from_1_to_100() {
    let name = "alsa_output.usb-Soundbar-00.analog-stereo";
    for percent in [1.0, 40.5, 100.0] {
        let text = format!("return {{ sound = {{ ceilings = {{ [\"{name}\"] = {percent} }} }} }}");
        let ceilings = settings(&text).unwrap().sound.ceilings;
        assert_eq!(ceilings, BTreeMap::from([(name.to_owned(), percent)]));
    }
    for percent in ["0.5", "101"] {
        let text = format!("return {{ sound = {{ ceilings = {{ [\"{name}\"] = {percent} }} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: sound.ceilings: "), "{err}");
        let outside = format!("{name} {percent} is outside 1 to 100");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn level_stiffness_outside_100_to_800_is_an_error_naming_it() {
    for stiffness in [100.0, 800.0] {
        let text = format!("return {{ sound = {{ level_stiffness = {stiffness} }} }}");
        assert_eq!(settings(&text).unwrap().sound.level_stiffness, stiffness);
    }
    for stiffness in ["99", "801"] {
        let text = format!("return {{ sound = {{ level_stiffness = {stiffness} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: sound.level_stiffness: "),
            "{err}"
        );
        let outside = format!("level_stiffness {stiffness} is outside 100 to 800");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn the_brightness_step_runs_from_1_to_25() {
    for step in [1.0, 25.0] {
        let text = format!("return {{ brightness = {{ step = {step} }} }}");
        assert_eq!(settings(&text).unwrap().brightness.step, step);
    }
    for step in ["0.5", "26"] {
        let text = format!("return {{ brightness = {{ step = {step} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: brightness.step: "), "{err}");
        let outside = format!("step {step} is outside 1 to 25");
        assert!(err.contains(&outside), "{err}");
    }
}

/// Rounded to a whole percent, as the settings' slider sets only whole ones.
#[test]
fn the_battery_s_alert_runs_from_5_to_50() {
    for (alert, kept) in [(5.0, 5.0), (12.4, 12.0), (50.0, 50.0)] {
        let text = format!("return {{ battery = {{ alert = {alert} }} }}");
        assert_eq!(settings(&text).unwrap().battery.alert, kept);
    }
    for alert in ["4", "51"] {
        let text = format!("return {{ battery = {{ alert = {alert} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: battery.alert: "), "{err}");
        let outside = format!("alert {alert} is outside 5 to 50");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn the_power_menu_s_idle_time_runs_from_0_to_60_seconds() {
    for idle in [0.0, 60.0] {
        let text = format!("return {{ power = {{ idle = {idle} }} }}");
        assert_eq!(settings(&text).unwrap().power.idle, idle);
    }
    for idle in ["-1", "61"] {
        let text = format!("return {{ power = {{ idle = {idle} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: power.idle: "), "{err}");
        let outside = format!("idle {idle} is outside 0 to 60");
        assert!(err.contains(&outside), "{err}");
    }
}

/// The scheme's alert unless it names another of the scheme's colours or
/// one of its own.
#[test]
fn the_colour_past_100_takes_a_role_or_a_colour_of_its_own() {
    let color = |text: &str| {
        let text = format!("return {{ sound = {{ amplified_color = {text:?} }} }}");
        settings(&text).map(|c| c.sound.amplified_color)
    };
    assert_eq!(color("scheme"), Ok(Paint::Scheme));
    assert_eq!(color("bad"), Ok(Paint::Role(Role::Bad)));
    let own = Paint::Own(Rgba::from_hex(0xfd4663, 1.0));
    assert_eq!(color("#fd4663"), Ok(own));
    let err = color("loud").unwrap_err();
    assert!(
        err.starts_with("config.luau: sound.amplified_color: "),
        "{err}"
    );
}

/// The scheme's outline unless it names another of the scheme's colours
/// or one of its own, with an opacity of its own too.
#[test]
fn a_border_colour_is_the_scheme_s_outline_a_role_or_its_own() {
    let color = |text: &str| {
        settings(&format!("return {{ border_color = {text:?} }}")).map(|c| c.border_color)
    };
    assert_eq!(color("scheme"), Ok(Paint::Scheme));
    assert_eq!(color("accent"), Ok(Paint::Role(Role::Accent)));
    let own = Rgba {
        r: 0xff,
        g: 0xc4,
        b: 0x0b,
        a: 0x80,
    };
    assert_eq!(color("#ffc40b80"), Ok(Paint::Own(own)));
    let err = color("gold").unwrap_err();
    assert!(err.starts_with("config.luau: border_color: "), "{err}");
}

/// In degrees from straight down the monitor, whose y runs down, 90 to the
/// right, as far as its distance.
#[test]
fn a_shadow_s_direction_turns_its_offset() {
    let offset = |direction: &str| {
        let text = format!("return {{ shadow = {{ direction = {direction}, distance = 4 }} }}");
        let o = settings(&text).unwrap().shadow.offset();
        let near = |v: f32| (v * 1000.0).round() / 1000.0;
        (near(o.x), near(o.y))
    };
    assert_eq!(offset("0"), (0.0, 4.0));
    assert_eq!(offset("90"), (4.0, 0.0));
    assert_eq!(offset("180"), (0.0, -4.0));
    assert_eq!(offset("-90"), (-4.0, 0.0));
}

/// Half its softness on every side, and as far again as it falls that
/// way, in whole pixels, and nowhere at a strength too faint to show.
#[test]
fn a_shadow_reaches_half_its_softness_and_as_far_as_it_falls() {
    let shadow = Config::default().shadow;
    let reach = |x: f32, y: f32| shadow.reach(renderer::Point::new(x, y));
    assert_eq!(
        [reach(0.0, 1.0), reach(0.0, -1.0), reach(1.0, 0.0)],
        [11, 7, 7]
    );
    let askew = Shadow {
        direction: 45.0,
        softness: 5.0,
        ..shadow
    };
    // 2.5 and 4 × cos 45°, up to a whole pixel.
    assert_eq!(askew.reach(renderer::Point::new(1.0, 0.0)), 6);
    let faint = Shadow {
        strength: 0.001,
        ..shadow
    };
    assert!(!faint.casts());
    assert_eq!(faint.reach(renderer::Point::new(0.0, 1.0)), 0);
}

/// At the shipped settings, a box at the top right 5 down from the top
/// gets 5 above it, 11 below and 7 to its left, and none on the right,
/// where it lies against the edge; one at the top left further in gets
/// all of it. A margin below 0 leaves none. Anchored to neither side, and
/// thrown to the right, the larger of the two on both.
#[test]
fn a_band_toward_an_anchored_edge_stays_within_its_margin() {
    use engine::Anchor;
    let shadow = Config::default().shadow;
    let (top_left, top_right) = (Anchor::TOP | Anchor::LEFT, Anchor::TOP | Anchor::RIGHT);
    assert_eq!(shadow.band(top_right, (5, 0, 0, 0)), (5, 0, 11, 7));
    assert_eq!(shadow.band(top_left, (44, 0, 0, 300)), (7, 7, 11, 7));
    assert_eq!(shadow.band(top_left, (-3, 0, 0, 2)), (0, 7, 11, 2));
    let thrown = Shadow {
        direction: 90.0,
        ..shadow
    };
    assert_eq!(thrown.band(Anchor::TOP, (0, 0, 0, 0)), (0, 11, 7, 11));
    let none = Shadow {
        strength: 0.0,
        ..shadow
    };
    assert_eq!(none.band(top_left, (44, 0, 0, 300)), (0, 0, 0, 0));
}

#[test]
fn a_shadow_past_its_range_is_an_error() {
    let ranges = [
        ("strength", ["0", "1"], ["-0.1", "1.1"], "0 to 1"),
        ("softness", ["0", "32"], ["-1", "33"], "0 to 32"),
        ("direction", ["-180", "180"], ["-181", "181"], "-180 to 180"),
        ("distance", ["0", "16"], ["-0.5", "16.5"], "0 to 16"),
    ];
    for (name, inside, outside, range) in ranges {
        let read = |value: &str| settings(&format!("return {{ shadow = {{ {name} = {value} }} }}"));
        for value in inside {
            assert!(read(value).is_ok(), "{name} {value}");
        }
        for value in outside {
            let err = read(value).unwrap_err();
            assert!(
                err.starts_with(&format!("config.luau: shadow.{name}: ")),
                "{err}"
            );
            assert!(err.contains(&format!("is outside {range}")), "{err}");
        }
    }
}

#[test]
fn a_glow_past_its_range_is_an_error_naming_it() {
    let ranges = [
        ("width", ["0", "32"], ["-1", "33"], "0 to 32"),
        ("strength", ["0", "1"], ["-0.1", "1.1"], "0 to 1"),
    ];
    for (name, inside, outside, range) in ranges {
        let read = |value: &str| {
            settings(&format!(
                "return {{ border_glow = {{ {name} = {value} }} }}"
            ))
        };
        for value in inside {
            assert!(read(value).is_ok(), "{name} {value}");
        }
        for value in outside {
            let err = read(value).unwrap_err();
            assert!(
                err.starts_with(&format!("config.luau: border_glow.{name}: ")),
                "{err}"
            );
            assert!(err.contains(&format!("is outside {range}")), "{err}");
        }
    }
}

#[test]
fn a_gradient_s_angle_past_180_is_an_error_naming_it() {
    let read = |value: &str| {
        settings(&format!(
            "return {{ border_gradient = {{ angle = {value} }} }}"
        ))
    };
    for value in ["-180", "180"] {
        assert!(read(value).is_ok(), "{value}");
    }
    for value in ["-181", "181"] {
        let err = read(value).unwrap_err();
        assert!(
            err.starts_with("config.luau: border_gradient.angle: "),
            "{err}"
        );
        assert!(err.contains("is outside -180 to 180"), "{err}");
    }
}

#[test]
fn a_pulse_shorter_than_a_fifth_of_a_second_is_an_error_naming_it() {
    let ranges = [
        ("duration", ["0.2", "5"], ["0.1", "5.5"], "0.2 to 5"),
        ("width", ["0", "32"], ["-1", "33"], "0 to 32"),
    ];
    for (name, inside, outside, range) in ranges {
        let read = |value: &str| {
            settings(&format!(
                "return {{ border_pulse = {{ {name} = {value} }} }}"
            ))
        };
        for value in inside {
            assert!(read(value).is_ok(), "{name} {value}");
        }
        for value in outside {
            let err = read(value).unwrap_err();
            assert!(
                err.starts_with(&format!("config.luau: border_pulse.{name}: ")),
                "{err}"
            );
            assert!(err.contains(&format!("is outside {range}")), "{err}");
        }
    }
}

#[test]
fn a_count_of_five_lights_is_an_error_naming_it() {
    let ranges = [
        ("count", ["0", "4"], ["-1", "5"], "0 to 4"),
        ("length", ["20", "600"], ["19", "601"], "20 to 600"),
        ("speed", ["50", "3000"], ["49", "3001"], "50 to 3000"),
        ("width", ["0", "8"], ["-1", "8.5"], "0 to 8"),
        ("glow", ["0", "32"], ["-1", "33"], "0 to 32"),
        ("fps", ["10", "160"], ["9", "161"], "10 to 160"),
    ];
    let read = |name: &str, value: &str| {
        settings(&format!(
            "return {{ border_light = {{ {name} = {value} }} }}"
        ))
    };
    for (name, inside, outside, range) in ranges {
        for value in inside {
            assert!(read(name, value).is_ok(), "{name} {value}");
        }
        for value in outside {
            let err = read(name, value).unwrap_err();
            assert!(
                err.starts_with(&format!("config.luau: border_light.{name}: ")),
                "{err}"
            );
            assert!(err.contains(&format!("is outside {range}")), "{err}");
        }
    }
    let err = read("count", "1.5").unwrap_err();
    assert!(
        err.starts_with("config.luau: border_light.count: "),
        "{err}"
    );
    assert!(err.contains("is not a whole number"), "{err}");
}

/// A file from before the pulse and the lights names neither, and keeps
/// no room round its line for them; one that sets a part of either leaves
/// the rest as shipped.
#[test]
fn a_settings_file_without_a_pulse_or_a_light_draws_neither() {
    let c = settings("return { border = 2 }").unwrap();
    assert!(!c.border_pulse.on() && c.border_light.lights() == 0);
    assert_eq!(c.line_reach(), 0);
    let c = settings("return { border = 2, border_pulse = { urgent = true } }").unwrap();
    assert!(c.border_pulse.on() && !c.border_pulse.notification);
    assert_eq!(c.border_pulse.duration, 1.2);
    assert_eq!(c.line_reach(), 12, "the pulse's glow at its widest");
    let c = settings("return { border = 2, border_pulse = { width = 20 } }").unwrap();
    assert_eq!(c.line_reach(), 0, "a pulse that nothing starts");
    let c = settings("return { border = 2, border_light = { count = 2 } }").unwrap();
    assert_eq!(c.border_light.lights(), 2);
    assert_eq!(c.border_light.stroke(c.border), 2.0, "the line's own width");
    assert_eq!(c.line_reach(), 8, "the lights' glow");
    let c = settings("return { border = 2, border_light = { count = 1, width = 7, glow = 0.5 } }")
        .unwrap();
    assert_eq!(c.border_light.stroke(c.border), 7.0);
    assert_eq!(
        c.line_reach(),
        3,
        "half of what it is wider by, and its glow"
    );
}

/// A file from before the glow and the gradient names neither, and one
/// that sets a part of either leaves the rest as shipped.
#[test]
fn a_settings_file_without_a_glow_or_a_gradient_draws_neither() {
    let c = settings("return { border = 2 }").unwrap();
    assert!(!c.border_glow.shows() && !c.border_gradient.on);
    assert_eq!(c.border_glow.reach(), 0);
    let c = settings("return { border_glow = { width = 9.5 } }").unwrap();
    let glow = BorderGlow {
        width: 9.5,
        strength: 0.6,
        color: Paint::Scheme,
    };
    assert_eq!(c.border_glow, glow);
    assert!(glow.shows());
    assert_eq!(glow.reach(), 10);
    let c = settings("return { border_glow = { width = 10, strength = 0 } }").unwrap();
    assert!(!c.border_glow.shows());
    assert_eq!(c.border_glow.reach(), 0);
    let c = settings("return { border_gradient = { on = true } }").unwrap();
    let gradient = BorderGradient {
        on: true,
        to: Paint::Role(Role::Alert),
        angle: 30.0,
    };
    assert_eq!(c.border_gradient, gradient);
}

#[test]
fn a_glow_s_and_a_gradient_s_colours_read_as_the_border_s_does() {
    let text = r##"return { border_glow = { color = "accent" },
        border_gradient = { to = "#ffc40b" } }"##;
    let c = settings(text).unwrap();
    assert_eq!(c.border_glow.color, Paint::Role(Role::Accent));
    let gold = Rgba::from_hex(0xffc40b, 1.0);
    assert_eq!(c.border_gradient.to, Paint::Own(gold));
    for (table, name) in [("border_glow", "color"), ("border_gradient", "to")] {
        let err = settings(&format!(r#"return {{ {table} = {{ {name} = "plaid" }} }}"#));
        let err = err.unwrap_err();
        assert!(
            err.starts_with(&format!("config.luau: {table}.{name}: ")),
            "{err}"
        );
    }
}

#[test]
fn every_outside_5_to_720_is_an_error_naming_it() {
    for every in ["4", "721"] {
        let err = settings(&format!("return {{ updates = {{ every = {every} }} }}")).unwrap_err();
        assert!(err.starts_with("config.luau: updates.every: "), "{err}");
        assert!(err.contains("outside 5 to 720"), "{err}");
    }
    let text = "return { updates = { every = 90 } }";
    assert_eq!(settings(text).unwrap().updates.every, 90.0);
}

/// Each at the ends of its range and just past them; the terminal's size
/// and lines are whole pixels and lines.
#[test]
fn the_terminal_s_numbers_outside_their_ranges_are_errors_naming_them() {
    let read = |path: &str, value: &str| {
        let set = match path.split_once('.') {
            Some((table, key)) => format!("{table} = {{ {key} = {value} }}"),
            None => format!("{path} = {value}"),
        };
        settings(&format!(
            "return {{ updates = {{ terminal = {{ {set} }} }} }}"
        ))
    };
    for (path, inside, outside, range) in [
        ("font.size", [7.0, 18.0], ["6.5", "18.5"], "7 to 18"),
        ("opacity", [0.0, 100.0], ["-1", "101"], "0 to 100"),
        ("width", [300.0, 1000.0], ["299", "1001"], "300 to 1000"),
        ("height", [200.0, 800.0], ["199", "801"], "200 to 800"),
        ("lines", [50.0, 5000.0], ["49", "5001"], "50 to 5000"),
    ] {
        for value in inside {
            let t = read(path, &value.to_string()).unwrap().updates.terminal;
            let got = match path {
                "font.size" => t.font.size,
                "opacity" => t.opacity,
                "width" => t.width,
                "height" => t.height,
                _ => t.lines,
            };
            assert_eq!(got, value, "{path}");
        }
        let key = path.rsplit('.').next().unwrap();
        for value in outside {
            let err = read(path, value).unwrap_err();
            let at = format!("config.luau: updates.terminal.{path}: ");
            assert!(err.starts_with(&at), "{err}");
            assert!(
                err.contains(&format!("{key} {value} is outside {range}")),
                "{err}"
            );
        }
    }
    let text =
        "return { updates = { terminal = { width = 640.4, height = 479.6, lines = 99.5 } } }";
    let t = settings(text).unwrap().updates.terminal;
    assert_eq!((t.width, t.height, t.lines), (640.0, 480.0, 100.0));
}

#[test]
fn the_update_s_run_and_end_and_the_terminal_s_size_take_their_constants() {
    let runs = [UpdateRun::Panel, UpdateRun::Terminal];
    assert_eq!(UPDATE_RUN.len(), runs.len());
    for ((constant, _), run) in UPDATE_RUN.into_iter().zip(runs) {
        let text =
            format!("return {{ updates = {{ update = {{ run = UpdateRun.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().updates.update.run, run);
    }
    let ends = [UpdateEnd::Stay, UpdateEnd::Back, UpdateEnd::Close];
    assert_eq!(UPDATE_END.len(), ends.len());
    for ((constant, _), ended) in UPDATE_END.into_iter().zip(ends) {
        let text =
            format!("return {{ updates = {{ update = {{ ended = UpdateEnd.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().updates.update.ended, ended);
    }
    let sizes = [TerminalSize::Panel, TerminalSize::Own];
    assert_eq!(TERMINAL_SIZE.len(), sizes.len());
    for ((constant, _), size) in TERMINAL_SIZE.into_iter().zip(sizes) {
        let text =
            format!("return {{ updates = {{ terminal = {{ size = TerminalSize.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().updates.terminal.size, size);
    }
}

/// Setting `rest` of the normal NZXT mode's preset by its old name,
/// `balanced`, as Luau, and the error it is, which names the setting by
/// its new one.
fn nzxt_error(rest: &str, setting: &str) -> String {
    let text = format!("return {{ nzxt = {{ balanced = {{ {rest} }} }} }}");
    let err = settings(&text).unwrap_err();
    let named = format!("config.luau: nzxt.normal.{setting}: ");
    assert!(err.starts_with(&named), "{err}");
    err
}

#[test]
fn a_curve_with_falling_temperatures_is_an_error() {
    let rising = "pump = { source = Source.Cpu, liquid = { {20, 40}, {40, 60} }, cpu = { {30, 40}, {90, 100} } }";
    let text = format!("return {{ nzxt = {{ balanced = {{ {rising} }} }} }}");
    let pump = settings(&text).unwrap().nzxt.normal.pump;
    assert_eq!(pump.source, NzxtSource::Cpu);
    assert_eq!(pump.running(), [(30.0, 40.0), (90.0, 100.0)]);
    let falling = "fan = { source = Source.Liquid, liquid = { {20, 40}, {40, 60}, {35, 80} }, cpu = { {30, 40}, {90, 100} } }";
    let err = nzxt_error(falling, "fan.liquid");
    assert!(
        err.contains("liquid's temperatures don't rise at its point 3, 35 °C"),
        "{err}"
    );
    let twice = "fan = { source = Source.Liquid, liquid = { {20, 40}, {40, 60} }, cpu = { {30, 40}, {30, 100} } }";
    let err = nzxt_error(twice, "fan.cpu");
    assert!(
        err.contains("cpu's temperatures don't rise at its point 2"),
        "{err}"
    );
}

/// 20 to 59 °C on the liquid, where the Kraken runs at full from 59, and
/// 20 to 100 °C on the CPU; 0 to 100 % but for the pump, which never
/// runs under 20 %; and 2 to 8 points.
#[test]
fn a_curve_outside_its_source_s_range_is_an_error() {
    let curves = |liquid: &str, cpu: &str| {
        format!("fan = {{ source = Source.Liquid, liquid = {{ {liquid} }}, cpu = {{ {cpu} }} }}")
    };
    let err = nzxt_error(
        &curves("{20, 40}, {65, 100}", "{30, 40}, {90, 100}"),
        "fan.liquid",
    );
    assert!(
        err.contains("point 2 is at 65 °C, not within 20 to 59"),
        "{err}"
    );
    let err = nzxt_error(
        &curves("{20, 40}, {55, 100}", "{10, 40}, {90, 100}"),
        "fan.cpu",
    );
    assert!(
        err.contains("point 1 is at 10 °C, not within 20 to 100"),
        "{err}"
    );
    let err = nzxt_error(
        &curves("{20, 40}, {55, 120}", "{30, 40}, {90, 100}"),
        "fan.liquid",
    );
    assert!(err.contains("sets 120 %, not within 0 to 100"), "{err}");
    let err = nzxt_error(&curves("{20, 40}", "{30, 40}, {90, 100}"), "fan.liquid");
    assert!(err.contains("liquid has 1 points, not 2 to 8"), "{err}");
    let nine = (0..9)
        .map(|k| format!("{{{}, 50}}", 20 + 4 * k))
        .collect::<Vec<_>>()
        .join(", ");
    let err = nzxt_error(&curves("{20, 40}, {55, 100}", &nine), "fan.cpu");
    assert!(err.contains("cpu has 9 points, not 2 to 8"), "{err}");
    let low = "pump = { source = Source.Liquid, liquid = { {20, 10}, {55, 100} }, cpu = { {30, 40}, {90, 100} } }";
    let err = nzxt_error(low, "pump");
    assert!(
        err.contains("liquid's point 1 runs the pump under 20 %"),
        "{err}"
    );
}

/// As many as the effect takes; an effect that takes none keeps them
/// for the next.
#[test]
fn an_effect_given_too_many_colours_is_an_error() {
    let lighting = |effect: &str, colors: &str| {
        format!(
            "lighting = {{ effect = Lighting.{effect}, colors = {{ {colors} }}, speed = Speed.Normal }}"
        )
    };
    let two = r##""#e0362c", "#ff9f1c""##;
    let err = nzxt_error(&lighting("Fixed", two), "lighting");
    assert!(err.contains("fixed takes 1 colour at most, not 2"), "{err}");
    let text = format!(
        "return {{ nzxt = {{ balanced = {{ {} }} }} }}",
        lighting("Wave", two)
    );
    assert_eq!(
        settings(&text).unwrap().nzxt.normal.lighting.colors.len(),
        2
    );
    let text = format!(
        "return {{ nzxt = {{ balanced = {{ {} }} }} }}",
        lighting("Rainbow", two)
    );
    let rainbow = settings(&text).unwrap().nzxt.normal.lighting;
    assert_eq!(
        (rainbow.effect, rainbow.colors.len()),
        (NzxtEffect::Rainbow, 2)
    );
    let nine = [r##""#112233""##; 9].join(", ");
    let err = nzxt_error(&lighting("Wave", &nine), "lighting.colors");
    assert!(err.contains("colors has 9 colours, not 1 to 8"), "{err}");
    let err = nzxt_error(&lighting("Fixed", ""), "lighting.colors");
    assert!(err.contains("colors has 0 colours, not 1 to 8"), "{err}");
}

/// Each constant of the NZXT presets reads as its value, and the
/// numbers outside their ranges are errors naming them.
#[test]
fn the_nzxt_settings_read_their_constants_and_ranges() {
    let sources = [NzxtSource::Liquid, NzxtSource::Cpu];
    for ((constant, _), source) in SOURCE.into_iter().zip(sources) {
        let text = format!(
            "return {{ nzxt = {{ performance = {{ fan = {{ source = Source.{constant} }} }} }} }}"
        );
        assert_eq!(settings(&text).unwrap().nzxt.full.fan.source, source);
    }
    assert_eq!(TURN.len(), NzxtTurn::ALL.len());
    for ((constant, value), turn) in TURN.into_iter().zip(NzxtTurn::ALL) {
        assert_eq!(turn.value(), value);
        let text = format!("return {{ nzxt = {{ orientation = Turn.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().nzxt.orientation, turn);
    }
    let quarters = NzxtTurn::ALL.map(NzxtTurn::quarters);
    assert_eq!(quarters, [0, 1, 2, 3], "clockwise");
    let shows = [NzxtShows::Liquid, NzxtShows::Black, NzxtShows::Picture];
    assert_eq!(SCREEN.len(), shows.len());
    for ((constant, _), show) in SCREEN.into_iter().zip(shows) {
        let text = format!(
            "return {{ nzxt = {{ performance = {{ screen = {{ show = Screen.{constant} }} }} }} }}"
        );
        assert_eq!(settings(&text).unwrap().nzxt.full.screen.show, show);
    }
    assert_eq!(LIGHTING.len(), NzxtEffect::ALL.len());
    for ((constant, value), effect) in LIGHTING.into_iter().zip(NzxtEffect::ALL) {
        assert_eq!(effect.value(), value);
        let text = format!(
            "return {{ nzxt = {{ performance = {{ lighting = {{ effect = Lighting.{constant}, colors = {{ \"#ffffff\" }} }} }} }} }}"
        );
        assert_eq!(settings(&text).unwrap().nzxt.full.lighting.effect, effect);
    }
    assert_eq!(SPEED.len(), NzxtSpeed::ALL.len());
    for ((constant, value), speed) in SPEED.into_iter().zip(NzxtSpeed::ALL) {
        assert_eq!(speed.value(), value);
        let text = format!(
            "return {{ nzxt = {{ performance = {{ lighting = {{ speed = Speed.{constant} }} }} }} }}"
        );
        assert_eq!(settings(&text).unwrap().nzxt.full.lighting.speed, speed);
    }
    for (text, setting) in [
        ("return { nzxt = { sample = 0.2 } }", "nzxt.sample"),
        (
            "return { nzxt = { orientation = 270 } }",
            "nzxt.orientation",
        ),
        (
            "return { nzxt = { power_saver = { screen = { brightness = 120 } } } }",
            "nzxt.quiet.screen.brightness",
        ),
    ] {
        let err = settings(text).unwrap_err();
        assert!(
            err.starts_with(&format!("config.luau: {setting}: ")),
            "{err}"
        );
    }
}

/// Files in the order written, each as it is written, which a preset's
/// screen names in the same words.
#[test]
fn nzxt_pictures_is_a_list_of_files() {
    let text = r#"return { nzxt = {
        pictures = { "~/Pictures/b.gif", "walls/a.png" },
        balanced = { screen = { show = Screen.Picture, picture = "walls/a.png" } },
    } }"#;
    let nzxt = settings(text).unwrap().nzxt;
    assert_eq!(nzxt.pictures, ["~/Pictures/b.gif", "walls/a.png"]);
    assert_eq!(nzxt.normal.screen.picture, nzxt.pictures[1]);
    let err = settings(r#"return { nzxt = { pictures = "~/Pictures" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: nzxt.pictures: "), "{err}");
}

/// The settings' window shows a cell for every one, and keeps to a page.
#[test]
fn a_list_of_more_than_64_pictures_is_refused() {
    let list = |n: usize| {
        let files: Vec<String> = (0..n).map(|i| format!("\"{i}.png\"")).collect();
        format!(
            "return {{ nzxt = {{ pictures = {{ {} }} }} }}",
            files.join(", ")
        )
    };
    assert_eq!(
        settings(&list(MOST_PICTURES)).unwrap().nzxt.pictures.len(),
        64
    );
    let err = settings(&list(MOST_PICTURES + 1)).unwrap_err();
    assert!(err.starts_with("config.luau: nzxt.pictures: "), "{err}");
    assert!(err.contains("pictures has 65 files, more than 64"), "{err}");
}

#[test]
fn a_palette_of_more_than_12_or_of_no_colour_is_an_error() {
    let text = r##"return { theme = { palette = { "#112233", "#445566ff" } } }"##;
    let palette = settings(text).unwrap().theme.palette;
    let want = [Rgba::from_hex(0x112233, 1.0), Rgba::from_hex(0x445566, 1.0)];
    assert_eq!(palette, Palette::Every(want.to_vec()));
    let thirteen = vec![r##""#112233""##; 13].join(", ");
    let err = settings(&format!(
        "return {{ theme = {{ palette = {{ {thirteen} }} }} }}"
    ))
    .unwrap_err();
    assert!(err.starts_with("config.luau: theme.palette: "), "{err}");
    assert!(err.contains("13 colours, more than 12"), "{err}");
    let err = settings(r#"return { theme = { palette = { "lilac" } } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: theme.palette"), "{err}");
    assert!(err.contains("\"lilac\" is neither #rrggbb"), "{err}");
}

/// A list for each scheme offers a scheme its own colours alone. One list,
/// as tonish kept the colours up to 0.17, is every scheme's, until the
/// window's changes name a scheme, whose lists then stand in its place;
/// over lists by name, the window's go over their own scheme's alone.
#[test]
fn a_palette_reads_as_a_list_for_each_scheme_or_as_one_list() {
    let [red, green, blue] = [0xd9665a, 0x8fbf7f, 0x112233].map(|c| Rgba::from_hex(c, 1.0));
    let each = r##"return { theme = { palette = {
        Nord = { "#d9665a", "#8fbf7f" }, ["Rosé Pine"] = {} } } }"##;
    let palette = settings(each).unwrap().theme.palette;
    let want = [
        ("Nord".to_owned(), vec![red, green]),
        ("Rosé Pine".to_owned(), vec![]),
    ];
    assert_eq!(palette, Palette::Each(want.into()));
    assert_eq!(palette.of("Nord"), [red, green]);
    assert_eq!(palette.of("Rosé Pine"), []);
    assert_eq!(palette.of("Tonish"), [], "a scheme the file leaves out");
    let one = r##"return { theme = { palette = { "#d9665a" } } }"##;
    let palette = settings(one).unwrap().theme.palette;
    assert_eq!(palette, Palette::Every(vec![red]));
    assert_eq!(
        (palette.of("Nord"), palette.of("Tonish")),
        (&[red][..], &[red][..])
    );
    let kept = r##"return { theme = { palette = { Tonish = { "#112233" } } } }"##;
    let palette = over(one, Some(kept)).theme.palette;
    assert_eq!(
        palette,
        Palette::Each([("Tonish".to_owned(), vec![blue])].into())
    );
    let palette = over(each, Some(kept)).theme.palette;
    assert_eq!(palette.of("Nord"), [red, green]);
    assert_eq!(palette.of("Tonish"), [blue]);
    let again = r##"return { theme = { palette = { Nord = { "#112233" } } } }"##;
    assert_eq!(over(each, Some(again)).theme.palette.of("Nord"), [blue]);
    let thirteen = vec![r##""#112233""##; 13].join(", ");
    let err = settings(&format!(
        "return {{ theme = {{ palette = {{ Nord = {{ {thirteen} }} }} }} }}"
    ))
    .unwrap_err();
    assert!(err.starts_with("config.luau: theme.palette: "), "{err}");
    assert!(err.contains("13 colours, more than 12"), "{err}");
    for neither in [
        r##"{ Nord = "#112233" }"##,
        r##""#112233""##,
        "{ Nord = { 3 } }",
    ] {
        let text = format!("return {{ theme = {{ palette = {neither} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: theme.palette"), "{err}");
        let both = "a list of colours for each scheme by its name";
        assert!(
            err.contains(both) && err.contains("or one list"),
            "{neither}: {err}"
        );
    }
}

/// An old file without them, or one that sets a few, leaves every other
/// colour of both sides to the scheme.
#[test]
fn the_overrides_follow_the_scheme_until_set() {
    let old = settings("return {}").unwrap().theme.overrides;
    for role in Role::ALL {
        assert_eq!(old.dark.get(role), Paint::Scheme, "{role:?}");
        assert_eq!(old.light.get(role), Paint::Scheme, "{role:?}");
    }
    let text = r##"return { theme = { overrides = { dark = { surface = "#000000" } } } }"##;
    let overrides = settings(text).unwrap().theme.overrides;
    for role in Role::ALL {
        let want = match role {
            Role::Surface => Paint::Own(Rgba::from_hex(0x000000, 1.0)),
            _ => Paint::Scheme,
        };
        assert_eq!(overrides.dark.get(role), want, "{role:?}");
        assert_eq!(overrides.light.get(role), Paint::Scheme, "{role:?}");
    }
}

/// Each side's colours take what every paint setting takes, under the
/// words of the scheme's colours alone, and an error names the setting.
#[test]
fn an_override_takes_scheme_a_role_or_a_colour_and_refuses_the_rest() {
    let side = |light: &str| {
        let text = format!("return {{ theme = {{ overrides = {{ light = {{ {light} }} }} }} }}");
        settings(&text).map(|c| c.theme.overrides.light)
    };
    let set = side(r##"accent = "scheme", outline = "second", surface = "#112233""##).unwrap();
    assert_eq!(set.get(Role::Accent), Paint::Scheme);
    assert_eq!(set.get(Role::Outline), Paint::Role(Role::Second));
    assert_eq!(
        set.get(Role::Surface),
        Paint::Own(Rgba::from_hex(0x112233, 1.0))
    );
    let err = side(r#"outline = "lilac""#).unwrap_err();
    assert!(
        err.starts_with("config.luau: theme.overrides.light.outline: "),
        "{err}"
    );
    assert!(err.contains(r#"none of "scheme", "accent""#), "{err}");
    let err = side(r##"background = "#000000""##).unwrap_err();
    assert!(
        err.starts_with("config.luau: theme.overrides.light"),
        "{err}"
    );
    assert!(err.contains("background"), "{err}");
}

#[test]
fn the_room_is_one_of_its_constants() {
    let rooms = [LauncherRoom::Over, LauncherRoom::Rest, LauncherRoom::Part];
    assert_eq!(ROOM.len(), rooms.len());
    for ((constant, _), room) in ROOM.into_iter().zip(rooms) {
        let text = format!("return {{ launcher = {{ room = Room.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.room, room);
    }
    let err = settings("return { launcher = { room = Room.All } }").unwrap_err();
    assert!(
        err.contains("Room has no All, only Over, Rest, Part"),
        "{err}"
    );
    let err = settings(r#"return { launcher = { room = "all" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: launcher.room: "), "{err}");
    assert!(err.contains("`over`, `rest`, `part`"), "{err}");
}

#[test]
fn every_window_list_has_a_constant() {
    let lists = [
        WindowList::Mixed,
        WindowList::Grouped,
        WindowList::Under,
        WindowList::Sign,
    ];
    assert_eq!(WINDOW_LIST.len(), lists.len());
    for ((constant, _), list) in WINDOW_LIST.into_iter().zip(lists) {
        let text =
            format!("return {{ launcher = {{ windows = {{ list = WindowList.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.windows.list, list);
    }
    let err = settings(r#"return { launcher = { windows = { list = "all" } } }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: launcher.windows.list: "),
        "{err}"
    );
}

#[test]
fn every_window_mark_and_first_line_has_a_constant() {
    let marks = [WindowMark::Workspace, WindowMark::Badge, WindowMark::Both];
    assert_eq!(WINDOW_MARK.len(), marks.len());
    for ((constant, _), mark) in WINDOW_MARK.into_iter().zip(marks) {
        let text =
            format!("return {{ launcher = {{ windows = {{ mark = WindowMark.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.windows.mark, mark);
    }
    let lines = [WindowLine::Title, WindowLine::App];
    assert_eq!(WINDOW_LINE.len(), lines.len());
    for ((constant, _), line) in WINDOW_LINE.into_iter().zip(lines) {
        let text =
            format!("return {{ launcher = {{ windows = {{ line = WindowLine.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.windows.line, line);
    }
}

#[test]
fn every_way_a_sum_shows_has_a_constant() {
    let shows = [SumShow::Row, SumShow::Large, SumShow::Field];
    assert_eq!(SUM_SHOW.len(), shows.len());
    for ((constant, _), show) in SUM_SHOW.into_iter().zip(shows) {
        let text = format!("return {{ launcher = {{ sums = {{ show = SumShow.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.sums.show, show);
    }
}

#[test]
fn every_decimal_mark_has_a_constant() {
    let marks = [Decimals::Typed, Decimals::Comma, Decimals::Point];
    assert_eq!(DECIMALS.len(), marks.len());
    for ((constant, _), mark) in DECIMALS.into_iter().zip(marks) {
        let text =
            format!("return {{ launcher = {{ sums = {{ decimals = Decimals.{constant} }} }} }}");
        assert_eq!(settings(&text).unwrap().launcher.sums.decimals, mark);
    }
}

#[test]
fn the_game_mode_s_hold_is_one_of_its_constants() {
    let holds = [
        None,
        Some(PowerMode::PowerSaver),
        Some(PowerMode::Performance),
    ];
    assert_eq!(HOLD.len(), holds.len());
    for ((constant, _), hold) in HOLD.into_iter().zip(holds) {
        let text = format!("return {{ gamemode = {{ power = Hold.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().gamemode.power, hold);
    }
    // power-profiles-daemon holds no balanced, which reads as a preset's.
    let err = settings(r#"return { gamemode = { power = "balanced" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: gamemode.power: "), "{err}");
    assert!(err.contains("holds no balanced"), "{err}");
}

/// In the game mode's choice and in each power mode's alike, by the name
/// the settings window writes and the title the panel shows.
#[test]
fn every_nzxt_mode_has_a_constant() {
    assert_eq!(NZXT_MODE.len(), NzxtMode::ALL.len());
    for ((constant, value), mode) in NZXT_MODE.into_iter().zip(NzxtMode::ALL) {
        assert_eq!((mode.title(), mode.name()), (constant, value));
        assert_eq!(NzxtMode::from_name(value), Some(mode));
        let text = format!(
            "return {{ gamemode = {{ nzxt = NzxtMode.{constant} }}, \
             powermode = {{ nzxt = {{ performance = NzxtMode.{constant} }} }} }}"
        );
        let config = settings(&text).unwrap();
        assert_eq!(config.gamemode.nzxt, mode, "{constant}");
        assert_eq!(config.powermode.nzxt.performance, mode, "{constant}");
    }
}

/// `Preset`'s constants and their words, which a file written before the
/// NZXT modes had names of their own gives `gamemode.nzxt`, from the
/// user's file and from the settings window's alike, read as the NZXT mode
/// in their power mode's place.
#[test]
fn gamemode_nzxt_reads_the_old_preset_names() {
    let modes = [NzxtMode::Quiet, NzxtMode::Normal, NzxtMode::Full];
    assert_eq!(PRESET.len(), modes.len());
    for ((constant, value), mode) in PRESET.into_iter().zip(modes) {
        let text = format!("return {{ gamemode = {{ nzxt = Preset.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().gamemode.nzxt, mode, "{constant}");
        let words = format!(r#"return {{ gamemode = {{ nzxt = "{value}" }} }}"#);
        assert_eq!(over("return {}", Some(&words)).gamemode.nzxt, mode);
    }
}

/// In each power mode's choice and in the game mode's, by its constants,
/// so that the old words, which still read, aren't taught anew.
#[test]
fn a_wrong_nzxt_mode_is_named_with_the_three() {
    let three = "\"loud\" is no NZXT mode: use NzxtMode.Quiet, NzxtMode.Normal or NzxtMode.Full";
    for (text, setting) in [
        (
            r#"return { powermode = { nzxt = { balanced = "loud" } } }"#,
            "powermode.nzxt.balanced",
        ),
        (
            r#"return { gamemode = { nzxt = "loud" } }"#,
            "gamemode.nzxt",
        ),
    ] {
        let err = settings(text).unwrap_err();
        assert!(
            err.starts_with(&format!("config.luau: {setting}: ")),
            "{err}"
        );
        assert!(err.contains(three), "{err}");
    }
}

/// Each power mode runs the NZXT mode in its own place, so that a file
/// written for an older tonish runs as it did, unless a file names
/// another; one named leaves the others as shipped. The thread starts
/// with the same, before the shell gives it the settings.
#[test]
fn powermode_nzxt_defaults_to_each_modes_own() {
    assert_eq!(Config::default().powermode.nzxt, PowerModeNzxt::OWN);
    let own = PowerMode::ALL.map(|m| PowerModeNzxt::OWN.of(m));
    assert_eq!(own, NzxtMode::ALL);
    let text = "return { powermode = { nzxt = { balanced = NzxtMode.Quiet } } }";
    let nzxt = settings(text).unwrap().powermode.nzxt;
    assert_eq!(
        nzxt,
        PowerModeNzxt {
            balanced: NzxtMode::Quiet,
            ..PowerModeNzxt::OWN
        }
    );
}

/// Under the power modes' names, which the presets had before the NZXT
/// modes had names of their own, from the user's file and from the
/// settings window's alike: what they set reaches the NZXT mode in their
/// place, and the rest of it stays as shipped.
#[test]
fn old_preset_sections_are_read_as_the_nzxt_modes() {
    let shipped = Config::default().nzxt;
    for (old, mode) in [
        ("power_saver", NzxtMode::Quiet),
        ("balanced", NzxtMode::Normal),
        ("performance", NzxtMode::Full),
    ] {
        let text =
            format!("return {{ nzxt = {{ {old} = {{ fan = {{ source = Source.Cpu }} }} }} }}");
        let words =
            format!(r#"return {{ nzxt = {{ {old} = {{ fan = {{ source = "cpu" }} }} }} }}"#);
        for nzxt in [
            settings(&text).unwrap().nzxt,
            over("return {}", Some(&words)).nzxt,
        ] {
            let mut want = shipped.preset(mode).clone();
            want.fan.source = NzxtSource::Cpu;
            assert_eq!(nzxt.preset(mode), &want, "{old}");
            for other in NzxtMode::ALL.into_iter().filter(|&m| m != mode) {
                assert_eq!(nzxt.preset(other), shipped.preset(other), "{old}");
            }
        }
    }
}

/// The new section's own settings win, and the old one fills in only what
/// the new one leaves out, at every depth; a curve is one setting, which
/// the new section's keeps whole.
#[test]
fn a_file_with_both_names_has_the_new_one_win() {
    let text = "return { nzxt = {
        balanced = {
            fan = { source = Source.Liquid, cpu = { {30, 40}, {90, 100} } },
            pump = { liquid = { {20, 40}, {40, 60} } },
            screen = { brightness = 30 },
        },
        normal = {
            fan = { source = Source.Cpu },
            pump = { liquid = { {20, 50}, {30, 60}, {55, 100} } },
        },
    } }";
    let normal = settings(text).unwrap().nzxt.normal;
    assert_eq!(normal.fan.source, NzxtSource::Cpu, "the new name's");
    assert_eq!(normal.fan.cpu, [(30.0, 40.0), (90.0, 100.0)], "the old's");
    assert_eq!(
        normal.pump.liquid,
        [(20.0, 50.0), (30.0, 60.0), (55.0, 100.0)]
    );
    assert_eq!(normal.screen.brightness, 30.0);
}

#[test]
fn every_choice_of_the_game_mode_s_animations_has_a_constant() {
    let choices = [Animations::AsSet, Animations::Faster, Animations::Off];
    assert_eq!(ANIMATIONS.len(), choices.len());
    for ((constant, _), choice) in ANIMATIONS.into_iter().zip(choices) {
        let text = format!("return {{ gamemode = {{ animations = Animations.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().gamemode.animations, choice);
    }
}

#[test]
fn the_game_mode_s_speed_runs_from_1_to_4() {
    for speed in [1.0, 2.5, 4.0] {
        let text = format!("return {{ gamemode = {{ speed = {speed} }} }}");
        assert_eq!(settings(&text).unwrap().gamemode.speed, speed);
    }
    for speed in ["0.5", "4.5"] {
        let text = format!("return {{ gamemode = {{ speed = {speed} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: gamemode.speed: "), "{err}");
        let outside = format!("speed {speed} is outside 1 to 4");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn every_label_and_meter_has_a_constant() {
    let labels = [Label::Icon, Label::Text, Label::None];
    for ((constant, _), label) in LABEL.into_iter().zip(labels) {
        let text = format!("return {{ gpu = {{ label = Label.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().gpu.label, label);
    }
    let meters = [Meter::Beside, Meter::Under, Meter::Upright, Meter::None];
    for ((constant, _), meter) in METER.into_iter().zip(meters) {
        let text = format!("return {{ system = {{ meter = Meter.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().system.meter, meter);
    }
}

#[test]
fn meter_style_takes_the_meter_styles() {
    let styles = [
        MeterStyle::Slim,
        MeterStyle::Rail,
        MeterStyle::Duotone,
        MeterStyle::Broken,
        MeterStyle::Ring,
    ];
    assert_eq!(METER_STYLE.len(), styles.len());
    for ((constant, _), style) in METER_STYLE.into_iter().zip(styles) {
        let text = format!("return {{ widgets = {{ meter_style = MeterStyle.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().widgets.meter_style, style);
    }
    let err = settings("return { widgets = { meter_style = MeterStyle.Thin } }").unwrap_err();
    let named = "MeterStyle has no Thin, only Slim, Rail, Duotone, Broken, Ring";
    assert!(err.contains(named), "{err}");
    let err = settings(r#"return { widgets = { meter_style = "thin" } }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: widgets.meter_style: "),
        "{err}"
    );
    assert!(
        err.contains("`slim`, `rail`, `duotone`, `broken`, `ring`"),
        "{err}"
    );
}

#[test]
fn meter_color_takes_the_icons_words_and_rgb() {
    for color in ["accent", "text", "dimmed", "second", "alert", "#3080c0"] {
        let text = format!(r#"return {{ widgets = {{ meter_color = "{color}" }} }}"#);
        assert_eq!(settings(&text).unwrap().widgets.meter_color, color);
    }
}

/// Not the layout's words, `"icons"` and `"faint"`, which the meters have
/// no use for, nor a colour CSS writes short.
#[test]
fn a_meter_color_that_is_neither_names_it() {
    let words = r#""text", "dimmed", "accent", "second" and "alert", nor #rrggbb"#;
    for color in ["lilac", "icons", "faint", "#30c"] {
        let text = format!(r#"return {{ widgets = {{ meter_color = "{color}" }} }}"#);
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: widgets.meter_color: "),
            "{err}"
        );
        let named = format!(r#"color "{color}" is none of {words}"#);
        assert!(err.contains(&named), "{err}");
    }
}

#[test]
fn the_adapters_counted_are_a_list_of_names_that_replaces_the_shipped_one() {
    let text = "return { net = { adapters = { \"eno2\", \"containers\" } } }";
    assert_eq!(settings(text).unwrap().net.adapters, ["eno2", "containers"]);
    assert!(Config::default().net.adapters.is_empty());
}

#[test]
fn a_constant_stands_for_its_value() {
    let vertical = "return { bar = { orientation = Orientation.Vertical } }";
    assert_eq!(
        settings(vertical).unwrap().bar.orientation,
        Orientation::Vertical
    );
    for (constant, _) in ORIENTATION {
        let text = format!("return {{ bar = {{ orientation = Orientation.{constant} }} }}");
        settings(&text).unwrap();
    }
}

#[test]
fn a_misspelt_constant_is_an_error_naming_its_line() {
    let text = "local wide = true\nreturn { bar = { orientation = Orientation.Horizonal } }";
    let err = settings(text).unwrap_err();
    assert!(err.starts_with("config.luau:2: "), "{err}");
    assert!(
        err.ends_with("Orientation has no Horizonal, only Horizontal, Vertical"),
        "{err}"
    );
}

#[test]
fn the_spacer_may_be_in_a_part_as_often_as_it_likes_and_nothing_else_twice() {
    let c =
        settings(r#"return { widgets = { left = { "spacer", "clock", "spacer", "spacer" } } }"#);
    assert_eq!(c.unwrap().widgets.left.len(), 4);
    let err = settings(r#"return { widgets = { left = { "clock", "spacer", "clock" } } }"#);
    assert!(err.unwrap_err().contains("\"clock\" is there twice"));
}

#[test]
fn every_spacer_may_be_in_a_part_as_often_as_it_likes() {
    let list = SPACERS.repeat(3);
    let quoted: Vec<_> = list.iter().map(|n| format!("{n:?}")).collect();
    let text = format!(
        "return {{ widgets = {{ left = {{ {}, \"clock\" }} }} }}",
        quoted.join(", ")
    );
    let left = settings(&text).unwrap().widgets.left;
    assert_eq!(left.len(), 10);
    assert!(left[..9].iter().eq(&list), "{left:?}");
}

#[test]
fn each_spacer_has_its_own_width_from_1_to_40() {
    let widths = |c: &Config| c.spacers().map(|s| s.width);
    assert_eq!(widths(&Config::default()), [16.0, 24.0, 32.0]);
    let text =
        "return { spacer = { width = 1 }, spacer2 = { width = 7 }, spacer3 = { width = 40 } }";
    assert_eq!(widths(&settings(text).unwrap()), [1.0, 7.0, 40.0]);
    let err = settings("return { spacer2 = { width = 0 } }").unwrap_err();
    assert!(err.starts_with("config.luau: spacer2.width: "), "{err}");
    assert!(err.contains("width 0 is outside 1 to 40"), "{err}");
    let wide = settings("return { spacer3 = { width = 41 } }").unwrap();
    assert_eq!(widths(&wide), [16.0, 24.0, 40.0]);
}

/// tonish 0.10.0 took a spacer up to 400 wide, and its files keep working:
/// read as the widest, with a warning that names the setting, from where a
/// file is read once.
#[test]
fn a_spacer_wider_than_40_is_read_as_40_and_named() {
    let text = "return { spacer = { width = 120 } }";
    assert_eq!(settings(text).unwrap().spacer.width, Spacer::MOST);
    let mut set = BTreeMap::new();
    set.insert("spacer.width", 120.0);
    set.insert("spacer2.width", 40.0);
    set.insert("spacer3.width", 12.0);
    let wide = Spacer::too_wide(|path| set.get(path).copied());
    assert_eq!(wide, [("spacer.width".to_owned(), 120.0)]);
    set.insert("spacer.width", 40.0);
    assert!(Spacer::too_wide(|path| set.get(path).copied()).is_empty());
    let folder = Folder::new("config-wide-spacer");
    let path = folder.path().join("config.luau");
    fs::write(&path, text).unwrap();
    assert_eq!(read(&path).as_deref(), Ok(text));
}

#[test]
fn a_setting_left_out_takes_the_shipped_value() {
    let config = settings("return { border = 2.5, bar = { thickness = 30 } }").unwrap();
    let shipped = Config::default();
    assert_eq!((config.border, config.bar.thickness), (2.5, 30.0));
    assert_eq!(config.bar.orientation, shipped.bar.orientation);
    assert_eq!(config.panel, shipped.panel);
    assert_eq!(settings("return {}").unwrap(), shipped);
}

#[test]
fn the_settings_panel_s_changes_go_over_the_file() {
    let text = "return { bar = { thickness = 30, gap = 4 } }";
    let changes = "return { bar = { thickness = 50 } }";
    let config = evaluate(
        text,
        "=config.luau",
        &stand_in(),
        DEFAULT_PROFILE,
        Some(changes),
    )
    .unwrap();
    assert_eq!((config.bar.thickness, config.bar.gap), (50.0, 4.0));
}

/// From the user's file and from the settings' own alike, over the
/// shipped `form`: the user's `changes.luau` says `detail = "simple"`,
/// which keeps the one line it showed.
#[test]
fn the_old_detail_and_layout_are_read_as_the_form() {
    let form = |text: &str, changes: Option<&str>| over(text, changes).hover.form;
    let simple = "return { hover = { detail = \"simple\" } }";
    let detailed = "return { hover = { detail = \"detailed\" } }";
    let row = "return { hover = { layout = \"row\" } }";
    let column = "return { hover = { layout = \"column\" } }";
    assert_eq!(form(simple, None), HoverForm::Line);
    assert_eq!(form(detailed, None), HoverForm::Card);
    assert_eq!(form(row, None), HoverForm::Line);
    assert_eq!(form(column, None), HoverForm::Card);
    assert_eq!(form("return {}", Some(simple)), HoverForm::Line);
    assert_eq!(form("return {}", Some(row)), HoverForm::Line);
}

/// In one file, the new name over the old ones and `detail` over the
/// older `layout`; and the panel's old name over the user's new one, as
/// any change of the panel goes over the file.
#[test]
fn the_form_wins_over_its_old_names() {
    let form = |text: &str| settings(text).unwrap().hover.form;
    let all =
        "return { hover = { form = HoverForm.Pictures, detail = \"simple\", layout = \"row\" } }";
    assert_eq!(form(all), HoverForm::Pictures);
    let both = "return { hover = { layout = \"row\", detail = \"detailed\" } }";
    assert_eq!(form(both), HoverForm::Card);
    let pictures = "return { hover = { form = HoverForm.Pictures } }";
    let simple = "return { hover = { detail = \"simple\" } }";
    assert_eq!(over(pictures, Some(simple)).hover.form, HoverForm::Line);
}

/// By the form's constants, and by the old names' own words for them.
#[test]
fn a_form_that_is_none_of_the_three_is_an_error_naming_them() {
    let err = settings("return { hover = { form = \"grid\" } }").unwrap_err();
    assert!(err.starts_with("config.luau: hover.form: "), "{err}");
    let named = "form takes HoverForm.Line, HoverForm.Card or HoverForm.Pictures";
    assert!(err.contains(named), "{err}");
    let err = settings("return { hover = { detail = \"grid\" } }").unwrap_err();
    assert!(err.starts_with("config.luau: hover.detail: "), "{err}");
    assert!(err.contains("\"detailed\" nor \"simple\""), "{err}");
    let err = settings("return { hover = { layout = \"grid\" } }").unwrap_err();
    assert!(err.starts_with("config.luau: hover.layout: "), "{err}");
    assert!(err.contains("\"column\" nor \"row\""), "{err}");
    let err = settings("return { hover = { layout = 3 } }").unwrap_err();
    assert!(err.contains("layout integer is neither"), "{err}");
}

/// `HoverForm.Shell` stands for the shell's form in a widget's look, and
/// for nothing in the shell's, which has no other to follow.
#[test]
fn the_shell_s_form_is_refused_for_hover_form() {
    let err = settings("return { hover = { form = HoverForm.Shell } }").unwrap_err();
    assert!(err.starts_with("config.luau: hover.form: "), "{err}");
    assert!(err.contains("form takes HoverForm.Line"), "{err}");
    let text = every_look("{ hover = HoverForm.Shell }");
    let config = settings(&text).unwrap();
    for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
        assert_eq!(config.look(kind.name).unwrap().hover, None, "{}", kind.name);
    }
    let err = settings(r#"return { os = { look = { hover = "grid" } } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: os.look.hover: "), "{err}");
    let named = r#"hover "grid" is none of "line", "card", "pictures", "shell""#;
    assert!(err.contains(named), "{err}");
}

/// [`Config::hover_form`]: the widget's own form where its look sets one,
/// and the shell's for every other widget and for a name that is no
/// widget's.
#[test]
fn a_widget_s_own_form_goes_over_the_shell_s() {
    let text = "return { hover = { form = HoverForm.Line }, \
                clock = { look = { hover = HoverForm.Pictures } } }";
    let config = settings(text).unwrap();
    assert_eq!(config.hover_form("clock"), HoverForm::Pictures);
    assert_eq!(config.hover_form("system"), HoverForm::Line);
    assert_eq!(config.hover_form(SPACER), HoverForm::Line);
    assert_eq!(Config::default().hover_form("clock"), HoverForm::Card);
}

#[test]
fn a_colour_is_hex_as_css_writes_it() {
    let opaque = settings("return { frame = { color = \"#C9a96e\" } }").unwrap();
    assert_eq!(opaque.frame.color, Rgba::from_hex(0xc9a96e, 1.0));
    let half = settings("return { frame = { color = \"#00000080\" } }").unwrap();
    assert_eq!(half.frame.color, Rgba::from_rgb(0, 0, 0, 128.0 / 255.0));
}

#[test]
fn a_motion_set_in_part_keeps_the_shipped_rest() {
    let config = settings("return { animation = { popout = { damping = 0.3 } } }").unwrap();
    let shipped = Config::default().animation;
    assert_eq!(config.animation.popout.damping, 0.3);
    assert_eq!(config.animation.popout.stiffness, shipped.popout.stiffness);
    assert_eq!(config.animation.ripples, shipped.ripples);
}

/// Each spring takes steps as many times shorter as it plays faster, so
/// that the motions differ and the steps' error doesn't: at every step,
/// the faster one is where the shipped one is after twice the time, bounce
/// and all.
#[test]
fn faster_plays_the_same_motion_in_less_time() {
    let shipped = Config::default().animation;
    let faster = shipped.faster(2.0);
    let aimed = |m: Motion| {
        let mut s = Spring::new(0.0);
        s.aim(1.0, m.stiffness, m.damping);
        s
    };
    let (mut slow, mut fast) = (aimed(shipped.popout), aimed(faster.popout));
    for i in 0..1000 {
        slow.step(0.001);
        fast.step(0.0005);
        assert!(
            (slow.value - fast.value).abs() < 1e-3,
            "step {i}: {slow:?} {fast:?}"
        );
    }
    assert!(fast.settled());
    // A kick is a speed, and the waves' time a time.
    assert_eq!(faster.detaching.kick, 2.0 * shipped.detaching.kick);
    assert_eq!(faster.attaching.kick, 2.0 * shipped.attaching.kick);
    assert_eq!(faster.ripples.duration, shipped.ripples.duration / 2.0);
    assert_eq!(faster.max_fps, shipped.max_fps);
}

#[test]
fn faster_by_1_changes_nothing() {
    let shipped = Config::default().animation;
    assert_eq!(shipped.faster(1.0), shipped);
}

/// Every spring jumps, and what only moves, such as how far a panel is
/// pulled before it breaks off, stays as set.
#[test]
fn still_leaves_no_wobble_ripples_or_kicks() {
    let shipped = Config::default().animation;
    let still = shipped.still();
    let springs = [
        still.popout,
        still.fold,
        still.drag,
        still.attaching.motion(),
        still.wobble.motion(),
        still.ripples.motion(),
        still.paced(shipped.popout),
    ];
    assert!(
        springs.iter().all(|m| m.stiffness == f32::INFINITY),
        "{springs:?}"
    );
    assert_eq!((still.wobble.amount, still.wobble.deform), (0.0, 0.0));
    assert_eq!((still.ripples.height, still.ripples.duration), (0.0, 0.0));
    assert_eq!((still.detaching.kick, still.attaching.kick), (0.0, 0.0));
    assert_eq!(still.kick(200.0), 0.0);
    assert_eq!(still.detaching.distance, shipped.detaching.distance);
    assert_eq!(still.max_fps, shipped.max_fps);
}

/// `config.luau` runs again in each profile, with its name, so that a file
/// written by hand can differ by profile as it does by monitor.
#[test]
fn the_script_sees_the_profile_s_name() {
    let text = r#"return { bar = { thickness = if profile == "Work" then 30 else 44 } }"#;
    let thickness = |profile| {
        let config = evaluate(text, "=config.luau", &stand_in(), profile, None).unwrap();
        config.bar.thickness
    };
    assert_eq!(thickness("Work"), 30.0);
    assert_eq!(thickness(DEFAULT_PROFILE), 44.0);
}

#[test]
fn a_setting_can_follow_the_monitor() {
    let text = r#"
        local wide = monitor.width > 3000
        return {
            bar = {
                length = monitor.width - 600,
                thickness = if monitor.name == "DP-1" then 30 else 44,
                radius = if wide then 12 else 6,
            },
        }
    "#;
    let config = evaluate(
        text,
        "=config.luau",
        &on(1920.0, "DP-1"),
        DEFAULT_PROFILE,
        None,
    )
    .unwrap();
    assert_eq!((config.bar.length, config.bar.thickness), (1320.0, 30.0));
    assert_eq!(config.bar.radius, [6.0; 4]);
    let wide = evaluate(
        text,
        "=config.luau",
        &on(3440.0, "HDMI-A-1"),
        DEFAULT_PROFILE,
        None,
    )
    .unwrap();
    assert_eq!((wide.bar.thickness, wide.bar.radius), (44.0, [12.0; 4]));
}

#[test]
fn at_a_scale_the_monitor_is_in_tonish_s_pixels_but_for_the_scale_itself() {
    let text = r#"
        return {
            scale = if monitor.width > 3000 then 2 else 1.5,
            bar = { length = monitor.width * 0.5 },
        }
    "#;
    let wide = evaluate(
        text,
        "=config.luau",
        &on(3440.0, "DP-1"),
        DEFAULT_PROFILE,
        None,
    )
    .unwrap();
    // Read at 1720, the second run would make the scale 1.5.
    assert_eq!((wide.scale, wide.bar.length), (2.0, 860.0));
    let narrow = evaluate(
        text,
        "=config.luau",
        &on(1920.0, "DP-1"),
        DEFAULT_PROFILE,
        None,
    )
    .unwrap();
    assert_eq!((narrow.scale, narrow.bar.length), (1.5, 640.0));
}

#[test]
fn a_radius_is_one_for_every_corner_or_a_table_of_them() {
    let one = settings("return { bar = { radius = 6 } }").unwrap();
    assert_eq!(one.bar.radius, [6.0; 4]);
    let named = r#"return { panel = { radius = {
        top_left = 1, top_right = 2, bottom_right = 3, bottom_left = 4,
    } } }"#;
    assert_eq!(settings(named).unwrap().panel.radius, [1.0, 2.0, 3.0, 4.0]);
    let two = "return { panel = { radius = { bottom_left = 14, bottom_right = 14 } } }";
    assert_eq!(settings(two).unwrap().panel.radius, [0.0, 0.0, 14.0, 14.0]);
    let none = settings("return { panel = { radius = {} } }").unwrap();
    assert_eq!(none.panel.radius, [0.0; 4]);
}

#[test]
fn a_misspelt_setting_is_an_error_naming_it_and_the_right_ones() {
    let err = settings("return { bar = { thicknes = 44 } }").unwrap_err();
    assert!(
        err.contains("`thicknes`") && err.contains("`thickness`"),
        "{err}"
    );
    let err = settings("return { thickness = 44 }").unwrap_err();
    assert!(err.contains("`bar`") && err.contains("`panel`"), "{err}");
}

#[test]
fn broken_luau_is_an_error_naming_its_line() {
    let err = settings("return {\n  bar = { thickness = }\n}").unwrap_err();
    assert!(err.starts_with("config.luau:2"), "{err}");
    let err = settings("local x = monitor.nope + 1\nreturn {}").unwrap_err();
    assert!(err.starts_with("config.luau:1"), "{err}");
    assert!(!err.contains('\n'), "{err}");
}

#[test]
fn a_script_that_returns_no_table_is_an_error() {
    let err = settings("return 5").unwrap_err();
    assert!(err.contains("not a table"), "{err}");
}

#[test]
fn a_script_that_never_ends_is_stopped() {
    let started = Instant::now();
    let err = settings("while true do end\nreturn {}").unwrap_err();
    assert!(
        err.starts_with("config.luau: ") && err.contains("longer than"),
        "{err}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn the_script_cannot_change_what_every_run_sees() {
    let err = settings("monitor.width = 1\nreturn {}").unwrap_err();
    assert!(
        err.contains("readonly") || err.contains("read-only"),
        "{err}"
    );
}

/// A colour that may follow the scheme takes the colour its place has as
/// `"scheme"`, another of the scheme's by its word, or one of its own, and
/// is written back as it was set; anything else is an error that names
/// what it takes.
#[test]
fn a_colour_takes_scheme_a_role_or_hex_and_nothing_else() {
    let text = r##"return {
        net = { colors = { up = "scheme", down = "#112233", good = "second" } },
        updates = { color = "bad", colors = { rebuild = "text" } },
        icons = { badge_colors = { vpn = "scheme", news = "good", unseen = "#445566" } },
    }"##;
    let c = settings(text).unwrap();
    let badges = c.icons.badge_colors;
    assert_eq!(badges.vpn, Paint::Scheme);
    assert_eq!(badges.news, Paint::Role(Role::Good));
    assert_eq!(badges.unseen, Paint::Own(Rgba::from_hex(0x445566, 1.0)));
    assert_eq!(c.net.colors.up, Paint::Scheme);
    assert_eq!(c.net.colors.down, Paint::Own(Rgba::from_hex(0x112233, 1.0)));
    assert_eq!(c.net.colors.good, Paint::Role(Role::Second));
    assert_eq!(c.updates.color, Paint::Role(Role::Bad));
    assert_eq!(c.updates.colors.rebuild, Paint::Role(Role::Text));
    for (paint, text) in [
        (c.net.colors.up, "scheme"),
        (c.net.colors.down, "#112233"),
        (c.net.colors.good, "second"),
        (c.updates.color, "bad"),
    ] {
        assert_eq!(paint_text(paint), text);
        assert_eq!(parse_paint(text), Some(paint));
    }
    for (setting, place) in [
        ("net = { colors = { up = \"lilac\" } }", "net.colors.up"),
        ("updates = { color = \"Accent\" }", "updates.color"),
        (
            "icons = { badge_colors = { power_over = \"hot\" } }",
            "icons.badge_colors.power_over",
        ),
    ] {
        let err = settings(&format!("return {{ {setting} }}")).unwrap_err();
        assert!(err.starts_with(&format!("config.luau: {place}: ")), "{err}");
        let words = r#"none of "scheme", "accent", "second", "alert", "good", "bad", "text", "surface", "raised", "shadow" and "outline", nor #rrggbb"#;
        assert!(err.contains(words), "{err}");
    }
}

/// A file from before the battery's badges, which sets the colours there
/// were, leaves the battery's four as shipped, and one that sets them
/// reads them as it reads the others.
#[test]
fn a_settings_file_without_the_battery_s_badge_colours_reads() {
    let old = r##"return { icons = { badge_colors = {
        vpn = "scheme", tailnet = "second", device = "#112233", news = "alert",
        unseen = "bad", power_under = "alert", power_over = "bad", awake = "text",
    } } }"##;
    let (badges, shipped) = (
        settings(old).unwrap().icons.badge_colors,
        Config::default().icons.badge_colors,
    );
    assert_eq!(badges.device, Paint::Own(Rgba::from_hex(0x112233, 1.0)));
    assert_eq!(badges.battery_charging, shipped.battery_charging);
    assert_eq!(badges.battery_low, shipped.battery_low);
    assert_eq!(badges.battery_full, shipped.battery_full);
    assert_eq!(badges.battery_held, shipped.battery_held);
    assert_eq!(
        shipped.battery_held,
        Paint::Own(Rgba::from_hex(0x9aa7b8, 1.0))
    );
    let new = r##"return { icons = { badge_colors = {
        battery_charging = "scheme", battery_low = "alert", battery_full = "#445566",
    } } }"##;
    let badges = settings(new).unwrap().icons.badge_colors;
    assert_eq!(badges.battery_charging, Paint::Scheme);
    assert_eq!(badges.battery_low, Paint::Role(Role::Alert));
    assert_eq!(
        badges.battery_full,
        Paint::Own(Rgba::from_hex(0x445566, 1.0))
    );
    assert_eq!(badges.battery_held, shipped.battery_held);
    assert_eq!(badges.vpn, shipped.vpn);
    let err =
        settings(r#"return { icons = { badge_colors = { battery_held = "hot" } } }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: icons.badge_colors.battery_held: "),
        "{err}"
    );
}

/// A file from before Nextcloud's badges, which sets the colours there
/// were.
#[test]
fn a_settings_file_without_the_sync_colours_reads_with_the_shipped_ones() {
    let old = r##"return { icons = { badge_colors = {
        vpn = "scheme", battery_held = "#112233",
    } } }"##;
    let badges = settings(old).unwrap().icons.badge_colors;
    let shipped = Config::default().icons.badge_colors;
    let want = BadgeColors {
        vpn: Paint::Scheme,
        battery_held: Paint::Own(Rgba::from_hex(0x112233, 1.0)),
        ..shipped
    };
    assert_eq!(badges, want);
}

#[test]
fn a_sync_colour_that_is_no_colour_is_an_error_naming_it() {
    for name in [
        "synced",
        "syncing",
        "sync_held",
        "sync_warning",
        "sync_error",
    ] {
        let set = |color: &str| {
            settings(&format!(
                "return {{ icons = {{ badge_colors = {{ {name} = \"{color}\" }} }} }}"
            ))
        };
        assert!(set("alert").is_ok(), "{name}");
        let err = set("hot").unwrap_err();
        let place = format!("config.luau: icons.badge_colors.{name}: ");
        assert!(err.starts_with(&place), "{err}");
    }
}

/// The scheme's backgrounds by their words, as a tile or a track takes
/// them: each the colour of whichever scheme shows, as the other roles
/// are.
#[test]
fn a_background_s_word_follows_the_scheme() {
    let text = r#"return {
        updates = { terminal = { background = "raised", color = "outline" } },
        sound = { line_track_color = "shadow", line_mark_color = "surface" },
    }"#;
    let c = settings(text).unwrap();
    let paints = [
        (c.updates.terminal.background, Role::Raised),
        (c.updates.terminal.color, Role::Outline),
        (c.sound.line_track_color, Role::Shadow),
        (c.sound.line_mark_color, Role::Surface),
    ];
    for (paint, role) in paints {
        assert_eq!(paint, Paint::Role(role));
        assert_eq!(paint_text(paint), role.word());
    }
    let tonish = crate::theme::schemes::named(crate::theme::schemes::TONISH);
    for theme in [tonish.dark.theme, tonish.light.theme] {
        let want = [theme.raised, theme.outline, theme.shadow, theme.surface];
        for ((paint, role), want) in paints.into_iter().zip(want) {
            assert_eq!(paint.resolve(&theme, theme.primary), want, "{role:?}");
            assert_eq!(theme.role(role.word()), Some(want), "{role:?}");
        }
    }
}

#[test]
fn an_icon_size_past_its_range_is_an_error_naming_it() {
    for size in ["-1", "49"] {
        let err = settings(&format!("return {{ icons = {{ size = {size} }} }}")).unwrap_err();
        assert!(err.starts_with("config.luau: icons.size: "), "{err}");
        assert!(err.contains("outside 0 to 48"), "{err}");
    }
    let text = "return { icons = { size = 48 } }";
    assert_eq!(settings(text).unwrap().icons.size, 48.0);
}

#[test]
fn badge_size_outside_0_3_to_0_7_is_an_error_naming_it() {
    for size in ["0.29", "0.71"] {
        let text = format!("return {{ icons = {{ badge_size = {size} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: icons.badge_size: "), "{err}");
        assert!(err.contains("outside 0.3 to 0.7"), "{err}");
    }
    for size in [0.3, 0.7] {
        let text = format!("return {{ icons = {{ badge_size = {size} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_size, size);
    }
}

#[test]
fn badge_border_outside_0_to_3_is_an_error_naming_it() {
    for border in ["-0.1", "3.1"] {
        let text = format!("return {{ icons = {{ badge_border = {border} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: icons.badge_border: "),
            "{err}"
        );
        assert!(err.contains("outside 0 to 3"), "{err}");
    }
    for border in [0.0, 3.0] {
        let text = format!("return {{ icons = {{ badge_border = {border} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_border, border);
    }
}

#[test]
fn badge_roundness_outside_0_to_1_is_an_error_naming_it() {
    for roundness in ["-0.1", "1.1"] {
        let text = format!("return {{ icons = {{ badge_roundness = {roundness} }} }}");
        let err = settings(&text).unwrap_err();
        let place = "config.luau: icons.badge_roundness: ";
        assert!(err.starts_with(place), "{err}");
        assert!(err.contains("outside 0 to 1"), "{err}");
    }
    for roundness in [0.0, 1.0] {
        let text = format!("return {{ icons = {{ badge_roundness = {roundness} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_roundness, roundness);
    }
}

#[test]
fn badge_outline_outside_0_5_to_3_is_an_error_naming_it() {
    for outline in ["0.4", "3.1"] {
        let text = format!("return {{ icons = {{ badge_outline = {outline} }} }}");
        let err = settings(&text).unwrap_err();
        let place = "config.luau: icons.badge_outline: ";
        assert!(err.starts_with(place), "{err}");
        assert!(err.contains("outside 0.5 to 3"), "{err}");
    }
    for outline in [0.5, 3.0] {
        let text = format!("return {{ icons = {{ badge_outline = {outline} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_outline, outline);
    }
}

#[test]
fn badge_offset_outside_minus_3_to_6_is_an_error_naming_it() {
    for offset in ["-3.1", "6.1"] {
        let text = format!("return {{ icons = {{ badge_offset = {offset} }} }}");
        let err = settings(&text).unwrap_err();
        let place = "config.luau: icons.badge_offset: ";
        assert!(err.starts_with(place), "{err}");
        assert!(err.contains("outside -3 to 6"), "{err}");
    }
    for offset in [-3.0, 6.0] {
        let text = format!("return {{ icons = {{ badge_offset = {offset} }} }}");
        assert_eq!(settings(&text).unwrap().icons.badge_offset, offset);
    }
}

#[test]
fn an_icon_colour_that_is_no_role_nor_hex_is_an_error() {
    for color in ["text", "dimmed", "accent", "second", "alert", "#3080c0"] {
        let text = format!(r#"return {{ icons = {{ color = "{color}" }} }}"#);
        assert_eq!(settings(&text).unwrap().icons.color, color);
    }
    for color in ["lilac", "#30c"] {
        let text = format!(r#"return {{ icons = {{ color = "{color}" }} }}"#);
        let err = settings(&text).unwrap_err();
        assert!(err.starts_with("config.luau: icons.color: "), "{err}");
        assert!(err.contains("nor #rrggbb"), "{err}");
    }
}

/// As shipped, and as a script sets them, each to both ends of its range.
#[test]
fn the_three_times_are_in_seconds() {
    let c = Config::default();
    let times = |c: &Config| (c.panel.close_after, c.hover.delay, c.notifications.timeout);
    assert_eq!(times(&c), (1.0, 0.5, 5.0));
    let text = "return { panel = { close_after = 2.5 }, hover = { delay = 0 },
        notifications = { timeout = 30 } }";
    assert_eq!(times(&settings(text).unwrap()), (2.5, 0.0, 30.0));
    let paths: Vec<_> = SECONDS.iter().map(|s| s.path).collect();
    assert_eq!(
        paths,
        ["panel.close_after", "hover.delay", "notifications.timeout"]
    );
    for s in SECONDS {
        let (table, key) = s.path.split_once('.').unwrap();
        for end in [s.least, s.most] {
            let text = format!("return {{ {table} = {{ {key} = {end} }} }}");
            assert!(settings(&text).is_ok(), "{text}");
        }
    }
}

/// A value past its range is taken for one an older tonish read in
/// milliseconds; one under it is only out of range.
#[test]
fn a_time_in_milliseconds_is_an_error_that_says_it_is_seconds_now() {
    for (table, key, value, range) in [
        ("panel", "close_after", 1000, "0 to 10"),
        ("hover", "delay", 500, "0 to 3"),
        ("notifications", "timeout", 5000, "1 to 30"),
    ] {
        let text = format!("return {{ {table} = {{ {key} = {value} }} }}");
        let err = settings(&text).unwrap_err();
        let at = format!("config.luau: {table}.{key}: {key} {value} is outside {range}");
        assert!(err.starts_with(&at), "{err}");
        assert!(
            err.ends_with("it is in seconds now, not in milliseconds"),
            "{err}"
        );
    }
    let err = settings("return { notifications = { timeout = 0.5 } }").unwrap_err();
    assert!(err.contains("timeout 0.5 is outside 1 to 30"), "{err}");
    assert!(!err.contains("milliseconds"), "{err}");
}

/// `shown` and `history` count, so that a part of one rounds to a whole.
#[test]
fn notifications_numbers_outside_their_ranges_are_errors_naming_them() {
    for (key, value, range) in [
        ("timeout", "0.5", "1 to 30"),
        ("timeout", "30.5", "1 to 30"),
        ("shown", "0", "1 to 5"),
        ("shown", "6", "1 to 5"),
        ("history", "-1", "0 to 200"),
        ("history", "201", "0 to 200"),
        ("width", "290", "300 to 520"),
        ("width", "530", "300 to 520"),
        ("lines", "0", "1 to 6"),
        ("lines", "7", "1 to 6"),
    ] {
        let text = format!("return {{ notifications = {{ {key} = {value} }} }}");
        let err = settings(&text).unwrap_err();
        let at = format!("config.luau: notifications.{key}: ");
        assert!(err.starts_with(&at), "{err}");
        let outside = format!("{key} {value} is outside {range}");
        assert!(err.contains(&outside), "{err}");
    }
    let text = "return { notifications = { timeout = 1, shown = 2.4, history = 0, lines = 3.6 } }";
    let n = settings(text).unwrap().notifications;
    assert_eq!(
        (n.timeout, n.shown, n.history, n.lines),
        (1.0, 2.0, 0.0, 4.0)
    );
}

#[test]
fn every_edge_to_come_out_of_has_a_constant() {
    let edges = [
        NotificationsEdge::Bar,
        NotificationsEdge::Top,
        NotificationsEdge::Right,
        NotificationsEdge::Bottom,
        NotificationsEdge::Left,
    ];
    assert_eq!(EDGE.len(), edges.len());
    for ((constant, value), edge) in EDGE.into_iter().zip(edges) {
        let text = format!("return {{ notifications = {{ edge = Edge.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().notifications.edge, edge);
        let text = format!("return {{ notifications = {{ edge = \"{value}\" }} }}");
        assert_eq!(settings(&text).unwrap().notifications.edge, edge);
    }
    let text = r#"return { notifications = { edge = "corner" } }"#;
    assert!(settings(text).is_err());
}

#[test]
fn every_place_to_come_out_from_and_rule_has_a_constant() {
    let places = [
        NotificationsFrom::Bell,
        NotificationsFrom::Middle,
        NotificationsFrom::Start,
        NotificationsFrom::End,
    ];
    assert_eq!(FROM.len(), places.len());
    for ((constant, _), from) in FROM.into_iter().zip(places) {
        let text = format!("return {{ notifications = {{ from = From.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().notifications.from, from);
    }
    let rules = [Rule::Show, Rule::Quietly, Rule::Never];
    assert_eq!(RULE.len(), rules.len());
    for ((constant, _), rule) in RULE.into_iter().zip(rules) {
        let text = format!("return {{ notifications = {{ low = Rule.{constant} }} }}");
        assert_eq!(settings(&text).unwrap().notifications.low, rule);
    }
}

#[test]
fn every_time_left_look_and_drain_has_a_constant() {
    let looks = [
        TimeLeft::Line,
        TimeLeft::Pill,
        TimeLeft::Edge,
        TimeLeft::Soft,
        TimeLeft::Glow,
        TimeLeft::Rim,
    ];
    let time_left = |text: &str| {
        let text = format!("return {{ notifications = {{ time_left = {{ {text} }} }} }}");
        settings(&text).unwrap().notifications.time_left
    };
    assert_eq!(TIME_LEFT.len(), looks.len());
    for ((constant, _), look) in TIME_LEFT.into_iter().zip(looks) {
        assert_eq!(time_left(&format!("look = TimeLeft.{constant}")).look, look);
    }
    let drains = [Drains::Start, Drains::Middle, Drains::End];
    assert_eq!(DRAINS.len(), drains.len());
    for ((constant, _), drain) in DRAINS.into_iter().zip(drains) {
        assert_eq!(
            time_left(&format!("drains = Drains.{constant}")).drains,
            drain
        );
    }
}

/// Each of its settings read, those left out as shipped, and its numbers
/// outside their ranges errors naming them; a switch in its place is an
/// error too.
#[test]
fn time_left_is_a_table_with_its_ranges() {
    let text = "return { notifications = { time_left = { show = false, look = TimeLeft.Glow, \
        color = \"good\", strength = 10, thickness = 3, track = true, \
        drains = Drains.Middle, warn = true } } }";
    assert_eq!(
        settings(text).unwrap().notifications.time_left,
        NotificationsTimeLeft {
            show: false,
            look: TimeLeft::Glow,
            color: Paint::Role(Role::Good),
            strength: 10.0,
            thickness: 3.0,
            track: true,
            drains: Drains::Middle,
            warn: true,
        }
    );
    let text = "return { notifications = { time_left = { thickness = 0.5, strength = 100 } } }";
    assert_eq!(
        settings(text).unwrap().notifications.time_left,
        NotificationsTimeLeft {
            thickness: 0.5,
            strength: 100.0,
            ..Config::default().notifications.time_left
        }
    );
    for (key, value, range) in [
        ("strength", "9", "10 to 100"),
        ("strength", "101", "10 to 100"),
        ("thickness", "0.4", "0.5 to 3"),
        ("thickness", "3.5", "0.5 to 3"),
    ] {
        let text = format!("return {{ notifications = {{ time_left = {{ {key} = {value} }} }} }}");
        let err = settings(&text).unwrap_err();
        let at = format!("config.luau: notifications.time_left.{key}: ");
        assert!(err.starts_with(&at), "{err}");
        assert!(
            err.contains(&format!("{key} {value} is outside {range}")),
            "{err}"
        );
    }
    let err = settings("return { notifications = { time_left = true } }").unwrap_err();
    assert!(
        err.starts_with("config.luau: notifications.time_left: "),
        "{err}"
    );
}

/// An hour before ten may leave out its 0; anything else names the
/// setting and the form it takes.
#[test]
fn a_time_is_read_as_hh_mm_and_named_when_wrong() {
    let morning = |text: &str| {
        let text = format!("return {{ notifications = {{ dnd = {{ morning = {text} }} }} }}");
        settings(&text).map(|c| c.notifications.dnd.morning)
    };
    let time = |h, m| jiff::civil::Time::constant(h, m, 0, 0);
    assert_eq!(morning("\"06:30\""), Ok(time(6, 30)));
    assert_eq!(morning("\"6:30\""), Ok(time(6, 30)));
    assert_eq!(morning("\"23:59\""), Ok(time(23, 59)));
    assert_eq!(morning("\"00:00\""), Ok(time(0, 0)));
    for wrong in [
        "8", "08", "24:00", "08:60", "08:5", "008:00", "8:00 am", "-1:00", "",
    ] {
        let err = morning(&format!("\"{wrong}\"")).unwrap_err();
        assert!(
            err.starts_with("config.luau: notifications.dnd.morning: "),
            "{err}"
        );
        let says = format!("\"{wrong}\" is no time of day: use \"HH:MM\"");
        assert!(err.contains(&says), "{err}");
    }
    let err = morning("8").unwrap_err();
    assert!(
        err.starts_with("config.luau: notifications.dnd.morning: "),
        "{err}"
    );
}

/// Each end as Do not disturb's morning is read, and an end left out as
/// shipped.
#[test]
fn quiet_hours_read_each_end_as_hh_mm() {
    let hours = |text: &str| {
        let text = format!("return {{ notifications = {{ dnd = {{ hours = {text} }} }} }}");
        settings(&text).map(|c| c.notifications.dnd.hours)
    };
    let time = |h, m| jiff::civil::Time::constant(h, m, 0, 0);
    let late = QuietHours {
        on: true,
        from: time(23, 30),
        to: time(7, 0),
    };
    assert_eq!(hours(r#"{ on = true, from = "23:30" }"#), Ok(late));
    let err = hours(r#"{ to = "7" }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: notifications.dnd.hours.to: "),
        "{err}"
    );
}

// ── A widget's own look ──────────────────────────────────────────────────────

/// Every widget's settings with `look` set to `look`, a Luau table.
fn every_look(look: &str) -> String {
    let sections: Vec<String> = (KINDS.iter())
        .filter(|k| !is_spacer(k.name))
        .map(|k| format!("{} = {{ look = {look} }}", k.name))
        .collect();
    format!("return {{ {} }}", sections.join(", "))
}

#[test]
fn a_scale_runs_from_a_half_to_two() {
    for scale in [0.5, 2.0] {
        let config = settings(&every_look(&format!("{{ scale = {scale} }}"))).unwrap();
        for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
            assert_eq!(
                config.look(kind.name).unwrap().scale,
                scale,
                "{}",
                kind.name
            );
        }
    }
    for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
        for scale in ["0.45", "2.1"] {
            let text = format!(
                "return {{ {} = {{ look = {{ scale = {scale} }} }} }}",
                kind.name
            );
            let err = settings(&text).unwrap_err();
            let at = format!("config.luau: {}.look.scale: ", kind.name);
            assert!(err.starts_with(&at), "{err}");
            let outside = format!("scale {scale} is outside 0.5 to 2");
            assert!(err.contains(&outside), "{err}");
        }
    }
}

/// 0 for the shell's, as the slider has it at its start, or a weight a
/// font can have.
#[test]
fn a_look_s_weight_is_the_shell_s_or_from_100_to_900() {
    for (weight, want) in [("0", 0), ("100", 100), ("650", 650), ("900", 900)] {
        let text =
            format!("return {{ clock = {{ look = {{ font = {{ weight = {weight} }} }} }} }}");
        assert_eq!(settings(&text).unwrap().clock.look.font.weight, want);
    }
    for weight in ["50", "950", "-1"] {
        let text =
            format!("return {{ clock = {{ look = {{ font = {{ weight = {weight} }} }} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: clock.look.font.weight: "),
            "{err}"
        );
        let named = format!("weight {weight} is neither 0 nor from 100 to 900");
        assert!(err.contains(&named), "{err}");
    }
}

/// `Shell` stands for the shell's own in a widget's look, and for nothing
/// in the shell's, which has no other to follow.
#[test]
fn the_shell_s_set_and_style_are_a_look_s_alone() {
    let text = every_look("{ icons = { set = IconSet.Lucide, style = IconStyle.Glow } }");
    let config = settings(&text).unwrap();
    for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
        let icons = config.look(kind.name).unwrap().icons;
        assert_eq!(icons.set, Some(IconSet::Lucide), "{}", kind.name);
        assert_eq!(icons.style, Some(IconStyle::Glow), "{}", kind.name);
    }
    let shell = Config::default().clock.look.icons;
    assert_eq!((shell.set, shell.style), (None, None));
    for (key, constant) in [("set", "IconSet"), ("style", "IconStyle")] {
        let text = format!("return {{ icons = {{ {key} = {constant}.Shell }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with(&format!("config.luau: icons.{key}: ")),
            "{err}"
        );
        let text = format!(r#"return {{ os = {{ look = {{ icons = {{ {key} = "lines" }} }} }} }}"#);
        let err = settings(&text).unwrap_err();
        let at = format!("config.luau: os.look.icons.{key}: ");
        assert!(err.starts_with(&at), "{err}");
        assert!(err.contains(r#""shell""#), "{err}");
    }
}

/// The settings as `text` and `changes` have them, a settings file and the
/// settings' window's.
fn over(text: &str, changes: Option<&str>) -> Config {
    evaluate(text, "=config.luau", &stand_in(), DEFAULT_PROFILE, changes).unwrap()
}

/// A colour of its own or one of the scheme's by its role, from the file
/// and from the window's alike, which its look takes over; while the
/// distribution's colour and the logo's own stay its logo's.
#[test]
fn the_os_s_role_colours_become_its_look_s() {
    let red = Paint::Own(Rgba::from_hex(0xff0000, 1.0));
    for (color, want) in [
        ("accent", Paint::Role(Role::Accent)),
        ("second", Paint::Role(Role::Second)),
        ("alert", Paint::Role(Role::Alert)),
        ("#ff0000", red),
    ] {
        let text = format!(r#"return {{ os = {{ color = "{color}" }} }}"#);
        for config in [over(&text, None), over("return {}", Some(&text))] {
            assert_eq!(config.os.look.color, want, "{color}");
            assert_eq!(config.os.color, "distro", "{color}");
        }
    }
    let own = r#"return { os = { color = "own" } }"#;
    for config in [over(own, None), over("return {}", Some(own))] {
        assert_eq!(
            (config.os.color.as_str(), config.os.look.color),
            ("own", Paint::Scheme)
        );
    }
    let both = r#"return { os = { color = "second", look = { color = "alert" } } }"#;
    let config = over(both, None);
    assert_eq!(
        config.os.look.color,
        Paint::Role(Role::Alert),
        "the new name wins"
    );
    let err = settings(r#"return { os = { color = "lilac" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: os.look.color: "), "{err}");
}

/// The old `look`, a constant, in the file and in the window's, while the
/// tray's `look` is now a table, which is read as the look it is.
#[test]
fn the_tray_s_look_reads_as_its_app_icons() {
    let old = "return { tray = { look = TrayLook.Own } }";
    for config in [over(old, None), over("return {}", Some(old))] {
        assert_eq!(config.tray.app_icons, TrayLook::Own);
        assert_eq!(config.tray.look, Config::default().tray.look);
    }
    let new = "return { tray = { app_icons = TrayLook.Mono, look = { scale = 1.5 } } }";
    for config in [over(new, None), over("return {}", Some(new))] {
        assert_eq!(config.tray.app_icons, TrayLook::Mono);
        assert_eq!(config.tray.look.scale, 1.5);
    }
    let both = "return { tray = { app_icons = TrayLook.Mono } }";
    let config = over(both, Some(old));
    assert_eq!(
        config.tray.app_icons,
        TrayLook::Own,
        "the window's over the file"
    );
}

/// The name's size is the scale of the picture and the name both, and the
/// picture's colour the look's, where it was a colour of its own; its
/// picture's size and its name's colour are gone, which a file may still
/// set.
#[test]
fn the_layout_s_sizes_and_colours_become_its_look_s() {
    let old = r#"return { layout = { text_size = 1.25, color = "second",
        icon_size = 20, label_color = "accent", label = true } }"#;
    for config in [over(old, None), over("return {}", Some(old))] {
        let l = &config.layout;
        assert_eq!(
            (l.look.scale, l.look.color),
            (1.25, Paint::Role(Role::Second))
        );
        assert!(l.label);
    }
    for color in ["icons", "dimmed"] {
        let text = format!(r#"return {{ layout = {{ color = "{color}" }} }}"#);
        assert_eq!(
            over(&text, None).layout.look.color,
            Paint::Scheme,
            "{color}"
        );
    }
}

/// Its family and its weight, and its size as the share of the rates'
/// shipped size it was, of the text size the same file sets, or else the
/// shipped one: as large as before.
#[test]
fn the_traffic_s_font_becomes_its_look_s() {
    let old = r#"return { font = { size = 12 },
        net = { font = { family = "serif", size = 7, weight = 500 } } }"#;
    let shipped_rates = 12.0 * crate::widgets::net::RATES;
    for config in [over(old, None), over("return {}", Some(old))] {
        let look = &config.net.look;
        assert_eq!(
            (look.font.family.as_str(), look.font.weight),
            ("serif", 500)
        );
        assert!(
            (look.scale * shipped_rates - 7.0).abs() < 0.05,
            "{}",
            look.scale
        );
    }
    let alone = "return { net = { font = { size = 17 } } }";
    assert_eq!(
        over(alone, None).net.look.scale,
        2.0,
        "17 is twice the shipped 8.5"
    );
    let none = "return { net = { font = { size = 8.5 } } }";
    let look = over(none, None).net.look;
    assert_eq!(look, Config::default().net.look, "the shipped font stays");
}

/// Of the sizes the window's file sets, or else the shipped ones, as the
/// window reads its file, which knows nothing of the user's: so that its
/// next write of the scale changes nothing.
#[test]
fn the_window_s_old_sizes_become_the_scales_its_next_write_keeps() {
    let mine = "return { font = { size = 12 }, icons = { size = 18 } }";
    let theirs = "return { net = { font = { size = 7 } }, tray = { size = 12 } }";
    let config = over(mine, Some(theirs));
    let read = crate::changes::Changes::parse(theirs).unwrap().luau();
    let written = over(mine, Some(&read));
    assert_eq!(config.net.look.scale, written.net.look.scale);
    assert_eq!(config.tray.look.scale, written.tray.look.scale);
    assert_eq!(
        (config.net.look.scale, config.tray.look.scale),
        (0.82, 0.92)
    );
}

/// As a share of the bar's icons' box, which the text's size is where the
/// icons have none of their own, as the tray's 0 was.
#[test]
fn the_tray_s_size_becomes_its_scale() {
    for (text, scale) in [
        ("return { tray = { size = 0 } }", 1.0),
        ("return { tray = { size = 26 } }", 2.0),
        (
            "return { icons = { size = 18 }, tray = { size = 12 } }",
            0.67,
        ),
        ("return { font = { size = 12 }, tray = { size = 18 } }", 1.5),
    ] {
        assert_eq!(over(text, None).tray.look.scale, scale, "{text}");
        assert_eq!(
            over("return {}", Some(text)).tray.look.scale,
            scale,
            "{text}"
        );
    }
}

#[test]
fn a_misspelt_icon_style_is_an_error() {
    let err = settings("return { icons = { style = IconStyle.Glo } }").unwrap_err();
    assert!(
        err.contains("IconStyle has no Glo, only Thin, Line"),
        "{err}"
    );
    let err = settings(r#"return { icons = { style = "glo" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: icons.style: "), "{err}");
}

#[test]
fn a_misspelt_hover_style_names_the_styles() {
    let err = settings("return { hover = { style = HoverStyle.Dropped } }").unwrap_err();
    let named = "HoverStyle has no Dropped, only Drop, Underlined, Outlined";
    assert!(err.contains(named), "{err}");
    let err = settings(r#"return { hover = { style = "dropped" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: hover.style: "), "{err}");
    assert!(err.contains("`drop`, `underlined`, `outlined`"), "{err}");
}

#[test]
fn a_misspelt_badge_corner_is_an_error_naming_it() {
    let err = settings("return { icons = { badge_corner = BadgeCorner.Right } }").unwrap_err();
    let named = "BadgeCorner has no Right, only TopLeft, TopRight, BottomLeft, BottomRight";
    assert!(err.contains(named), "{err}");
    let err = settings(r#"return { icons = { badge_corner = "right" } }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: icons.badge_corner: "),
        "{err}"
    );
    let corners = "`top_left`, `top_right`, `bottom_left`, `bottom_right`";
    assert!(err.contains(corners), "{err}");
}

#[test]
fn a_misspelt_badge_style_is_an_error() {
    let err = settings("return { icons = { badge_style = BadgeStyle.Filed } }").unwrap_err();
    let named = "BadgeStyle has no Filed, only Filled, Outlined, Symbol";
    assert!(err.contains(named), "{err}");
    let err = settings(r#"return { icons = { badge_style = "filed" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: icons.badge_style: "), "{err}");
    assert!(err.contains("`filled`, `outlined`, `symbol`"), "{err}");
}

/// The sizes of Hyprland's windows, each from 0 to its most.
#[test]
fn hyprland_s_window_looks_are_checked_against_their_ranges() {
    for (name, most) in [
        ("border_size", 10.0),
        ("rounding", 40.0),
        ("gaps_in", 40.0),
        ("gaps_out", 60.0),
    ] {
        let read = |value: f32| {
            let text = format!("return {{ hyprland = {{ {name} = {value} }} }}");
            settings(&text)
        };
        for value in [0.0, most] {
            let h = read(value).unwrap().hyprland;
            let got = match name {
                "border_size" => h.border_size,
                "rounding" => h.rounding,
                "gaps_in" => h.gaps_in,
                _ => h.gaps_out,
            };
            assert_eq!(got, value, "{name}");
        }
        for value in [-1.0, most + 1.0] {
            let err = read(value).unwrap_err();
            let named = format!("config.luau: hyprland.{name}: ");
            assert!(err.starts_with(&named), "{err}");
            let outside = format!("{name} {value} is outside 0 to {most}");
            assert!(err.contains(&outside), "{err}");
        }
    }
}

/// As `border_color` takes one: the scheme's own, a role's word, or a
/// colour of its own.
#[test]
fn a_window_border_s_colour_is_the_scheme_s_a_role_s_or_its_own() {
    let text = r##"return { hyprland = {
        active_border = "#C9a96e", inactive_border = "scheme" } }"##;
    let h = settings(text).unwrap().hyprland;
    let own = Paint::Own(Rgba::from_hex(0xc9a96e, 1.0));
    assert_eq!((h.active_border, h.inactive_border), (own, Paint::Scheme));
    assert!(!h.apply, "off unless the file turns it on");
    let err = settings(r#"return { hyprland = { active_border = "rose" } }"#).unwrap_err();
    assert!(
        err.starts_with("config.luau: hyprland.active_border: "),
        "{err}"
    );
}

#[test]
fn the_hover_s_inverse_radius_is_checked_from_0_to_24() {
    for radius in [0.0, 24.0] {
        let text = format!("return {{ hover = {{ inverse_radius = {radius} }} }}");
        assert_eq!(settings(&text).unwrap().hover.inverse_radius, radius);
    }
    for radius in ["-1", "25"] {
        let text = format!("return {{ hover = {{ inverse_radius = {radius} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: hover.inverse_radius: "),
            "{err}"
        );
        let outside = format!("inverse_radius {radius} is outside 0 to 24");
        assert!(err.contains(&outside), "{err}");
    }
}

#[test]
fn the_indicator_s_padding_is_checked_from_0_to_24() {
    for padding in [0.0, 24.0] {
        let text = format!("return {{ sound = {{ indicator_padding = {padding} }} }}");
        assert_eq!(settings(&text).unwrap().sound.indicator_padding, padding);
    }
    for padding in ["-1", "25"] {
        let text = format!("return {{ sound = {{ indicator_padding = {padding} }} }}");
        let err = settings(&text).unwrap_err();
        assert!(
            err.starts_with("config.luau: sound.indicator_padding: "),
            "{err}"
        );
        let outside = format!("indicator_padding {padding} is outside 0 to 24");
        assert!(err.contains(&outside), "{err}");
    }
}

/// The switch's section and its name in a part of the bar, left out rather
/// than an error that would cost the file every other setting, from the
/// user's file and the settings' own alike; and named as a file is
/// read, for the warnings.
#[test]
fn a_file_that_sets_the_switch_and_puts_it_on_the_bar_loads_without_it() {
    let text = r#"return {
        switch = { command = "noctalia" },
        widgets = { left = { "os", "switch" }, right = { "switch", "clock" } },
    }"#;
    let config = settings(text).unwrap();
    assert_eq!(config.widgets.left, ["os"]);
    assert_eq!(config.widgets.right, ["clock"]);
    let changes = r#"return { widgets = { right = { "net", "switch" } } }"#;
    let config = evaluate(
        "return {}",
        "=config.luau",
        &stand_in(),
        DEFAULT_PROFILE,
        Some(changes),
    )
    .unwrap();
    assert_eq!(config.widgets.right, ["net"]);
    let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
    let mine = run(&lua, text, "=config.luau").unwrap();
    assert_eq!(retire(&mine), Ok(vec!["switch"]));
    let taken = vec![
        ("left", "switch".to_string()),
        ("right", "switch".to_string()),
    ];
    assert_eq!(retire_widgets(&mine), Ok(taken));
    let folder = Folder::new("config-retired-switch");
    let path = folder.path().join("config.luau");
    fs::write(&path, text).unwrap();
    assert_eq!(read(&path).as_deref(), Ok(text));
}

/// The VPN's own widget went into the network's, so a file of an earlier
/// tonish that sets it, or puts it on the bar, loads as the switch's does,
/// its `capsule` and `label` with it.
#[test]
fn a_file_that_sets_the_vpn_and_puts_it_on_the_bar_loads_without_it() {
    let text = r#"return {
        vpn = { capsule = true, label = true },
        widgets = { right = { "network", "vpn", "clock" } },
    }"#;
    let config = settings(text).unwrap();
    assert_eq!(config.widgets.right, ["network", "clock"]);
    let changes = r#"return { vpn = { label = true }, widgets = { center = { "vpn" } } }"#;
    let config = evaluate(
        "return {}",
        "=config.luau",
        &stand_in(),
        DEFAULT_PROFILE,
        Some(changes),
    )
    .unwrap();
    assert_eq!(config.widgets.center, Vec::<String>::new());
    let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
    let mine = run(&lua, text, "=config.luau").unwrap();
    assert_eq!(retire(&mine), Ok(vec!["vpn"]));
    assert_eq!(
        retire_widgets(&mine),
        Ok(vec![("right", "vpn".to_string())])
    );
    let folder = Folder::new("config-retired-vpn");
    let path = folder.path().join("config.luau");
    fs::write(&path, text).unwrap();
    assert_eq!(read(&path).as_deref(), Ok(text));
}

/// Left out rather than an error, from the user's file and the settings
/// panel's alike, a `hover` that sets nothing else included; and named
/// as a file is read, for the warning.
#[test]
fn a_file_that_sets_the_hover_s_old_gap_loads_without_it() {
    let gap = "return { hover = { gap = 6 } }";
    assert_eq!(settings(gap), Ok(Config::default()));
    let changes = "return { hover = { gap = 6, size = 1.2 } }";
    let config = evaluate(
        gap,
        "=config.luau",
        &stand_in(),
        DEFAULT_PROFILE,
        Some(changes),
    )
    .unwrap();
    assert_eq!(config.hover.size, 1.2);
    let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
    let mine = run(&lua, changes, "=config.luau").unwrap();
    assert_eq!(retire(&mine), Ok(vec!["hover.gap"]));
    let hover: Table = mine.get("hover").unwrap();
    assert_eq!(hover.get::<Option<f32>>("gap").unwrap(), None);
    assert_eq!(hover.get::<f32>("size").unwrap(), 1.2);
    let folder = Folder::new("config-retired");
    let path = folder.path().join("config.luau");
    fs::write(&path, gap).unwrap();
    assert_eq!(read(&path).as_deref(), Ok(gap));
}

#[test]
fn a_misspelt_icon_set_is_an_error() {
    let err = settings("return { icons = { set = IconSet.GameIcon } }").unwrap_err();
    assert!(err.contains("IconSet has no GameIcon, only "), "{err}");
    let err = settings(r#"return { icons = { set = "game-icons" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: icons.set: "), "{err}");
}

#[test]
fn an_error_names_the_setting() {
    let err = settings(r#"return { bar = { thickness = "wide" } }"#).unwrap_err();
    assert!(err.starts_with("config.luau: bar.thickness: "), "{err}");
}

#[test]
fn wrong_values_are_errors() {
    for (text, says) in [
        (
            "bar = { orientation = \"diagonal\" }",
            "Orientation.Horizontal or Orientation.Vertical",
        ),
        ("bar = { thickness = 0 }", "less than 1"),
        (
            "hover = { layout = \"grid\" }",
            "neither \"column\" nor \"row\"",
        ),
        (
            "hover = { form = \"grid\" }",
            "HoverForm.Line, HoverForm.Card or HoverForm.Pictures",
        ),
        (
            "hover = { detail = \"grid\" }",
            "neither \"detailed\" nor \"simple\"",
        ),
        ("hover = { size = 3 }", "size 3 is outside 0.6 to 1.5"),
        ("hover = { delay = -10 }", "delay -10 is outside 0 to 3"),
        ("hover = { shadow = 2 }", "shadow 2 is outside 0 to 1"),
        ("bar = { thickness = \"wide\" }", "thickness"),
        ("bar = { length = 0.5 }", "neither 0"),
        ("bar = { gap = -1 }", "gap -1 is negative"),
        ("bar = { radius = -2 }", "radius -2 is negative"),
        (
            "bar = { radius = { bottom_left = -4 } }",
            "radius -4 is negative",
        ),
        ("bar = { radius = { 1, 2, 3, 4 } }", "a table of them"),
        ("bar = { radius = { top = 2 } }", "no corner `top`"),
        (
            "bar = { inverse_radius = -3 }",
            "inverse_radius -3 is negative",
        ),
        ("border = -1", "border -1 is negative"),
        ("scale = 4", "scale 4 is outside 0.5 to 3"),
        ("scale = 0.25", "scale 0.25 is outside 0.5 to 3"),
        ("font = { family = \" \" }", "family is empty"),
        ("font = { size = 0.5 }", "size 0.5 is less than 1"),
        (
            "font = { weight = 1200 }",
            "weight 1200 is outside 1 to 1000",
        ),
        ("animation = { max_fps = -30 }", "max_fps -30 is negative"),
        ("hud = { show = 1 }", "hud.show"),
        ("frame = { width = -2 }", "width -2 is negative"),
        ("frame = { color = \"red\" }", "neither #rrggbb"),
        ("frame = { color = \"#12345\" }", "neither #rrggbb"),
        ("frame = { color = \"#+1234567\" }", "neither #rrggbb"),
        (
            "clock = { format = \"{:%H:%}\" }",
            "\"{:%H:%}\" is not text with times in braces",
        ),
        (
            "clock = { format = \"%H:%M\" }",
            "shows no time: put it in braces",
        ),
        ("clock = { panel = \"{:%H\" }", "clock.panel"),
        ("clock = { hover = \"{%A}\" }", "clock.hover"),
        (
            "clock = { holidays = \"de-xx\" }",
            "clock.holidays: holidays \"de-xx\" is neither",
        ),
        (
            "animation = { popout = { stiffness = 0 } }",
            "animation.popout.stiffness: stiffness 0 is less than 1",
        ),
        ("animation = { drag = { damping = 0 } }", "less than 0.05"),
        (
            "animation = { detaching = { pull = 1 } }",
            "outside 0 to 0.9",
        ),
        (
            "animation = { detaching = { distance = 5 } }",
            "less than 20",
        ),
        ("animation = { wobble = { amount = -1 } }", "amount -1"),
        ("animation = { wobble = { deform = 3 } }", "outside 0 to 2"),
        (
            "animation = { liquid = { viscosity = 0 } }",
            "outside 0.2 to 4",
        ),
        ("animation = { liquid = { spread = 3 } }", "outside 0 to 2"),
        (
            "animation = { liquid = { roundness = 0.1 } }",
            "outside 0.4 to 2",
        ),
        ("animation = { ripples = { reach = -1 } }", "reach -1"),
        ("animation = { fold = { speed = 3 } }", "speed"),
        ("panel = { gap = 4 }", "gap"),
    ] {
        let err = settings(&format!("return {{ {text} }}")).unwrap_err();
        assert!(err.contains(says), "{text}: {err}");
    }
}

#[test]
fn errors_name_the_file() {
    let err = read(Path::new("/nonexistent/tonish.luau")).unwrap_err();
    assert!(err.starts_with("/nonexistent/tonish.luau: "), "{err}");
    let err = evaluate(
        "return 5",
        "@/x/config.luau",
        &stand_in(),
        DEFAULT_PROFILE,
        None,
    )
    .unwrap_err();
    assert!(err.starts_with("/x/config.luau: "), "{err}");
}

#[test]
fn install_writes_the_shipped_file_and_never_overwrites_one() {
    let folder = Folder::new("install");
    let path = folder.path().join("tonish").join("config.luau");
    install(&path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT);

    fs::write(&path, "return {}").unwrap();
    let again = install(&path).unwrap_err().kind();
    let kept = fs::read_to_string(&path).unwrap();
    assert_eq!(again, std::io::ErrorKind::AlreadyExists);
    assert_eq!(kept, "return {}");
}

#[test]
fn the_types_are_written_when_they_differ() {
    let folder = Folder::new("types");
    let dir = folder.path();
    let path = dir.join("tonish.d.luau");
    let first = write_types(dir).unwrap();
    let unchanged = write_types(dir).unwrap();
    fs::write(&path, "-- an older tonish's types").unwrap();
    let older = write_types(dir).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!((first, unchanged, older), (true, false, true));
    assert_eq!(text, TYPES);
}

/// `spacer.unused` counted the spacers in the settings' list of the
/// widgets on no part, or listed them in an older tonish: whichever it is,
/// from the user's file or the window's, it loads, and the window's next
/// write leaves it out.
#[test]
fn a_file_that_still_counts_unused_spacers_loads() {
    for unused in ["2", "60", "{}", r#"{ "spacer", "spacer" }"#] {
        let text = format!("return {{ spacer = {{ width = 30, unused = {unused} }} }}");
        for config in [over(&text, None), over("return {}", Some(&text))] {
            assert_eq!(config.spacer.width, 30.0, "{unused}");
        }
        let lua = state(&stand_in(), DEFAULT_PROFILE).unwrap();
        let mine = run(&lua, &text, "=config.luau").unwrap();
        assert_eq!(retire(&mine), Ok(vec!["spacer.unused"]), "{unused}");
        let changes = crate::changes::Changes::parse(&text).unwrap();
        assert!(!changes.sets("spacer.unused"), "{unused}");
        assert!(changes.sets("spacer.width"), "{unused}");
        assert!(!changes.luau().contains("unused"), "{}", changes.luau());
    }
}

/// A preset as the shipped file has it: the pump's and the fan's liquid and
/// CPU curves, both on the liquid, the screen on the liquid at
/// `brightness`, and the lighting.
fn nzxt_preset(
    [pump_liquid, pump_cpu]: [[(f32, f32); 4]; 2],
    [fan_liquid, fan_cpu]: [[(f32, f32); 4]; 2],
    brightness: f32,
    (effect, colors, speed): (NzxtEffect, &[u32], NzxtSpeed),
) -> NzxtPreset {
    let curves = |liquid: [(f32, f32); 4], cpu: [(f32, f32); 4]| NzxtCurves {
        source: NzxtSource::Liquid,
        liquid: liquid.to_vec(),
        cpu: cpu.to_vec(),
    };
    NzxtPreset {
        pump: curves(pump_liquid, pump_cpu),
        fan: curves(fan_liquid, fan_cpu),
        screen: NzxtScreen {
            show: NzxtShows::Liquid,
            picture: String::new(),
            brightness,
        },
        lighting: NzxtLighting {
            effect,
            colors: colors.iter().map(|&c| Rgba::from_hex(c, 1.0)).collect(),
            speed,
        },
    }
}
