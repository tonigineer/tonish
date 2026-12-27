//! The sets of icons others drew, which tonish takes in place of its own
//! where `icons.set` picks one: each set's drawing for each symbol, and
//! how tonish makes those it lacks.
//!
//! The drawings are copied into tonish from `assets/icons/`, rather than
//! fetched or read from the system, so that tonish draws them offline and
//! at a version that doesn't move. The README there says where each set
//! came from, at which version, and under which licence.
//!
//! No set draws all of tonish's icons. Where one lacks an icon, tonish makes
//! it in the same way for every set, rather than leaving the icon out: an
//! "off" is the set's own icon faded, with a slash over it; a weaker Wi-Fi
//! or a quieter speaker is its strongest, dimmed; and where it has nothing
//! near, tonish's own symbol stands in, drawn as the set's `StandIn`
//! rather than in the style, in which it would stand out among the set's.
//! Two are drawings made by hand in the set's manner instead, in
//! `assets/icons/tonish/`: Solar's memory, which the user asked to look
//! like a memory module, and its GPU, whose only chip with a bolt read as
//! the CPU at the bar's size. The user chose the sets with each of these in
//! view.

use serde::Deserialize;

use super::symbols::Symbol;

/// Who draws tonish's icons, which `icons.set` picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconSet {
    /// tonish itself, in every style.
    #[default]
    Tonish,
    /// Pixel art, by Gerrit Halfmann.
    Pixelarticons,
    /// A pencil's line, by CyCraft.
    Pepicons,
    /// Silhouettes, by Lorc, Delapouite, Sbed, Skoll, Lord Berandas and
    /// PriorBlue.
    GameIcons,
    /// Microsoft's emoji, in their own colours.
    FluentEmoji,
    /// A line over a fill of the same colour, by ByteDance.
    IconPark,
    /// Lines with a break in each, by 480 Design.
    Solar,
    /// Badges in their own colours, by Streamline.
    Kameleon,
    /// Plump outlines, by Streamline.
    Plump,
    /// Even round lines, by the Lucide contributors.
    Lucide,
    /// Even round lines, by Paweł Kuna.
    Tabler,
    /// Soft outlines, by Phosphor Icons.
    Phosphor,
    /// Google's rounded outlines.
    MaterialSymbols,
    /// Filled shapes, by Phosphor Icons.
    PhosphorFill,
    /// Hairlines, by Phosphor Icons.
    PhosphorThin,
    /// Filled shapes in two strengths of one colour, by 480 Design.
    SolarDuotone,
    /// Heavy shapes on a grid of eight, by the Picon contributors.
    Picon,
    /// Flat shapes in their own colours, by Goran Spasojevic.
    GlyphsPoly,
    /// A pen's wobbly line, by Streamline.
    Freehand,
}

impl IconSet {
    pub const ALL: [IconSet; 19] = [
        IconSet::Tonish,
        IconSet::Pixelarticons,
        IconSet::Pepicons,
        IconSet::GameIcons,
        IconSet::FluentEmoji,
        IconSet::IconPark,
        IconSet::Solar,
        IconSet::Kameleon,
        IconSet::Plump,
        IconSet::Lucide,
        IconSet::Tabler,
        IconSet::Phosphor,
        IconSet::MaterialSymbols,
        IconSet::PhosphorFill,
        IconSet::PhosphorThin,
        IconSet::SolarDuotone,
        IconSet::Picon,
        IconSet::GlyphsPoly,
        IconSet::Freehand,
    ];

    /// As its author names it, which the settings' window shows.
    pub fn name(self) -> &'static str {
        match self {
            IconSet::Tonish => "tonish",
            IconSet::Pixelarticons => "Pixelarticons",
            IconSet::Pepicons => "Pepicons Pencil",
            IconSet::GameIcons => "Game Icons",
            IconSet::FluentEmoji => "Fluent Emoji Flat",
            IconSet::IconPark => "IconPark TwoTone",
            IconSet::Solar => "Solar Broken",
            IconSet::Kameleon => "Streamline Kameleon",
            IconSet::Plump => "Streamline Plump",
            IconSet::Lucide => "Lucide",
            IconSet::Tabler => "Tabler",
            IconSet::Phosphor => "Phosphor",
            IconSet::MaterialSymbols => "Material Symbols",
            IconSet::PhosphorFill => "Phosphor Fill",
            IconSet::PhosphorThin => "Phosphor Thin",
            IconSet::SolarDuotone => "Solar Bold Duotone",
            IconSet::Picon => "Picon",
            IconSet::GlyphsPoly => "Glyphs Poly",
            IconSet::Freehand => "Streamline Freehand",
        }
    }

    /// As the settings write it, under the constant `IconSet.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            IconSet::Tonish => "tonish",
            IconSet::Pixelarticons => "pixelarticons",
            IconSet::Pepicons => "pepicons",
            IconSet::GameIcons => "game_icons",
            IconSet::FluentEmoji => "fluent_emoji",
            IconSet::IconPark => "icon_park",
            IconSet::Solar => "solar",
            IconSet::Kameleon => "kameleon",
            IconSet::Plump => "plump",
            IconSet::Lucide => "lucide",
            IconSet::Tabler => "tabler",
            IconSet::Phosphor => "phosphor",
            IconSet::MaterialSymbols => "material_symbols",
            IconSet::PhosphorFill => "phosphor_fill",
            IconSet::PhosphorThin => "phosphor_thin",
            IconSet::SolarDuotone => "solar_duotone",
            IconSet::Picon => "picon",
            IconSet::GlyphsPoly => "glyphs_poly",
            IconSet::Freehand => "freehand",
        }
    }

    pub fn from_value(value: &str) -> Option<IconSet> {
        IconSet::ALL.into_iter().find(|s| s.value() == value)
    }

    /// Drawn in its own colours, which the icon colour, the style and its
    /// glow leave as they are.
    pub fn keeps_colours(self) -> bool {
        matches!(
            self,
            IconSet::FluentEmoji | IconSet::Kameleon | IconSet::GlyphsPoly
        )
    }

    /// Drawn on whole pixels where the box is large enough: its 24-pixel
    /// grid is scaled by a whole number rather than by [`fit`](Self::fit),
    /// since any other scale would blur each of its pixels, which are the
    /// set's point.
    pub(super) fn pixel_art(self) -> bool {
        self == IconSet::Pixelarticons
    }

    /// The share of the box a drawing's square spans, round its middle, so
    /// that the set's median ink spans 18.5 of 24 units as tonish's own
    /// icons do. Measured on each set's drawings for the bar, drawn with
    /// `rsvg-convert` at 200 px, counting alpha over 40 as ink.
    pub(super) fn fit(self) -> f32 {
        match self {
            IconSet::Tonish => 1.0,
            IconSet::Pixelarticons => 0.917,
            IconSet::Pepicons | IconSet::FluentEmoji | IconSet::IconPark => 0.875,
            IconSet::GameIcons => 0.844,
            IconSet::Solar => 0.856,
            IconSet::Kameleon => 0.77,
            IconSet::Plump => 0.819,
            IconSet::Lucide => 0.838,
            IconSet::Tabler | IconSet::SolarDuotone => 0.918,
            // Thin's own measure is 0.988, only because less of a hairline
            // passes the threshold; it takes the other weights' scale so that
            // the three are one size.
            IconSet::Phosphor | IconSet::PhosphorFill | IconSet::PhosphorThin => 0.94,
            IconSet::MaterialSymbols => 0.934,
            IconSet::Picon | IconSet::Freehand => 0.771,
            // Its measure is 1.049, and a drawing scaled past its square
            // could be cut at the box's edge.
            IconSet::GlyphsPoly => 1.0,
        }
    }

    /// The width of the lines its drawings are stroked with, in 24ths of a
    /// drawing's square, as the files in `assets/icons/` have them; none
    /// for tonish's own, whose style sets it, and for the sets that draw
    /// filled shapes or in colour. Pixelarticons and Pepicons fill their
    /// lines rather than stroke them, two units of 24 and about one of 20,
    /// and so do Phosphor, 16 units of 256 and 8 for Thin, Material Symbols,
    /// about two of 24, and Streamline Freehand, about one of 24.
    pub(super) fn line(self) -> Option<f32> {
        match self {
            IconSet::Solar | IconSet::Plump | IconSet::Phosphor => Some(1.5),
            IconSet::IconPark | IconSet::Pixelarticons => Some(2.0),
            IconSet::Lucide | IconSet::Tabler | IconSet::MaterialSymbols => Some(2.0),
            IconSet::Pepicons => Some(1.2),
            IconSet::PhosphorThin => Some(0.75),
            IconSet::Freehand => Some(1.0),
            IconSet::Tonish | IconSet::GameIcons | IconSet::FluentEmoji | IconSet::Kameleon => None,
            IconSet::PhosphorFill | IconSet::SolarDuotone | IconSet::Picon => None,
            IconSet::GlyphsPoly => None,
        }
    }

    /// None for tonish's own, which the style draws.
    pub(super) fn stand_in(self) -> Option<StandIn> {
        match self {
            IconSet::Tonish => None,
            IconSet::Pixelarticons => Some(StandIn::Square),
            IconSet::Pepicons | IconSet::Solar | IconSet::Plump => Some(StandIn::Line),
            IconSet::Lucide | IconSet::Tabler | IconSet::Phosphor | IconSet::MaterialSymbols => {
                Some(StandIn::Line)
            }
            IconSet::PhosphorThin | IconSet::Freehand => Some(StandIn::Line),
            IconSet::GameIcons | IconSet::FluentEmoji | IconSet::Kameleon => Some(StandIn::Filled),
            IconSet::PhosphorFill | IconSet::SolarDuotone | IconSet::Picon => Some(StandIn::Filled),
            IconSet::GlyphsPoly => Some(StandIn::Filled),
            IconSet::IconPark => Some(StandIn::TwoTone),
        }
    }

    pub(super) fn drawing(self, symbol: Symbol) -> Drawing {
        match self {
            IconSet::Tonish => Own,
            IconSet::Pixelarticons => pixelarticons(symbol),
            IconSet::Pepicons => pepicons(symbol),
            IconSet::GameIcons => game_icons(symbol),
            IconSet::FluentEmoji => fluent_emoji(symbol),
            IconSet::IconPark => icon_park(symbol),
            IconSet::Solar => solar(symbol),
            IconSet::Kameleon => kameleon(symbol),
            IconSet::Plump => plump(symbol),
            IconSet::Lucide => lucide(symbol),
            IconSet::Tabler => tabler(symbol),
            IconSet::Phosphor => phosphor(symbol),
            IconSet::MaterialSymbols => material_symbols(symbol),
            IconSet::PhosphorFill => phosphor_fill(symbol),
            IconSet::PhosphorThin => phosphor_thin(symbol),
            IconSet::SolarDuotone => solar_duotone(symbol),
            IconSet::Picon => picon(symbol),
            IconSet::GlyphsPoly => glyphs_poly(symbol),
            IconSet::Freehand => freehand(symbol),
        }
    }
}

/// How tonish draws what a set lacks, so that it looks like the set's own
/// whatever the style: a set's drawings take no style, and tonish's own in
/// the style stood out among them, as a filled icon among Solar's lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StandIn {
    /// Round lines as wide as the set's.
    Line,
    /// The same with square ends and corners, for pixel art.
    Square,
    /// The set's line over a faint fill of the same colour.
    TwoTone,
    /// Solid shapes, for a set of silhouettes or of coloured badges.
    Filled,
}

/// How a set draws a symbol, each SVG a whole file of `assets/icons/`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Drawing {
    File(&'static str),
    /// Its drawing faded, with tonish's slash over it, for an "off" the set
    /// doesn't draw.
    Slash(&'static str),
    /// Its drawing at this alpha, for a weaker Wi-Fi or a quieter speaker.
    Dim(&'static str, f32),
    /// tonish's own symbol where the set has nothing near, in the style for
    /// tonish's own set and as the set's [`StandIn`] for any other.
    Own,
}

impl Drawing {
    /// Its file and the alpha it is drawn at, for all but tonish's own.
    pub(super) fn file(self) -> Option<(&'static str, f32)> {
        match self {
            File(file) => Some((file, 1.0)),
            // Faint enough for the slash to read over it.
            Slash(file) => Some((file, 0.4)),
            Dim(file, alpha) => Some((file, alpha)),
            Own => None,
        }
    }
}

use Drawing::{Dim, File, Own, Slash};

/// A set's table from each symbol to its drawing, each file named as in
/// the set's folder of `assets/icons/`, or as `From("folder", "name")` in
/// another folder, as tonish's own drawings in a set's manner are. The
/// files are built into tonish, so that a name with no file fails the
/// build rather than the drawing, and a symbol with no line in a table
/// fails it too.
macro_rules! table {
    (@drawing $folder:literal, Own) => {
        Own
    };
    (@drawing $folder:literal, From($other:literal, $file:literal)) => {
        File(include_str!(concat!("../../../../assets/icons/", $other, "/", $file, ".svg")))
    };
    (@drawing $folder:literal, $how:ident($file:literal $(, $alpha:literal)?)) => {
        $how(
            include_str!(concat!("../../../../assets/icons/", $folder, "/", $file, ".svg"))
            $(, $alpha)?
        )
    };
    ($folder:literal, $symbol:expr, {
        $($pattern:pat => $how:ident $(($file:literal $(, $alpha:literal)?))?,)*
    }) => {
        match $symbol {
            $($pattern => table!(@drawing $folder, $how $(($file $(, $alpha)?))?),)*
        }
    };
}

// ── The sets' tables ─────────────────────────────────────────────────────────

fn pixelarticons(symbol: Symbol) -> Drawing {
    table!("pixelarticons", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => File("memory-stick"),
        Symbol::Gpu => File("gpu"),
        Symbol::Drive => File("server"),
        Symbol::Activity => File("audio-waveform"),
        Symbol::Package => File("package"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => Slash("bluetooth"),
        Symbol::Speaker(0) => File("volume"),
        Symbol::Speaker(1) => File("volume-1"),
        Symbol::Speaker(_) => File("volume-3"),
        Symbol::Muted => File("volume-x"),
        Symbol::Mic => File("mic"),
        Symbol::MicMuted => File("mic-off"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield"),
        Symbol::Unguarded => File("shield-off"),
        Symbol::Wired => File("plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("wifi", 0.3),
        Symbol::Wifi(1) => Dim("wifi", 0.55),
        Symbol::Wifi(2) => Dim("wifi", 0.8),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => Slash("wifi"),
        Symbol::Gear => File("settings-cog"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar-2"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("signal"),
        Symbol::Upload => File("arrow-up"),
        Symbol::Download => File("arrow-down"),
        Symbol::Headphones => File("headphone"),
        Symbol::Display => File("monitor"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("smartphone"),
        Symbol::Chat => File("chat"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music"),
        Symbol::Layers => File("duplicate"),
        Symbol::Bolt => File("zap"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("speed-medium"),
        Symbol::GaugeOff => Slash("speed-medium"),
        Symbol::BoltOff => Slash("zap"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery-2"),
        Symbol::BatteryOff => Slash("battery-2"),
        Symbol::Refresh => File("refresh"),
        Symbol::Install => File("download"),
        Symbol::News => File("article"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("stop"),
        Symbol::Exclude => File("minus-box"),
        Symbol::Include => File("plus-box"),
        Symbol::External => File("external-link"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("git-commit"),
        Symbol::Container => File("box"),
        Symbol::Loopback => File("corner-down-left"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("close"),
        Symbol::Pin => Own,
        Symbol::ChevronLeft => File("chevron-left"),
        Symbol::ChevronRight => File("chevron-right"),
        Symbol::ChevronDown => File("chevron-down"),
        Symbol::ChevronsUpDown => File("chevrons-vertical"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("undo"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("logout"),
        Symbol::Restart => File("refresh"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => File("cpu"),
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-alt"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("colors-swatch"),
        Symbol::Bar => File("layout-header"),
        Symbol::Info => File("circle-info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn pepicons(symbol: Symbol) -> Drawing {
    table!("pepicons-pencil", symbol, {
        Symbol::Cpu => Own,
        Symbol::Memory => Own,
        Symbol::Gpu => Own,
        Symbol::Drive => File("database"),
        Symbol::Activity => Own,
        Symbol::Package => File("gift"),
        Symbol::Search => File("loop"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => File("bluetooth-off"),
        Symbol::Speaker(0) => Dim("speaker-low", 0.5),
        Symbol::Speaker(1) => File("speaker-low"),
        Symbol::Speaker(_) => File("speaker-high"),
        Symbol::Muted => File("speaker-high-off"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => File("microphone-off"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield-check"),
        Symbol::Unguarded => File("shield-off"),
        Symbol::Wired => File("internet"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("wifi", 0.3),
        Symbol::Wifi(1) => Dim("wifi", 0.55),
        Symbol::Wifi(2) => Dim("wifi", 0.8),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => File("wifi-off"),
        Symbol::Gear => File("gear"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => Own,
        Symbol::Droplet => Own,
        Symbol::Ping => Own,
        Symbol::Upload => File("arrow-up"),
        Symbol::Download => File("arrow-down"),
        Symbol::Headphones => File("headphone"),
        Symbol::Display => File("monitor"),
        Symbol::Gamepad => File("controller"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => Own,
        Symbol::Phone => File("smartphone-notch"),
        Symbol::Chat => File("text-bubble"),
        Symbol::Terminal => Own,
        Symbol::Music => File("music-note-single"),
        Symbol::Layers => File("duplicate"),
        Symbol::Bolt => File("electricity"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => Own,
        Symbol::GaugeOff => Own,
        Symbol::BoltOff => Slash("electricity"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("arrows-spin"),
        Symbol::Install => File("cloud-down"),
        Symbol::News => File("bulletin-notice"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("square-filled"),
        Symbol::Exclude => File("minus-circle"),
        Symbol::Include => File("plus-circle"),
        Symbol::External => File("open"),
        Symbol::Lock => File("lock-closed"),
        Symbol::Bridge => File("chain"),
        Symbol::Container => Own,
        Symbol::Loopback => File("arrow-spin"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("times"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => File("angle-left"),
        Symbol::ChevronRight => File("angle-right"),
        Symbol::ChevronDown => File("angle-down"),
        Symbol::ChevronsUpDown => File("angle-down"),
        Symbol::Check => File("checkmark"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => Own,
        Symbol::Power => File("power"),
        Symbol::LogOut => File("leave"),
        Symbol::Restart => File("repeat"),
        Symbol::Hibernate => Own,
        Symbol::Firmware => Own,
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("cup"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("paint-pallet"),
        Symbol::Bar => Own,
        Symbol::Info => File("info-circle"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn game_icons(symbol: Symbol) -> Drawing {
    table!("game-icons", symbol, {
        Symbol::Cpu => File("processor"),
        Symbol::Memory => File("ram"),
        Symbol::Gpu => File("computer-fan"),
        Symbol::Drive => File("database"),
        Symbol::Activity => File("heart-beats"),
        Symbol::Package => File("cardboard-box"),
        Symbol::Search => File("magnifying-glass"),
        Symbol::Bluetooth => Own,
        Symbol::BluetoothOff => Own,
        Symbol::Speaker(0) => File("speaker"),
        Symbol::Speaker(1) => Dim("sound-on", 0.7),
        Symbol::Speaker(_) => File("sound-on"),
        Symbol::Muted => File("sound-off"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => Slash("microphone"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield"),
        Symbol::Unguarded => Slash("shield"),
        Symbol::Wired => File("jack-plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("network-bars", 0.3),
        Symbol::Wifi(1) => Dim("network-bars", 0.55),
        Symbol::Wifi(2) => Dim("network-bars", 0.8),
        Symbol::Wifi(_) => File("network-bars"),
        Symbol::Offline => File("unplugged"),
        Symbol::Gear => File("cog"),
        Symbol::Clock => File("alarm-clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("medical-thermometer"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("network-bars"),
        Symbol::Upload => File("cloud-upload"),
        Symbol::Download => File("cloud-download"),
        Symbol::Headphones => File("headphones"),
        Symbol::Display => File("pc"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => Own,
        Symbol::Phone => File("smartphone"),
        Symbol::Chat => File("chat-bubble"),
        Symbol::Terminal => Own,
        Symbol::Music => File("musical-notes"),
        Symbol::Layers => File("stack"),
        Symbol::Bolt => File("electric"),
        Symbol::Leaf => File("falling-leaf"),
        Symbol::Gauge => File("speedometer"),
        Symbol::GaugeOff => Slash("speedometer"),
        Symbol::BoltOff => Slash("electric"),
        Symbol::LeafOff => Slash("falling-leaf"),
        Symbol::Battery => File("battery-50"),
        Symbol::BatteryOff => Slash("battery-50"),
        Symbol::Refresh => File("cycle"),
        Symbol::Install => File("save-arrow"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => File("ringing-bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("plain-square"),
        Symbol::Exclude => File("interdiction"),
        Symbol::Include => File("health-normal"),
        Symbol::External => Own,
        Symbol::Lock => File("padlock"),
        Symbol::Bridge => File("bridge"),
        Symbol::Container => File("cargo-crate"),
        Symbol::Loopback => File("return-arrow"),
        Symbol::Virtual => Own,
        Symbol::Close => File("cross-mark"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => Own,
        Symbol::Check => File("check-mark"),
        Symbol::Plus => File("health-normal"),
        Symbol::Undo => File("anticlockwise-rotation"),
        Symbol::Power => File("power-button"),
        Symbol::LogOut => File("exit-door"),
        Symbol::Restart => File("cycle"),
        Symbol::Hibernate => File("snowing"),
        Symbol::Firmware => File("processor"),
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-cup"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("large-paint-brush"),
        Symbol::Bar => Own,
        Symbol::Info => File("info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn fluent_emoji(symbol: Symbol) -> Drawing {
    table!("fluent-emoji-flat", symbol, {
        Symbol::Cpu => File("brain"),
        Symbol::Memory => Own,
        Symbol::Gpu => File("video-game"),
        Symbol::Drive => File("computer-disk"),
        Symbol::Activity => File("chart-increasing"),
        Symbol::Package => File("package"),
        Symbol::Search => File("magnifying-glass-tilted-left"),
        Symbol::Bluetooth => Own,
        Symbol::BluetoothOff => Own,
        Symbol::Speaker(0) => File("speaker-low-volume"),
        Symbol::Speaker(1) => File("speaker-medium-volume"),
        Symbol::Speaker(_) => File("speaker-high-volume"),
        Symbol::Muted => File("muted-speaker"),
        Symbol::Mic => File("studio-microphone"),
        Symbol::MicMuted => Slash("studio-microphone"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("locked"),
        Symbol::Unguarded => File("unlocked"),
        Symbol::Wired => File("electric-plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("antenna-bars", 0.3),
        Symbol::Wifi(1) => Dim("antenna-bars", 0.55),
        Symbol::Wifi(2) => Dim("antenna-bars", 0.8),
        Symbol::Wifi(_) => File("antenna-bars"),
        Symbol::Offline => Slash("wireless"),
        Symbol::Gear => File("gear"),
        Symbol::Clock => File("three-oclock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("antenna-bars"),
        Symbol::Upload => File("up-arrow"),
        Symbol::Download => File("down-arrow"),
        Symbol::Headphones => File("headphone"),
        Symbol::Display => File("desktop-computer"),
        Symbol::Gamepad => File("video-game"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("computer-mouse"),
        Symbol::Phone => File("mobile-phone"),
        Symbol::Chat => File("speech-balloon"),
        Symbol::Terminal => Own,
        Symbol::Music => File("musical-score"),
        Symbol::Layers => File("bookmark-tabs"),
        Symbol::Bolt => File("high-voltage"),
        Symbol::Leaf => File("herb"),
        Symbol::Gauge => Own,
        Symbol::GaugeOff => Own,
        Symbol::BoltOff => Slash("high-voltage"),
        Symbol::LeafOff => Slash("herb"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("counterclockwise-arrows-button"),
        Symbol::Install => File("inbox-tray"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("crescent-moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("stop-button"),
        Symbol::Exclude => File("no-entry"),
        Symbol::Include => File("plus"),
        Symbol::External => File("outbox-tray"),
        Symbol::Lock => File("locked"),
        Symbol::Bridge => File("link"),
        Symbol::Container => File("package"),
        Symbol::Loopback => File("curly-loop"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("multiply"),
        Symbol::Pin => File("pushpin"),
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => Own,
        Symbol::Check => File("check-mark"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("right-arrow-curving-left"),
        Symbol::Power => Own,
        Symbol::LogOut => File("door"),
        Symbol::Restart => File("repeat-button"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => Own,
        Symbol::HybridSleep => File("zzz"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("hot-beverage"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("artist-palette"),
        Symbol::Bar => Own,
        Symbol::Info => File("information"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn icon_park(symbol: Symbol) -> Drawing {
    table!("icon-park-twotone", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => Own,
        Symbol::Gpu => File("chip"),
        Symbol::Drive => File("hard-disk"),
        Symbol::Activity => File("electrocardiogram"),
        Symbol::Package => File("box"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => Own,
        Symbol::BluetoothOff => Own,
        Symbol::Speaker(0) => File("volume-small"),
        Symbol::Speaker(1) => File("volume-down"),
        Symbol::Speaker(_) => File("volume-up"),
        Symbol::Muted => File("volume-mute"),
        Symbol::Mic => File("voice"),
        Symbol::MicMuted => Slash("voice"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("protect"),
        Symbol::Unguarded => Slash("shield"),
        Symbol::Wired => File("ethernet-on"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("signal-strength", 0.3),
        Symbol::Wifi(1) => Dim("signal-strength", 0.55),
        Symbol::Wifi(2) => Dim("signal-strength", 0.8),
        Symbol::Wifi(_) => File("signal-strength"),
        Symbol::Offline => Slash("signal-strength"),
        Symbol::Gear => File("setting-two"),
        Symbol::Clock => File("time"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("chart-histogram-two"),
        Symbol::Upload => File("up-two"),
        Symbol::Download => File("down-two"),
        Symbol::Headphones => File("headset"),
        Symbol::Display => File("computer"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("enter-the-keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("iphone"),
        Symbol::Chat => File("comment"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music-one"),
        Symbol::Layers => File("layers"),
        Symbol::Bolt => File("lightning"),
        Symbol::Leaf => File("leaves-two"),
        // IconPark's one gauge with its needle upright, `dashboard-one`, is
        // 49 wide, which would draw its line thinner than the set's.
        Symbol::Gauge => Own,
        Symbol::GaugeOff => Own,
        Symbol::BoltOff => Slash("lightning"),
        Symbol::LeafOff => Slash("leaves-two"),
        Symbol::Battery => File("battery-working"),
        Symbol::BatteryOff => Slash("battery-working"),
        Symbol::Refresh => File("refresh-one"),
        Symbol::Install => File("inbox-in"),
        Symbol::News => File("newspaper-folding"),
        Symbol::Bell => File("remind"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("brightness"),
        Symbol::Stop => File("square"),
        Symbol::Exclude => File("reduce-one"),
        Symbol::Include => File("add-one"),
        Symbol::External => File("circle-right-up"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("connection-point-two"),
        Symbol::Container => File("cube-four"),
        Symbol::Loopback => File("u-turn-left"),
        Symbol::Virtual => File("vr-glasses"),
        Symbol::Close => File("close-one"),
        Symbol::Pin => File("pushpin"),
        Symbol::ChevronLeft => File("left-c"),
        Symbol::ChevronRight => File("right-c"),
        Symbol::ChevronDown => File("down-c"),
        Symbol::ChevronsUpDown => File("sort"),
        Symbol::Check => File("correct"),
        Symbol::Plus => File("plus-cross"),
        Symbol::Undo => File("back"),
        Symbol::Power => File("power-supply"),
        Symbol::LogOut => File("open-door"),
        Symbol::Restart => File("rotate"),
        Symbol::Hibernate => Own,
        Symbol::Firmware => File("chip"),
        Symbol::HybridSleep => File("sleep"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("tea"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("color-filter"),
        Symbol::Bar => File("top-bar"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn solar(symbol: Symbol) -> Drawing {
    table!("solar", symbol, {
        Symbol::Cpu => File("cpu-broken"),
        Symbol::Memory => From("tonish", "memory-broken"),
        Symbol::Gpu => From("tonish", "gpu-broken"),
        Symbol::Drive => File("ssd-round-broken"),
        Symbol::Activity => File("pulse-broken"),
        Symbol::Package => File("box-broken"),
        Symbol::Search => File("magnifer-broken"),
        Symbol::Bluetooth => File("bluetooth-broken"),
        Symbol::BluetoothOff => File("bluetooth-off-broken"),
        Symbol::Speaker(0) => File("volume-broken"),
        Symbol::Speaker(1) => File("volume-small-broken"),
        Symbol::Speaker(_) => File("volume-loud-broken"),
        Symbol::Muted => File("volume-cross-broken"),
        Symbol::Mic => File("microphone-broken"),
        Symbol::MicMuted => File("microphone-off-broken"),
        Symbol::Shield => File("shield-broken"),
        Symbol::Guarded => File("shield-check-broken"),
        Symbol::Unguarded => File("shield-cross-broken"),
        Symbol::Wired => File("wi-fi-router-broken"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wi-fi-none-broken"),
        Symbol::Wifi(1) => File("wi-fi-low-broken"),
        Symbol::Wifi(2) => File("wi-fi-high-broken"),
        Symbol::Wifi(_) => File("wi-fi-broken"),
        Symbol::Offline => File("wi-fi-off-broken"),
        Symbol::Gear => File("settings-broken"),
        Symbol::Clock => File("clock-circle-broken"),
        Symbol::Calendar => File("calendar-broken"),
        Symbol::Thermometer => File("temperature-broken"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("signal-broken"),
        Symbol::Upload => File("arrow-up-broken"),
        Symbol::Download => File("arrow-down-broken"),
        Symbol::Headphones => File("headphones-round-broken"),
        Symbol::Display => File("monitor-broken"),
        Symbol::Gamepad => File("gamepad-broken"),
        Symbol::Keyboard => File("keyboard-broken"),
        Symbol::Mouse => File("mouse-broken"),
        Symbol::Phone => File("smartphone-broken"),
        Symbol::Chat => File("chat-round-broken"),
        Symbol::Terminal => File("programming-broken"),
        Symbol::Music => File("music-note-broken"),
        Symbol::Layers => File("layers-broken"),
        Symbol::Bolt => File("bolt-broken"),
        Symbol::Leaf => File("leaf-broken"),
        Symbol::Gauge => File("speedometer-middle-broken"),
        Symbol::GaugeOff => Slash("speedometer-middle-broken"),
        Symbol::BoltOff => Slash("bolt-broken"),
        Symbol::LeafOff => Slash("leaf-broken"),
        Symbol::Battery => File("battery-half-minimalistic-broken"),
        Symbol::BatteryOff => Slash("battery-half-minimalistic-broken"),
        Symbol::Refresh => File("refresh-broken"),
        Symbol::Install => File("inbox-in-broken"),
        Symbol::News => File("document-text-broken"),
        Symbol::Bell => File("bell-broken"),
        Symbol::Moon => File("moon-broken"),
        Symbol::Sun => File("sun-broken"),
        Symbol::Stop => File("stop-broken"),
        Symbol::Exclude => File("minus-circle-broken"),
        Symbol::Include => File("add-circle-broken"),
        Symbol::External => File("square-share-line-broken"),
        Symbol::Lock => File("lock-broken"),
        Symbol::Bridge => File("git-commit-broken"),
        Symbol::Container => File("container-broken"),
        Symbol::Loopback => File("repeat-broken"),
        Symbol::Virtual => File("cloud-broken"),
        Symbol::Close => File("close-broken"),
        Symbol::Pin => File("pin-broken"),
        Symbol::ChevronLeft => File("alt-arrow-left-broken"),
        Symbol::ChevronRight => File("alt-arrow-right-broken"),
        Symbol::ChevronDown => File("alt-arrow-down-broken"),
        Symbol::ChevronsUpDown => File("chevrons-up-down-broken"),
        Symbol::Check => File("check-broken"),
        Symbol::Plus => File("add-broken"),
        Symbol::Undo => File("undo-left-broken"),
        Symbol::Power => File("power-broken"),
        Symbol::LogOut => File("logout-2-broken"),
        Symbol::Restart => File("restart-broken"),
        Symbol::Hibernate => File("snowflake-broken"),
        Symbol::Firmware => File("cpu-broken"),
        Symbol::HybridSleep => File("moon-sleep-broken"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("cup-hot-broken"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("palette-broken"),
        Symbol::Bar => File("panel-top-broken"),
        Symbol::Info => File("info-circle-broken"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn kameleon(symbol: Symbol) -> Drawing {
    table!("streamline-kameleon-color", symbol, {
        Symbol::Cpu => File("servers"),
        Symbol::Memory => Own,
        Symbol::Gpu => Own,
        Symbol::Drive => Own,
        Symbol::Activity => Own,
        Symbol::Package => File("box-open"),
        Symbol::Search => File("graph-magnifier"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => Slash("bluetooth"),
        Symbol::Speaker(0) => Dim("speaker", 0.5),
        Symbol::Speaker(1) => Dim("speaker", 0.75),
        Symbol::Speaker(_) => File("speaker"),
        Symbol::Muted => Slash("speaker"),
        Symbol::Mic => File("microphone-2"),
        Symbol::MicMuted => Slash("microphone-2"),
        Symbol::Shield => File("captain-shield"),
        Symbol::Guarded => File("captain-shield"),
        Symbol::Unguarded => Slash("captain-shield"),
        Symbol::Wired => File("plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("antenna", 0.3),
        Symbol::Wifi(1) => Dim("antenna", 0.55),
        Symbol::Wifi(2) => Dim("antenna", 0.8),
        Symbol::Wifi(_) => File("antenna"),
        Symbol::Offline => Slash("antenna"),
        Symbol::Gear => File("settings-4"),
        Symbol::Clock => Own,
        Symbol::Calendar => Own,
        Symbol::Thermometer => Own,
        Symbol::Droplet => Own,
        Symbol::Ping => Own,
        Symbol::Upload => File("upload-cloud-computer"),
        Symbol::Download => File("download-cloud"),
        Symbol::Headphones => File("headset-2"),
        Symbol::Display => File("laptop"),
        Symbol::Gamepad => File("joystick"),
        Symbol::Keyboard => File("enter-key"),
        Symbol::Mouse => Own,
        Symbol::Phone => File("smartphone"),
        Symbol::Chat => Own,
        Symbol::Terminal => Own,
        Symbol::Music => File("keyboard"),
        Symbol::Layers => Own,
        Symbol::Bolt => Own,
        Symbol::Leaf => File("sprout"),
        Symbol::Gauge => Own,
        Symbol::GaugeOff => Own,
        Symbol::BoltOff => Own,
        Symbol::LeafOff => Slash("sprout"),
        Symbol::Battery => File("battery-medium"),
        Symbol::BatteryOff => Slash("battery-medium"),
        Symbol::Refresh => Own,
        Symbol::Install => File("download-cloud"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => Own,
        Symbol::Moon => Own,
        Symbol::Sun => Own,
        Symbol::Stop => Own,
        Symbol::Exclude => Own,
        Symbol::Include => Own,
        Symbol::External => Own,
        Symbol::Lock => Own,
        Symbol::Bridge => Own,
        Symbol::Container => File("box-trolley"),
        Symbol::Loopback => Own,
        Symbol::Virtual => Own,
        Symbol::Close => Own,
        Symbol::Pin => Own,
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => Own,
        Symbol::Check => Own,
        Symbol::Plus => Own,
        Symbol::Undo => Own,
        Symbol::Power => File("power"),
        Symbol::LogOut => Own,
        Symbol::Restart => Own,
        Symbol::Hibernate => Own,
        Symbol::Firmware => Own,
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("tea-cup"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => Own,
        Symbol::Bar => Own,
        Symbol::Info => Own,
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn plump(symbol: Symbol) -> Drawing {
    table!("streamline-plump", symbol, {
        Symbol::Cpu => File("computer-pc-desktop"),
        Symbol::Memory => Own,
        Symbol::Gpu => Own,
        Symbol::Drive => File("hard-drive-2"),
        Symbol::Activity => File("wave-signal-square"),
        Symbol::Package => File("archive-box"),
        Symbol::Search => File("zoom-in"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => Slash("bluetooth"),
        Symbol::Speaker(0) => Dim("speaker-2", 0.5),
        Symbol::Speaker(1) => File("speaker-2"),
        Symbol::Speaker(_) => File("volume-level-high"),
        Symbol::Muted => Slash("volume-level-high"),
        Symbol::Mic => File("voice-scan-1"),
        Symbol::MicMuted => Slash("voice-scan-1"),
        Symbol::Shield => File("shield-1"),
        Symbol::Guarded => File("shield-1"),
        Symbol::Unguarded => Slash("shield-1"),
        Symbol::Wired => Own,
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("wifi", 0.3),
        Symbol::Wifi(1) => Dim("wifi", 0.55),
        Symbol::Wifi(2) => Dim("wifi", 0.8),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => Slash("wifi"),
        Symbol::Gear => File("cog"),
        Symbol::Clock => File("circle-clock"),
        Symbol::Calendar => File("calendar-mark"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("signal-full"),
        Symbol::Upload => File("upload-box-1"),
        Symbol::Download => File("download-box-2"),
        Symbol::Headphones => File("customer-support-3"),
        Symbol::Display => File("screen-1"),
        Symbol::Gamepad => File("controller-1"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse-wireless"),
        Symbol::Phone => File("phone-vibrate"),
        Symbol::Chat => File("chat-bubble-text-square"),
        Symbol::Terminal => File("browser-code-1"),
        Symbol::Music => File("music-note-2"),
        Symbol::Layers => File("layers-1"),
        Symbol::Bolt => File("flash-1"),
        Symbol::Leaf => File("leaf-protect"),
        Symbol::Gauge => File("dashboard-gauge-2"),
        Symbol::GaugeOff => Slash("dashboard-gauge-2"),
        Symbol::BoltOff => Slash("flash-1"),
        Symbol::LeafOff => Slash("leaf-protect"),
        Symbol::Battery => File("battery-low-3"),
        Symbol::BatteryOff => Slash("battery-low-3"),
        Symbol::Refresh => File("synchronize"),
        Symbol::Install => File("download-box-2"),
        Symbol::News => File("news-paper"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon-stars"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => Own,
        Symbol::Exclude => File("block-1"),
        Symbol::Include => Own,
        Symbol::External => Own,
        Symbol::Lock => File("padlock-key"),
        Symbol::Bridge => File("link-chain"),
        Symbol::Container => File("module"),
        Symbol::Loopback => File("return-3"),
        Symbol::Virtual => File("virtual-reality"),
        Symbol::Close => Own,
        Symbol::Pin => Own,
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => Own,
        Symbol::Check => File("check-thick"),
        Symbol::Plus => Own,
        Symbol::Undo => File("rotate-left"),
        Symbol::Power => File("button-power-1"),
        Symbol::LogOut => File("door"),
        Symbol::Restart => File("rotate-left"),
        Symbol::Hibernate => Own,
        Symbol::Firmware => Own,
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-mug"),
        Symbol::Film => Own,
        Symbol::Play | Symbol::Pause | Symbol::Fullscreen | Symbol::Windowed => Own,
        Symbol::Palette => File("paint-palette"),
        Symbol::Bar => File("browser-website-1"),
        Symbol::Info => File("information-circle"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn lucide(symbol: Symbol) -> Drawing {
    table!("lucide", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => File("memory-stick"),
        Symbol::Gpu => File("gpu"),
        Symbol::Drive => File("hard-drive"),
        Symbol::Activity => File("activity"),
        Symbol::Package => File("package"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => File("bluetooth-off"),
        Symbol::Speaker(0) => File("volume"),
        Symbol::Speaker(1) => File("volume-1"),
        Symbol::Speaker(_) => File("volume-2"),
        Symbol::Muted => File("volume-x"),
        Symbol::Mic => File("mic"),
        Symbol::MicMuted => File("mic-off"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield-check"),
        Symbol::Unguarded => File("shield-off"),
        Symbol::Wired => File("ethernet-port"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi-zero"),
        Symbol::Wifi(1) => File("wifi-low"),
        Symbol::Wifi(2) => File("wifi-high"),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => File("wifi-off"),
        Symbol::Gear => File("settings"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => File("droplet"),
        Symbol::Ping => File("signal"),
        Symbol::Upload => File("arrow-up"),
        Symbol::Download => File("arrow-down"),
        Symbol::Headphones => File("headphones"),
        Symbol::Display => File("monitor"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("smartphone"),
        Symbol::Chat => File("message-circle"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music"),
        Symbol::Layers => File("layers"),
        Symbol::Bolt => File("zap"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("gauge"),
        Symbol::GaugeOff => Slash("gauge"),
        Symbol::BoltOff => Slash("zap"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("refresh-cw"),
        Symbol::Install => File("download"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("square"),
        Symbol::Exclude => File("ban"),
        Symbol::Include => File("plus-circle"),
        Symbol::External => File("external-link"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("git-commit"),
        Symbol::Container => File("container"),
        Symbol::Loopback => File("corner-down-left"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("x"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => File("chevron-left"),
        Symbol::ChevronRight => File("chevron-right"),
        Symbol::ChevronDown => File("chevron-down"),
        Symbol::ChevronsUpDown => File("chevrons-up-down"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("undo"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("log-out"),
        Symbol::Restart => File("rotate-ccw"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => File("microchip"),
        Symbol::HybridSleep => File("moon-star"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee"),
        Symbol::Film => Own,
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("maximize"),
        Symbol::Windowed => File("minimize"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("panel-top"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn tabler(symbol: Symbol) -> Drawing {
    table!("tabler", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => File("memory"),
        Symbol::Gpu => File("gpu"),
        Symbol::Drive => File("database"),
        Symbol::Activity => File("activity"),
        Symbol::Package => File("package"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => File("bluetooth-off"),
        Symbol::Speaker(0) => Dim("volume-2", 0.5),
        Symbol::Speaker(1) => File("volume-2"),
        Symbol::Speaker(_) => File("volume"),
        Symbol::Muted => File("volume-off"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => File("microphone-off"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield-check"),
        Symbol::Unguarded => File("shield-off"),
        Symbol::Wired => File("plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi-0"),
        Symbol::Wifi(1) => File("wifi-1"),
        Symbol::Wifi(2) => File("wifi-2"),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => File("wifi-off"),
        Symbol::Gear => File("settings"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("temperature"),
        Symbol::Droplet => File("droplet"),
        Symbol::Ping => File("chart-bar"),
        Symbol::Upload => File("arrow-up"),
        Symbol::Download => File("arrow-down"),
        Symbol::Headphones => File("headphones"),
        Symbol::Display => File("device-desktop"),
        Symbol::Gamepad => File("device-gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("device-mobile"),
        Symbol::Chat => File("message-circle"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music"),
        Symbol::Layers => File("stack"),
        Symbol::Bolt => File("bolt"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("gauge"),
        Symbol::GaugeOff => Slash("gauge"),
        Symbol::BoltOff => Slash("bolt"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("refresh"),
        Symbol::Install => File("download"),
        Symbol::News => File("news"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("square"),
        Symbol::Exclude => File("ban"),
        Symbol::Include => File("circle-plus"),
        Symbol::External => File("external-link"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("git-commit"),
        Symbol::Container => File("container"),
        Symbol::Loopback => File("corner-down-left"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("x"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => File("chevron-left"),
        Symbol::ChevronRight => File("chevron-right"),
        Symbol::ChevronDown => File("chevron-down"),
        Symbol::ChevronsUpDown => File("selector"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("arrow-back-up"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("logout"),
        Symbol::Restart => File("rotate"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => File("cpu"),
        Symbol::HybridSleep => File("moon-stars"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee"),
        Symbol::Film => Own,
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("maximize"),
        Symbol::Windowed => File("minimize"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("layout-navbar"),
        Symbol::Info => File("info-circle"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn phosphor(symbol: Symbol) -> Drawing {
    table!("phosphor", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => File("memory"),
        Symbol::Gpu => File("graphics-card"),
        Symbol::Drive => File("hard-drive"),
        Symbol::Activity => File("activity"),
        Symbol::Package => File("package"),
        Symbol::Search => File("magnifying-glass"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => File("bluetooth-slash"),
        Symbol::Speaker(0) => File("speaker-none"),
        Symbol::Speaker(1) => File("speaker-low"),
        Symbol::Speaker(_) => File("speaker-high"),
        Symbol::Muted => File("speaker-x"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => File("microphone-slash"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield-check"),
        Symbol::Unguarded => File("shield-slash"),
        Symbol::Wired => File("plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi-none"),
        Symbol::Wifi(1) => File("wifi-low"),
        Symbol::Wifi(2) => File("wifi-medium"),
        Symbol::Wifi(_) => File("wifi-high"),
        Symbol::Offline => File("wifi-slash"),
        Symbol::Gear => File("gear"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("thermometer-simple"),
        Symbol::Droplet => File("drop"),
        Symbol::Ping => File("chart-bar"),
        Symbol::Upload => File("arrow-up"),
        Symbol::Download => File("arrow-down"),
        Symbol::Headphones => File("headphones"),
        Symbol::Display => File("monitor"),
        Symbol::Gamepad => File("game-controller"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("device-mobile"),
        Symbol::Chat => File("chat"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music-note"),
        Symbol::Layers => File("stack"),
        Symbol::Bolt => File("lightning"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("gauge"),
        Symbol::GaugeOff => Slash("gauge"),
        Symbol::BoltOff => Slash("lightning"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery-empty"),
        Symbol::BatteryOff => Slash("battery-empty"),
        Symbol::Refresh => File("arrows-clockwise"),
        Symbol::Install => File("download"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("square"),
        Symbol::Exclude => File("prohibit"),
        Symbol::Include => File("plus-circle"),
        Symbol::External => File("arrow-square-out"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("git-commit"),
        Symbol::Container => File("shipping-container"),
        Symbol::Loopback => File("arrow-u-down-left"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("x"),
        Symbol::Pin => File("push-pin"),
        Symbol::ChevronLeft => File("caret-left"),
        Symbol::ChevronRight => File("caret-right"),
        Symbol::ChevronDown => File("caret-down"),
        Symbol::ChevronsUpDown => File("caret-up-down"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("arrow-u-up-left"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("sign-out"),
        Symbol::Restart => File("arrow-counter-clockwise"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => File("cpu"),
        Symbol::HybridSleep => File("moon-stars"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee"),
        Symbol::Film => Own,
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("arrows-out"),
        Symbol::Windowed => File("arrows-in"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("browser"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn material_symbols(symbol: Symbol) -> Drawing {
    table!("material-symbols", symbol, {
        Symbol::Cpu => File("memory-outline-rounded"),
        Symbol::Memory => File("memory-alt-outline-rounded"),
        Symbol::Gpu => File("developer-board-outline-rounded"),
        Symbol::Drive => File("hard-drive-outline-rounded"),
        Symbol::Activity => File("ecg-outline-rounded"),
        Symbol::Package => File("package-2-outline-rounded"),
        Symbol::Search => File("search-outline-rounded"),
        Symbol::Bluetooth => File("bluetooth-outline-rounded"),
        Symbol::BluetoothOff => File("bluetooth-disabled-outline-rounded"),
        Symbol::Speaker(0) => File("volume-mute-outline-rounded"),
        Symbol::Speaker(1) => File("volume-down-outline-rounded"),
        Symbol::Speaker(_) => File("volume-up-outline-rounded"),
        Symbol::Muted => File("volume-off-outline-rounded"),
        Symbol::Mic => File("mic-outline-rounded"),
        Symbol::MicMuted => File("mic-off-outline-rounded"),
        Symbol::Shield => File("shield-outline-rounded"),
        Symbol::Guarded => File("safety-check-outline-rounded"),
        Symbol::Unguarded => File("remove-moderator-outline-rounded"),
        Symbol::Wired => File("lan-outline-rounded"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("signal-wifi-0-bar-outline-rounded"),
        Symbol::Wifi(1) => File("network-wifi-1-bar-outline-rounded"),
        Symbol::Wifi(2) => File("network-wifi-2-bar-outline-rounded"),
        Symbol::Wifi(_) => File("signal-wifi-4-bar-outline-rounded"),
        Symbol::Offline => File("signal-wifi-off-outline-rounded"),
        Symbol::Gear => File("settings-outline-rounded"),
        Symbol::Clock => File("schedule-outline-rounded"),
        Symbol::Calendar => File("calendar-month-outline-rounded"),
        Symbol::Thermometer => File("thermometer-outline-rounded"),
        Symbol::Droplet => File("water-drop-outline-rounded"),
        Symbol::Ping => File("signal-cellular-alt-outline-rounded"),
        Symbol::Upload => File("upload-outline-rounded"),
        Symbol::Download => File("download-outline-rounded"),
        Symbol::Headphones => File("headphones-outline-rounded"),
        Symbol::Display => File("monitor-outline-rounded"),
        Symbol::Gamepad => File("gamepad-outline-rounded"),
        Symbol::Keyboard => File("keyboard-outline-rounded"),
        Symbol::Mouse => File("mouse-outline-rounded"),
        Symbol::Phone => File("mobile-outline-rounded"),
        Symbol::Chat => File("chat-outline-rounded"),
        Symbol::Terminal => File("terminal-outline-rounded"),
        Symbol::Music => File("music-note-outline-rounded"),
        Symbol::Layers => File("layers-outline-rounded"),
        Symbol::Bolt => File("bolt-outline-rounded"),
        Symbol::Leaf => File("eco-outline-rounded"),
        Symbol::Gauge => File("speed-outline-rounded"),
        Symbol::GaugeOff => Slash("speed-outline-rounded"),
        Symbol::BoltOff => Slash("bolt-outline-rounded"),
        Symbol::LeafOff => Slash("eco-outline-rounded"),
        Symbol::Battery => File("battery-horiz-000-outline-rounded"),
        Symbol::BatteryOff => Slash("battery-horiz-000-outline-rounded"),
        Symbol::Refresh => File("refresh-outline-rounded"),
        Symbol::Install => File("download-outline-rounded"),
        Symbol::News => File("newspaper-outline-rounded"),
        Symbol::Bell => File("notifications-outline-rounded"),
        Symbol::Moon => File("dark-mode-outline-rounded"),
        Symbol::Sun => File("sunny-outline-rounded"),
        Symbol::Stop => File("square-outline-rounded"),
        Symbol::Exclude => File("block-outline-rounded"),
        Symbol::Include => File("add-circle-outline-rounded"),
        Symbol::External => File("open-in-new-outline-rounded"),
        Symbol::Lock => File("lock-outline-rounded"),
        Symbol::Bridge => File("commit-outline-rounded"),
        Symbol::Container => File("box-outline-rounded"),
        Symbol::Loopback => File("repeat-outline-rounded"),
        Symbol::Virtual => File("cloud-outline-rounded"),
        Symbol::Close => File("close-outline-rounded"),
        Symbol::Pin => File("keep-outline-rounded"),
        Symbol::ChevronLeft => File("chevron-left-outline-rounded"),
        Symbol::ChevronRight => File("chevron-right-outline-rounded"),
        Symbol::ChevronDown => File("keyboard-arrow-down-outline-rounded"),
        Symbol::ChevronsUpDown => File("unfold-more-outline-rounded"),
        Symbol::Check => File("check-outline-rounded"),
        Symbol::Plus => File("add-outline-rounded"),
        Symbol::Undo => File("undo-outline-rounded"),
        Symbol::Power => File("power-settings-new-outline-rounded"),
        Symbol::LogOut => File("logout-outline-rounded"),
        Symbol::Restart => File("rotate-left-outline-rounded"),
        Symbol::Hibernate => File("snowflake-outline-rounded"),
        Symbol::Firmware => File("memory-outline-rounded"),
        Symbol::HybridSleep => File("moon-stars-outline-rounded"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-outline-rounded"),
        Symbol::Film => Own,
        Symbol::Play => File("play-arrow-outline-rounded"),
        Symbol::Pause => File("pause-outline-rounded"),
        Symbol::Fullscreen => File("fullscreen-outline-rounded"),
        Symbol::Windowed => File("fullscreen-exit-outline-rounded"),
        Symbol::Palette => File("palette-outline-rounded"),
        Symbol::Bar => File("toolbar-outline-rounded"),
        Symbol::Info => File("info-outline-rounded"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn phosphor_fill(symbol: Symbol) -> Drawing {
    table!("phosphor", symbol, {
        Symbol::Cpu => File("cpu-fill"),
        Symbol::Memory => File("memory-fill"),
        Symbol::Gpu => File("graphics-card-fill"),
        Symbol::Drive => File("hard-drive-fill"),
        Symbol::Activity => File("activity-fill"),
        Symbol::Package => File("package-fill"),
        Symbol::Search => File("magnifying-glass-fill"),
        Symbol::Bluetooth => File("bluetooth-fill"),
        Symbol::BluetoothOff => File("bluetooth-slash-fill"),
        Symbol::Speaker(0) => File("speaker-none-fill"),
        Symbol::Speaker(1) => File("speaker-low-fill"),
        Symbol::Speaker(_) => File("speaker-high-fill"),
        Symbol::Muted => File("speaker-x-fill"),
        Symbol::Mic => File("microphone-fill"),
        Symbol::MicMuted => File("microphone-slash-fill"),
        Symbol::Shield => File("shield-fill"),
        Symbol::Guarded => File("shield-check-fill"),
        Symbol::Unguarded => File("shield-slash-fill"),
        Symbol::Wired => File("plug-fill"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi-none-fill"),
        Symbol::Wifi(1) => File("wifi-low-fill"),
        Symbol::Wifi(2) => File("wifi-medium-fill"),
        Symbol::Wifi(_) => File("wifi-high-fill"),
        Symbol::Offline => File("wifi-slash-fill"),
        Symbol::Gear => File("gear-fill"),
        Symbol::Clock => File("clock-fill"),
        Symbol::Calendar => File("calendar-fill"),
        Symbol::Thermometer => File("thermometer-simple-fill"),
        Symbol::Droplet => File("drop-fill"),
        Symbol::Ping => File("chart-bar-fill"),
        Symbol::Upload => File("arrow-up-fill"),
        Symbol::Download => File("arrow-down-fill"),
        Symbol::Headphones => File("headphones-fill"),
        Symbol::Display => File("monitor-fill"),
        Symbol::Gamepad => File("game-controller-fill"),
        Symbol::Keyboard => File("keyboard-fill"),
        Symbol::Mouse => File("mouse-fill"),
        Symbol::Phone => File("device-mobile-fill"),
        Symbol::Chat => File("chat-fill"),
        Symbol::Terminal => File("terminal-fill"),
        Symbol::Music => File("music-note-fill"),
        Symbol::Layers => File("stack-fill"),
        Symbol::Bolt => File("lightning-fill"),
        Symbol::Leaf => File("leaf-fill"),
        Symbol::Gauge => File("gauge-fill"),
        Symbol::GaugeOff => Slash("gauge-fill"),
        Symbol::BoltOff => Slash("lightning-fill"),
        Symbol::LeafOff => Slash("leaf-fill"),
        Symbol::Battery => File("battery-empty-fill"),
        Symbol::BatteryOff => Slash("battery-empty-fill"),
        Symbol::Refresh => File("arrows-clockwise-fill"),
        Symbol::Install => File("download-fill"),
        Symbol::News => File("newspaper-fill"),
        Symbol::Bell => File("bell-fill"),
        Symbol::Moon => File("moon-fill"),
        Symbol::Sun => File("sun-fill"),
        Symbol::Stop => File("square-fill"),
        Symbol::Exclude => File("prohibit-fill"),
        Symbol::Include => File("plus-circle-fill"),
        Symbol::External => File("arrow-square-out-fill"),
        Symbol::Lock => File("lock-fill"),
        Symbol::Bridge => File("git-commit-fill"),
        Symbol::Container => File("shipping-container-fill"),
        Symbol::Loopback => File("arrow-u-down-left-fill"),
        Symbol::Virtual => File("cloud-fill"),
        Symbol::Close => File("x-fill"),
        Symbol::Pin => File("push-pin-fill"),
        Symbol::ChevronLeft => File("caret-left-fill"),
        Symbol::ChevronRight => File("caret-right-fill"),
        Symbol::ChevronDown => File("caret-down-fill"),
        Symbol::ChevronsUpDown => File("caret-up-down-fill"),
        Symbol::Check => File("check-fill"),
        Symbol::Plus => File("plus-fill"),
        Symbol::Undo => File("arrow-u-up-left-fill"),
        Symbol::Power => File("power-fill"),
        Symbol::LogOut => File("sign-out-fill"),
        Symbol::Restart => File("arrow-counter-clockwise-fill"),
        Symbol::Hibernate => File("snowflake-fill"),
        Symbol::Firmware => File("cpu-fill"),
        Symbol::HybridSleep => File("moon-stars-fill"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-fill"),
        Symbol::Film => Own,
        Symbol::Play => File("play-fill"),
        Symbol::Pause => File("pause-fill"),
        Symbol::Fullscreen => File("arrows-out-fill"),
        Symbol::Windowed => File("arrows-in-fill"),
        Symbol::Palette => File("palette-fill"),
        Symbol::Bar => File("browser-fill"),
        Symbol::Info => File("info-fill"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn phosphor_thin(symbol: Symbol) -> Drawing {
    table!("phosphor", symbol, {
        Symbol::Cpu => File("cpu-thin"),
        Symbol::Memory => File("memory-thin"),
        Symbol::Gpu => File("graphics-card-thin"),
        Symbol::Drive => File("hard-drive-thin"),
        Symbol::Activity => File("activity-thin"),
        Symbol::Package => File("package-thin"),
        Symbol::Search => File("magnifying-glass-thin"),
        Symbol::Bluetooth => File("bluetooth-thin"),
        Symbol::BluetoothOff => File("bluetooth-slash-thin"),
        Symbol::Speaker(0) => File("speaker-none-thin"),
        Symbol::Speaker(1) => File("speaker-low-thin"),
        Symbol::Speaker(_) => File("speaker-high-thin"),
        Symbol::Muted => File("speaker-x-thin"),
        Symbol::Mic => File("microphone-thin"),
        Symbol::MicMuted => File("microphone-slash-thin"),
        Symbol::Shield => File("shield-thin"),
        Symbol::Guarded => File("shield-check-thin"),
        Symbol::Unguarded => File("shield-slash-thin"),
        Symbol::Wired => File("plug-thin"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi-none-thin"),
        Symbol::Wifi(1) => File("wifi-low-thin"),
        Symbol::Wifi(2) => File("wifi-medium-thin"),
        Symbol::Wifi(_) => File("wifi-high-thin"),
        Symbol::Offline => File("wifi-slash-thin"),
        Symbol::Gear => File("gear-thin"),
        Symbol::Clock => File("clock-thin"),
        Symbol::Calendar => File("calendar-thin"),
        Symbol::Thermometer => File("thermometer-simple-thin"),
        Symbol::Droplet => File("drop-thin"),
        Symbol::Ping => File("chart-bar-thin"),
        Symbol::Upload => File("arrow-up-thin"),
        Symbol::Download => File("arrow-down-thin"),
        Symbol::Headphones => File("headphones-thin"),
        Symbol::Display => File("monitor-thin"),
        Symbol::Gamepad => File("game-controller-thin"),
        Symbol::Keyboard => File("keyboard-thin"),
        Symbol::Mouse => File("mouse-thin"),
        Symbol::Phone => File("device-mobile-thin"),
        Symbol::Chat => File("chat-thin"),
        Symbol::Terminal => File("terminal-thin"),
        Symbol::Music => File("music-note-thin"),
        Symbol::Layers => File("stack-thin"),
        Symbol::Bolt => File("lightning-thin"),
        Symbol::Leaf => File("leaf-thin"),
        Symbol::Gauge => File("gauge-thin"),
        Symbol::GaugeOff => Slash("gauge-thin"),
        Symbol::BoltOff => Slash("lightning-thin"),
        Symbol::LeafOff => Slash("leaf-thin"),
        Symbol::Battery => File("battery-empty-thin"),
        Symbol::BatteryOff => Slash("battery-empty-thin"),
        Symbol::Refresh => File("arrows-clockwise-thin"),
        Symbol::Install => File("download-thin"),
        Symbol::News => File("newspaper-thin"),
        Symbol::Bell => File("bell-thin"),
        Symbol::Moon => File("moon-thin"),
        Symbol::Sun => File("sun-thin"),
        Symbol::Stop => File("square-thin"),
        Symbol::Exclude => File("prohibit-thin"),
        Symbol::Include => File("plus-circle-thin"),
        Symbol::External => File("arrow-square-out-thin"),
        Symbol::Lock => File("lock-thin"),
        Symbol::Bridge => File("git-commit-thin"),
        Symbol::Container => File("shipping-container-thin"),
        Symbol::Loopback => File("arrow-u-down-left-thin"),
        Symbol::Virtual => File("cloud-thin"),
        Symbol::Close => File("x-thin"),
        Symbol::Pin => File("push-pin-thin"),
        Symbol::ChevronLeft => File("caret-left-thin"),
        Symbol::ChevronRight => File("caret-right-thin"),
        Symbol::ChevronDown => File("caret-down-thin"),
        Symbol::ChevronsUpDown => File("caret-up-down-thin"),
        Symbol::Check => File("check-thin"),
        Symbol::Plus => File("plus-thin"),
        Symbol::Undo => File("arrow-u-up-left-thin"),
        Symbol::Power => File("power-thin"),
        Symbol::LogOut => File("sign-out-thin"),
        Symbol::Restart => File("arrow-counter-clockwise-thin"),
        Symbol::Hibernate => File("snowflake-thin"),
        Symbol::Firmware => File("cpu-thin"),
        Symbol::HybridSleep => File("moon-stars-thin"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee-thin"),
        Symbol::Film => Own,
        Symbol::Play => File("play-thin"),
        Symbol::Pause => File("pause-thin"),
        Symbol::Fullscreen => File("arrows-out-thin"),
        Symbol::Windowed => File("arrows-in-thin"),
        Symbol::Palette => File("palette-thin"),
        Symbol::Bar => File("browser-thin"),
        Symbol::Info => File("info-thin"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn solar_duotone(symbol: Symbol) -> Drawing {
    table!("solar", symbol, {
        Symbol::Cpu => File("cpu-bold-duotone"),
        Symbol::Memory => Own,
        Symbol::Gpu => Own,
        Symbol::Drive => File("ssd-round-bold-duotone"),
        Symbol::Activity => File("pulse-bold-duotone"),
        Symbol::Package => File("box-bold-duotone"),
        Symbol::Search => File("magnifer-bold-duotone"),
        Symbol::Bluetooth => File("bluetooth-bold-duotone"),
        Symbol::BluetoothOff => File("bluetooth-off-bold-duotone"),
        Symbol::Speaker(0) => File("volume-bold-duotone"),
        Symbol::Speaker(1) => File("volume-small-bold-duotone"),
        Symbol::Speaker(_) => File("volume-loud-bold-duotone"),
        Symbol::Muted => File("volume-cross-bold-duotone"),
        Symbol::Mic => File("microphone-bold-duotone"),
        Symbol::MicMuted => File("microphone-off-bold-duotone"),
        Symbol::Shield => File("shield-bold-duotone"),
        Symbol::Guarded => File("shield-check-bold-duotone"),
        Symbol::Unguarded => File("shield-cross-bold-duotone"),
        Symbol::Wired => File("wi-fi-router-bold-duotone"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wi-fi-none-bold-duotone"),
        Symbol::Wifi(1) => File("wi-fi-low-bold-duotone"),
        Symbol::Wifi(2) => File("wi-fi-high-bold-duotone"),
        Symbol::Wifi(_) => File("wi-fi-bold-duotone"),
        Symbol::Offline => File("wi-fi-off-bold-duotone"),
        Symbol::Gear => File("settings-bold-duotone"),
        Symbol::Clock => File("clock-circle-bold-duotone"),
        Symbol::Calendar => File("calendar-bold-duotone"),
        Symbol::Thermometer => File("temperature-bold-duotone"),
        Symbol::Droplet => Own,
        Symbol::Ping => File("signal-bold-duotone"),
        Symbol::Upload => File("arrow-up-bold-duotone"),
        Symbol::Download => File("arrow-down-bold-duotone"),
        Symbol::Headphones => File("headphones-round-bold-duotone"),
        Symbol::Display => File("monitor-bold-duotone"),
        Symbol::Gamepad => File("gamepad-bold-duotone"),
        Symbol::Keyboard => File("keyboard-bold-duotone"),
        Symbol::Mouse => File("mouse-bold-duotone"),
        Symbol::Phone => File("smartphone-bold-duotone"),
        Symbol::Chat => File("chat-round-bold-duotone"),
        Symbol::Terminal => File("programming-bold-duotone"),
        Symbol::Music => File("music-note-bold-duotone"),
        Symbol::Layers => File("layers-bold-duotone"),
        Symbol::Bolt => File("bolt-bold-duotone"),
        Symbol::Leaf => File("leaf-bold-duotone"),
        Symbol::Gauge => File("speedometer-middle-bold-duotone"),
        Symbol::GaugeOff => Slash("speedometer-middle-bold-duotone"),
        Symbol::BoltOff => Slash("bolt-bold-duotone"),
        Symbol::LeafOff => Slash("leaf-bold-duotone"),
        Symbol::Battery => File("battery-half-minimalistic-bold-duotone"),
        Symbol::BatteryOff => Slash("battery-half-minimalistic-bold-duotone"),
        Symbol::Refresh => File("refresh-bold-duotone"),
        Symbol::Install => File("inbox-in-bold-duotone"),
        Symbol::News => File("document-text-bold-duotone"),
        Symbol::Bell => File("bell-bold-duotone"),
        Symbol::Moon => File("moon-bold-duotone"),
        Symbol::Sun => File("sun-bold-duotone"),
        Symbol::Stop => File("stop-bold-duotone"),
        Symbol::Exclude => File("minus-circle-bold-duotone"),
        Symbol::Include => File("add-circle-bold-duotone"),
        Symbol::External => File("square-share-line-bold-duotone"),
        Symbol::Lock => File("lock-bold-duotone"),
        Symbol::Bridge => File("git-commit-bold-duotone"),
        Symbol::Container => File("container-bold-duotone"),
        Symbol::Loopback => File("repeat-bold-duotone"),
        Symbol::Virtual => File("cloud-bold-duotone"),
        Symbol::Close => File("close-bold-duotone"),
        Symbol::Pin => File("pin-bold-duotone"),
        Symbol::ChevronLeft => File("alt-arrow-left-bold-duotone"),
        Symbol::ChevronRight => File("alt-arrow-right-bold-duotone"),
        Symbol::ChevronDown => File("alt-arrow-down-bold-duotone"),
        Symbol::ChevronsUpDown => File("chevrons-up-down-bold-duotone"),
        Symbol::Check => File("check-bold-duotone"),
        Symbol::Plus => File("add-bold-duotone"),
        Symbol::Undo => File("undo-left-bold-duotone"),
        Symbol::Power => File("power-bold-duotone"),
        Symbol::LogOut => File("logout-2-bold-duotone"),
        Symbol::Restart => File("restart-bold-duotone"),
        Symbol::Hibernate => File("snowflake-bold-duotone"),
        Symbol::Firmware => File("cpu-bold-duotone"),
        Symbol::HybridSleep => File("moon-sleep-bold-duotone"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("cup-hot-bold-duotone"),
        Symbol::Film => Own,
        Symbol::Play => Own,
        Symbol::Pause => Own,
        Symbol::Fullscreen => Own,
        Symbol::Windowed => Own,
        Symbol::Palette => File("palette-bold-duotone"),
        Symbol::Bar => File("panel-top-bold-duotone"),
        Symbol::Info => File("info-circle-bold-duotone"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn picon(symbol: Symbol) -> Drawing {
    table!("picon", symbol, {
        Symbol::Cpu => File("cpu"),
        Symbol::Memory => File("ram"),
        Symbol::Gpu => File("chip"),
        Symbol::Drive => File("drive"),
        Symbol::Activity => File("graph"),
        Symbol::Package => File("package"),
        Symbol::Search => File("magnifier"),
        Symbol::Bluetooth => File("bluetooth"),
        Symbol::BluetoothOff => Slash("bluetooth"),
        Symbol::Speaker(0) => File("quiet"),
        Symbol::Speaker(1) => File("volume"),
        Symbol::Speaker(_) => File("louder"),
        Symbol::Muted => File("mute"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => Slash("microphone"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield"),
        Symbol::Unguarded => Slash("shield"),
        Symbol::Wired => File("rj"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => File("wifi1"),
        Symbol::Wifi(1) => File("wifi2"),
        Symbol::Wifi(2) => File("wifi3"),
        Symbol::Wifi(_) => File("wifi4"),
        Symbol::Offline => File("wifi0"),
        Symbol::Gear => File("cog"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => File("droplet"),
        Symbol::Ping => File("gsm4"),
        Symbol::Upload => File("upload"),
        Symbol::Download => File("download"),
        Symbol::Headphones => File("headphone"),
        Symbol::Display => File("screen"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("phone"),
        Symbol::Chat => File("chat"),
        Symbol::Terminal => File("cli"),
        Symbol::Music => File("music"),
        Symbol::Layers => File("stack"),
        Symbol::Bolt => File("thunderbolt"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("monitor"),
        Symbol::GaugeOff => Slash("monitor"),
        Symbol::BoltOff => Slash("thunderbolt"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("refresh"),
        Symbol::Install => File("inbox"),
        Symbol::News => File("newspaper"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("stop"),
        Symbol::Exclude => File("forbidden"),
        Symbol::Include => File("add"),
        Symbol::External => File("external"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("commit"),
        Symbol::Container => File("container"),
        Symbol::Loopback => File("loop"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => File("times"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => File("left"),
        Symbol::ChevronRight => File("right"),
        Symbol::ChevronDown => File("down"),
        Symbol::ChevronsUpDown => File("updown"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("revert"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("logout"),
        Symbol::Restart => File("reload"),
        Symbol::Hibernate => File("hibernate"),
        Symbol::Firmware => Own,
        Symbol::HybridSleep => File("bed"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => File("coffee"),
        Symbol::Film => File("film"),
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("fullscreen"),
        Symbol::Windowed => File("windowed"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("window"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn glyphs_poly(symbol: Symbol) -> Drawing {
    table!("glyphs-poly", symbol, {
        Symbol::Cpu => Own,
        Symbol::Memory => File("sd-card"),
        Symbol::Gpu => Own,
        Symbol::Drive => File("hard-drive"),
        Symbol::Activity => File("activity"),
        Symbol::Package => File("box"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => Own,
        Symbol::BluetoothOff => Own,
        Symbol::Speaker(0) => File("volume-1"),
        Symbol::Speaker(1) => File("volume-2"),
        Symbol::Speaker(_) => File("volume-3"),
        Symbol::Muted => File("volume-mute"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => File("microphone-slash"),
        Symbol::Shield => File("shield"),
        Symbol::Guarded => File("shield-1"),
        Symbol::Unguarded => File("shield-exclamation"),
        Symbol::Wired => File("plug"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("wifi", 0.3),
        Symbol::Wifi(1) => Dim("wifi", 0.5),
        Symbol::Wifi(2) => Dim("wifi", 0.75),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => Slash("wifi"),
        Symbol::Gear => File("cog"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar"),
        Symbol::Thermometer => File("temperature"),
        Symbol::Droplet => File("droplet"),
        Symbol::Ping => File("signal-100"),
        Symbol::Upload => Own,
        Symbol::Download => Own,
        Symbol::Headphones => File("headphones"),
        Symbol::Display => File("monitor"),
        Symbol::Gamepad => File("gamepad"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("mobile"),
        Symbol::Chat => File("comment"),
        Symbol::Terminal => File("cli"),
        Symbol::Music => File("music"),
        Symbol::Layers => File("layer-group"),
        Symbol::Bolt => File("bolt"),
        Symbol::Leaf => File("leaf"),
        Symbol::Gauge => File("tachometer"),
        Symbol::GaugeOff => Slash("tachometer"),
        Symbol::BoltOff => Slash("bolt"),
        Symbol::LeafOff => Slash("leaf"),
        Symbol::Battery => File("battery"),
        Symbol::BatteryOff => Slash("battery"),
        Symbol::Refresh => File("arrows-round"),
        Symbol::Install => File("save"),
        Symbol::News => Own,
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("stop"),
        Symbol::Exclude => File("stop-sign"),
        Symbol::Include => Own,
        Symbol::External => File("arrow-external"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("arrows-route"),
        Symbol::Container => File("box-1"),
        Symbol::Loopback => File("repeat"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => Own,
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => File("sort"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("arrow-u-turn"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("door-open"),
        Symbol::Restart => File("replay"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => Own,
        Symbol::HybridSleep => File("night"),
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => Own,
        Symbol::Film => File("film"),
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("view-expand"),
        Symbol::Windowed => File("view-collapse"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("window"),
        Symbol::Info => File("info-circle"),
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

fn freehand(symbol: Symbol) -> Drawing {
    table!("streamline-freehand", symbol, {
        Symbol::Cpu => File("microprocessor-computer-chip-processor"),
        Symbol::Memory => File("memory-computer-ram"),
        Symbol::Gpu => Own,
        Symbol::Drive => File("hard-drive-exertnal-1"),
        Symbol::Activity => File("analytics-graph-line-triple"),
        Symbol::Package => File("archive-box"),
        Symbol::Search => File("search-magnifier"),
        Symbol::Bluetooth => File("bluetooth-logo"),
        Symbol::BluetoothOff => Slash("bluetooth-logo"),
        Symbol::Speaker(0) => File("volume-control-down-1"),
        Symbol::Speaker(1) => File("volume-control-medium-1"),
        Symbol::Speaker(_) => File("volume-control-up-1"),
        Symbol::Muted => Slash("volume-control-medium-1"),
        Symbol::Mic => File("microphone"),
        Symbol::MicMuted => File("microphone-off"),
        Symbol::Shield => File("security-shield-wall"),
        Symbol::Guarded => File("security-shield-wall"),
        Symbol::Unguarded => Slash("security-shield-wall"),
        Symbol::Wired => File("network-connector"),
        Symbol::Tailnet => Own,
        Symbol::Logo(_) | Symbol::Tile => Own,
        Symbol::Wifi(0) => Dim("wifi-on", 0.3),
        Symbol::Wifi(1) => Dim("wifi-on", 0.5),
        Symbol::Wifi(2) => Dim("wifi-on", 0.75),
        Symbol::Wifi(_) => File("wifi-on"),
        Symbol::Offline => Slash("wifi-on"),
        Symbol::Gear => File("settings-cog"),
        Symbol::Clock => File("time-clock-circle"),
        Symbol::Calendar => File("calendar-date"),
        Symbol::Thermometer => Own,
        Symbol::Droplet => Own,
        Symbol::Ping => File("signal-low"),
        Symbol::Upload => File("upload-brackets"),
        Symbol::Download => File("download-brackets"),
        Symbol::Headphones => File("headphones-1"),
        Symbol::Display => File("desktop-monitor"),
        Symbol::Gamepad => File("video-game-controller"),
        Symbol::Keyboard => File("keyboard"),
        Symbol::Mouse => File("mouse"),
        Symbol::Phone => File("mobile-phone-smartphone"),
        Symbol::Chat => File("conversation-chat"),
        Symbol::Terminal => File("terminal"),
        Symbol::Music => File("music-note-1"),
        Symbol::Layers => File("layers-stacked-1"),
        Symbol::Bolt => File("connect-flash"),
        Symbol::Leaf => Own,
        Symbol::Gauge => Own,
        Symbol::GaugeOff => Own,
        Symbol::BoltOff => Slash("connect-flash"),
        Symbol::LeafOff => Own,
        Symbol::Battery => File("charging-battery-high-1"),
        Symbol::BatteryOff => Slash("charging-battery-empty"),
        Symbol::Refresh => File("synchronize-arrows"),
        Symbol::Install => File("download-harddrive-1"),
        Symbol::News => File("newspaper-fold"),
        Symbol::Bell => File("alert-alarm-bell"),
        Symbol::Moon => Own,
        Symbol::Sun => File("light-mode-brightness-half"),
        Symbol::Stop => File("alerts-stop-sign"),
        Symbol::Exclude => File("delete-disable-block-1"),
        Symbol::Include => Own,
        Symbol::External => File("share-forward"),
        Symbol::Lock => File("lock-circle"),
        Symbol::Bridge => Own,
        Symbol::Container => File("shape-cube"),
        Symbol::Loopback => File("keyboard-arrow-return"),
        Symbol::Virtual => File("cloud-check"),
        Symbol::Close => File("remove-delete-sign-bold"),
        Symbol::Pin => File("task-list-pin-1"),
        Symbol::ChevronLeft => Own,
        Symbol::ChevronRight => Own,
        Symbol::ChevronDown => Own,
        Symbol::ChevronsUpDown => Own,
        Symbol::Check => Own,
        Symbol::Plus => File("add-sign-bold"),
        Symbol::Undo => Own,
        Symbol::Power => File("power-button"),
        Symbol::LogOut => File("safety-exit-door"),
        Symbol::Restart => File("flip-rotate-clockwise"),
        Symbol::Hibernate => Own,
        Symbol::Firmware => File("microprocessor-computer-chip-flash"),
        Symbol::HybridSleep => Own,
        Symbol::SleepThenHibernate => Own,
        Symbol::Cup => Own,
        Symbol::Film => File("movies-clapboard"),
        Symbol::Play => Own,
        Symbol::Pause => Own,
        Symbol::Fullscreen => File("resize-expand-arrow"),
        Symbol::Windowed => File("retract-shrink-arrow"),
        Symbol::Palette => File("color-palette"),
        Symbol::Bar => File("app-window-layout"),
        Symbol::Info => Own,
        Symbol::LayoutMaster | Symbol::LayoutScrolling | Symbol::LayoutDwindle => Own,
        Symbol::LayoutMonocle | Symbol::LayoutOther => Own,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use renderer::{Point, Rgba, Scene};

    use super::*;
    use crate::icons::symbols::{IconStyle, Symbols};
    use crate::testing::with_pen;
    use crate::theme::Theme;
    use crate::widgets::Pen;

    /// A bitmap on a scene, its pixels straight RGBA.
    struct Laid {
        rgba: Vec<u8>,
        side: usize,
        opacity: f32,
        id: u64,
    }

    impl Laid {
        fn alpha(&self) -> impl Iterator<Item = u8> + '_ {
            self.rgba.as_chunks::<4>().0.iter().map(|p| p[3])
        }

        /// The larger of its ink's width and height, counting alpha over
        /// 40, as the sets' scales were measured.
        fn span(&self) -> usize {
            let inked = |i: usize| self.rgba[4 * i + 3] > 40;
            let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
            for i in (0..self.side * self.side).filter(|&i| inked(i)) {
                let (x, y) = (i % self.side, i / self.side);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
            (x1 + 1).saturating_sub(x0).max((y1 + 1).saturating_sub(y0))
        }
    }

    /// The bitmaps `symbol` puts on a scene, the lowest first, drawn by
    /// `set` in `style` in a box `px` pixels square on a whole pixel.
    fn laid(set: IconSet, style: IconStyle, symbol: Symbol, px: f32, color: Rgba) -> Vec<Laid> {
        laid_by(set, style, px, |pen, scene, center| {
            pen.icon(scene, symbol, center, px, color);
        })
    }

    /// The bitmaps `draw` puts on a scene, the lowest first, with `set` and
    /// `style` the pen's, round the middle of a box `px` pixels square on a
    /// whole pixel.
    fn laid_by(
        set: IconSet,
        style: IconStyle,
        px: f32,
        draw: impl FnOnce(&Pen, &mut Scene, Point),
    ) -> Vec<Laid> {
        with_pen(|pen| {
            (pen.icons.set, pen.icons.style) = (set, style);
            let mut scene = Scene::new();
            let center = Point::new(100.0 + px / 2.0, 100.0 + px / 2.0);
            draw(pen, &mut scene, center);
            (scene.shapes.iter().filter_map(|s| s.pixels()))
                .map(|p| Laid {
                    rgba: p.rgba.to_vec(),
                    side: p.size.0,
                    opacity: p.opacity,
                    id: p.id,
                })
                .collect()
        })
    }

    fn white() -> Rgba {
        Rgba::from_hex(0xffffff, 1.0)
    }

    /// The symbols `set` draws from a file of its own, whole.
    fn its_own(set: IconSet) -> impl Iterator<Item = Symbol> {
        (Symbol::ALL.into_iter()).filter(move |&s| matches!(set.drawing(s), File(_)))
    }

    /// The symbols `set` lacks, which tonish draws as the set's stand-in.
    fn stand_ins(set: IconSet) -> impl Iterator<Item = Symbol> {
        (Symbol::ALL.into_iter()).filter(move |&s| set.drawing(s) == Own)
    }

    #[test]
    fn every_set_draws_every_symbol() {
        for set in IconSet::ALL {
            for symbol in Symbol::ALL {
                let laid = laid(set, IconStyle::Line, symbol, 24.0, white());
                let inked = laid.iter().any(|l| l.alpha().any(|a| a > 0));
                assert!(inked, "{symbol:?} by {set:?}");
            }
        }
    }

    /// Each set's median ink spans about the 18.5 of 24 units that
    /// tonish's own lines run along, as the sets' scales were measured to,
    /// and tonish's own icons do too, their strokes counted. The box is 48
    /// pixels, which pixel art fills at twice its grid: in one of 30 its
    /// grid spans 24 pixels rather than 27.5, so that its pixels stay
    /// whole, and its ink falls short.
    #[test]
    fn every_set_stands_about_as_high_as_tonish_s_icons() {
        let px = 48.0;
        let ink = crate::icons::symbols::INK * px;
        for set in IconSet::ALL {
            let symbols = match set {
                IconSet::Tonish => Symbol::ALL.to_vec(),
                _ => its_own(set).collect(),
            };
            let mut spans: Vec<_> = (symbols.into_iter())
                .map(|s| laid(set, IconStyle::Line, s, px, white())[0].span())
                .collect();
            spans.sort();
            let median = spans[spans.len() / 2] as f32;
            assert!(
                (median - ink).abs() <= ink / 8.0,
                "{set:?}: {median} against {ink}"
            );
        }
    }

    /// Pixelarticons has no Bluetooth off, so its Bluetooth is struck
    /// through from corner to corner.
    #[test]
    fn a_set_without_an_off_drawing_slashes_its_own() {
        let set = IconSet::Pixelarticons;
        assert_eq!(
            set.drawing(Symbol::BluetoothOff),
            Slash(svg_of(set, Symbol::Bluetooth))
        );
        let on = &laid(set, IconStyle::Line, Symbol::Bluetooth, 24.0, white())[0];
        let off = &laid(set, IconStyle::Line, Symbol::BluetoothOff, 24.0, white())[0];
        let diagonal = (0..24).map(|i| 4 * (24 * i + i) + 3);
        let struck = diagonal.filter(|&a| on.rgba[a] == 0 && off.rgba[a] > 128);
        assert!(struck.count() >= 4);
    }

    fn svg_of(set: IconSet, symbol: Symbol) -> &'static str {
        set.drawing(symbol).file().unwrap().0
    }

    #[test]
    fn a_set_in_one_colour_takes_the_icon_colour() {
        let color = Rgba::from_hex(0x3080c0, 1.0);
        for set in IconSet::ALL.into_iter().filter(|s| !s.keeps_colours()) {
            for symbol in Symbol::ALL {
                for laid in laid(set, IconStyle::Line, symbol, 24.0, color) {
                    for p in laid.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0) {
                        assert_eq!(p[..3], [0x30, 0x80, 0xc0], "{symbol:?} by {set:?}");
                    }
                }
            }
        }
    }

    /// From a box of 24 pixels up, and smoothed in a smaller one.
    #[test]
    fn pixel_art_lands_on_whole_pixels() {
        let set = IconSet::Pixelarticons;
        for px in [24.0, 30.0, 48.0] {
            for symbol in its_own(set) {
                let laid = &laid(set, IconStyle::Line, symbol, px, white())[0];
                assert!(
                    laid.alpha().all(|a| a == 0 || a == 255),
                    "{symbol:?} at {px} px"
                );
            }
        }
        let small = &laid(set, IconStyle::Line, Symbol::Cpu, 16.0, white())[0];
        assert!(small.alpha().any(|a| a != 0 && a != 255));
    }

    #[test]
    fn glow_lays_the_accent_under_a_set_too() {
        let primary = Theme::builtin().primary;
        for set in IconSet::ALL.into_iter().skip(1) {
            let symbol = its_own(set).next().unwrap();
            let laid = laid(set, IconStyle::Glow, symbol, 30.0, white());
            if set.keeps_colours() {
                assert_eq!(laid.len(), 1, "{set:?}");
                continue;
            }
            assert_eq!(laid.len(), 2, "{set:?}");
            let halo = laid[0].rgba.as_chunks::<4>().0.iter().find(|p| p[3] > 0);
            assert_eq!(
                halo.unwrap()[..3],
                [primary.r, primary.g, primary.b],
                "{set:?}"
            );
        }
    }

    /// Glow is apart: its halo needs a margin round the box, so its ink is
    /// a larger bitmap, which `glow_lays_a_halo_under_a_stand_in_too` reads.
    #[test]
    fn a_stand_in_is_drawn_alike_in_every_style_but_glow() {
        let styles = || IconStyle::ALL.into_iter().filter(|&s| s != IconStyle::Glow);
        for set in IconSet::ALL.into_iter().skip(1) {
            for symbol in stand_ins(set) {
                let mut drawn = styles().map(|style| laid(set, style, symbol, 24.0, white()));
                let first = drawn.next().unwrap();
                assert_eq!(first.len(), 1, "{symbol:?} by {set:?}");
                for other in drawn {
                    assert_eq!(other.len(), 1, "{symbol:?} by {set:?}");
                    assert!(other[0].rgba == first[0].rgba, "{symbol:?} by {set:?}");
                }
            }
        }
    }

    /// The halo lies under the stand-in as every other style draws it,
    /// rather than under Glow's own thinner line.
    #[test]
    fn glow_lays_a_halo_under_a_stand_in_too() {
        let primary = Theme::builtin().primary;
        for set in IconSet::ALL.into_iter().skip(1) {
            let symbol = stand_ins(set).next().unwrap();
            let plain = &laid(set, IconStyle::Thin, symbol, 30.0, white())[0];
            let glow = laid(set, IconStyle::Glow, symbol, 30.0, white());
            assert_eq!(glow.len(), 2, "{set:?}");
            let halo = glow[0].rgba.as_chunks::<4>().0.iter().find(|p| p[3] > 0);
            assert_eq!(
                halo.unwrap()[..3],
                [primary.r, primary.g, primary.b],
                "{set:?}"
            );
            let ink = &glow[1];
            let margin = (ink.side - plain.side) / 2;
            assert!(margin > 0, "{set:?}");
            for y in 0..plain.side {
                let from = 4 * ((y + margin) * ink.side + margin);
                let row = 4 * y * plain.side..4 * (y + 1) * plain.side;
                assert!(
                    ink.rgba[from..from + 4 * plain.side] == plain.rgba[row],
                    "{set:?}, row {y}"
                );
            }
        }
    }

    /// A badge is too small for a stand-in's line, as it is for a style's.
    /// The tile is the symbol, since no set draws it and its outline and
    /// its filled shape differ, as the tailnet's dots don't.
    #[test]
    fn a_stand_in_in_a_badge_stays_filled() {
        let symbol = Symbol::Tile;
        for set in IconSet::ALL.into_iter().skip(1) {
            assert_eq!(set.drawing(symbol), Own, "{set:?}");
            let badge = laid_by(set, IconStyle::Line, 24.0, |pen, scene, center| {
                pen.filled_icon(scene, symbol, center, 24.0, white());
            });
            let filled = laid(IconSet::Tonish, IconStyle::Filled, symbol, 24.0, white());
            assert_eq!(badge.len(), 1, "{set:?}");
            assert!(badge[0].rgba == filled[0].rgba, "{set:?}");
            if set.line().is_some() {
                let lined = laid(set, IconStyle::Line, symbol, 24.0, white());
                assert!(badge[0].rgba != lined[0].rgba, "{set:?}");
            }
        }
    }

    /// What stays tonish's own in a set that draws the rest are the icons
    /// none of these sets has: the tailnet, Hyprland's layouts, "sleep,
    /// then hibernate", the film, the apps' logos and their tile.
    #[test]
    fn a_complete_set_draws_all_but_what_no_set_can() {
        let complete = [
            IconSet::Lucide,
            IconSet::Tabler,
            IconSet::Phosphor,
            IconSet::MaterialSymbols,
            IconSet::PhosphorFill,
            IconSet::PhosphorThin,
        ];
        for set in complete {
            for symbol in Symbol::ALL {
                let tonish_s = matches!(
                    symbol,
                    Symbol::Tailnet
                        | Symbol::LayoutMaster
                        | Symbol::LayoutScrolling
                        | Symbol::LayoutDwindle
                        | Symbol::LayoutMonocle
                        | Symbol::LayoutOther
                        | Symbol::SleepThenHibernate
                        | Symbol::Film
                        | Symbol::Logo(_)
                        | Symbol::Tile
                );
                assert_eq!(
                    set.drawing(symbol) == Own,
                    tonish_s,
                    "{symbol:?} by {set:?}"
                );
            }
        }
    }

    #[test]
    fn a_set_in_its_own_colours_ignores_the_icon_colour() {
        for set in IconSet::ALL.into_iter().filter(|s| s.keeps_colours()) {
            for symbol in its_own(set) {
                let red = laid(
                    set,
                    IconStyle::Bold,
                    symbol,
                    24.0,
                    Rgba::from_hex(0xff0000, 1.0),
                );
                let blue = laid(
                    set,
                    IconStyle::Glow,
                    symbol,
                    24.0,
                    Rgba::from_hex(0x0000ff, 1.0),
                );
                assert_eq!(red.len(), 1, "{symbol:?} by {set:?}");
                assert_eq!(red[0].rgba, blue[0].rgba, "{symbol:?} by {set:?}");
            }
        }
    }

    /// A drawing in its own colours fades with the icon's colour against
    /// the colour at rest, as an "off" does, and stays the pixmap it was,
    /// so that the GPU keeps its texture.
    #[test]
    fn an_off_state_fades_a_set_in_its_own_colours() {
        let rest = Symbols::from_config(&crate::config::Config::default()).rest(&Theme::builtin());
        let set = IconSet::FluentEmoji;
        let on = &laid(set, IconStyle::Line, Symbol::Cpu, 24.0, rest)[0];
        let off = &laid(set, IconStyle::Line, Symbol::Cpu, 24.0, rest.faded(0.5))[0];
        assert_eq!(on.opacity, 1.0);
        assert!((off.opacity - 0.5).abs() < 0.01, "{}", off.opacity);
        assert_eq!(on.id, off.id);
    }

    #[test]
    fn a_new_colour_draws_a_set_in_its_own_colours_nothing_new() {
        let accent = Theme::builtin().primary;
        for set in [IconSet::Kameleon, IconSet::GlyphsPoly] {
            assert_eq!(set.drawing(Symbol::Package).file().unwrap().1, 1.0);
            let first = &laid(set, IconStyle::Line, Symbol::Package, 26.0, white())[0];
            let again = &laid(set, IconStyle::Line, Symbol::Package, 26.0, accent)[0];
            assert_eq!(first.id, again.id, "{set:?}");
        }
    }

    /// Kameleon has no muted speaker, and Glyphs Poly no Wi-Fi that is
    /// off: tonish strikes the set's own through, in the colour the widget
    /// gives it, over the set's own colours.
    #[test]
    fn a_slash_over_a_set_in_its_own_colours_takes_the_icon_s_colour() {
        let alert = Theme::builtin().alert;
        let slashed = [
            (IconSet::Kameleon, Symbol::Muted),
            (IconSet::GlyphsPoly, Symbol::Offline),
        ];
        for (set, symbol) in slashed {
            assert!(matches!(set.drawing(symbol), Slash(_)), "{set:?}");
            let laid = laid(set, IconStyle::Line, symbol, 24.0, alert);
            assert_eq!(laid.len(), 2, "{set:?}");
            let slash = laid[1].rgba.as_chunks::<4>().0.iter().find(|p| p[3] > 0);
            assert_eq!(slash.unwrap()[..3], [alert.r, alert.g, alert.b], "{set:?}");
        }
    }

    fn folder() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icons"))
    }

    /// At the bar's size, the GPU's drawing differs from the CPU's in at
    /// least a sixth of the pixels either inks: Solar's chip with a bolt,
    /// which read as its CPU, differed in 6 of 90, and the nearest of the
    /// others, IconPark's upright chip, differs in 36 of 148.
    #[test]
    fn every_set_tells_the_gpu_from_the_cpu() {
        let px = 16.0;
        let inked = |set, symbol| -> Vec<bool> {
            let layers = laid(set, IconStyle::Line, symbol, px, white());
            let side = layers[0].side;
            (0..side * side)
                .map(|i| (layers.iter()).any(|l| l.side == side && l.rgba[4 * i + 3] > 64))
                .collect()
        };
        for set in IconSet::ALL {
            let (cpu, gpu) = (inked(set, Symbol::Cpu), inked(set, Symbol::Gpu));
            assert_eq!(cpu.len(), gpu.len(), "{set:?}");
            let either = cpu.iter().zip(&gpu).filter(|(c, g)| **c || **g).count();
            let apart = cpu.iter().zip(&gpu).filter(|(c, g)| c != g).count();
            let share = apart as f32 / either as f32;
            assert!(share >= 1.0 / 6.0, "{set:?}: {apart} of {either}");
        }
    }

    /// A drawing copied in but named in no table is a stray, or a typo in
    /// the table that another drawing's name happens to cover.
    #[test]
    fn every_vendored_file_is_named_in_a_table() {
        let named: Vec<&str> = (IconSet::ALL.into_iter())
            .flat_map(|set| Symbol::ALL.map(|s| set.drawing(s).file()))
            .flatten()
            .map(|(file, _)| file)
            .collect();
        let mut count = 0;
        for set in fs::read_dir(folder()).unwrap() {
            let set = set.unwrap().path();
            if !set.is_dir() {
                continue;
            }
            for file in fs::read_dir(&set).unwrap() {
                let file = file.unwrap().path();
                if file.extension().is_some_and(|e| e == "svg") {
                    let svg = fs::read_to_string(&file).unwrap();
                    assert!(named.contains(&svg.as_str()), "{}", file.display());
                    count += 1;
                }
            }
        }
        assert!(count > 300, "{count} drawings");
    }

    /// Each `stroke-width` in a drawing, against the side of its `viewBox`,
    /// is its set's line in 24ths of the drawing's square. A set that
    /// fills its lines, as Pixelarticons and Pepicons do, has none to check,
    /// and one that draws no line has no line to be checked against. Glyphs
    /// Poly strokes the edges of its coloured shapes, 3 and 4 units of 80,
    /// to round them: those are no line a stand-in could take, and only a
    /// set in its own colours may stroke without one.
    #[test]
    fn every_stroked_set_s_line_is_its_drawings_stroke_width() {
        let values = |svg: &'static str, attribute: &str| {
            let quoted = format!("{attribute}=\"");
            (svg.split(quoted.as_str()).skip(1))
                .map(|rest| rest.split('"').next().unwrap())
                .collect::<Vec<_>>()
        };
        for set in IconSet::ALL {
            let mut stroked = 0;
            for symbol in Symbol::ALL {
                let Some((svg, _)) = set.drawing(symbol).file() else {
                    continue;
                };
                let view = values(svg, "viewBox")[0];
                let side: f32 = view.split(' ').nth(2).unwrap().parse().unwrap();
                for width in values(svg, "stroke-width") {
                    let width: f32 = width.parse().unwrap();
                    stroked += 1;
                    let Some(line) = set.line() else {
                        assert!(set.keeps_colours(), "{set:?} has no line");
                        continue;
                    };
                    assert_eq!(width * 24.0 / side, line, "{set:?}'s {symbol:?}");
                }
            }
            let strokes = matches!(
                set,
                IconSet::Solar
                    | IconSet::Plump
                    | IconSet::IconPark
                    | IconSet::Lucide
                    | IconSet::Tabler
                    | IconSet::GlyphsPoly
            );
            assert_eq!(stroked > 0, strokes, "{set:?}");
        }
    }

    /// Game Icons' licence asks for each drawing's author to be named.
    #[test]
    fn every_game_icons_drawing_is_credited_to_its_author() {
        let readme = fs::read_to_string(folder().join("README.md")).unwrap();
        let credits = (readme.lines())
            .find(|l| l.starts_with("Game Icons are by many authors."))
            .unwrap();
        for file in fs::read_dir(folder().join("game-icons")).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_some_and(|e| e == "svg") {
                let name = file.file_stem().unwrap().to_str().unwrap();
                assert!(credits.contains(&format!("`{name}`")), "{name}");
            }
        }
    }
}
