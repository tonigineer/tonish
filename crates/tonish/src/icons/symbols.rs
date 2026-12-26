//! The icons tonish draws, on the bar, on the panels and in their chrome,
//! as against the apps' icons the theme has: each a symbol on a 24-unit
//! grid with 2.75 units of margin, in one of the styles the settings'
//! `icons.style` picks, written as an SVG and drawn with resvg in white,
//! once for each size, or a set's drawing of it where `icons.set` picks
//! one. A new colour, as each frame of a scheme crossing over into another
//! brings, only colours what was drawn.
//!
//! SVG rather than signed distances worked out on the CPU, or boxes and
//! rings the GPU draws: the styles come from a page of SVGs the user chose
//! them from, so that what was chosen is what is drawn, and resvg brings
//! the masks, caps and joins they need, which would each be a distance of
//! its own for every style.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, Rgba, Scene};
use serde::Deserialize;

use super::logos::Logo;
use super::sets::{Drawing, IconSet, StandIn};
use crate::config::{BadgeColors, BadgeCorner, BadgeStyle, Config};
use crate::sync::lock;
use crate::theme::Theme;
use crate::widgets::Pen;

/// How much of its box a symbol's ink spans, from 2.75 to 21.25 of its 24
/// units, which a badge on its corner is sized and placed from.
pub const INK: f32 = 18.5 / 24.0;

/// The inside of [`Symbol::Battery`]'s body, on its 24-unit grid: its
/// left, top, right and bottom, clear of the boldest style's line, which
/// the battery's widget fills from the left to the level.
pub const BATTERY_INSIDE: [f32; 4] = [5.0, 9.25, 16.5, 14.75];

/// How opaque the Duotone style's fill is, of the icon's colour, which the
/// bar's Duotone meter fills its outline with too.
pub const FAINT: f32 = 0.28;

/// An icon tonish draws, on the bar, on a panel or in the chrome round the
/// panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Cpu,
    Memory,
    Gpu,
    /// A drive with a line across and a light, for the disks, and a pulse,
    /// for how busy they are.
    Drive,
    Activity,
    /// A box, for packages to update.
    Package,
    /// A magnifying glass, for the launcher.
    Search,
    Bluetooth,
    BluetoothOff,
    /// A speaker with this many of its two waves lit, 0 to 2.
    Speaker(u8),
    Muted,
    Mic,
    MicMuted,
    /// A VPN's shield up; with a check, for one that carries the traffic;
    /// in outline and struck through, for none.
    Shield,
    Guarded,
    Unguarded,
    Wired,
    /// Three by three dots, for Tailscale's tailnet. No set draws one, as
    /// none has Tailscale's mark, so every set takes tonish's own.
    Tailnet,
    /// Wi-Fi's fan with this many of its three arcs lit, 0 to 3.
    Wifi(u8),
    Offline,
    /// A cog, for the settings.
    Gear,
    Clock,
    /// A leaf of a calendar, for the week.
    Calendar,
    Thermometer,
    /// A drop of water, for a liquid cooler's liquid.
    Droplet,
    /// Three bars rising, for a ping.
    Ping,
    /// An arrow up and one down, for what is sent and what is received.
    Upload,
    Download,
    Headphones,
    Display,
    Gamepad,
    Keyboard,
    Mouse,
    Phone,
    /// A speech bubble, a terminal, a note and a stack of layers, for the
    /// special workspaces by what their names say they hold.
    Chat,
    Terminal,
    Music,
    Layers,
    /// How a workspace's windows tile, by Hyprland's layouts: a main window
    /// beside the rest, columns on a strip wider than the monitor, each
    /// window split from the last, and one window over the others; and two
    /// windows apart, for a layout from Lua or a plugin. No set draws
    /// tilings, and a set's nearest grid would say none of them, so every
    /// set takes tonish's own.
    LayoutMaster,
    LayoutScrolling,
    LayoutDwindle,
    LayoutMonocle,
    LayoutOther,
    /// A bolt, for the fastest server, a power limit raised, or the
    /// performance power mode.
    Bolt,
    /// The other power modes: a leaf, for the power saver, and a gauge with
    /// its needle at the middle, for balanced; the gauge struck through, for
    /// no power mode at all.
    Leaf,
    Gauge,
    GaugeOff,
    /// The bolt and the leaf struck through, for a power mode that can't be
    /// set.
    BoltOff,
    LeafOff,
    /// A battery on its side, empty, which the battery's widget fills to
    /// its level over [`BATTERY_INSIDE`]; and struck through, for none.
    Battery,
    BatteryOff,
    /// An arrow round, to look again.
    Refresh,
    /// An arrow down into a tray, to update.
    Install,
    /// A page of news.
    News,
    /// A bell, for notifications, and a crescent moon, for Do not disturb.
    Bell,
    Moon,
    /// A sun, for the monitors' brightness.
    Sun,
    /// A square, to stop.
    Stop,
    /// A circle struck through, to leave a package out, and one with a
    /// plus, to take it in again.
    Exclude,
    Include,
    /// An arrow out of a box, to open something elsewhere, as in the
    /// browser.
    External,
    /// What the traffic's interfaces are: a tunnel's padlock, a bridge's
    /// three nodes on a line, the containers' boxes, the loopback's loop,
    /// and a cloud for any other virtual one.
    Lock,
    Bridge,
    Container,
    Loopback,
    Virtual,
    /// A card's close button, and the pin it turns into once pinned.
    Close,
    Pin,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    /// A chevron up over one down, as a button that opens a menu has.
    ChevronsUpDown,
    Check,
    Plus,
    /// An arrow back, which drops a change.
    Undo,
    /// The power menu's entries, beside the padlock and the moon, which
    /// lock and sleep: the power symbol, a door with an arrow out of it, an
    /// arrow round the other way from [`Symbol::Refresh`], a snowflake for
    /// hibernating, a chip for the firmware's setup, and the moon with a
    /// snowflake beside it, and with an arrow on to one, for sleeping that
    /// hibernates too, at once and later.
    Power,
    LogOut,
    Restart,
    Hibernate,
    Firmware,
    HybridSleep,
    SleepThenHibernate,
    /// The settings' areas that no widget's symbol stands for: a painter's
    /// palette for how tonish looks, a monitor with a bar along its top for
    /// the bar, and an i in a circle for what tonish says of itself.
    Palette,
    Bar,
    Info,
    /// A cup with steam over it, for staying awake.
    Cup,
    /// A play mark on a screen, for the video. No set draws one tonish's
    /// own wouldn't say better, so every set takes it.
    Film,
    /// A video's controls: the play arrow and the pause's two bars, and a
    /// box's four corners pointing out, to fill the monitor, and in, back
    /// to its card. No set in `assets/icons/` holds them, so every set
    /// takes tonish's own.
    Play,
    Pause,
    Fullscreen,
    Windowed,
    /// An app's logo, for its icon in the tray. No set draws one, so every
    /// set takes tonish's own.
    Logo(Logo),
    /// A rounded square, for the tray's icon of an app it has no logo
    /// for, which the app's first letter is written on, apart from it,
    /// since a letter is no part.
    Tile,
}

impl Symbol {
    pub const ALL: [Symbol; 105] = [
        Symbol::Cpu,
        Symbol::Memory,
        Symbol::Gpu,
        Symbol::Drive,
        Symbol::Activity,
        Symbol::Package,
        Symbol::Search,
        Symbol::Bluetooth,
        Symbol::BluetoothOff,
        Symbol::Speaker(0),
        Symbol::Speaker(1),
        Symbol::Speaker(2),
        Symbol::Muted,
        Symbol::Mic,
        Symbol::MicMuted,
        Symbol::Shield,
        Symbol::Guarded,
        Symbol::Unguarded,
        Symbol::Wired,
        Symbol::Tailnet,
        Symbol::Wifi(0),
        Symbol::Wifi(1),
        Symbol::Wifi(2),
        Symbol::Wifi(3),
        Symbol::Offline,
        Symbol::Gear,
        Symbol::Clock,
        Symbol::Calendar,
        Symbol::Thermometer,
        Symbol::Droplet,
        Symbol::Ping,
        Symbol::Upload,
        Symbol::Download,
        Symbol::Headphones,
        Symbol::Display,
        Symbol::Gamepad,
        Symbol::Keyboard,
        Symbol::Mouse,
        Symbol::Phone,
        Symbol::Chat,
        Symbol::Terminal,
        Symbol::Music,
        Symbol::Layers,
        Symbol::LayoutMaster,
        Symbol::LayoutScrolling,
        Symbol::LayoutDwindle,
        Symbol::LayoutMonocle,
        Symbol::LayoutOther,
        Symbol::Bolt,
        Symbol::Leaf,
        Symbol::Gauge,
        Symbol::GaugeOff,
        Symbol::BoltOff,
        Symbol::LeafOff,
        Symbol::Battery,
        Symbol::BatteryOff,
        Symbol::Refresh,
        Symbol::Install,
        Symbol::News,
        Symbol::Bell,
        Symbol::Moon,
        Symbol::Sun,
        Symbol::Stop,
        Symbol::Exclude,
        Symbol::Include,
        Symbol::External,
        Symbol::Lock,
        Symbol::Bridge,
        Symbol::Container,
        Symbol::Loopback,
        Symbol::Virtual,
        Symbol::Close,
        Symbol::Pin,
        Symbol::ChevronLeft,
        Symbol::ChevronRight,
        Symbol::ChevronDown,
        Symbol::ChevronsUpDown,
        Symbol::Check,
        Symbol::Plus,
        Symbol::Undo,
        Symbol::Power,
        Symbol::LogOut,
        Symbol::Restart,
        Symbol::Hibernate,
        Symbol::Firmware,
        Symbol::HybridSleep,
        Symbol::SleepThenHibernate,
        Symbol::Cup,
        Symbol::Film,
        Symbol::Play,
        Symbol::Pause,
        Symbol::Fullscreen,
        Symbol::Windowed,
        Symbol::Palette,
        Symbol::Bar,
        Symbol::Info,
        Symbol::Logo(Logo::Nextcloud),
        Symbol::Logo(Logo::Steam),
        Symbol::Logo(Logo::AusweisApp),
        Symbol::Logo(Logo::Vesktop),
        Symbol::Logo(Logo::Signal),
        Symbol::Logo(Logo::Spotify),
        Symbol::Logo(Logo::ProtonVpn),
        Symbol::Logo(Logo::Blueman),
        Symbol::Tile,
    ];

    /// The speaker at a volume `share` of its most, 1 at full, its waves
    /// lit by how loud it is; struck through while `muted`.
    pub fn speaker(share: f32, muted: bool) -> Symbol {
        match share {
            _ if muted => Symbol::Muted,
            ..0.01 => Symbol::Speaker(0),
            ..0.5 => Symbol::Speaker(1),
            _ => Symbol::Speaker(2),
        }
    }

    fn parts(self) -> Vec<Part> {
        match self {
            Symbol::Cpu | Symbol::Firmware => vec![
                shape(rect(6.0, 6.0, 12.0, 12.0, 2.0)),
                cut(rect(9.75, 9.75, 4.5, 4.5, 0.8), true),
                line(
                    "M9.5 2.75V6M14.5 2.75V6M9.5 18v3.25M14.5 18v3.25M2.75 9.5H6M2.75 14.5H6M18 9.5h3.25M18 14.5h3.25",
                ),
            ],
            Symbol::Memory => vec![
                shape(rect(2.75, 6.5, 18.5, 9.5, 1.6)),
                cut(rect(6.0, 9.25, 2.75, 4.0, 0.5), true),
                cut(rect(10.63, 9.25, 2.75, 4.0, 0.5), true),
                cut(rect(15.25, 9.25, 2.75, 4.0, 0.5), true),
                line("M6.5 16v2.75M10 16v2.75M14 16v2.75M17.5 16v2.75"),
            ],
            Symbol::Gpu => vec![
                shape(rect(5.0, 6.5, 16.25, 10.5, 1.8)),
                cut(Outline::Circle(14.25, 11.75, 2.9), false),
                dot(Outline::Circle(14.25, 11.75, 0.9)),
                line("M2.75 5h2.25v14.5M8.5 19.5h5.5"),
            ],
            Symbol::Drive => vec![
                shape(rect(3.0, 6.25, 18.0, 11.5, 2.25)),
                cut(Outline::Path("M3 13.25h18"), false),
                cut(Outline::Path("M6.5 15.5h4"), false),
                cut(Outline::Circle(17.0, 15.5, 0.85), true),
            ],
            Symbol::Activity => vec![line("M2.75 12h4l2.5-6.5 5 13 2.5-6.5h4.5")],
            Symbol::Package => vec![
                shape(rect(3.0, 4.5, 18.0, 4.5, 1.2)),
                shape(Outline::Path(
                    "M4.75 9V18.25A1.75 1.75 0 0 0 6.5 20H17.5A1.75 1.75 0 0 0 19.25 18.25V9Z",
                )),
                cut(Outline::Path("M10 13h4"), false),
            ],
            Symbol::Search => vec![
                line("M16.5 10.5a6 6 0 1 1-12 0a6 6 0 1 1 12 0Z"),
                line("M15 15l5.25 5.25"),
            ],
            Symbol::Bluetooth => vec![line(RUNE)],
            Symbol::BluetoothOff => vec![line(RUNE).dim(true), line(SLASH)],
            Symbol::Speaker(waves) => vec![
                shape(Outline::Path(SPEAKER)),
                line(WAVE[0]).dim(waves < 1),
                line(WAVE[1]).dim(waves < 2),
            ],
            Symbol::Muted => vec![
                shape(Outline::Path(SPEAKER)),
                line("M15.5 9.5l5 5M20.5 9.5l-5 5"),
            ],
            Symbol::Mic => vec![shape(rect(9.0, 3.0, 6.0, 11.0, 3.0)), line(HOLDER)],
            Symbol::MicMuted => vec![
                shape(rect(9.0, 3.0, 6.0, 11.0, 3.0)),
                line(HOLDER),
                line(SLASH),
            ],
            Symbol::Shield => vec![shape(Outline::Path(SHIELD))],
            Symbol::Guarded => vec![
                shape(Outline::Path(SHIELD)),
                cut(Outline::Path("M8.75 12l2.25 2.25 4.25-4.5"), false),
            ],
            Symbol::Unguarded => vec![line(SHIELD), line(SLASH)],
            Symbol::Wired => vec![
                shape(rect(9.0, 3.0, 6.0, 5.0, 1.0)),
                shape(rect(3.0, 16.0, 6.0, 5.0, 1.0)),
                shape(rect(15.0, 16.0, 6.0, 5.0, 1.0)),
                line("M12 8v4M6 16v-4h12v4"),
            ],
            Symbol::Tailnet => [5.0, 12.0, 19.0]
                .into_iter()
                .flat_map(|y| [5.0, 12.0, 19.0].map(|x| dot(Outline::Circle(x, y, 2.25))))
                .collect(),
            Symbol::Wifi(arcs) => wifi(arcs),
            Symbol::Offline => struck(wifi(0)),
            Symbol::Gear => vec![
                shape(Outline::Path(GEAR)),
                cut(Outline::Circle(12.0, 12.0, 3.0), true),
            ],
            Symbol::Clock => vec![
                shape(Outline::Circle(12.0, 12.0, 9.25)),
                cut(Outline::Path("M12 7.25V12l3.25 2.25"), false),
            ],
            Symbol::Calendar => vec![
                shape(rect(3.25, 4.75, 17.5, 16.5, 2.25)),
                cut(Outline::Path("M3.25 10h17.5"), false),
                line("M8 2.75v4M16 2.75v4"),
            ],
            Symbol::Thermometer => vec![
                shape(Outline::Path(
                    "M10 4.75a2 2 0 0 1 4 0v8.5a4.25 4.25 0 1 1-4 0Z",
                )),
                cut(Outline::Path("M12 9v8"), false),
            ],
            Symbol::Droplet => vec![
                shape(Outline::Path(
                    "M12 2.75C9 6.75 5.75 10.25 5.75 14.5a6.25 6.25 0 0 0 12.5 0C18.25 10.25 15 6.75 12 2.75Z",
                )),
                cut(
                    Outline::Path("M9.25 14.75a2.75 2.75 0 0 0 2.75 2.75"),
                    false,
                ),
            ],
            Symbol::Ping => vec![
                shape(rect(3.25, 15.0, 3.5, 6.0, 1.0)),
                shape(rect(10.25, 9.5, 3.5, 11.5, 1.0)),
                shape(rect(17.25, 3.0, 3.5, 18.0, 1.0)),
            ],
            Symbol::Upload => vec![line("M12 19.75V4.25M5.75 10.5L12 4.25l6.25 6.25")],
            Symbol::Download => vec![line("M12 4.25v15.5M5.75 13.5L12 19.75l6.25-6.25")],
            Symbol::Headphones => vec![
                line("M3.75 15v-3a8.25 8.25 0 0 1 16.5 0v3"),
                shape(rect(2.75, 13.5, 5.25, 7.75, 1.75)),
                shape(rect(16.0, 13.5, 5.25, 7.75, 1.75)),
            ],
            Symbol::Display => vec![
                shape(rect(2.75, 3.75, 18.5, 12.75, 2.0)),
                line("M12 16.5v4M7.75 20.5h8.5"),
            ],
            Symbol::Gamepad => vec![
                shape(Outline::Path(GAMEPAD)),
                cut(Outline::Path("M7.75 9.75v3.5M6 11.5h3.5"), false),
                cut(Outline::Circle(15.5, 10.25, 0.85), true),
                cut(Outline::Circle(17.5, 12.5, 0.85), true),
            ],
            Symbol::Keyboard => vec![
                shape(rect(2.75, 6.0, 18.5, 12.0, 2.0)),
                cut(
                    Outline::Path("M6.75 10h.01M10 10h.01M14 10h.01M17.25 10h.01M8 14h8"),
                    false,
                ),
            ],
            Symbol::Mouse => vec![
                shape(rect(6.0, 2.75, 12.0, 18.5, 6.0)),
                cut(Outline::Path("M12 6.75v3.5"), false),
            ],
            Symbol::Phone => vec![
                shape(rect(6.25, 2.75, 11.5, 18.5, 2.5)),
                cut(Outline::Path("M10.75 18h2.5"), false),
            ],
            Symbol::Chat => vec![shape(Outline::Path(
                "M6 4h12a3 3 0 0 1 3 3v7.5a3 3 0 0 1-3 3h-7.5L6 21.25V17.5a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3Z",
            ))],
            Symbol::Terminal => vec![
                shape(rect(2.75, 4.0, 18.5, 16.0, 2.5)),
                cut(Outline::Path("M7 9l3 3-3 3"), false),
                cut(Outline::Path("M12.5 15.25h4.5"), false),
            ],
            Symbol::Music => vec![
                line("M9 17.5V5.75l11.25-2.5V15"),
                shape(Outline::Circle(6.25, 17.5, 2.75)),
                shape(Outline::Circle(17.5, 15.0, 2.75)),
            ],
            Symbol::Palette => vec![
                shape(Outline::Path(
                    "M12 21.25a9.25 9.25 0 0 1 0-18.5a9.25 8.3 0 0 1 9.25 8.3a4.65 4.65 0 0 1-4.65 4.65h-2.1a1.6 1.6 0 0 0-1.3 2.6l.3.35a1.6 1.6 0 0 1-1.5 2.6Z",
                )),
                cut(
                    Outline::Path("M13.4 6.9h.01M17.1 10.6h.01M6.9 12.5h.01M8.75 7.85h.01"),
                    false,
                ),
            ],
            Symbol::Bar => vec![
                shape(rect(2.75, 4.75, 18.5, 14.5, 2.5)),
                cut(Outline::Path("M2.75 9.5h18.5"), false),
            ],
            Symbol::Info => vec![
                shape(Outline::Circle(12.0, 12.0, 9.25)),
                cut(Outline::Path("M12 11.25v5.25M12 7.75h.01"), false),
            ],
            Symbol::Layers => vec![
                shape(Outline::Path("M12 3l9 4.75-9 4.75-9-4.75Z")),
                line("M3 12l9 4.75 9-4.75M3 16.5l9 4.75 9-4.75"),
            ],
            Symbol::LayoutMaster => vec![
                shape(rect(2.75, 4.75, 18.5, 14.5, 2.5)),
                cut(Outline::Path("M12 4.75v14.5M12 12h9.25"), false),
            ],
            Symbol::LayoutScrolling => vec![
                shape(rect(6.5, 4.75, 11.0, 14.5, 2.25)),
                cut(Outline::Path("M12 4.75v14.5"), false),
                dot(Outline::Circle(3.7, 9.5, 0.95)),
                dot(Outline::Circle(3.7, 14.5, 0.95)),
                dot(Outline::Circle(20.3, 9.5, 0.95)),
                dot(Outline::Circle(20.3, 14.5, 0.95)),
            ],
            Symbol::LayoutDwindle => vec![
                shape(rect(2.75, 4.75, 18.5, 14.5, 2.5)),
                cut(Outline::Path("M11 4.75v14.5M11 12h10.25M16 12v7.25"), false),
            ],
            Symbol::LayoutMonocle => vec![
                shape(rect(2.75, 7.0, 16.25, 12.25, 2.5)),
                line("M5.75 4h12.75a2.75 2.75 0 0 1 2.75 2.75v9.5"),
            ],
            // The front window's outline cut round it too, so that the solid
            // styles keep the two apart where they overlap.
            Symbol::LayoutOther => vec![
                shape(rect(2.75, 4.75, 12.0, 9.0, 2.0)),
                cut(rect(9.25, 10.25, 12.0, 9.0, 2.0), false),
                shape(rect(9.25, 10.25, 12.0, 9.0, 2.0)),
            ],
            Symbol::Bolt => bolt(),
            Symbol::Leaf => leaf(),
            Symbol::Gauge => gauge(),
            Symbol::GaugeOff => struck(gauge()),
            Symbol::BoltOff => struck(bolt()),
            Symbol::LeafOff => struck(leaf()),
            Symbol::Battery => battery(),
            Symbol::BatteryOff => struck(battery()),
            Symbol::Refresh => vec![line(
                "M19.75 12a7.75 7.75 0 1 1-2.27-5.48L20 9M20 4.25V9h-4.75",
            )],
            Symbol::Install => vec![line(
                "M12 3.25v11M7.5 10l4.5 4.5 4.5-4.5M3.75 15v3.25a2.5 2.5 0 0 0 2.5 2.5h11.5a2.5 2.5 0 0 0 2.5-2.5V15",
            )],
            Symbol::News => vec![
                shape(rect(4.0, 2.75, 16.0, 18.5, 2.25)),
                cut(Outline::Path("M8 7.5h8M8 11.5h8M8 15.5h5"), false),
            ],
            Symbol::Bell => vec![
                shape(Outline::Path(
                    "M12 3a6 6 0 0 1 6 6v3.75l1.75 3a.75.75 0 0 1-.65 1.12H4.9a.75.75 0 0 1-.65-1.12L6 12.75V9a6 6 0 0 1 6-6Z",
                )),
                line("M10 19.75a2.25 2.25 0 0 0 4 0"),
            ],
            Symbol::Moon => vec![shape(Outline::Path(
                "M20 14.5A8.5 8.5 0 1 1 9.5 4a8 8 0 0 0 10.5 10.5Z",
            ))],
            Symbol::Sun => vec![shape(Outline::Circle(12.0, 12.0, 4.25)), line(RAYS)],
            Symbol::Stop => vec![shape(rect(5.0, 5.0, 14.0, 14.0, 2.5))],
            Symbol::Exclude => vec![
                shape(Outline::Circle(12.0, 12.0, 9.0)),
                cut(Outline::Path("M5.75 5.75l12.5 12.5"), false),
            ],
            Symbol::Include => vec![
                shape(Outline::Circle(12.0, 12.0, 9.0)),
                cut(Outline::Path("M12 7.5v9M7.5 12h9"), false),
            ],
            Symbol::External => vec![line(
                "M10.5 4.25H6.5a3 3 0 0 0-3 3v10.25a3 3 0 0 0 3 3h10.25a3 3 0 0 0 3-3V13.5M14.25 3.5h6.25v6.25M20.5 3.5l-8.75 8.75",
            )],
            Symbol::Lock => vec![
                shape(rect(4.5, 10.25, 15.0, 11.0, 2.25)),
                line("M8 10.25V7a4 4 0 0 1 8 0v3.25"),
                cut(Outline::Path("M12 14.5v2.5"), false),
            ],
            Symbol::Bridge => vec![
                shape(Outline::Circle(5.0, 12.0, 2.25)),
                shape(Outline::Circle(12.0, 12.0, 2.25)),
                shape(Outline::Circle(19.0, 12.0, 2.25)),
                line("M7.25 12h2.5M14.25 12h2.5"),
            ],
            Symbol::Container => vec![
                shape(rect(3.25, 3.25, 7.75, 7.75, 1.5)),
                shape(rect(13.0, 3.25, 7.75, 7.75, 1.5)),
                shape(rect(3.25, 13.0, 7.75, 7.75, 1.5)),
                shape(rect(13.0, 13.0, 7.75, 7.75, 1.5)),
            ],
            Symbol::Loopback => vec![
                line("M18.25 12a7.25 7.25 0 1 1-14.5 0a7.25 7.25 0 1 1 14.5 0"),
                dot(Outline::Circle(18.25, 12.0, 2.5)),
            ],
            Symbol::Virtual => vec![shape(Outline::Path(
                "M7.25 19A4 4 0 0 1 7.3 11A5.25 5.25 0 0 1 17.69 11.06A4 4 0 0 1 17 19Z",
            ))],
            Symbol::Close => vec![line("M6.5 6.5l11 11M17.5 6.5l-11 11")],
            Symbol::Pin => vec![
                shape(Outline::Path(
                    "M8.25 2.75h7.5a.75.75 0 0 1 0 1.5H14.5v5.5l3.75 3.75v1.5H5.75V13.5L9.5 9.75v-5.5H8.25a.75.75 0 0 1 0-1.5Z",
                )),
                line("M12 15v6.25"),
            ],
            Symbol::ChevronLeft => vec![line("M14.5 5.5L8 12l6.5 6.5")],
            Symbol::ChevronRight => vec![line("M9.5 5.5L16 12l-6.5 6.5")],
            Symbol::ChevronDown => vec![line("M5.5 9.5L12 16l6.5-6.5")],
            Symbol::ChevronsUpDown => vec![line("M7.5 9L12 4.5 16.5 9M7.5 15l4.5 4.5 4.5-4.5")],
            Symbol::Check => vec![line("M4.75 12.5l4.75 4.75L19.25 7.5")],
            Symbol::Plus => vec![line("M12 5v14M5 12h14")],
            Symbol::Undo => vec![line(
                "M9 4.5L4.75 8.75 9 13M4.75 8.75h9.5a5.75 5.75 0 0 1 0 11.5H9.5",
            )],
            Symbol::Power => vec![line("M12 3.75v8M7.02 6.81A7.75 7.75 0 1 0 16.98 6.81")],
            // The door open on its left, which the solid styles fill shut.
            Symbol::LogOut => vec![
                shape(Outline::Path(
                    "M13.75 3.25h4.5a2.5 2.5 0 0 1 2.5 2.5v12.5a2.5 2.5 0 0 1-2.5 2.5h-4.5",
                )),
                line("M16 12H4.25M8.25 8l-4 4 4 4"),
            ],
            Symbol::Restart => vec![line("M4.25 12a7.75 7.75 0 1 0 2.27-5.48L4 9M4 4.25V9h4.75")],
            Symbol::Hibernate => vec![line(SNOWFLAKE)],
            Symbol::HybridSleep => vec![
                shape(Outline::Path(
                    "M16.6 12.3A7 7 0 1 1 8.8 3.6a6 6 0 0 0 7.8 8.7Z",
                )),
                line("M18.25 15v6M15.65 16.5l5.2 3M15.65 19.5l5.2-3"),
            ],
            Symbol::SleepThenHibernate => vec![
                shape(Outline::Path(
                    "M13.14 9.91A5.25 5.25 0 1 1 7.29 3.39a4.5 4.5 0 0 0 5.85 6.53Z",
                )),
                line("M4.75 17.75h7.75M10.25 15.25l2.5 2.5-2.5 2.5"),
                line("M18 14.5v6.5M15.19 16.13l5.62 3.25M15.19 19.38l5.62-3.25"),
            ],
            Symbol::Cup => vec![
                shape(Outline::Path(
                    "M3.75 9.5h12.5v6.25a4.75 4.75 0 0 1-4.75 4.75h-3a4.75 4.75 0 0 1-4.75-4.75Z",
                )),
                line("M16.25 11.25h1.5a2.75 2.75 0 0 1 0 5.5h-1.5"),
                line("M7.75 6.75c-1-1.1 1-2.15 0-3.5M12.25 6.75c-1-1.1 1-2.15 0-3.5"),
            ],
            Symbol::Film => vec![
                shape(rect(2.75, 4.75, 18.5, 14.5, 3.5)),
                cut(Outline::Path("M10 9v6l5.25-3Z"), true),
            ],
            // Its middle right of the box's, where the eye puts a
            // triangle's, as players draw it.
            Symbol::Play => vec![shape(Outline::Path("M7 4.5v15l12.75-7.5Z"))],
            Symbol::Pause => vec![
                shape(rect(6.0, 4.5, 4.25, 15.0, 1.25)),
                shape(rect(13.75, 4.5, 4.25, 15.0, 1.25)),
            ],
            Symbol::Fullscreen => vec![line(
                "M4.25 9.75V4.25h5.5M14.25 4.25h5.5v5.5M19.75 14.25v5.5h-5.5M9.75 19.75h-5.5v-5.5",
            )],
            Symbol::Windowed => vec![line(
                "M9.75 4.25v5.5h-5.5M19.75 9.75h-5.5v-5.5M14.25 19.75v-5.5h5.5M4.25 14.25h5.5v5.5",
            )],
            Symbol::Logo(logo) => logo.parts(),
            Symbol::Tile => vec![shape(rect(3.25, 3.25, 17.5, 17.5, 4.5))],
        }
    }
}

const SHIELD: &str =
    "M12 3l7.25 2.75v5.5c0 4.6-3.05 8.1-7.25 9.75-4.2-1.65-7.25-5.15-7.25-9.75v-5.5Z";
const RUNE: &str = "M6.75 7.5L17 16.25 12 20.75V3.25L17 7.75 6.75 16.5";
const SPEAKER: &str =
    "M3.75 9.25h3.5L12 5v14l-4.75-4.25h-3.5a.75.75 0 0 1-.75-.75v-4a.75.75 0 0 1 .75-.75Z";
const WAVE: [&str; 2] = [
    "M15.25 9.25a4 4 0 0 1 0 5.5",
    "M18 6.25a8.25 8.25 0 0 1 0 11.5",
];
const ARC: [&str; 3] = [
    "M8.82 16.07A4.5 4.5 0 0 1 15.18 16.07",
    "M5.99 13.24A8.5 8.5 0 0 1 18.01 13.24",
    "M3.16 10.41A12.5 12.5 0 0 1 20.84 10.41",
];
/// The microphone's holder, its stem and its foot.
const HOLDER: &str = "M5.75 11a6.25 6.25 0 0 0 12.5 0M12 17.25V21M9 21h6";
const SLASH: &str = "M3.75 3.75l16.5 16.5";
/// Three arms through the middle, 8.75 units long either way, each with a
/// chevron 5.5 units out.
const SNOWFLAKE: &str = "M12 3.25V20.75M19.58 7.62L4.42 16.38M19.58 16.38L4.42 7.63M14.12 4.38L12 6.5L9.88 4.38M19.66 10.03L16.76 9.25L17.54 6.35M17.54 17.65L16.76 14.75L19.66 13.97M9.88 19.62L12 17.5L14.12 19.62M4.34 13.97L7.24 14.75L6.46 17.65M6.46 6.35L7.24 9.25L4.34 10.03";
/// Eight rays round the sun's disc, from 7 units out to 9.25.
const RAYS: &str = "M12 2.75V5M12 19v2.25M2.75 12H5M19 12h2.25M5.46 5.46l1.59 1.59M16.95 16.95l1.59 1.59M5.46 18.54l1.59-1.59M16.95 7.05l1.59-1.59";
/// Eight teeth, between a root circle of 7 units and the teeth's ends at
/// 9.25.
const GEAR: &str = "M10.31 5.21L10.47 2.88A9.25 9.25 0 0 1 13.53 2.88L13.69 5.21A7 7 0 0 1 15.61 6L17.37 4.47A9.25 9.25 0 0 1 19.53 6.63L18 8.39A7 7 0 0 1 18.79 10.31L21.12 10.47A9.25 9.25 0 0 1 21.12 13.53L18.79 13.69A7 7 0 0 1 18 15.61L19.53 17.37A9.25 9.25 0 0 1 17.37 19.53L15.61 18A7 7 0 0 1 13.69 18.79L13.53 21.12A9.25 9.25 0 0 1 10.47 21.12L10.31 18.79A7 7 0 0 1 8.39 18L6.63 19.53A9.25 9.25 0 0 1 4.47 17.37L6 15.61A7 7 0 0 1 5.21 13.69L2.88 13.53A9.25 9.25 0 0 1 2.88 10.47L5.21 10.31A7 7 0 0 1 6 8.39L4.47 6.63A9.25 9.25 0 0 1 6.63 4.47L8.39 6A7 7 0 0 1 10.31 5.21Z";
const GAMEPAD: &str = "M8.25 6h7.5c2.75 0 4.2 1.5 4.6 3.9l.75 5.2c.25 1.9-1.1 3.15-2.7 3.15-.95 0-1.7-.45-2.25-1.2L15 15.75H9l-1.15 1.3c-.55.75-1.3 1.2-2.25 1.2-1.6 0-2.95-1.25-2.7-3.15l.75-5.2C4.05 7.5 5.5 6 8.25 6Z";

fn bolt() -> Vec<Part> {
    vec![shape(Outline::Path(
        "M13.25 2.75 4.5 13.75h6.75l-1 7.5 9.25-11.25h-6.75Z",
    ))]
}

/// The body as a line in every style, so that the solid styles leave its
/// inside open for the widget's fill, and the terminal at its right end.
fn battery() -> Vec<Part> {
    vec![
        line(
            "M5.25 7h11a2.5 2.5 0 0 1 2.5 2.5v5a2.5 2.5 0 0 1-2.5 2.5h-11a2.5 2.5 0 0 1-2.5-2.5v-5a2.5 2.5 0 0 1 2.5-2.5Z",
        ),
        shape(rect(19.75, 10.0, 1.5, 4.0, 0.75)),
    ]
}

fn leaf() -> Vec<Part> {
    vec![
        shape(Outline::Path(
            "M6.5 17.5C4.5 11 9 4.5 20.75 3.25C19.5 15 13 19.5 6.5 17.5Z",
        )),
        cut(Outline::Path("M8 16l7.5-7.5"), false),
        line("M6.5 17.5l-3.25 3.25"),
    ]
}

/// `parts` faint under a slash, as an "off".
fn struck(parts: Vec<Part>) -> Vec<Part> {
    let mut parts: Vec<Part> = parts.into_iter().map(|p| p.dim(true)).collect();
    parts.push(line(SLASH));
    parts
}

/// A dial three quarters round, open at its foot, with a tick at either
/// side and its needle upright, at the middle.
fn gauge() -> Vec<Part> {
    vec![
        shape(Outline::Path("M5.64 19.61A9 9 0 1 1 18.36 19.61Z")),
        cut(
            Outline::Path("M12 15.75V8.75M6.5 13.75H8M16 13.75h1.5"),
            false,
        ),
        cut(Outline::Circle(12.0, 15.75, 1.75), true),
    ]
}

/// Wi-Fi's dot, and its three arcs, those past `arcs` dim.
fn wifi(arcs: u8) -> Vec<Part> {
    let mut parts = vec![dot(Outline::Circle(12.0, 19.25, 1.35))];
    parts.extend((0..3).map(|i| line(ARC[i]).dim(usize::from(arcs) <= i)));
    parts
}

/// What a part of a symbol is, which decides how each style draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// A closed outline, which the solid styles fill and the others stroke.
    Shape,
    /// A detail of a shape, which the solid styles cut out of it, its
    /// inside where it is closed and a stroke along it where it is open,
    /// and the others stroke.
    Cut { closed: bool },
    /// A stroke in every style.
    Line,
    /// Filled in every style.
    Dot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Outline {
    Path(&'static str),
    /// Its left, top, width, height and corner radius.
    Rect(f32, f32, f32, f32, f32),
    /// Its centre and radius.
    Circle(f32, f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Part {
    role: Role,
    outline: Outline,
    /// Shown faintly, as a Wi-Fi arc the signal doesn't reach.
    dim: bool,
}

impl Part {
    fn dim(self, dim: bool) -> Self {
        Self { dim, ..self }
    }
}

/// The colour `color` names in `icons.color`'s words, in `theme`, so that
/// a widget with a colour of its own reads them as the bar's icons do.
pub fn ink(color: &str, theme: &Theme) -> Rgba {
    let text = theme.on_surface.alpha(0.9);
    match color {
        "text" => text,
        "dimmed" => theme.on_surface.alpha(0.62),
        role => theme.role(role).unwrap_or(text),
    }
}

pub(super) fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Outline {
    Outline::Rect(x, y, w, h, r)
}

pub(super) fn shape(outline: Outline) -> Part {
    Part {
        role: Role::Shape,
        outline,
        dim: false,
    }
}

pub(super) fn cut(outline: Outline, closed: bool) -> Part {
    Part {
        role: Role::Cut { closed },
        ..shape(outline)
    }
}

pub(super) fn line(d: &'static str) -> Part {
    Part {
        role: Role::Line,
        ..shape(Outline::Path(d))
    }
}

fn dot(outline: Outline) -> Part {
    Part {
        role: Role::Dot,
        ..shape(outline)
    }
}

/// How tonish's own icons are drawn, which `icons.style` picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    /// A 1.2-unit line with round ends.
    Thin,
    /// A 1.7-unit line with round ends and joins.
    #[default]
    Line,
    /// A 2.4-unit line.
    Bold,
    /// A 1.8-unit line with square ends, mitred joins and square corners.
    Square,
    /// A 1.5-unit line over a faint fill of its colour.
    Duotone,
    /// A 1.5-unit line over a fill in the scheme's accent.
    AccentDuotone,
    /// Solid shapes, their details cut out of them.
    Filled,
    /// Solid shapes with every corner rounded off.
    Soft,
    /// A thin line over a blurred halo in the scheme's accent.
    Glow,
}

impl IconStyle {
    pub const ALL: [IconStyle; 9] = [
        IconStyle::Thin,
        IconStyle::Line,
        IconStyle::Bold,
        IconStyle::Square,
        IconStyle::Duotone,
        IconStyle::AccentDuotone,
        IconStyle::Filled,
        IconStyle::Soft,
        IconStyle::Glow,
    ];

    /// As the settings' window shows it.
    pub fn name(self) -> &'static str {
        match self {
            IconStyle::Thin => "Thin",
            IconStyle::Line => "Line",
            IconStyle::Bold => "Bold",
            IconStyle::Square => "Square",
            IconStyle::Duotone => "Duotone",
            IconStyle::AccentDuotone => "Accent duotone",
            IconStyle::Filled => "Filled",
            IconStyle::Soft => "Soft",
            IconStyle::Glow => "Glow",
        }
    }

    /// As the settings write it, under the constant `IconStyle.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            IconStyle::Thin => "thin",
            IconStyle::Line => "line",
            IconStyle::Bold => "bold",
            IconStyle::Square => "square",
            IconStyle::Duotone => "duotone",
            IconStyle::AccentDuotone => "accent_duotone",
            IconStyle::Filled => "filled",
            IconStyle::Soft => "soft",
            IconStyle::Glow => "glow",
        }
    }

    pub fn from_value(value: &str) -> Option<IconStyle> {
        IconStyle::ALL.into_iter().find(|s| s.value() == value)
    }

    fn manner(self) -> Manner {
        let line = |width| Manner {
            fill: Fill::None,
            width,
            square: false,
            round: 1.0,
            glow: false,
        };
        match self {
            IconStyle::Thin => line(1.2),
            IconStyle::Line => line(1.7),
            IconStyle::Bold => line(2.4),
            IconStyle::Square => Manner {
                square: true,
                round: 0.0,
                ..line(1.8)
            },
            IconStyle::Duotone => Manner {
                fill: Fill::Faint,
                ..line(1.5)
            },
            IconStyle::AccentDuotone => Manner {
                fill: Fill::Accent,
                ..line(1.5)
            },
            IconStyle::Filled => Manner {
                fill: Fill::Solid {
                    cut: 1.8,
                    soften: 0.0,
                },
                ..line(2.2)
            },
            IconStyle::Soft => Manner {
                fill: Fill::Solid {
                    cut: 1.9,
                    soften: 1.3,
                },
                round: 1.6,
                ..line(2.4)
            },
            IconStyle::Glow => Manner {
                glow: true,
                ..line(1.35)
            },
        }
    }

    /// The layers it draws, the lowest first.
    fn layers(self) -> &'static [Layer] {
        match self {
            IconStyle::AccentDuotone | IconStyle::Glow => &[Layer::Accent, Layer::Ink],
            _ => &[Layer::Ink],
        }
    }
}

/// What a style draws in one colour, drawn once as a mask, which each new
/// colour then only colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    /// In the scheme's accent: Accent duotone's fills, or Glow's halo.
    Accent,
    /// In the icon's colour.
    Ink,
}

/// A symbol as a set and a style draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Icon {
    set: IconSet,
    symbol: Symbol,
    style: IconStyle,
}

impl Icon {
    fn drawing(self) -> Drawing {
        self.set.drawing(self.symbol)
    }

    /// Its set's drawing in the set's own colours, under its layers.
    fn keeps_colours(self) -> bool {
        self.set.keeps_colours() && self.drawing() != Drawing::Own
    }

    /// How tonish draws it for a set that lacks it, and none for a set's own
    /// drawing or for tonish's own set.
    fn stand_in(self) -> Option<StandIn> {
        (self.drawing() == Drawing::Own)
            .then(|| self.set.stand_in())
            .flatten()
    }

    /// How its parts are drawn where tonish draws them: in the style, or as
    /// its set's stand-in, whose line is the set's as it lands on tonish's
    /// grid, since a stand-in isn't scaled by the set's fit.
    fn manner(self) -> Manner {
        let Some(stand_in) = self.stand_in() else {
            return self.style.manner();
        };
        // A set without a line of its own is one of filled shapes, which
        // take no line.
        let Some(width) = self.set.line().filter(|_| stand_in != StandIn::Filled) else {
            return IconStyle::Filled.manner();
        };
        let line = Manner {
            fill: Fill::None,
            width: width * self.set.fit(),
            square: false,
            round: 1.0,
            glow: false,
        };
        match stand_in {
            StandIn::Filled => IconStyle::Filled.manner(),
            StandIn::Line => line,
            StandIn::Square => Manner {
                square: true,
                round: 0.0,
                ..line
            },
            StandIn::TwoTone => Manner {
                fill: Fill::Faint,
                ..line
            },
        }
    }

    /// A set's drawing takes no style but Glow, whose halo is the drawing's
    /// own ink blurred, for every set drawn in one colour.
    fn glows(self) -> bool {
        self.style.manner().glow && !self.keeps_colours()
    }

    /// The layers it draws, the lowest first.
    fn layers(self) -> &'static [Layer] {
        match self.drawing() {
            Drawing::Own if self.stand_in().is_none() => self.style.layers(),
            // tonish's slash takes the icon's colour, over the set's own.
            Drawing::Slash(_) if self.keeps_colours() => &[Layer::Ink],
            _ if self.keeps_colours() => &[],
            _ if self.glows() => &[Layer::Accent, Layer::Ink],
            _ => &[Layer::Ink],
        }
    }

    /// The pixels its pixmaps have round its box on each side: Glow's halo
    /// reaches past the box, and would be cut off at its edge. An eighth of
    /// the box is three units, past which the halo has all but faded.
    fn margin(self, px: u32) -> u32 {
        if self.glows() { px.div_ceil(8) } else { 0 }
    }
}

/// How a style draws a symbol's parts, in the grid's units.
#[derive(Clone, Copy, Debug)]
struct Manner {
    fill: Fill,
    /// Of every stroke.
    width: f32,
    /// Square ends and mitred joins, where the rest have round ones.
    square: bool,
    /// The rectangles' corner radii, as shares of each symbol's own.
    round: f32,
    glow: bool,
}

#[derive(Clone, Copy, Debug)]
enum Fill {
    /// Strokes alone.
    None,
    /// The shapes filled faintly in the icon's colour under their strokes.
    Faint,
    /// The shapes filled in the scheme's accent under their strokes.
    Accent,
    /// The shapes filled, with their cuts, open ones `cut` wide, taken out
    /// of them, and their outline grown by a round stroke `soften` wide.
    Solid { cut: f32, soften: f32 },
}

/// What every layer is drawn in, so that its alpha alone is its mask.
const WHITE: &str = "#fff";

fn dim(p: &Part) -> &'static str {
    if p.dim { r#" opacity=".3""# } else { "" }
}

/// The element for `outline`, its corners rounded by `round` of their own
/// radius, with `attributes` after its geometry.
fn element(out: &mut String, outline: Outline, round: f32, attributes: &str) {
    // Writing to a String can't fail.
    let _ = match outline {
        Outline::Path(d) => write!(out, r#"<path d="{d}" {attributes}/>"#),
        Outline::Rect(x, y, w, h, r) => {
            let r = (r * round).min(w / 2.0).min(h / 2.0);
            write!(
                out,
                r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" {attributes}/>"#
            )
        }
        Outline::Circle(cx, cy, r) => {
            write!(out, r#"<circle cx="{cx}" cy="{cy}" r="{r}" {attributes}/>"#)
        }
    };
}

/// `parts` in the manner `m`, in `ink`, with what they need defined in
/// `defs`: all but Accent duotone's fills, which are a layer of their own.
fn marks(out: &mut String, defs: &mut String, parts: &[Part], m: Manner, ink: &str) {
    let (cap, join) = if m.square {
        ("square", "miter")
    } else {
        ("round", "round")
    };
    let stroke = |width: f32| {
        format!(
            r#"fill="none" stroke="{ink}" stroke-width="{width}" stroke-linecap="{cap}" stroke-linejoin="{join}""#
        )
    };
    if let Fill::Solid { cut, soften } = m.fill {
        let cuts: Vec<_> = (parts.iter())
            .filter(|p| matches!(p.role, Role::Cut { .. }))
            .collect();
        let mask = if cuts.is_empty() {
            ""
        } else {
            defs.push_str(
                r##"<mask id="cut" maskUnits="userSpaceOnUse" x="-2" y="-2" width="28" height="28"><rect x="-2" y="-2" width="28" height="28" fill="#fff"/>"##,
            );
            for p in cuts {
                let how = match p.role {
                    Role::Cut { closed: true } => r##"fill="#000""##.to_owned(),
                    _ => format!(
                        r##"fill="none" stroke="#000" stroke-width="{cut}" stroke-linecap="round" stroke-linejoin="round""##
                    ),
                };
                element(defs, p.outline, m.round, &how);
            }
            defs.push_str("</mask>");
            r#" mask="url(#cut)""#
        };
        let grown = if soften > 0.0 {
            format!(r#" stroke="{ink}" stroke-width="{soften}" stroke-linejoin="round""#)
        } else {
            String::new()
        };
        let _ = write!(out, "<g{mask}>");
        for p in parts.iter().filter(|p| p.role == Role::Shape) {
            element(
                out,
                p.outline,
                m.round,
                &format!(r#"fill="{ink}"{grown}{}"#, dim(p)),
            );
        }
        out.push_str("</g>");
        for p in parts {
            match p.role {
                Role::Line => element(out, p.outline, m.round, &(stroke(m.width) + dim(p))),
                Role::Dot => element(
                    out,
                    p.outline,
                    m.round,
                    &format!(r#"fill="{ink}"{}"#, dim(p)),
                ),
                _ => {}
            }
        }
        return;
    }
    for p in parts {
        if p.role == Role::Dot {
            element(
                out,
                p.outline,
                m.round,
                &format!(r#"fill="{ink}"{}"#, dim(p)),
            );
            continue;
        }
        if p.role == Role::Shape
            && let Fill::Faint = m.fill
        {
            let how = format!(r#"fill="{ink}" fill-opacity="{FAINT}"{}"#, dim(p));
            element(out, p.outline, m.round, &how);
        }
        element(out, p.outline, m.round, &(stroke(m.width) + dim(p)));
    }
}

/// Accent duotone's fills, in `ink`.
fn fills(out: &mut String, parts: &[Part], m: Manner, ink: &str) {
    for p in parts.iter().filter(|p| p.role == Role::Shape) {
        let how = format!(r#"fill="{ink}" fill-opacity=".55"{}"#, dim(p));
        element(out, p.outline, m.round, &how);
    }
}

/// How wide the halo is, as a share of the line it is under, and how far
/// it is blurred, in the grid's units.
const HALO: f32 = 1.8;
const BLUR: f32 = 1.3;

/// `symbol`'s `layer` in the manner `m`, in `ink`, as an SVG whose 24 units
/// are `px` pixels, with `margin` pixels round them.
fn svg(symbol: Symbol, m: Manner, layer: Layer, ink: &str, px: u32, margin: u32) -> String {
    let parts = symbol.parts();
    let (mut defs, mut body) = (String::new(), String::new());
    match layer {
        // Unblurred: `mask` blurs it.
        Layer::Accent if m.glow => {
            body.push_str(r#"<g opacity=".95">"#);
            let halo = Manner {
                width: m.width * HALO,
                ..m
            };
            marks(&mut body, &mut defs, &parts, halo, ink);
            body.push_str("</g>");
        }
        Layer::Accent => fills(&mut body, &parts, m, ink),
        Layer::Ink => marks(&mut body, &mut defs, &parts, m, ink),
    }
    document(&defs, &body, px, margin)
}

/// An SVG of `body` on the 24-unit grid, whose 24 units are `px` pixels,
/// with `margin` pixels round them.
fn document(defs: &str, body: &str, px: u32, margin: u32) -> String {
    let out = margin as f32 * 24.0 / px as f32;
    let side = 24.0 + 2.0 * out;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="{} {} {side} {side}"><defs>{defs}</defs>{body}</svg>"#,
        -out, -out
    )
}

/// The line tonish lays over a set's drawing of an "off" the set doesn't
/// draw, in white, two units wide from corner to corner, as an SVG.
fn slash(px: u32, margin: u32) -> String {
    let mut body = String::new();
    let how = format!(r#"fill="none" stroke="{WHITE}" stroke-width="2" stroke-linecap="round""#);
    element(&mut body, Outline::Path(SLASH), 1.0, &how);
    document("", &body, px, margin)
}

/// `icon`'s `layer`, drawn `px` physical pixels square and its margin round
/// it, as each pixel's alpha.
fn mask(icon: Icon, layer: Layer, px: u32) -> Option<Arc<[u8]>> {
    type Kept = HashMap<(Icon, u32, Layer), Arc<[u8]>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let key = (icon, px, layer);
    if let Some(found) = lock(&KEPT).get_or_insert_with(HashMap::new).get(&key) {
        return Some(found.clone());
    }
    #[cfg(test)]
    RENDERED.with(|n| n.set(n.get() + 1));
    let margin = icon.margin(px);
    let whole = px + 2 * margin;
    let own = icon.drawing() == Drawing::Own;
    let mut mask = match layer {
        // A stand-in's halo is its ink blurred, as its set's drawings' are.
        Layer::Accent if !own || icon.stand_in().is_some() => mask(icon, Layer::Ink, px)?.to_vec(),
        _ if own => {
            let svg = svg(icon.symbol, icon.manner(), layer, WHITE, px, margin);
            super::mask(svg.as_bytes(), whole, whole as f32, false)?
        }
        _ => inked(icon, px, margin)?,
    };
    if layer == Layer::Accent && icon.glows() {
        blur(&mut mask, whole as usize, BLUR * px as f32 / 24.0);
    }
    let mask: Arc<[u8]> = mask.into();
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    // A bar asks for a couple of dozen, a layer or two of each icon at each
    // monitor's scale, an open panel for as many again at the sizes of its
    // headings, rows and buttons, and the settings' pickers for five symbols
    // in every style and set; past that, they are sizes and styles no longer
    // shown. Each is a byte a pixel, about 1 KB at 30 px, and drawing one
    // again with resvg costs some 35 µs.
    if kept.len() > 1024 {
        kept.clear();
    }
    kept.insert(key, mask.clone());
    Some(mask)
}

/// How many pixels across the square of `set`'s drawings is in a box `px`
/// pixels square, and whether it lands on whole pixels, unsmoothed.
///
/// Pixel art keeps its pixels whole from a box of 24 pixels, scaled by the
/// largest whole number that fits. In a smaller box it can't, and drawn
/// unsmoothed at a smaller scale it loses its thinner lines, so it is
/// smoothed there and fitted as the other sets are.
fn span(set: IconSet, px: u32) -> (f32, bool) {
    if set.pixel_art() && px >= 24 {
        ((24 * (px / 24)) as f32, true)
    } else {
        (px as f32 * set.fit(), false)
    }
}

fn fade(a: u8, alpha: f32) -> u8 {
    (f32::from(a) * alpha + 0.5) as u8
}

/// The ink of `icon`'s drawing from a set, `px` pixels square and `margin`
/// round it, as each pixel's alpha: the drawing and the slash tonish lays
/// over it, or the slash alone for a set that keeps its colours, whose
/// drawing is [`coloured`].
fn inked(icon: Icon, px: u32, margin: u32) -> Option<Vec<u8>> {
    let whole = px + 2 * margin;
    let mut mask = match icon.drawing().file() {
        Some((file, alpha)) if !icon.keeps_colours() => {
            let (long, crisp) = span(icon.set, px);
            let mut mask = super::mask(file.as_bytes(), whole, long, crisp)?;
            mask.iter_mut().for_each(|a| *a = fade(*a, alpha));
            mask
        }
        _ => vec![0; (whole * whole) as usize],
    };
    if let Drawing::Slash(_) = icon.drawing() {
        let slash = super::mask(slash(px, margin).as_bytes(), whole, whole as f32, false)?;
        // White over white, as resvg lays one shape over another.
        for (under, &over) in mask.iter_mut().zip(&slash) {
            let rest = (u16::from(*under) * u16::from(255 - over) + 127) / 255;
            *under = over + rest as u8;
        }
    }
    Some(mask)
}

/// `icon`'s drawing from a set that keeps its colours, as the set drew it,
/// `px` physical pixels square.
fn coloured(icon: Icon, px: u32) -> Option<Arc<Pixmap>> {
    type Kept = HashMap<(IconSet, Symbol, u32), Arc<Pixmap>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let key = (icon.set, icon.symbol, px);
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(found) = kept.get(&key) {
        return Some(found.clone());
    }
    // A bar asks for a dozen at each monitor's scale, an open panel for as
    // many again, and the settings' picker for five of each set; a new
    // colour asks for none.
    if kept.len() > 512 {
        kept.clear();
    }
    let (file, alpha) = icon.drawing().file()?;
    #[cfg(test)]
    RENDERED.with(|n| n.set(n.get() + 1));
    let mut rgba = super::svg_within(file.as_bytes(), px, span(icon.set, px).0)?;
    for [.., a] in rgba.as_chunks_mut::<4>().0 {
        *a = fade(*a, alpha);
    }
    let side = px as usize;
    let pixmap = Pixmap::new((side, side), rgba);
    kept.insert(key, pixmap.clone());
    Some(pixmap)
}

#[cfg(test)]
thread_local! {
    /// What resvg drew, counted per thread, so that a test tells its own
    /// drawing from that of tests running beside it.
    static RENDERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static DRAWN: std::cell::RefCell<Option<Vec<Drawn>>> = const { std::cell::RefCell::new(None) };
}

/// An icon [`Symbols::draw`] put on a scene, as a test of a panel sees it,
/// so that it can tell which icons the panel shows without reading pixels.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub set: IconSet,
    pub style: IconStyle,
    pub symbol: Symbol,
    pub center: Point,
    pub side: f32,
    pub color: Rgba,
}

/// What `f` returns, and every icon it drew on this thread meanwhile.
#[cfg(test)]
pub(crate) fn drawn<R>(f: impl FnOnce() -> R) -> (R, Vec<Drawn>) {
    DRAWN.set(Some(Vec::new()));
    let r = f();
    (r, DRAWN.take().unwrap_or_default())
}

/// `mask`, `side` pixels square, blurred as resvg blurs a Gaussian of
/// `deviation` pixels from 2 up: five box blurs, each down the columns
/// and then along the rows, with nothing past the edges (`box_blur.rs` in
/// resvg 0.48, after Ivan Kutskir's "Fastest Gaussian blur").
///
/// tonish blurs Glow's halo rather than leaving it to resvg's
/// `feGaussianBlur`: with it, an icon's halo and line took 220 to 470 µs
/// to draw, and with these boxes they take 60 to 90 µs, for a 30 to 60 px
/// box on an i9-13900K. Under a deviation of 2 px, a box under 37 px,
/// resvg blurs with an IIR filter instead, and the boxes, which can't be
/// narrower than three pixels, spread the halo wider: by up to 34 of 255
/// at 30 px, the note's, and 56 at 24, the headphones'.
fn blur(mask: &mut [u8], side: usize, deviation: f32) {
    let mut between = vec![0; mask.len()];
    let mut sums = vec![0; side];
    for width in boxes(deviation) {
        let reach = (width - 1) / 2;
        down(mask, &mut between, side, reach, &mut sums);
        across(&between, mask, side, reach);
    }
}

/// The widths of the five boxes whose blurs in turn come nearest to a
/// Gaussian of `deviation`, as resvg's `create_box_gauss` works them out.
fn boxes(deviation: f32) -> [usize; 5] {
    const STEPS: f32 = 5.0;
    if deviation <= 0.0 {
        return [1; 5];
    }
    let variance = 12.0 * deviation * deviation;
    let ideal = (variance / STEPS).sqrt() + 1.0;
    let mut narrow = ideal.floor() as usize;
    if narrow.is_multiple_of(2) {
        narrow -= 1;
    }
    let w = narrow as f32;
    let narrows =
        ((variance - STEPS * w * w - 4.0 * STEPS * w - 3.0 * STEPS) / (-4.0 * w - 4.0)).round();
    std::array::from_fn(|i| {
        if (i as f32) < narrows {
            narrow
        } else {
            narrow + 2
        }
    })
}

/// Each column of `from`, `side` pixels square, averaged over `reach`
/// pixels up and down into `to`, a row at a time, which the compiler does
/// for many pixels at once: a column at a time, the blur took 40% longer.
fn down(from: &[u8], to: &mut [u8], side: usize, reach: usize, sums: &mut [u32]) {
    let rows = |at: usize| from.chunks_exact(side).nth(at);
    let mean = 1.0 / (2 * reach + 1) as f32;
    sums.fill(0);
    for row in from.chunks_exact(side).take(reach) {
        sums.iter_mut()
            .zip(row)
            .for_each(|(s, &a)| *s += u32::from(a));
    }
    for (y, out) in to.chunks_exact_mut(side).enumerate() {
        if let Some(row) = rows(y + reach) {
            sums.iter_mut()
                .zip(row)
                .for_each(|(s, &a)| *s += u32::from(a));
        }
        // Rounded, as resvg rounds each pass; a mean over an odd width is
        // never halfway between two levels.
        out.iter_mut()
            .zip(&*sums)
            .for_each(|(o, &s)| *o = (s as f32 * mean + 0.5) as u8);
        if let Some(row) = y.checked_sub(reach).and_then(rows) {
            sums.iter_mut()
                .zip(row)
                .for_each(|(s, &a)| *s -= u32::from(a));
        }
    }
}

/// Each row of `from`, `side` pixels square, averaged over `reach` pixels
/// each way into `to`.
fn across(from: &[u8], to: &mut [u8], side: usize, reach: usize) {
    let mean = 1.0 / (2 * reach + 1) as f32;
    for (row, out) in from.chunks_exact(side).zip(to.chunks_exact_mut(side)) {
        let mut sum: u32 = row.iter().take(reach).map(|&a| u32::from(a)).sum();
        for (x, o) in out.iter_mut().enumerate() {
            sum += row.get(x + reach).map_or(0, |&a| u32::from(a));
            *o = (sum as f32 * mean + 0.5) as u8;
            if let Some(gone) = x.checked_sub(reach) {
                sum -= u32::from(row[gone]);
            }
        }
    }
}

/// `icon`'s `layer` in `color`, `px` physical pixels square and its margin
/// round it.
///
/// Its mask is coloured on the CPU rather than tinted by the backends as a
/// [`Bitmap`] is drawn, since a tint would change the renderer, both
/// backends and the test that compares them, for no time worth having:
/// while one colour scheme crosses over into another, which colours every
/// icon again at every frame, the bar's draws, about 21 a monitor in the
/// 0.3 s it takes, one a frame at 60 Hz, took a median of 0.14 ms with the
/// icons in Line and in Glow, no longer than a redraw without one, by
/// `just bench-desktop` on an RTX 4090 and an i9-13900K.
fn pixmap(icon: Icon, px: u32, layer: Layer, color: Rgba) -> Option<Arc<Pixmap>> {
    type Kept = HashMap<(Icon, u32, Layer, Rgba), Arc<Pixmap>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let key = (icon, px, layer, color);
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(found) = kept.get(&key) {
        return Some(found.clone());
    }
    // A scheme crossing over to another asks for a new colour on every
    // frame for each layer of each icon shown, each once: a bar has a couple
    // of dozen, and an open panel as many again. Each is four bytes a pixel,
    // about 4 KB at 30 px.
    if kept.len() > 512 {
        kept.clear();
    }
    let mask = mask(icon, layer, px)?;
    let whole = (px + 2 * icon.margin(px)) as usize;
    let pixmap = super::colour(&mask, (whole, whole), color);
    kept.insert(key, pixmap.clone());
    Some(pixmap)
}

/// How icons look, from the settings: the set and the style every icon is
/// drawn in, wherever it is, and the box and the colour of those on the
/// bar, since the workspaces and every other place keep their own.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbols {
    pub set: IconSet,
    pub style: IconStyle,
    /// The box the bar's icons fit, but for the workspaces', in tonish's
    /// pixels, before a widget is scaled to fit its bar.
    pub side: f32,
    /// As `icons.color` has it.
    pub color: String,
    pub badge_corner: BadgeCorner,
    pub badge_style: BadgeStyle,
    /// How round a badge's corners are, as a share of half its height.
    pub badge_roundness: f32,
    /// The line round an outlined badge, in tonish's pixels at `side`.
    pub badge_outline: f32,
    /// A badge on a corner of the bar's icons across, as a share of the
    /// icon's box.
    pub badge_size: f32,
    /// The ring round a badge, in tonish's pixels at `side`.
    pub badge_border: f32,
    /// How far past its corner a badge sits, across and down, in tonish's
    /// pixels at `side`.
    pub badge_offset: f32,
    pub badge_colors: BadgeColors,
}

impl Symbols {
    /// `icons.size` of 0 is the font size, so that the icons stay as large
    /// as the text beside them as it changes.
    pub fn from_config(config: &Config) -> Self {
        let icons = &config.icons;
        Self {
            set: icons.set,
            style: icons.style,
            side: if icons.size > 0.0 {
                icons.size
            } else {
                config.font.size
            },
            color: icons.color.clone(),
            badge_corner: icons.badge_corner,
            badge_style: icons.badge_style,
            badge_roundness: icons.badge_roundness,
            badge_outline: icons.badge_outline,
            badge_size: icons.badge_size,
            badge_border: icons.badge_border,
            badge_offset: icons.badge_offset,
            badge_colors: icons.badge_colors,
        }
    }

    /// The colour of an icon at rest, which follows the scheme.
    pub fn rest(&self, theme: &Theme) -> Rgba {
        ink(&self.color, theme)
    }

    /// One of the 24 units of the drawing in a box `side` logical pixels
    /// square, in logical pixels.
    pub fn unit(&self, side: f32) -> f32 {
        self.set.fit() * side / 24.0
    }

    /// How wide the lines of an icon in a box `side` logical pixels square
    /// are, in logical pixels: its set's, or its style's where the set has
    /// none of its own.
    pub fn line(&self, side: f32) -> f32 {
        match self.set.line() {
            Some(line) => line * self.unit(side),
            None => self.style.manner().width * side / 24.0,
        }
    }

    /// Whether `symbol`'s shapes are drawn solid, so that what lies on one,
    /// as an app's letter on its [`Symbol::Tile`], is cut out of it in the
    /// bar's colour rather than written in the icon's. A stand-in follows
    /// its set rather than the style.
    pub fn fills(&self, symbol: Symbol) -> bool {
        let icon = Icon {
            set: self.set,
            symbol,
            style: self.style,
        };
        icon.drawing() == Drawing::Own && matches!(icon.manner().fill, Fill::Solid { .. })
    }

    /// `symbol` in its box `side` logical pixels square round `center`, in
    /// `color`, and its accent, if its style has one, under it. A set that
    /// keeps its own colours keeps them, but fades with `color`'s alpha
    /// against the colour at rest, as an icon that is off does.
    pub fn draw(
        &self,
        scene: &mut Scene,
        pen: &Pen,
        symbol: Symbol,
        center: Point,
        side: f32,
        color: Rgba,
    ) {
        self.draw_in(
            self.set, self.style, scene, pen, symbol, center, side, color,
        );
    }

    /// As [`Symbols::draw`], but tonish's own drawing in the style whatever
    /// the set, as `Drawing::Own` draws it, for a widget that draws over
    /// its parts where tonish put them.
    pub fn draw_own(
        &self,
        scene: &mut Scene,
        pen: &Pen,
        symbol: Symbol,
        center: Point,
        side: f32,
        color: Rgba,
    ) {
        self.draw_in(
            IconSet::Tonish,
            self.style,
            scene,
            pen,
            symbol,
            center,
            side,
            color,
        );
    }

    /// As [`Symbols::draw`], but tonish's own drawing filled whatever the
    /// style, so that it is solid and in one tone, for a symbol too small
    /// for a style's lines and second tone, as one in a badge is, and for a
    /// stand-in's line too. A set's drawing takes no style, and is drawn as
    /// ever.
    pub fn draw_filled(
        &self,
        scene: &mut Scene,
        pen: &Pen,
        symbol: Symbol,
        center: Point,
        side: f32,
        color: Rgba,
    ) {
        let style = IconStyle::Filled;
        let set = match self.set.drawing(symbol) {
            Drawing::Own => IconSet::Tonish,
            _ => self.set,
        };
        self.draw_in(set, style, scene, pen, symbol, center, side, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_in(
        &self,
        set: IconSet,
        style: IconStyle,
        scene: &mut Scene,
        pen: &Pen,
        symbol: Symbol,
        center: Point,
        side: f32,
        color: Rgba,
    ) {
        let icon = Icon { set, symbol, style };
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| {
            if let Some(drawn) = drawn {
                drawn.push(Drawn {
                    set,
                    style,
                    symbol,
                    center,
                    side,
                    color,
                });
            }
        });
        let scale = pen.scale;
        let px = (side * scale).round().max(4.0) as u32;
        // From the box's corner, on the same physical pixel whatever the
        // style, and the margin out from it.
        let out = icon.margin(px) as f32 / scale;
        let box_side = px as f32 / scale;
        let at = Point::new(
            center.x - box_side / 2.0 - out,
            center.y - box_side / 2.0 - out,
        );
        if icon.keeps_colours()
            && let Some(pixmap) = coloured(icon, px)
        {
            let rest = self.rest(pen.theme).a.max(1);
            let opacity = (f32::from(color.a) / f32::from(rest)).min(1.0);
            scene.push(Bitmap::new(pixmap, at, scale, opacity));
        }
        for &layer in icon.layers() {
            let paint = match layer {
                // So that an icon faded, as one that is off, fades its
                // halo or its fills with it.
                Layer::Accent => (pen.theme.primary).faded(f32::from(color.a) / 255.0),
                Layer::Ink => color,
            };
            // The alpha is the bitmap's opacity rather than the pixmap's, so
            // that an icon fading with its panel is one pixmap, and one
            // texture of the GPU's, on every frame of the fade.
            if let Some(pixmap) = pixmap(icon, px, layer, paint.alpha(1.0)) {
                let opacity = f32::from(paint.a) / 255.0;
                scene.push(Bitmap::new(pixmap, at, scale, opacity));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use renderer::shapes::Pixels;

    use super::*;
    use crate::testing::with_pen;

    fn tonish(symbol: Symbol, style: IconStyle) -> Icon {
        Icon {
            set: IconSet::Tonish,
            symbol,
            style,
        }
    }

    /// The styles drawn in the icon's colour alone.
    fn one_colour() -> impl Iterator<Item = IconStyle> {
        IconStyle::ALL
            .into_iter()
            .filter(|s| s.layers() == [Layer::Ink])
    }

    fn ink(mask: &[u8]) -> u32 {
        mask.iter().map(|&a| u32::from(a)).sum()
    }

    fn rendered() -> usize {
        RENDERED.get()
    }

    /// The bitmaps `symbol` puts on a scene in `style`, the lowest first.
    fn drawn_in(style: IconStyle, symbol: Symbol, color: Rgba) -> Vec<(Vec<u8>, f32)> {
        with_pen(|pen| {
            pen.icons.style = style;
            let mut scene = Scene::new();
            pen.icon(&mut scene, symbol, Point::new(20.0, 20.0), 30.0, color);
            let pixels = scene.shapes.iter().filter_map(|s| s.pixels());
            pixels
                .map(|p: Pixels| (p.rgba.to_vec(), p.opacity))
                .collect()
        })
    }

    /// `Symbol::ALL` is written out by hand beside the enum, and the
    /// compiler can't tell whether it holds every symbol: one left out would
    /// be drawn but never tested. So the enum's variants are read from this
    /// file's own source.
    #[test]
    fn all_holds_every_symbol() {
        let source = include_str!("symbols.rs");
        let (_, body) = source.split_once("pub enum Symbol {").unwrap();
        let (body, _) = body.split_once("\n}").unwrap();
        let listed: Vec<String> = (Symbol::ALL.iter())
            .map(|s| format!("{s:?}").split('(').next().unwrap().to_owned())
            .collect();
        let variants = (body.lines().map(str::trim))
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .map(|l| l.trim_end_matches(',').split('(').next().unwrap());
        for variant in variants {
            assert!(listed.iter().any(|s| s == variant), "{variant}");
        }
        for waves in 0..=2 {
            assert!(Symbol::ALL.contains(&Symbol::Speaker(waves)));
        }
        for arcs in 0..=3 {
            assert!(Symbol::ALL.contains(&Symbol::Wifi(arcs)));
        }
    }

    #[test]
    fn every_symbol_draws_in_every_style() {
        for symbol in Symbol::ALL {
            for style in IconStyle::ALL {
                let line = mask(tonish(symbol, style), Layer::Ink, 24).unwrap();
                assert!(ink(&line) > 0, "{symbol:?} in {style:?}");
                // Accent duotone's fills are the shapes', which a symbol
                // drawn in lines alone, such as the launcher's glass, lacks.
                if style.manner().glow {
                    let halo = mask(tonish(symbol, style), Layer::Accent, 24).unwrap();
                    assert!(ink(&halo) > 0, "{symbol:?}'s halo");
                }
            }
        }
    }

    /// The ink keeps to its 2.75 units of margin, less half the widest
    /// stroke and a pixel of smoothing. Square's mitred joins come to points
    /// past that, such as the bolt's, but stay in the box, which has no
    /// margin round it to catch them.
    #[test]
    fn every_symbol_keeps_inside_its_box_but_glow_s_halo() {
        let px = 48;
        for style in IconStyle::ALL {
            let m = style.manner();
            let soften = match m.fill {
                Fill::Solid { soften, .. } => soften,
                _ => 0.0,
            };
            let reach = if m.square {
                2.75
            } else {
                m.width.max(soften) / 2.0 + 24.0 / px as f32
            };
            for symbol in Symbol::ALL {
                let icon = tonish(symbol, style);
                let margin = icon.margin(px);
                let whole = (px + 2 * margin) as usize;
                let mask = mask(icon, Layer::Ink, px).unwrap();
                for (i, &a) in mask.iter().enumerate() {
                    let unit = |at: usize| (at as f32 + 0.5 - margin as f32) * 24.0 / px as f32;
                    let (x, y) = (unit(i % whole), unit(i / whole));
                    let inside = |u: f32| (2.75 - reach..=21.25 + reach).contains(&u);
                    assert!(
                        a <= 8 || (inside(x) && inside(y)),
                        "{symbol:?} in {style:?} at {x}, {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_style_draws_its_own_pixels() {
        let drawings: Vec<Vec<_>> = (IconStyle::ALL.iter())
            .map(|&style| {
                let icon = tonish(Symbol::Speaker(2), style);
                (style.layers().iter())
                    .map(|&layer| mask(icon, layer, 30).unwrap())
                    .collect()
            })
            .collect();
        for (i, a) in drawings.iter().enumerate() {
            for (j, b) in drawings.iter().enumerate().skip(i + 1) {
                let (s, t) = (IconStyle::ALL[i], IconStyle::ALL[j]);
                assert_ne!(a, b, "{s:?} and {t:?}");
            }
        }
    }

    #[test]
    fn a_dim_part_is_fainter_than_a_lit_one() {
        for style in IconStyle::ALL {
            let ink = |symbol| ink(&mask(tonish(symbol, style), Layer::Ink, 30).unwrap());
            let wifi = [0, 1, 2, 3].map(|arcs| ink(Symbol::Wifi(arcs)));
            assert!(wifi.is_sorted() && wifi[0] < wifi[3], "{style:?}: {wifi:?}");
            let speaker = [0, 1, 2].map(|waves| ink(Symbol::Speaker(waves)));
            assert!(
                speaker[0] < speaker[1] && speaker[1] < speaker[2],
                "{style:?}"
            );
        }
    }

    /// The firmware's setup is a chip, as the CPU is, in most sets too.
    #[test]
    fn no_two_symbols_are_drawn_alike_but_the_firmware_and_the_cpu() {
        let alike = [(Symbol::Cpu, Symbol::Firmware)];
        let masks: Vec<_> = (Symbol::ALL.iter())
            .map(|&s| mask(tonish(s, IconStyle::Line), Layer::Ink, 24).unwrap())
            .collect();
        for (i, a) in masks.iter().enumerate() {
            for (j, b) in masks.iter().enumerate().skip(i + 1) {
                let (s, t) = (Symbol::ALL[i], Symbol::ALL[j]);
                if alike.contains(&(s, t)) {
                    assert_eq!(a, b, "{s:?} and {t:?}");
                    continue;
                }
                assert_ne!(a, b, "{s:?} and {t:?}");
            }
        }
    }

    #[test]
    fn a_mask_asked_for_twice_is_drawn_once() {
        let icon = tonish(Symbol::Gear, IconStyle::Soft);
        let first = mask(icon, Layer::Ink, 31).unwrap();
        let drawn = rendered();
        let again = mask(icon, Layer::Ink, 31).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(rendered(), drawn);
    }

    #[test]
    fn a_new_colour_draws_no_mask_again() {
        for style in IconStyle::ALL {
            let icon = tonish(Symbol::Package, style);
            for &layer in style.layers() {
                pixmap(icon, 29, layer, Rgba::from_hex(0xff0000, 1.0)).unwrap();
                let drawn = rendered();
                let blue = pixmap(icon, 29, layer, Rgba::from_hex(0x3080c0, 0.8)).unwrap();
                assert_eq!(rendered(), drawn, "{style:?}");
                let mask = mask(icon, layer, 29).unwrap();
                for (p, &a) in blue.rgba().as_chunks::<4>().0.iter().zip(mask.iter()) {
                    let alpha = (u16::from(a) * 204 / 255) as u8;
                    assert_eq!(*p, [0x30, 0x80, 0xc0, alpha], "{style:?}");
                }
            }
        }
    }

    /// Colouring a white mask comes to what resvg draws in the colour, as
    /// premultiplied channels, to within resvg's rounding where a faint
    /// part lies under another, as Bluetooth's rune under its slash.
    #[test]
    fn a_mask_in_a_colour_is_the_symbol_drawn_in_it() {
        let color = Rgba::from_hex(0x3080c0, 1.0);
        for style in one_colour() {
            for symbol in Symbol::ALL {
                let coloured = pixmap(tonish(symbol, style), 30, Layer::Ink, color).unwrap();
                let svg = svg(symbol, style.manner(), Layer::Ink, "#3080c0", 30, 0);
                let drawn = super::super::svg_within(svg.as_bytes(), 30, 30.0).unwrap();
                let pairs = coloured
                    .rgba()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(drawn.as_chunks::<4>().0);
                for (a, b) in pairs {
                    let premultiplied =
                        |p: &[u8; 4], c: usize| u16::from(p[c]) * u16::from(p[3]) / 255;
                    for c in 0..3 {
                        let (x, y) = (premultiplied(a, c), premultiplied(b, c));
                        assert!(x.abs_diff(y) <= 2, "{symbol:?} in {style:?}: {a:?} {b:?}");
                    }
                    assert!(
                        a[3].abs_diff(b[3]) <= 1,
                        "{symbol:?} in {style:?}: {a:?} {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_accent_is_drawn_under_the_icon() {
        let primary = Theme::builtin().primary;
        let ink = Rgba::from_hex(0xffffff, 1.0);
        for style in IconStyle::ALL {
            let drawn = drawn_in(style, Symbol::Speaker(2), ink);
            let rgb = |rgba: &[u8]| {
                let [r, g, b, _] = *rgba.as_chunks::<4>().0.iter().max_by_key(|p| p[3]).unwrap();
                (r, g, b)
            };
            let lit = (primary.r, primary.g, primary.b);
            match style {
                IconStyle::AccentDuotone | IconStyle::Glow => {
                    assert_eq!(drawn.len(), 2, "{style:?}");
                    assert_eq!(rgb(&drawn[0].0), lit, "{style:?}");
                    assert_eq!(rgb(&drawn[1].0), (255, 255, 255), "{style:?}");
                }
                _ => assert_eq!(drawn.len(), 1, "{style:?}"),
            }
        }
    }

    #[test]
    fn an_off_state_fades_the_halo_with_the_line() {
        let most = |rgba: &[u8]| rgba.as_chunks::<4>().0.iter().map(|p| p[3]).max().unwrap();
        let on = Rgba::from_hex(0xffffff, 1.0);
        let lit = drawn_in(IconStyle::Glow, Symbol::Bluetooth, on);
        let off = drawn_in(IconStyle::Glow, Symbol::Bluetooth, on.faded(0.5));
        // What shows is the pixmap's alpha at the bitmap's opacity.
        let shown = |(rgba, opacity): &(Vec<u8>, f32)| f32::from(most(rgba)) * opacity;
        assert_eq!(lit.len(), 2);
        for (lit, off) in lit.iter().zip(&off) {
            let (lit, off) = (shown(lit), shown(off));
            assert!(lit > 0.0 && (off - lit / 2.0).abs() <= 1.0, "{lit} {off}");
        }
    }

    /// A panel that fades in asks for each of its icons at a new alpha on
    /// every frame, and a pixmap for each would be a texture for the GPU
    /// to upload on each.
    #[test]
    fn an_icon_that_fades_keeps_its_pixmap() {
        let drawn = |alpha: f32| {
            with_pen(|pen| {
                pen.icons.style = IconStyle::Glow;
                let mut scene = Scene::new();
                let color = Rgba::from_hex(0xffffff, alpha);
                pen.icon(&mut scene, Symbol::Cpu, Point::new(20.0, 20.0), 30.0, color);
                let pixels = scene.shapes.iter().filter_map(|s| s.pixels());
                pixels
                    .map(|p: Pixels| (p.id, p.opacity))
                    .collect::<Vec<_>>()
            })
        };
        let (full, half) = (drawn(1.0), drawn(0.5));
        assert_eq!(full.len(), 2, "the halo and the line");
        for (full, half) in full.iter().zip(&half) {
            assert_eq!(full.0, half.0, "one pixmap at every alpha");
            assert_eq!(full.1, 1.0);
            assert!((half.1 - 0.5).abs() < 0.01, "{}", half.1);
        }
    }

    #[test]
    fn the_box_is_the_font_size_where_the_size_is_zero() {
        let mut config = Config::default();
        config.font.size = 20.0;
        assert_eq!(Symbols::from_config(&config).side, 20.0);
        config.icons.size = 16.0;
        assert_eq!(Symbols::from_config(&config).side, 16.0);
    }

    #[test]
    fn the_rest_colour_follows_the_scheme() {
        let t = Theme::builtin();
        let rest = |color: &str| {
            let mut config = Config::default();
            config.icons.color = color.into();
            Symbols::from_config(&config).rest(&t)
        };
        assert_eq!(rest("text"), t.on_surface.alpha(0.9));
        assert_eq!(rest("dimmed"), t.on_surface.alpha(0.62));
        assert_eq!(rest("accent"), t.primary);
        assert_eq!(rest("alert"), t.alert);
        assert_eq!(rest("#3080c0"), Rgba::from_hex(0x3080c0, 1.0));
    }

    /// The width of the lines of `set`'s icons in `style`, in a box 24
    /// pixels square, and in one half that.
    fn lines(set: IconSet, style: IconStyle) -> (f32, f32) {
        let symbols = Symbols {
            set,
            style,
            side: 24.0,
            ..Symbols::from_config(&Config::default())
        };
        (symbols.line(24.0), symbols.line(12.0))
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn tonish_s_own_line_is_its_style_s_width() {
        for style in IconStyle::ALL {
            let (whole, half) = lines(IconSet::Tonish, style);
            let width = style.manner().width;
            assert!(close(whole, width) && close(half, width / 2.0), "{style:?}");
        }
    }

    /// The sets drawn filled or in colour.
    const FILLED: [IconSet; 7] = [
        IconSet::GameIcons,
        IconSet::FluentEmoji,
        IconSet::Kameleon,
        IconSet::PhosphorFill,
        IconSet::SolarDuotone,
        IconSet::Picon,
        IconSet::GlyphsPoly,
    ];

    /// The sets drawn filled or in colour have no line of their own, and
    /// take the style's, as tonish's own icons would be drawn in it; a set
    /// with a line keeps it in every style, in its drawing's units.
    #[test]
    fn a_set_without_a_line_takes_its_style_s() {
        for set in FILLED {
            for style in IconStyle::ALL {
                assert_eq!(lines(set, style), lines(IconSet::Tonish, style), "{set:?}");
            }
        }
        for style in [IconStyle::Thin, IconStyle::Bold] {
            let (whole, half) = lines(IconSet::Solar, style);
            let width = 1.5 * IconSet::Solar.fit();
            assert!(close(whole, width) && close(half, width / 2.0), "{style:?}");
        }
    }

    // ── Stand-ins ────────────────────────────────────────────────────────────

    /// The first of the symbols `set` lacks, as the set's stand-in draws it
    /// in `style`, 30 pixels square.
    fn stand_in(set: IconSet, style: IconStyle) -> (Symbol, Arc<[u8]>) {
        let lacked = |s: &Symbol| set.drawing(*s) == Drawing::Own;
        let symbol = Symbol::ALL.into_iter().find(lacked).unwrap();
        let icon = Icon { set, symbol, style };
        (symbol, mask(icon, Layer::Ink, 30).unwrap())
    }

    /// A set with a line has its stand-ins drawn with it, as wide as it
    /// lands on tonish's grid: round for most, square for pixel art, and
    /// over a faint fill for IconPark's two tones.
    #[test]
    fn a_stand_in_s_line_is_its_set_s() {
        for set in IconSet::ALL.into_iter().skip(1) {
            let Some(line) = set.line() else {
                continue;
            };
            let like = match set {
                IconSet::Pixelarticons => IconStyle::Square,
                IconSet::IconPark => IconStyle::Duotone,
                _ => IconStyle::Line,
            };
            let manner = Manner {
                width: line * set.fit(),
                ..like.manner()
            };
            let (symbol, stand_in) = stand_in(set, IconStyle::Bold);
            let svg = svg(symbol, manner, Layer::Ink, WHITE, 30, 0);
            let drawn = super::super::mask(svg.as_bytes(), 30, 30.0, false).unwrap();
            assert!(stand_in[..] == drawn[..], "{set:?}");
        }
    }

    #[test]
    fn a_set_of_filled_shapes_has_filled_stand_ins() {
        for set in FILLED {
            let (symbol, stand_in) = stand_in(set, IconStyle::Thin);
            let filled = mask(tonish(symbol, IconStyle::Filled), Layer::Ink, 30).unwrap();
            assert!(stand_in == filled, "{set:?}");
        }
    }

    /// The tray writes an app's letter on its tile, and cuts it out of a
    /// solid one. No set draws the tile, so a set's stand-in decides it.
    #[test]
    fn a_tile_is_solid_where_the_style_or_its_set_s_stand_in_fills_it() {
        let fills = |set, style, symbol| {
            let symbols = Symbols {
                set,
                style,
                ..Symbols::from_config(&Config::default())
            };
            symbols.fills(symbol)
        };
        let tile = Symbol::Tile;
        assert!(fills(IconSet::Tonish, IconStyle::Filled, tile));
        assert!(fills(IconSet::Tonish, IconStyle::Soft, tile));
        assert!(!fills(IconSet::Tonish, IconStyle::Line, tile));
        assert!(fills(IconSet::GameIcons, IconStyle::Line, tile));
        assert!(!fills(IconSet::Solar, IconStyle::Filled, tile));
        // A set's own drawing is no shape of tonish's to cut a letter from.
        assert!(!fills(IconSet::GameIcons, IconStyle::Filled, Symbol::Cpu));
    }

    // ── Glow's halo ──────────────────────────────────────────────────────────

    /// Glow's halo, `px` across, blurred by resvg's own `feGaussianBlur`
    /// rather than by [`blur`].
    fn resvg_s_halo(symbol: Symbol, px: u32) -> Vec<u8> {
        let icon = tonish(symbol, IconStyle::Glow);
        let margin = icon.margin(px);
        let out = margin as f32 * 24.0 / px as f32;
        let side = 24.0 + 2.0 * out;
        let filter = format!(
            r#"<defs><filter id="halo" filterUnits="userSpaceOnUse" x="{}" y="{}" width="{side}" height="{side}"><feGaussianBlur stdDeviation="{BLUR}"/></filter>"#,
            -out, -out
        );
        let svg = svg(
            symbol,
            IconStyle::Glow.manner(),
            Layer::Accent,
            WHITE,
            px,
            margin,
        )
        .replacen("<defs>", &filter, 1)
        .replacen("</defs>", r#"</defs><g filter="url(#halo)">"#, 1)
        .replacen("</svg>", "</g></svg>", 1);
        let whole = px + 2 * margin;
        super::super::mask(svg.as_bytes(), whole, whole as f32, false).unwrap()
    }

    fn furthest_from_resvg(px: u32) -> u8 {
        let mut furthest = 0;
        for symbol in Symbol::ALL {
            let ours = mask(tonish(symbol, IconStyle::Glow), Layer::Accent, px).unwrap();
            let theirs = resvg_s_halo(symbol, px);
            let off = ours.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b)).max();
            furthest = furthest.max(off.unwrap());
        }
        furthest
    }

    #[test]
    fn glow_s_halo_is_resvg_s_blur_from_two_pixels() {
        for px in [38, 60] {
            let off = furthest_from_resvg(px);
            assert!(off <= 2, "{px} px: {off}");
        }
    }

    /// resvg blurs less than 2 px with an IIR filter, which boxes three
    /// pixels wide at the narrowest can't follow: the note at 30 px is the
    /// furthest from it, by 34.
    #[test]
    fn glow_s_halo_is_near_resvg_s_blur_below_two_pixels() {
        let off = furthest_from_resvg(30);
        assert!(off <= 34, "{off}");
    }

    #[test]
    fn glow_s_halo_fades_before_its_pixmap_ends() {
        for px in [24, 30, 48] {
            for symbol in Symbol::ALL {
                let icon = tonish(symbol, IconStyle::Glow);
                let whole = (px + 2 * icon.margin(px)) as usize;
                let halo = mask(icon, Layer::Accent, px).unwrap();
                let border = (0..whole)
                    .flat_map(|i| [i, whole * (whole - 1) + i, whole * i, whole * i + whole - 1]);
                let brightest = border.map(|i| halo[i]).max().unwrap();
                assert!(brightest <= 8, "{symbol:?} at {px} px: {brightest}");
            }
        }
    }
}
