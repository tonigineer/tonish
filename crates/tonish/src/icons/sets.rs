//! The sets of icons others drew, which tonish takes in place of its own
//! where `icons.set` picks one: each set's drawing for each symbol, and
//! how tonish makes those it lacks.
//!
//! The drawings are copied into tonish from `assets/icons/`, rather than
//! fetched or read from the system, so that tonish draws them offline and
//! at a version that doesn't move. The README there says where each set
//! came from, at which version, and under which licence.
//!
//! There is one set for each manner that reads differently at the bar's
//! size, and every set draws the same icons. No set's authors drew all of
//! tonish's, so tonish completes each: an "off" is the set's own icon
//! faded, with a slash over it; a weaker Wi-Fi or a quieter speaker is its
//! strongest, dimmed; and what the set has nothing near is a drawing made
//! for tonish in the set's manner, a file in `assets/icons/tonish/` as the
//! set's own are files, since a rule in code can thin a line but can't
//! choose which half of a two-tone icon is the lighter. The apps' logos and
//! their tile are such drawings in every set, since no set draws them.

use serde::Deserialize;

use super::logos::Logo;
use super::symbols::{BATTERY_INSIDE, Symbol};

/// Who draws tonish's icons, which `icons.set` picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconSet {
    /// tonish itself, in every style.
    #[default]
    Tonish,
    /// Even round lines, by the Lucide contributors.
    Lucide,
    /// Hairlines, by Phosphor Icons.
    PhosphorThin,
    /// Filled shapes, by Phosphor Icons.
    PhosphorFill,
    /// Heavy shapes on a grid of eight, by the Picon contributors.
    Picon,
    /// Filled shapes in two strengths of one colour, by 480 Design.
    SolarDuotone,
    /// Pixel art, by Gerrit Halfmann.
    Pixelarticons,
    /// Flat shapes in their own colours, by Goran Spasojevic.
    GlyphsPoly,
}

impl IconSet {
    pub const ALL: [IconSet; 8] = [
        IconSet::Tonish,
        IconSet::Lucide,
        IconSet::PhosphorThin,
        IconSet::PhosphorFill,
        IconSet::Picon,
        IconSet::SolarDuotone,
        IconSet::Pixelarticons,
        IconSet::GlyphsPoly,
    ];

    /// The values of the sets that went, each with the nearest in manner of
    /// those that stay, which a settings file that names it gets.
    const OLD: [(&'static str, IconSet); 11] = [
        ("tabler", IconSet::Lucide),
        ("phosphor", IconSet::Lucide),
        ("material_symbols", IconSet::Lucide),
        ("solar", IconSet::Lucide),
        ("plump", IconSet::Lucide),
        ("icon_park", IconSet::Lucide),
        ("pepicons", IconSet::Lucide),
        ("freehand", IconSet::PhosphorThin),
        ("game_icons", IconSet::Picon),
        ("fluent_emoji", IconSet::GlyphsPoly),
        ("kameleon", IconSet::GlyphsPoly),
    ];

    /// As its author names it, which the settings' window shows.
    pub fn name(self) -> &'static str {
        match self {
            IconSet::Tonish => "tonish",
            IconSet::Lucide => "Lucide",
            IconSet::PhosphorThin => "Phosphor Thin",
            IconSet::PhosphorFill => "Phosphor Fill",
            IconSet::Picon => "Picon",
            IconSet::SolarDuotone => "Solar Bold Duotone",
            IconSet::Pixelarticons => "Pixelarticons",
            IconSet::GlyphsPoly => "Glyphs Poly",
        }
    }

    /// As the settings write it, under the constant `IconSet.<name>`.
    pub const fn value(self) -> &'static str {
        match self {
            IconSet::Tonish => "tonish",
            IconSet::Lucide => "lucide",
            IconSet::PhosphorThin => "phosphor_thin",
            IconSet::PhosphorFill => "phosphor_fill",
            IconSet::Picon => "picon",
            IconSet::SolarDuotone => "solar_duotone",
            IconSet::Pixelarticons => "pixelarticons",
            IconSet::GlyphsPoly => "glyphs_poly",
        }
    }

    /// The set `value` names, or names in an older settings file.
    pub fn from_value(value: &str) -> Option<IconSet> {
        let old = || IconSet::OLD.into_iter().find(|(v, _)| *v == value);
        (IconSet::ALL.into_iter().find(|s| s.value() == value)).or_else(|| old().map(|(_, s)| s))
    }

    /// Drawn in its own colours, which the icon colour, the style and its
    /// glow leave as they are.
    pub fn keeps_colours(self) -> bool {
        self == IconSet::GlyphsPoly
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
            IconSet::Lucide => 0.838,
            // Thin's own measure is 0.988, only because less of a hairline
            // passes the threshold; it takes Fill's scale so that the two
            // are one size.
            IconSet::PhosphorThin | IconSet::PhosphorFill => 0.94,
            IconSet::Picon => 0.771,
            IconSet::SolarDuotone => 0.918,
            IconSet::Pixelarticons => 0.917,
            // Its measure is 1.049, and a drawing scaled past its square
            // could be cut at the box's edge.
            IconSet::GlyphsPoly => 1.0,
        }
    }

    /// The width of the lines its drawings are stroked with, in 24ths of a
    /// drawing's square, as the files in `assets/icons/` have them; none
    /// for tonish's own, whose style sets it, and for the sets that draw
    /// filled shapes or in colour. Pixelarticons fills its lines rather
    /// than strokes them, two units of 24, and so does Phosphor Thin, 8
    /// units of 256.
    pub(super) fn line(self) -> Option<f32> {
        match self {
            IconSet::Lucide | IconSet::Pixelarticons => Some(2.0),
            IconSet::PhosphorThin => Some(0.75),
            IconSet::Tonish | IconSet::PhosphorFill | IconSet::Picon => None,
            IconSet::SolarDuotone | IconSet::GlyphsPoly => None,
        }
    }

    /// The inside of its [`Symbol::Battery`], in 24ths of a drawing's
    /// square: its left, top, right and bottom, clear of the body's wall
    /// where the grid leaves the room, which the battery's widget fills
    /// from the left to the level. Read from each set's drawing.
    pub fn battery_inside(self) -> [f32; 4] {
        match self {
            IconSet::Tonish => BATTERY_INSIDE,
            IconSet::Lucide => [4.25, 8.25, 15.75, 15.75],
            IconSet::PhosphorThin | IconSet::PhosphorFill => [3.0, 7.5, 18.75, 16.5],
            // Its wall is one of the grid's eight units, and its inside
            // two high, which a gap would halve.
            IconSet::Picon => [3.0, 9.0, 18.0, 15.0],
            IconSet::SolarDuotone => [4.5, 8.5, 17.0, 15.5],
            IconSet::Pixelarticons => [5.0, 8.0, 17.0, 16.0],
            IconSet::GlyphsPoly => [4.8, 9.0, 16.8, 15.0],
        }
    }

    pub(super) fn drawing(self, symbol: Symbol) -> Drawing {
        match self {
            IconSet::Tonish => Own,
            IconSet::Lucide => lucide(symbol),
            IconSet::PhosphorThin => phosphor_thin(symbol),
            IconSet::PhosphorFill => phosphor_fill(symbol),
            IconSet::Picon => picon(symbol),
            IconSet::SolarDuotone => solar_duotone(symbol),
            IconSet::Pixelarticons => pixelarticons(symbol),
            IconSet::GlyphsPoly => glyphs_poly(symbol),
        }
    }
}

/// Read by hand rather than derived with an alias for each old value, so
/// that the old values have one home, `IconSet::OLD`, and a misspelt value
/// is told the sets there are and none that went.
impl<'de> Deserialize<'de> for IconSet {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        const VALUES: [&str; IconSet::ALL.len()] = {
            let mut values = [""; IconSet::ALL.len()];
            let mut i = 0;
            while i < values.len() {
                values[i] = IconSet::ALL[i].value();
                i += 1;
            }
            values
        };
        let value = String::deserialize(deserializer)?;
        IconSet::from_value(&value)
            .ok_or_else(|| serde::de::Error::unknown_variant(&value, &VALUES))
    }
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
    /// tonish's own symbol in the style, which only tonish's own set has.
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
/// another folder, as tonish's own drawings in a set's manner are, and
/// `SlashFrom` for one of those under tonish's slash. The
/// files are built into tonish, so that a name with no file fails the
/// build rather than the drawing, and a symbol with no line in a table
/// fails it too.
macro_rules! table {
    (@drawing $folder:literal, From($other:literal, $file:literal)) => {
        File(include_str!(concat!("../../../../assets/icons/", $other, "/", $file, ".svg")))
    };
    (@drawing $folder:literal, SlashFrom($other:literal, $file:literal)) => {
        Slash(include_str!(concat!("../../../../assets/icons/", $other, "/", $file, ".svg")))
    };
    (@drawing $folder:literal, $how:ident($file:literal $(, $alpha:literal)?)) => {
        $how(
            include_str!(concat!("../../../../assets/icons/", $folder, "/", $file, ".svg"))
            $(, $alpha)?
        )
    };
    ($folder:literal, $symbol:expr, {
        $($pattern:pat => $how:ident($file:literal $(, $alpha:literal)?),)*
    }) => {
        match $symbol {
            $($pattern => table!(@drawing $folder, $how($file $(, $alpha)?)),)*
        }
    };
}

// ── The sets' tables ─────────────────────────────────────────────────────────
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
        Symbol::Tailnet => From("tonish", "tailnet-line"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-line"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-line"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-line"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-line"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-line"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-line"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-line"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-line"),
        Symbol::Tile => From("tonish", "tile-line"),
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
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-line"),
        Symbol::Cup => File("coffee"),
        Symbol::Film => From("tonish", "film-line"),
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("maximize"),
        Symbol::Windowed => File("minimize"),
        Symbol::Previous => File("skip-back"),
        Symbol::Next => File("skip-forward"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("panel-top"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster => From("tonish", "layout-master-line"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-line"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-line"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-line"),
        Symbol::LayoutOther => From("tonish", "layout-other-line"),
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
        Symbol::Tailnet => From("tonish", "tailnet-thin"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-thin"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-thin"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-thin"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-thin"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-thin"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-thin"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-thin"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-thin"),
        Symbol::Tile => From("tonish", "tile-thin"),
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
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-thin"),
        Symbol::Cup => File("coffee-thin"),
        Symbol::Film => From("tonish", "film-thin"),
        Symbol::Play => File("play-thin"),
        Symbol::Pause => File("pause-thin"),
        Symbol::Fullscreen => File("arrows-out-thin"),
        Symbol::Windowed => File("arrows-in-thin"),
        Symbol::Previous => File("skip-back-thin"),
        Symbol::Next => File("skip-forward-thin"),
        Symbol::Palette => File("palette-thin"),
        Symbol::Bar => File("browser-thin"),
        Symbol::Info => File("info-thin"),
        Symbol::LayoutMaster => From("tonish", "layout-master-thin"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-thin"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-thin"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-thin"),
        Symbol::LayoutOther => From("tonish", "layout-other-thin"),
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
        Symbol::Tailnet => From("tonish", "tailnet-fill"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-fill"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-fill"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-fill"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-fill"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-fill"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-fill"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-fill"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-fill"),
        Symbol::Tile => From("tonish", "tile-fill"),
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
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-fill"),
        Symbol::Cup => File("coffee-fill"),
        Symbol::Film => From("tonish", "film-fill"),
        Symbol::Play => File("play-fill"),
        Symbol::Pause => File("pause-fill"),
        Symbol::Fullscreen => File("arrows-out-fill"),
        Symbol::Windowed => File("arrows-in-fill"),
        Symbol::Previous => File("skip-back-fill"),
        Symbol::Next => File("skip-forward-fill"),
        Symbol::Palette => File("palette-fill"),
        Symbol::Bar => File("browser-fill"),
        Symbol::Info => File("info-fill"),
        Symbol::LayoutMaster => From("tonish", "layout-master-fill"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-fill"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-fill"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-fill"),
        Symbol::LayoutOther => From("tonish", "layout-other-fill"),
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
        Symbol::Tailnet => From("tonish", "tailnet-block"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-block"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-block"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-block"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-block"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-block"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-block"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-block"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-block"),
        Symbol::Tile => From("tonish", "tile-block"),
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
        Symbol::Battery => From("tonish", "battery-block"),
        Symbol::BatteryOff => SlashFrom("tonish", "battery-block"),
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
        Symbol::Firmware => From("tonish", "firmware-block"),
        Symbol::HybridSleep => File("bed"),
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-block"),
        Symbol::Cup => File("coffee"),
        Symbol::Film => File("film"),
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("fullscreen"),
        Symbol::Windowed => File("windowed"),
        Symbol::Previous => File("previous"),
        Symbol::Next => File("next"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("window"),
        Symbol::Info => File("info"),
        Symbol::LayoutMaster => From("tonish", "layout-master-block"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-block"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-block"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-block"),
        Symbol::LayoutOther => From("tonish", "layout-other-block"),
    })
}

fn solar_duotone(symbol: Symbol) -> Drawing {
    table!("solar", symbol, {
        Symbol::Cpu => File("cpu-bold-duotone"),
        Symbol::Memory => From("tonish", "memory-duotone"),
        Symbol::Gpu => From("tonish", "gpu-duotone"),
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
        Symbol::Tailnet => From("tonish", "tailnet-duotone"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-duotone"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-duotone"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-duotone"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-duotone"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-duotone"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-duotone"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-duotone"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-duotone"),
        Symbol::Tile => From("tonish", "tile-duotone"),
        Symbol::Wifi(0) => File("wi-fi-none-bold-duotone"),
        Symbol::Wifi(1) => File("wi-fi-low-bold-duotone"),
        Symbol::Wifi(2) => File("wi-fi-high-bold-duotone"),
        Symbol::Wifi(_) => File("wi-fi-bold-duotone"),
        Symbol::Offline => File("wi-fi-off-bold-duotone"),
        Symbol::Gear => File("settings-bold-duotone"),
        Symbol::Clock => File("clock-circle-bold-duotone"),
        Symbol::Calendar => File("calendar-bold-duotone"),
        Symbol::Thermometer => File("temperature-bold-duotone"),
        Symbol::Droplet => From("tonish", "droplet-duotone"),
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
        Symbol::Battery => From("tonish", "battery-duotone"),
        Symbol::BatteryOff => SlashFrom("tonish", "battery-duotone"),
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
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-duotone"),
        Symbol::Cup => File("cup-hot-bold-duotone"),
        Symbol::Film => From("tonish", "film-duotone"),
        Symbol::Play => From("tonish", "play-duotone"),
        Symbol::Pause => From("tonish", "pause-duotone"),
        Symbol::Fullscreen => From("tonish", "fullscreen-duotone"),
        Symbol::Windowed => From("tonish", "windowed-duotone"),
        Symbol::Previous => File("skip-previous-bold-duotone"),
        Symbol::Next => File("skip-next-bold-duotone"),
        Symbol::Palette => File("palette-bold-duotone"),
        Symbol::Bar => File("panel-top-bold-duotone"),
        Symbol::Info => File("info-circle-bold-duotone"),
        Symbol::LayoutMaster => From("tonish", "layout-master-duotone"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-duotone"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-duotone"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-duotone"),
        Symbol::LayoutOther => From("tonish", "layout-other-duotone"),
    })
}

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
        Symbol::Tailnet => From("tonish", "tailnet-pixel"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-pixel"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-pixel"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-pixel"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-pixel"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-pixel"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-pixel"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-pixel"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-pixel"),
        Symbol::Tile => From("tonish", "tile-pixel"),
        Symbol::Wifi(0) => Dim("wifi", 0.3),
        Symbol::Wifi(1) => Dim("wifi", 0.55),
        Symbol::Wifi(2) => Dim("wifi", 0.8),
        Symbol::Wifi(_) => File("wifi"),
        Symbol::Offline => Slash("wifi"),
        Symbol::Gear => File("settings-cog"),
        Symbol::Clock => File("clock"),
        Symbol::Calendar => File("calendar-2"),
        Symbol::Thermometer => File("thermometer"),
        Symbol::Droplet => From("tonish", "droplet-pixel"),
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
        Symbol::Battery => From("tonish", "battery-pixel"),
        Symbol::BatteryOff => SlashFrom("tonish", "battery-pixel"),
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
        Symbol::Pin => From("tonish", "pin-pixel"),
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
        Symbol::HybridSleep => From("tonish", "hybrid-sleep-pixel"),
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-pixel"),
        Symbol::Cup => File("coffee-alt"),
        Symbol::Film => From("tonish", "film-pixel"),
        Symbol::Play => From("tonish", "play-pixel"),
        Symbol::Pause => From("tonish", "pause-pixel"),
        Symbol::Fullscreen => From("tonish", "fullscreen-pixel"),
        Symbol::Windowed => From("tonish", "windowed-pixel"),
        Symbol::Previous => File("prev"),
        Symbol::Next => File("next"),
        Symbol::Palette => File("colors-swatch"),
        Symbol::Bar => File("layout-header"),
        Symbol::Info => File("circle-info"),
        Symbol::LayoutMaster => From("tonish", "layout-master-pixel"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-pixel"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-pixel"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-pixel"),
        Symbol::LayoutOther => From("tonish", "layout-other-pixel"),
    })
}

fn glyphs_poly(symbol: Symbol) -> Drawing {
    table!("glyphs-poly", symbol, {
        Symbol::Cpu => From("tonish", "cpu-poly"),
        Symbol::Memory => File("sd-card"),
        Symbol::Gpu => From("tonish", "gpu-poly"),
        Symbol::Drive => File("hard-drive"),
        Symbol::Activity => File("activity"),
        Symbol::Package => File("box"),
        Symbol::Search => File("search"),
        Symbol::Bluetooth => From("tonish", "bluetooth-poly"),
        Symbol::BluetoothOff => From("tonish", "bluetooth-off-poly"),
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
        Symbol::Tailnet => From("tonish", "tailnet-poly"),
        Symbol::Logo(Logo::Nextcloud) => From("tonish", "nextcloud-poly"),
        Symbol::Logo(Logo::Steam) => From("tonish", "steam-poly"),
        Symbol::Logo(Logo::AusweisApp) => From("tonish", "ausweisapp-poly"),
        Symbol::Logo(Logo::Vesktop) => From("tonish", "vesktop-poly"),
        Symbol::Logo(Logo::Signal) => From("tonish", "signal-poly"),
        Symbol::Logo(Logo::Spotify) => From("tonish", "spotify-poly"),
        Symbol::Logo(Logo::ProtonVpn) => From("tonish", "protonvpn-poly"),
        Symbol::Logo(Logo::Blueman) => From("tonish", "blueman-poly"),
        Symbol::Tile => From("tonish", "tile-poly"),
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
        Symbol::Upload => From("tonish", "upload-poly"),
        Symbol::Download => From("tonish", "download-poly"),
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
        Symbol::Battery => From("tonish", "battery-poly"),
        Symbol::BatteryOff => SlashFrom("tonish", "battery-poly"),
        Symbol::Refresh => File("arrows-round"),
        Symbol::Install => File("save"),
        Symbol::News => From("tonish", "news-poly"),
        Symbol::Bell => File("bell"),
        Symbol::Moon => File("moon"),
        Symbol::Sun => File("sun"),
        Symbol::Stop => File("stop"),
        Symbol::Exclude => File("stop-sign"),
        Symbol::Include => From("tonish", "include-poly"),
        Symbol::External => File("arrow-external"),
        Symbol::Lock => File("lock"),
        Symbol::Bridge => File("arrows-route"),
        Symbol::Container => File("box-1"),
        Symbol::Loopback => File("repeat"),
        Symbol::Virtual => File("cloud"),
        Symbol::Close => From("tonish", "close-poly"),
        Symbol::Pin => File("pin"),
        Symbol::ChevronLeft => From("tonish", "chevron-left-poly"),
        Symbol::ChevronRight => From("tonish", "chevron-right-poly"),
        Symbol::ChevronDown => From("tonish", "chevron-down-poly"),
        Symbol::ChevronsUpDown => File("sort"),
        Symbol::Check => File("check"),
        Symbol::Plus => File("plus"),
        Symbol::Undo => File("arrow-u-turn"),
        Symbol::Power => File("power"),
        Symbol::LogOut => File("door-open"),
        Symbol::Restart => File("replay"),
        Symbol::Hibernate => File("snowflake"),
        Symbol::Firmware => From("tonish", "firmware-poly"),
        Symbol::HybridSleep => File("night"),
        Symbol::SleepThenHibernate => From("tonish", "sleep-then-hibernate-poly"),
        Symbol::Cup => From("tonish", "cup-poly"),
        Symbol::Film => File("film"),
        Symbol::Play => File("play"),
        Symbol::Pause => File("pause"),
        Symbol::Fullscreen => File("view-expand"),
        Symbol::Windowed => File("view-collapse"),
        Symbol::Previous => From("tonish", "seek-skip-back-poly"),
        Symbol::Next => File("seek-skip-1"),
        Symbol::Palette => File("palette"),
        Symbol::Bar => File("window"),
        Symbol::Info => File("info-circle"),
        Symbol::LayoutMaster => From("tonish", "layout-master-poly"),
        Symbol::LayoutScrolling => From("tonish", "layout-scrolling-poly"),
        Symbol::LayoutDwindle => From("tonish", "layout-dwindle-poly"),
        Symbol::LayoutMonocle => From("tonish", "layout-monocle-poly"),
        Symbol::LayoutOther => From("tonish", "layout-other-poly"),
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
            // One the set's authors drew, and one tonish drew for it.
            for symbol in [its_own(set).next().unwrap(), Symbol::Tile] {
                let laid = laid(set, IconStyle::Glow, symbol, 30.0, white());
                if set.keeps_colours() {
                    assert_eq!(laid.len(), 1, "{symbol:?} by {set:?}");
                    continue;
                }
                assert_eq!(laid.len(), 2, "{symbol:?} by {set:?}");
                let halo = laid[0].rgba.as_chunks::<4>().0.iter().find(|p| p[3] > 0);
                assert_eq!(
                    halo.unwrap()[..3],
                    [primary.r, primary.g, primary.b],
                    "{symbol:?} by {set:?}"
                );
            }
        }
    }

    /// A set's drawing takes no style, whether its authors drew it or tonish
    /// did. Glow is apart: its halo needs a margin round the box, so its
    /// ink is a larger bitmap.
    #[test]
    fn a_set_draws_alike_in_every_style_but_glow() {
        let styles = || IconStyle::ALL.into_iter().filter(|&s| s != IconStyle::Glow);
        let symbols = [
            Symbol::Cpu,
            Symbol::Tailnet,
            Symbol::Logo(Logo::Steam),
            Symbol::Tile,
        ];
        for set in IconSet::ALL.into_iter().skip(1) {
            for symbol in symbols {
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

    /// A badge asks for a symbol filled, which only tonish's own can be: a
    /// set's tile is the set's drawing there too, and takes no halo.
    #[test]
    fn a_set_s_drawing_in_a_badge_is_the_set_s_without_a_halo() {
        let symbol = Symbol::Tile;
        for set in IconSet::ALL.into_iter().skip(1) {
            let badge = laid_by(set, IconStyle::Glow, 24.0, |pen, scene, center| {
                pen.filled_icon(scene, symbol, center, 24.0, white());
            });
            let plain = laid(set, IconStyle::Line, symbol, 24.0, white());
            assert_eq!(badge.len(), 1, "{set:?}");
            assert!(badge[0].rgba == plain[0].rgba, "{set:?}");
        }
    }

    /// All of them, the apps' logos and their tile too, so that no icon of
    /// a set is tonish's own symbol standing in for one.
    #[test]
    fn every_set_draws_the_same_icons_from_files() {
        for set in IconSet::ALL {
            let files = (Symbol::ALL.into_iter())
                .filter(|&s| set.drawing(s).file().is_some())
                .count();
            let all = match set {
                IconSet::Tonish => 0,
                _ => Symbol::ALL.len(),
            };
            assert_eq!(files, all, "{set:?}");
        }
    }

    /// The drawings tonish made for Solar Bold Duotone, as the set's own
    /// are: the part that leads at full strength, the rest at half.
    #[test]
    fn every_duotone_drawing_has_two_strengths() {
        let set = IconSet::SolarDuotone;
        let mut seen = 0;
        for file in fs::read_dir(folder().join("tonish")).unwrap() {
            let file = file.unwrap().path();
            let name = file.file_name().unwrap().to_str().unwrap();
            if !name.ends_with("-duotone.svg") {
                continue;
            }
            let svg = fs::read_to_string(&file).unwrap();
            let symbol = (Symbol::ALL.into_iter())
                .find(|&s| matches!(set.drawing(s), File(drawn) if drawn == svg))
                .unwrap_or_else(|| panic!("{name} is no drawing of {set:?}"));
            let laid = &laid(set, IconStyle::Line, symbol, 48.0, white())[0];
            let full = laid.alpha().filter(|&a| a == 255).count();
            let half = laid.alpha().filter(|a| (126..=129).contains(a)).count();
            assert!(full >= 16 && half >= 16, "{name}: {full} full, {half} half");
            seen += 1;
        }
        assert!(seen >= 24, "{seen} drawings");
    }

    /// The apps' logos and their tile among them, and the icons tonish drew
    /// for it: drawn in white, each still has a pixel that is no grey.
    #[test]
    fn every_icon_of_a_colour_set_carries_colour() {
        for set in IconSet::ALL.into_iter().filter(|s| s.keeps_colours()) {
            for symbol in Symbol::ALL {
                let laid = laid(set, IconStyle::Line, symbol, 24.0, white());
                let coloured = laid.iter().any(|l| {
                    (l.rgba.as_chunks::<4>().0.iter()).any(|p| {
                        p[3] > 32
                            && p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap() > 16
                    })
                });
                assert!(coloured, "{symbol:?} by {set:?}");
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
        let set = IconSet::GlyphsPoly;
        // An app's logo too, which is in its app's colours there.
        for symbol in [Symbol::Cpu, Symbol::Logo(Logo::Steam)] {
            let on = &laid(set, IconStyle::Line, symbol, 24.0, rest)[0];
            let off = &laid(set, IconStyle::Line, symbol, 24.0, rest.faded(0.5))[0];
            assert_eq!(on.opacity, 1.0, "{symbol:?}");
            assert!((off.opacity - 0.5).abs() < 0.01, "{}", off.opacity);
            assert_eq!(on.id, off.id, "{symbol:?}");
        }
    }

    #[test]
    fn a_new_colour_draws_a_set_in_its_own_colours_nothing_new() {
        let accent = Theme::builtin().primary;
        let set = IconSet::GlyphsPoly;
        assert_eq!(set.drawing(Symbol::Package).file().unwrap().1, 1.0);
        let first = &laid(set, IconStyle::Line, Symbol::Package, 26.0, white())[0];
        let again = &laid(set, IconStyle::Line, Symbol::Package, 26.0, accent)[0];
        assert_eq!(first.id, again.id);
    }

    /// Glyphs Poly has no Wi-Fi that is off: tonish strikes the set's own
    /// through, in the colour the widget gives it, over the set's own
    /// colours.
    #[test]
    fn a_slash_over_a_set_in_its_own_colours_takes_the_icon_s_colour() {
        let alert = Theme::builtin().alert;
        let slashed = [(IconSet::GlyphsPoly, Symbol::Offline)];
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
        assert!(count >= 688, "{count} drawings");
    }

    /// Each `stroke-width` a drawing inks with, against the side of its
    /// `viewBox`, is its set's line in 24ths of the drawing's square. A
    /// set that fills its lines, as Pixelarticons does, has none to check:
    /// Phosphor Thin fills its own hairlines too, and the drawings tonish
    /// made for it stroke theirs as wide. A set without a line has none to
    /// be checked against, and may stroke where a drawing needs it: Glyphs
    /// Poly to round the edges of its shapes, and the apps' marks tonish
    /// drew for a cut through a filled shape or a two-tone one's ring.
    #[test]
    fn every_stroked_set_s_line_is_its_drawings_stroke_width() {
        let values = |svg: &'static str, attribute: &str| {
            let quoted = format!("{attribute}=\"");
            (svg.split(quoted.as_str()).skip(1))
                .map(|rest| rest.split('"').next().unwrap())
                .collect::<Vec<_>>()
        };
        for set in IconSet::ALL {
            let Some(line) = set.line() else {
                continue;
            };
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
                    assert_eq!(width * 24.0 / side, line, "{set:?}'s {symbol:?}");
                }
            }
            let fills_its_lines = set == IconSet::Pixelarticons;
            assert_eq!(stroked == 0, fills_its_lines, "{set:?}");
        }
    }
}
