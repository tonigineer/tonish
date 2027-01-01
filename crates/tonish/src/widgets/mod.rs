//! Widgets on the bar. Each shows something there, opens a panel of its own
//! at a left click on it where it has one, and answers the messages every
//! widget answers to, as `tonish msg clock toggle` does for the clock:
//! [`Widget`] is what the shell asks of each, so that a new one is a new
//! type and a variant in [`Message`](crate::ipc::Message), not a change to
//! the shell.

pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod clock;
pub mod gamemode;
pub(crate) mod graph;
pub(crate) mod hover;
pub(crate) mod icon_badge;
pub mod launcher;
pub mod layout;
pub(crate) mod lines;
pub mod look;
pub(crate) mod markup;
pub(crate) mod meter;
pub mod net;
pub mod network;
pub mod notifications;
pub mod nzxt;
pub mod os;
pub mod player;
pub mod power;
pub mod powermode;
pub(crate) mod rates;
pub(crate) mod sheet;
pub mod sound;
pub mod stats;
pub mod tray;
pub mod updates;
pub mod video;
pub mod workspaces;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Rgba, Scene};

use crate::config::HoverForm;
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::units::Span;

pub use clock::Clock;
pub use hover::{Card, Facts, Hover, Line};
pub use launcher::Launcher;
pub use net::Net;
pub use os::Os;
pub use stats::Stats;

/// The room a widget has across its bar, which it shrinks to fit, on a bar
/// along any edge, and how much larger than at the shell's size it is
/// drawn: its look's scale, which the room still bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub orientation: Orientation,
    /// Across the bar, inside a capsule where the widgets have one.
    pub room: f32,
    pub zoom: f32,
}

/// `v` of a panel laid out at the shipped text size, at the bar's `size`.
pub(crate) fn grown(size: f32, v: f32) -> f32 {
    v * size / crate::fonts::SHIPPED
}

/// How high a line of the bar's text is, as a share of its size, which a
/// widget with a picture and a figure is scaled to fit.
pub(crate) const LINE: f32 = 1.3;

/// The least a widget keeps from either side of its room.
const MARGIN: f32 = 2.0;

/// `color` lit `amount` of the way toward the bar's text, as a wave running
/// through a widget lights what it passes. The text's colour rather than
/// white, which would vanish on a scheme's light side: the text stands out
/// from the bar on either.
pub(crate) fn toward_text(color: Rgba, amount: f32, theme: &Theme) -> Rgba {
    color.mix(theme.on_surface, amount)
}

/// `color` lit `amount` of the way toward whichever of the scheme's accent
/// and its text stands further from it on the bar, as the sonar's wave lights
/// what it passes. The accent where it stands out, as on icons in the text's
/// own colour, which a light toward the text would hardly change; the text
/// where the accent is near the icons' colour, as in a scheme whose accent
/// is a grey, such as gta-vi's.
pub(crate) fn toward_light(color: Rgba, amount: f32, theme: &Theme) -> Rgba {
    // As each shows over the bar: the colours keep their opacity apart.
    let shown = |c: Rgba| {
        let a = f32::from(c.a) / 255.0;
        let ground = theme.surface;
        [(c.r, ground.r), (c.g, ground.g), (c.b, ground.b)]
            .map(|(v, g)| f32::from(v) * a + f32::from(g) * (1.0 - a))
    };
    let here = shown(color);
    let far = |to: Rgba| {
        let there = shown(to);
        (0..3).map(|i| (there[i] - here[i]).powi(2)).sum::<f32>()
    };
    let to = if far(theme.primary) > far(theme.on_surface) {
        theme.primary
    } else {
        theme.on_surface
    };
    color.mix(to, amount)
}

impl Fit {
    pub fn new(orientation: Orientation, room: f32) -> Self {
        Self {
            orientation,
            room,
            zoom: 1.0,
        }
    }

    /// The room inside the margins.
    pub fn inner(self) -> f32 {
        (self.room - 2.0 * MARGIN).max(1.0)
    }

    /// What a widget `across` large across the bar, before the zoom, is
    /// scaled by to fit it: the zoom at most, so that a thick bar doesn't
    /// blow it up past its scale, and a fifth of it at the least, past
    /// which nothing reads.
    pub fn scale(self, across: f32) -> f32 {
        (self.inner() / (across * self.zoom)).clamp(0.2, 1.0) * self.zoom
    }

    /// For a line of text `width` long, `size` to the em, with `pad` at its
    /// ends: its scale, and its length along the bar. Down a side, the
    /// line's width is across the bar and its height along it.
    pub fn text(self, width: f32, size: f32, pad: f32) -> (f32, f32) {
        self.block(width, size * LINE, pad)
    }

    /// As [`Fit::text`], for lines of text `width` long at the longest and
    /// `height` high together.
    pub fn block(self, width: f32, height: f32, pad: f32) -> (f32, f32) {
        match self.orientation {
            Orientation::Horizontal => {
                let k = self.scale(height);
                (k, (width.ceil() + 2.0 * pad) * k)
            }
            Orientation::Vertical => {
                let k = self.scale(width);
                (k, (height + 2.0 * pad) * k)
            }
        }
    }
}

/// What a widget draws with, the same for every widget in a frame.
pub struct Pen<'a> {
    pub fonts: &'a mut Fonts,
    pub theme: &'a Theme,
    /// Of the surface drawn on, for which text is rasterised.
    pub scale: f32,
    pub now: &'a Zoned,
    /// The looks the settings chose for toggles, sliders and choices, which
    /// every panel draws its own in, so that they are one design.
    pub controls: crate::config::Controls,
    /// The set and the style the settings chose for icons, which every icon
    /// is drawn in, wherever it is, for the same reason.
    pub icons: Symbols,
    /// The shadow the bar and the panels cast, which the hovers and the
    /// menus over a panel cast too, as one light would.
    pub shadow: crate::config::Shadow,
    /// Where the surface drawn on lies on its monitor, by which the line's
    /// gradient is laid, and `None` off a monitor, as in a window.
    pub place: Option<crate::hang::Place>,
    /// How far the line's pulse is lit at the frame drawn, from 0 to 1, as
    /// [`Edges::lit`](crate::hang::Edges::lit) takes it.
    pub pulse: f32,
}

/// A duration's unit letters, as [`Pen::write_span`] sets them against
/// their numbers: their share of the numbers' size and of their colour's
/// opacity, so that the numbers lead and the whole still reads as one
/// figure; and the room between its two pieces, in shares of a space, less
/// than a word's, for the same reason.
const UNIT_SIZE: f32 = 0.8;
const UNIT_INK: f32 = 0.55;
const SPAN_GAP: f32 = 0.45;

/// How long `span` is in `face` with its numbers at `size`, as
/// [`Pen::write_span`] sets it. Without the font, a guess, as
/// [`Fonts::measure`] makes it.
pub(crate) fn span_width<'f>(
    fonts: &mut Fonts,
    face: impl Into<Face<'f>>,
    span: &Span,
    size: f32,
) -> f32 {
    let face = face.into();
    let gap = SPAN_GAP * fonts.measure(face, " ", size);
    let pieces: f32 = (span.pieces())
        .map(|(number, unit)| {
            fonts.measure(face, &number.to_string(), size)
                + fonts.measure(face, unit, UNIT_SIZE * size)
        })
        .sum();
    pieces + gap * (span.pieces().count() - 1) as f32
}

/// Where a line of text is set from, along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

impl Pen<'_> {
    /// `symbol` in a box `side` logical pixels square round `center`, in
    /// `color`, as [`Symbols::draw`] draws it.
    pub fn icon(&self, scene: &mut Scene, symbol: Symbol, center: Point, side: f32, color: Rgba) {
        self.icons.draw(scene, self, symbol, center, side, color);
    }

    /// As [`Pen::icon`], filled whatever the style, as
    /// [`Symbols::draw_filled`] draws it.
    pub fn filled_icon(
        &self,
        scene: &mut Scene,
        symbol: Symbol,
        center: Point,
        side: f32,
        color: Rgba,
    ) {
        self.icons
            .draw_filled(scene, self, symbol, center, side, color);
    }

    /// `text` in the sans-serif font, `size` to the em, its middle at
    /// `center`. Nothing without the font.
    pub fn text(&mut self, scene: &mut Scene, text: &str, center: Point, size: f32, color: Rgba) {
        self.write(scene, text, center, Align::Middle, size, color);
    }

    /// As [`Pen::text`], with `at` the line's start, middle or end, and
    /// its middle across.
    pub fn write(
        &mut self,
        scene: &mut Scene,
        text: &str,
        at: Point,
        align: Align,
        size: f32,
        color: Rgba,
    ) {
        self.write_in(Family::Sans, scene, text, at, align, size, color);
    }

    /// As [`Pen::write`], in `face` rather than the sans-serif font.
    #[allow(clippy::too_many_arguments)]
    pub fn write_in<'f>(
        &mut self,
        face: impl Into<Face<'f>>,
        scene: &mut Scene,
        text: &str,
        at: Point,
        align: Align,
        size: f32,
        color: Rgba,
    ) {
        let scale = self.scale;
        let Some(font) = self.fonts.face(face.into()) else {
            return;
        };
        let (w, h) = (font.width(text, size), font.height(size));
        let x = match align {
            Align::Start => at.x,
            Align::Middle => at.x - w / 2.0,
            Align::End => at.x - w,
        };
        scene.push(font.text(text, Point::new(x, at.y - h / 2.0), size, scale, color));
    }

    /// As [`Pen::write`], with each sign the settings' font lacks in one
    /// that has it, as [`Fonts::runs`] cuts `text`, on the baseline of the
    /// settings' font.
    pub(crate) fn write_mixed(
        &mut self,
        scene: &mut Scene,
        text: &str,
        at: Point,
        align: Align,
        size: f32,
        color: Rgba,
    ) {
        let scale = self.scale;
        let w = self.fonts.measure_mixed(text, size);
        let Some(font) = self.fonts.get(Family::Sans) else {
            return;
        };
        let (top, ascent) = (at.y - font.height(size) / 2.0, font.ascent(size, scale));
        let mut x = match align {
            Align::Start => at.x,
            Align::Middle => at.x - w / 2.0,
            Align::End => at.x - w,
        };
        for (run, pattern) in self.fonts.runs(text) {
            let Some(font) = self.fonts.face((&pattern).into()) else {
                continue;
            };
            let lower = ascent - font.ascent(size, scale);
            scene.push(font.text(run, Point::new(x, top + lower), size, scale, color));
            x += font.width(run, size);
        }
    }

    /// `span` in `face` as one figure, where [`Pen::write_in`] would set
    /// its text: its numbers at `size` in `color`, and against each its
    /// unit, smaller and fainter, on the numbers' baseline.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_span<'f>(
        &mut self,
        face: impl Into<Face<'f>>,
        scene: &mut Scene,
        span: &Span,
        at: Point,
        align: Align,
        size: f32,
        color: Rgba,
    ) {
        let (face, scale) = (face.into(), self.scale);
        let w = span_width(self.fonts, face, span, size);
        let Some(font) = self.fonts.face(face) else {
            return;
        };
        let small = UNIT_SIZE * size;
        let gap = SPAN_GAP * font.width(" ", size);
        let top = at.y - font.height(size) / 2.0;
        let lower = font.ascent(size, scale) - font.ascent(small, scale);
        let faint = color.faded(UNIT_INK);
        let mut x = match align {
            Align::Start => at.x,
            Align::Middle => at.x - w / 2.0,
            Align::End => at.x - w,
        };
        for (k, (number, unit)) in span.pieces().enumerate() {
            if k > 0 {
                x += gap;
            }
            let number = number.to_string();
            scene.push(font.text(&number, Point::new(x, top), size, scale, color));
            x += font.width(&number, size);
            scene.push(font.text(unit, Point::new(x, top + lower), small, scale, faint));
            x += font.width(unit, small);
        }
    }

    /// As [`Pen::width_in`], of `span` as [`Pen::write_span`] sets it.
    pub(crate) fn span_width<'f>(
        &mut self,
        face: impl Into<Face<'f>>,
        span: &Span,
        size: f32,
    ) -> f32 {
        span_width(self.fonts, face, span, size)
    }

    /// Where the middle of the capitals of a line [`Pen::write`] sets with
    /// its middle at `y`, `size` to the em, is: a little above `y`.
    pub fn capitals(&mut self, y: f32, size: f32) -> f32 {
        y + self
            .fonts
            .get(Family::Sans)
            .map_or(0.0, |font| font.capitals(size))
    }

    /// How long `text` is at `size` in the sans-serif font, 0 without it.
    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        self.width_in(Family::Sans, text, size)
    }

    /// As [`Pen::width`], in `face`.
    pub fn width_in<'f>(&mut self, face: impl Into<Face<'f>>, text: &str, size: f32) -> f32 {
        self.fonts
            .face(face.into())
            .map_or(0.0, |font| font.width(text, size))
    }

    /// The pattern of the font to set `text` in, for a [`Face::Named`],
    /// where the settings' lacks a sign of it, as a Latin font lacks the
    /// Chinese names a workspace may have: the one fontconfig picks for that
    /// sign, as tonish's text has no fallback.
    pub(crate) fn fallback(&mut self, text: &str) -> Option<String> {
        let font = self.fonts.get(Family::Sans)?;
        let missing = text.chars().find(|c| !c.is_whitespace() && !font.has(*c))?;
        Some(crate::fonts::charset(missing))
    }

    /// `text` in `face` at `size`, cut to `width` with an ellipsis where it
    /// is longer.
    pub fn fit_in<'f>(
        &mut self,
        face: impl Into<Face<'f>>,
        text: &str,
        width: f32,
        size: f32,
    ) -> String {
        let face = face.into();
        crate::fonts::fit(text, width, |line| self.width_in(face, line, size))
    }
}

/// What a press on a widget on the bar does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    /// As on any widget: its panel opens at a click, and the settings at a
    /// right-click.
    Usual,
    /// The widget answered it itself, and nothing opens.
    Done,
    /// As `Done`, and what the widget shows on the bar changed with it, as
    /// the tray's chevron slides what it hides out.
    Redraw,
    /// Its panel opens, as the widget has it now.
    Panel,
    /// Its panel closes.
    Close,
    /// The widget holds on to the press, as the tray's icons do to be
    /// dragged: [`Widget::held`] hears where the pointer goes, and
    /// [`Widget::let_go`] where the button goes up.
    Hold,
    /// The shell turns over the switch of its own that the widget shows,
    /// as the game mode's, as `tonish msg <name> toggle` does, but without
    /// waiting for what that asks of other programs, which a frame
    /// shouldn't.
    Toggle,
    /// The settings open at its part, as a panel's Settings button opens
    /// them, for a widget whose part holds what a panel would.
    Settings,
}

/// What a press on a widget's panel does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    Nothing,
    Redraw,
    /// Sets settings, as the settings' window does, and draws again.
    Change(Vec<(&'static str, crate::changes::Value)>),
    /// Closes the panel and sets settings, as the tray's switch does,
    /// which moves the icon the panel hangs from.
    ChangeAndClose(Vec<(&'static str, crate::changes::Value)>),
    /// Closes the panel, as after the launcher started an app.
    Close,
    /// Closes the panel and does what the launcher asks of the shell.
    Shell(launcher::Act),
    /// Closes the panel and opens the settings at the part of the widget
    /// named, for what the panel has no room for, as the NZXT presets.
    Settings(&'static str),
    /// The widget holds on to the press, as [`BarPress::Hold`] has it.
    Hold,
}

/// Where the pointer is while a widget holds on to a press, in logical
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// Over the bar the widget is on, this far along it from the widget's
    /// middle, wherever on the bar that is.
    Bar(f32),
    /// Over the widget's panel: at this point on the card, and the card's
    /// rect.
    Panel(Point, [Point; 2]),
    /// Anywhere else.
    Away,
}

/// A kind of widget the bar can hold: the name the settings file gives it,
/// and the name and the symbol the settings' window shows it by, among the
/// bar's widgets. The spacers have no symbol: they are room, and show
/// nothing.
pub struct Kind {
    pub name: &'static str,
    pub title: &'static str,
    pub symbol: Option<Symbol>,
}

/// Room on the bar, which the lists may name as often as they like: three
/// kinds, each as wide as its own section's `width`, so that one width can
/// stand between widgets and another at a part's ends.
pub const SPACERS: [&str; 3] = ["spacer", "spacer2", "spacer3"];

/// Spacer 1, the one spacer of the files written before there were three.
pub const SPACER: &str = SPACERS[0];

/// Which of the [`SPACERS`] `name` is, as its place among them.
pub fn spacer_kind(name: &str) -> Option<usize> {
    SPACERS.iter().position(|&s| s == name)
}

pub fn is_spacer(name: &str) -> bool {
    spacer_kind(name).is_some()
}

/// The bar's spacers numbered by width, which [`sort_spacers`] gives.
#[derive(Clone, Debug, PartialEq)]
pub struct SortedSpacers {
    pub lists: [Vec<String>; 3],
    pub widths: [f32; 3],
    /// Each kind's new place in [`SPACERS`], by its old one.
    pub renumbered: [usize; 3],
}

/// `lists` and `widths` with the spacers numbered by width, so that
/// Spacer 1 is the narrowest: the widths narrowest first, and every
/// spacer renamed after its kind's new number, so that each keeps its
/// width on the bar. None where the kinds are in order already. Kinds as
/// wide as each other keep their order, so that sorted kinds stay as they
/// are.
pub fn sort_spacers(lists: &[Vec<String>; 3], widths: [f32; 3]) -> Option<SortedSpacers> {
    if widths.is_sorted() {
        return None;
    }
    let mut order = [0, 1, 2];
    // Stable, which keeps kinds of one width in their order.
    order.sort_by(|&p, &q| widths[p].total_cmp(&widths[q]));
    let mut renumbered = [0; 3];
    for (new, &old) in order.iter().enumerate() {
        renumbered[old] = new;
    }
    let lists = lists.each_ref().map(|list| {
        (list.iter())
            .map(|name| match spacer_kind(name) {
                Some(kind) => SPACERS[renumbered[kind]].to_owned(),
                None => name.clone(),
            })
            .collect()
    });
    Some(SortedSpacers {
        lists,
        widths: order.map(|k| widths[k]),
        renumbered,
    })
}

/// Every widget there is, in the order the settings' window lists those
/// on no part of the bar. A new widget is a module here, a line here, a
/// `Component` it makes in `panel.rs`, a `look` among its settings that
/// [`Config::look`](crate::config::Config::look) names, and its settings'
/// groups in `settings/widgets/`, which a part of an area in
/// `settings/areas/` names.
pub const KINDS: [Kind; 26] = [
    Kind {
        name: "os",
        title: "OS",
        symbol: Some(Symbol::Terminal),
    },
    Kind {
        name: "launcher",
        title: "Launcher",
        symbol: Some(Symbol::Search),
    },
    Kind {
        name: "workspaces",
        title: "Workspaces",
        symbol: Some(Symbol::Layers),
    },
    Kind {
        name: "layout",
        title: "Layout",
        symbol: Some(Symbol::LayoutMaster),
    },
    Kind {
        name: "net",
        title: "Traffic",
        symbol: Some(Symbol::Download),
    },
    Kind {
        name: "system",
        title: "System",
        symbol: Some(Symbol::Cpu),
    },
    Kind {
        name: "gpu",
        title: "GPU",
        symbol: Some(Symbol::Gpu),
    },
    Kind {
        name: "disks",
        title: "Disks",
        symbol: Some(Symbol::Drive),
    },
    Kind {
        name: "sound",
        title: "Sound",
        symbol: Some(Symbol::Speaker(2)),
    },
    Kind {
        name: "video",
        title: "Video",
        symbol: Some(Symbol::Film),
    },
    Kind {
        name: "player",
        title: "Player",
        symbol: Some(Symbol::Music),
    },
    Kind {
        name: "brightness",
        title: "Brightness",
        symbol: Some(Symbol::Sun),
    },
    Kind {
        name: "network",
        title: "Network",
        symbol: Some(Symbol::Wifi(3)),
    },
    Kind {
        name: "bluetooth",
        title: "Bluetooth",
        symbol: Some(Symbol::Bluetooth),
    },
    Kind {
        name: "updates",
        title: "Updates",
        symbol: Some(Symbol::Package),
    },
    Kind {
        name: "notifications",
        title: "Notifications",
        symbol: Some(Symbol::Bell),
    },
    Kind {
        name: "tray",
        title: "Tray",
        symbol: Some(Symbol::Container),
    },
    Kind {
        name: "clock",
        title: "Clock",
        symbol: Some(Symbol::Clock),
    },
    Kind {
        name: "nzxt",
        title: "NZXT",
        symbol: Some(Symbol::Droplet),
    },
    Kind {
        name: "power",
        title: "Power",
        symbol: Some(Symbol::Power),
    },
    Kind {
        name: "battery",
        title: "Battery",
        symbol: Some(Symbol::Battery),
    },
    Kind {
        name: "powermode",
        title: "Power mode",
        symbol: Some(Symbol::Gauge),
    },
    Kind {
        name: "gamemode",
        title: "Game mode",
        symbol: Some(Symbol::Gamepad),
    },
    Kind {
        name: SPACERS[0],
        title: "Spacer 1",
        symbol: None,
    },
    Kind {
        name: SPACERS[1],
        title: "Spacer 2",
        symbol: None,
    },
    Kind {
        name: SPACERS[2],
        title: "Spacer 3",
        symbol: None,
    },
];

pub fn known(name: &str) -> bool {
    KINDS.iter().any(|k| k.name == name)
}

/// The panel's name for widget `name`.
pub fn title(name: &str) -> &'static str {
    KINDS
        .iter()
        .find(|k| k.name == name)
        .map_or("Widget", |k| k.title)
}

pub trait Widget {
    /// In messages, as in `tonish msg clock`.
    fn name(&self) -> &'static str;

    /// Along the bar, in logical pixels, worked out without a font, so that
    /// laying out the bar needs none. Most measure it once, as they are
    /// made from the settings; the workspaces, the tray and the updates
    /// change theirs as they run.
    fn length(&self) -> f32;

    /// On the bar, its middle at `center`.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen);

    /// What `tonish msg <name> show` prints: what it shows on the bar.
    fn show(&self, now: &Zoned) -> String;

    /// Its panel's width and height, in logical pixels.
    fn panel_size(&self) -> (f32, f32);

    /// Whether it has a panel for a click and the messages to open. Asked
    /// apart from [`Widget::panel_size`], since a panel of no size is still
    /// one: the launcher's opens folded into the bar.
    fn has_panel(&self) -> bool {
        true
    }

    /// How far along the bar from its middle its panel hangs.
    fn panel_offset(&self) -> f32 {
        0.0
    }

    /// Whether the panel it shows, or is about to, opens where `panel.opens`
    /// says rather than at the widget. Asked each time the panel is placed,
    /// since a widget with more than one panel may answer for each.
    fn panel_by_setting(&self) -> bool {
        true
    }

    /// Where its panel's heading has the button that closes it, from the
    /// panel's top right corner: as every panel has it at the shipped size,
    /// grown as its panel is.
    fn panel_button(&self) -> (f32, f32) {
        sheet::BUTTON
    }

    /// What its panel holds, on the card `rect`, as it opens: `fade` runs
    /// from 0 to 1 as the card grows to its size. `pointer` is where the
    /// pointer is on the card, if it is.
    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    );

    /// A press of `button` at `at` on its panel, the card `rect`: the left
    /// button's, and the right's, which only the tray answers, for an app's
    /// menu, and the video, to mark a recommendation finished.
    fn press_panel(&self, _at: Point, _rect: [Point; 2], _button: engine::Button) -> Pressed {
        Pressed::Nothing
    }

    /// Whether a press at `at` on its panel does something, for the
    /// pointer's shape.
    fn pressable(&self, _at: Point, _rect: [Point; 2]) -> bool {
        false
    }

    /// Whether its panel shows where the pointer is on it, which has it
    /// drawn again as the pointer moves there.
    fn follows_pointer(&self) -> bool {
        false
    }

    /// Whether its panel fills its card's monitor, as a video does in
    /// fullscreen: the shell draws [`Widget::draw_fullscreen`] over
    /// everything else on the popup then, and gives it every press there,
    /// the pointer anywhere on it, and Escape before the card.
    fn fullscreen(&self) -> bool {
        false
    }

    /// What it shows while it fills its monitor, `rect` the whole popup,
    /// which is the monitor; `pointer` is where the pointer is on it, if it
    /// is.
    fn draw_fullscreen(
        &self,
        _scene: &mut Scene,
        _rect: [Point; 2],
        _pointer: Option<Point>,
        _pen: &mut Pen,
    ) {
    }

    /// A press of `button` at `at` on the popup while it fills its
    /// monitor, wherever its card is under it.
    fn press_fullscreen(&self, _at: Point, _button: engine::Button) -> Pressed {
        Pressed::Nothing
    }

    /// Back to its card, from filling its monitor: at Escape, and as the
    /// card closes or another card takes its place as the active one.
    fn leave_fullscreen(&self) {}

    /// Its panel opens on a card, once at each opening, and before the
    /// shell asks the size the card opens at, which what it does here may
    /// change. A widget made again for new settings hears it too, where a
    /// card shows its panel. The fold after [`Widget::panel_closed`] draws
    /// its panel without opening it.
    fn panel_opened(&self) {}

    /// Its panel closes, and what opened on it with it.
    fn panel_closed(&self) {}

    /// The last card that showed its panel has gone: after the fold that
    /// follows [`Widget::panel_closed`], with its popup, or once a card
    /// that moved to another widget's place has faded its panel out.
    /// Nothing draws its panel from now until it opens again, while the
    /// fold still did.
    fn panel_gone(&self) {}

    /// The left button goes up after a press on its panel, wherever the
    /// pointer is then, which ends a drag that press started.
    fn release_panel(&self) {}

    /// How long from `now` until what it shows changes by itself, so that
    /// the shell draws it again then. `None` for never.
    fn next_change(&self, now: &Zoned) -> Option<Duration>;

    /// Whether what it draws on the bar is in motion, which has the bar
    /// drawn at the compositor's frames, as `animation.max_fps` caps them,
    /// until no widget on it is. Asked after every draw of the bar, so it
    /// is to cost no more than a look at a clock. A motion of its panel
    /// comes through [`Widget::panel_moving`] or [`Widget::next_change`]
    /// instead.
    fn moving(&self) -> bool {
        false
    }

    /// A press of `button` on it on the bar, `along` from its middle along
    /// the bar, for a widget whose parts each do something of their own.
    fn press_bar(&self, _along: f32, _button: engine::Button) -> BarPress {
        BarPress::Usual
    }

    /// The pointer went to `held` while it holds on to a press. Returns
    /// whether what it shows changed with that.
    fn held(&self, _held: Held) -> bool {
        false
    }

    /// The button it holds on to went up at `held`; or another press came
    /// first, with `held` [`Held::Away`], as where a compositor lost the
    /// release, which ends the hold all the same.
    fn let_go(&self, _held: Held) -> Pressed {
        Pressed::Nothing
    }

    /// A wheel's `steps` over it on the bar, down being positive.
    fn scroll(&self, _steps: f32) {}

    /// Whether its panel shows its own way to a new size, clipped to the
    /// card as the card grows or shrinks, rather than fading out and in
    /// again as the card gets there.
    fn draws_resize(&self) -> bool {
        false
    }

    /// A wheel's `steps` at `at` on its panel, the card `rect`. Returns
    /// whether the panel changed.
    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], _steps: f32) -> bool {
        false
    }

    /// The wheel's `notches` at `at` on its panel, the card `rect`, which
    /// zoom a graph there, down being positive, which widens it: asked
    /// before [`Widget::scroll_panel`], with Shift held or where Shift
    /// can't be known. Returns whether a graph was under the pointer,
    /// which keeps the wheel from scrolling the panel too.
    fn zoom_panel(&self, _at: Point, _rect: [Point; 2], _notches: f32) -> bool {
        false
    }

    /// Whether its panel is in motion by itself, as a graph's zoom is,
    /// which has the panel drawn at the compositor's frames until it isn't.
    /// Asked after every draw of the panel, so it is to cost as little as
    /// [`Widget::moving`].
    fn panel_moving(&self) -> bool {
        false
    }

    /// The figures of its hover, for a widget that draws none of the three
    /// forms its own way, from which [`Widget::hover_line`],
    /// [`Widget::hover_card`] and [`Widget::hover_pictures`] make each.
    fn facts(&self, _now: &Zoned) -> Option<Facts> {
        None
    }

    /// Its hover as one line, every figure by its name.
    fn hover_line(&self, now: &Zoned) -> Option<Line> {
        self.facts(now).map(|f| f.line())
    }

    /// Its hover as a card: a heading naming the thing, and rows of a label
    /// and a value.
    fn hover_card(&self, now: &Zoned) -> Option<Card> {
        self.facts(now).map(|f| f.card())
    }

    /// Its hover as a card with pictures where they say more than a
    /// number. Made from [`Widget::facts`], it is the card, since facts
    /// hold no pictures.
    fn hover_pictures(&self, now: &Zoned) -> Option<Card> {
        self.facts(now).map(|f| f.card())
    }

    /// What a small card under it shows while the pointer rests on it, in
    /// `form`, if anything.
    fn hover(&self, now: &Zoned, form: HoverForm) -> Option<Hover> {
        match form {
            HoverForm::Line => self.hover_line(now).map(Hover::Line),
            HoverForm::Card => self.hover_card(now).map(Hover::Card),
            HoverForm::Pictures => self.hover_pictures(now).map(Hover::Pictures),
        }
    }

    /// What the same card shows in `form` as the shell brings it out
    /// without the pointer, to say that what the widget shows changed, as
    /// the layout's says from which layout.
    fn announcement(&self, now: &Zoned, form: HoverForm) -> Option<Hover> {
        self.hover(now, form)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Icons in the text's own colour light toward the accent, which shows
    /// on them; dimmed icons in a scheme whose accent is a grey, as gta-vi's
    /// dark side is, light toward the text, which the accent would hardly
    /// change.
    #[test]
    fn a_wave_lights_toward_whichever_of_the_accent_and_the_text_stands_out() {
        let mut t = Theme::builtin();
        assert_eq!(toward_light(t.on_surface.alpha(0.9), 1.0, &t), t.primary);
        t.primary = Rgba::from_hex(0x9998b3, 1.0);
        t.surface = Rgba::from_hex(0x1c1c21, 1.0);
        t.on_surface = Rgba::from_hex(0xf2f2f3, 1.0);
        let dimmed = t.on_surface.alpha(0.62);
        assert_eq!(toward_light(dimmed, 1.0, &t), t.on_surface);
    }

    /// At a scale of 1, where a pixel is a logical one. The line starts
    /// where its two fonts' width puts it, and its runs follow on.
    #[test]
    fn signs_of_another_font_stand_on_the_baseline_of_the_settings() {
        crate::testing::with_pen(|pen| {
            let Some(other) = crate::testing::elsewhere(pen.fonts, '五') else {
                return;
            };
            let size = 20.0;
            let at = Point::new(200.0, 50.0);
            let ink = pen.theme.on_surface;
            let (first, second) = ("Workspace ", "五");
            let long = pen.width(first, size);
            let whole = long + pen.width_in(Face::Named(&other), second, size);
            let mut ascent = |face| pen.fonts.face(face).unwrap().ascent(size, 1.0);
            let ascents = [ascent(Face::Of(Family::Sans)), ascent(Face::Named(&other))];
            for (align, start) in [
                (Align::Start, at.x),
                (Align::Middle, at.x - whole / 2.0),
                (Align::End, at.x - whole),
            ] {
                let mut scene = Scene::new();
                pen.write_mixed(&mut scene, "Workspace 五", at, align, size, ink);
                let [a, b] = &scene.shapes[..] else {
                    panic!("{} runs", scene.shapes.len());
                };
                let (a, b) = (a.bounds()[0], b.bounds()[0]);
                assert!((a.x - start).abs() <= 0.5, "{align:?}: {a:?} from {start}");
                assert!((b.x - (start + long)).abs() <= 0.5, "{align:?}: {b:?}");
                assert_eq!(a.y + ascents[0], b.y + ascents[1], "{align:?}");
            }
        });
    }

    #[test]
    fn a_text_its_font_has_whole_is_written_the_same_mixed_or_not() {
        crate::testing::with_pen(|pen| {
            let (at, ink) = (Point::new(80.3, 20.7), pen.theme.on_surface);
            for align in [Align::Start, Align::Middle, Align::End] {
                let (mut plain, mut mixed) = (Scene::new(), Scene::new());
                pen.write(&mut plain, "Workspace 5", at, align, 13.0, ink);
                pen.write_mixed(&mut mixed, "Workspace 5", at, align, 13.0, ink);
                let drawn = |scene: &Scene| {
                    let mut px = vec![0; 200 * 40 * 4];
                    renderer::cpu::draw(&mut px, 200, 40, 1.0, &scene.shapes);
                    px
                };
                assert!(drawn(&plain) == drawn(&mixed), "{align:?}");
            }
        });
    }

    /// Each widget with a hover, in each form, with a reading stood in for
    /// it where its reader reads nothing in the tests, and the system, the
    /// GPU and the disks with made-up readings: however much the widget
    /// knows, its line is one line high and leads with a figure that says
    /// something; its card holds rows alone, no taller than a heading and
    /// four rows; and its pictures are no taller than the caps let any be,
    /// which eight meters, the traffic's minute, a month of six weeks and a
    /// strip are. Every widget with a hover has all three, but the
    /// launcher's pictures, which its field says better.
    #[test]
    fn every_widget_s_hover_keeps_to_its_form() {
        use crate::config::Config;
        use crate::panel::Component;
        use crate::testing::{stand_in_readings, with_pen};
        use hover::{Mark, Tone};
        stand_in_readings();
        let config = Config::default();
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let now = Zoned::now();
        let em = config.font.size * config.hover.size;
        let height =
            |h: Hover| with_pen(|pen| hover::size(&h, pen.fonts, em, Orientation::Horizontal).1);
        let row = |c: Card, k| c.row(Mark::Dot, Tone::Second, format!("Row {k}"), "1");
        let meter = |c: Card, k| c.meter(Mark::Dot, Tone::Second, format!("Meter {k}"), "1", 0.5);
        let line = height(Hover::Line(Line::new().figure(
            Mark::Dot,
            Tone::Accent,
            "Lead",
            "1",
        )));
        let card = height(Hover::Card((0..4).fold(Card::new("Heading"), row)));
        let six_weeks = jiff::civil::date(2026, 8, 1);
        let pairs = vec![Some((1.0, 1.0)); 2];
        let peaks = ["1".to_owned(), "1".to_owned()];
        let fullest = ((0..8).fold(Card::new("Heading"), meter))
            .traffic(pairs, 2, [Tone::Accent; 2], peaks)
            .month(six_weeks, Some(1), vec![2], Tone::Accent)
            .strip(12, 0..1, Tone::Accent);
        let pictures = height(Hover::Pictures(fullest));
        let mut forms = Vec::new();
        for k in KINDS {
            let Some(mut c) =
                with_pen(|pen| crate::panel::component(k.name, &config, fit, pen.fonts))
            else {
                continue;
            };
            if let Component::Brightness(b) = &mut c {
                b.set_monitor("DP-1");
            }
            let three = match &c {
                Component::Stats(s) => {
                    let r = s.made_up(100.0);
                    (s.line_of(&r), s.card_of(&r), s.pictures_of(&r))
                }
                c => {
                    let Some(w) = c.widget() else {
                        continue;
                    };
                    (
                        w.hover_line(&now),
                        w.hover_card(&now),
                        w.hover_pictures(&now),
                    )
                }
            };
            if three.0.is_some() || three.1.is_some() || three.2.is_some() {
                forms.push((k.name, three));
            }
        }
        for (name, (l, c, p)) in &forms {
            let l = l.clone().unwrap_or_else(|| panic!("{name} has no line"));
            assert!(!l.figures()[0].1.is_empty(), "{name}");
            assert_eq!(height(Hover::Line(l)), line, "{name}");
            let c = c.clone().unwrap_or_else(|| panic!("{name} has no card"));
            assert!(
                c.kinds().iter().all(|&k| k == "row"),
                "{name}: {:?}",
                c.kinds()
            );
            assert!(height(Hover::Card(c)) <= card, "{name}");
            if let Some(p) = p {
                assert!(height(Hover::Pictures(p.clone())) <= pictures, "{name}");
            }
        }
        let names: Vec<_> = forms.iter().map(|(name, _)| *name).collect();
        let want = [
            "os",
            "launcher",
            "layout",
            "net",
            "system",
            "gpu",
            "disks",
            "sound",
            "video",
            "player",
            "brightness",
            "network",
            "bluetooth",
            "updates",
            "notifications",
            "clock",
            "nzxt",
            "battery",
            "powermode",
            "gamemode",
        ];
        assert_eq!(names, want);
        let without: Vec<_> = (forms.iter())
            .filter(|(_, (.., p))| p.is_none())
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(without, ["launcher"]);
    }

    /// Each form from the method that gives it.
    #[test]
    fn a_widget_s_hover_takes_the_form_it_is_asked_for() {
        use crate::config::{Config, HoverForm};
        use crate::testing::with_pen;
        let config = Config::default();
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let c = with_pen(|pen| crate::panel::component("clock", &config, fit, pen.fonts));
        let clock = c.as_ref().and_then(|c| c.widget()).unwrap();
        let now = Zoned::now();
        let hover = |form| clock.hover(&now, form);
        assert!(matches!(hover(HoverForm::Line), Some(Hover::Line(_))));
        assert!(matches!(hover(HoverForm::Card), Some(Hover::Card(_))));
        assert!(matches!(
            hover(HoverForm::Pictures),
            Some(Hover::Pictures(_))
        ));
    }

    #[test]
    fn a_widget_shrinks_to_a_thin_bar_but_never_grows_on_a_thick_one() {
        let thin = Fit::new(Orientation::Horizontal, 14.0);
        assert_eq!(thin.scale(20.0), 0.5);
        assert_eq!(Fit::new(Orientation::Horizontal, 60.0).scale(20.0), 1.0);
        assert_eq!(
            Fit::new(Orientation::Horizontal, 2.0).scale(20.0),
            0.2,
            "the least"
        );
    }

    /// Its look's scale times as large where the bar has the room, and as
    /// large as the room inside the bar's margins, which stay as they are,
    /// where it has not.
    #[test]
    fn a_zoomed_widget_grows_as_far_as_its_room_lets_it() {
        let fit = Fit::new(Orientation::Horizontal, 44.0);
        let twice = Fit { zoom: 2.0, ..fit };
        assert_eq!((fit.scale(13.0), twice.scale(13.0)), (1.0, 2.0));
        assert_eq!(twice.inner(), fit.inner());
        let filled = 30.0 * twice.scale(30.0);
        assert!((filled - twice.inner()).abs() < 1e-3, "{filled}");
    }

    /// The lines of text a span of 2h 7min is written as in `color`, its
    /// numbers 20 to the em, from `at`: each by its box and its colour, in
    /// the order written.
    fn span_written(at: Point, align: Align, color: Rgba) -> (Scene, Vec<[Point; 2]>) {
        let span = Span::of(2 * 3600 + 7 * 60);
        let mut scene = Scene::new();
        crate::testing::with_pen(|pen| {
            pen.write_span(Family::Sans, &mut scene, &span, at, align, 20.0, color);
        });
        let boxes = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.bounds())
            .collect();
        (scene, boxes)
    }

    /// Each number in the colour and its unit after it in a share of the
    /// colour's opacity, at a share of the numbers' size, the two on one
    /// baseline.
    #[test]
    fn a_span_s_units_are_fainter_and_smaller_than_its_numbers() {
        use crate::testing::{with_pen, written_in};
        let color = Theme::builtin().primary;
        let faint = color.faded(UNIT_INK);
        assert!(faint.a < color.a);
        let (size, small) = (20.0, UNIT_SIZE * 20.0);
        let (scene, boxes) = span_written(Point::new(10.0, 40.0), Align::Start, color);
        let inks: Vec<Rgba> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color())
            .collect();
        assert_eq!(inks, [color, faint, color, faint]);
        let at = |text: &str, size: f32| {
            let lines = written_in(&scene, Family::Sans, text, size).expect("a font");
            assert_eq!(lines.len(), 1, "{text} at {size}");
            lines[0]
        };
        let written = [
            at("2", size),
            at("h", small),
            at("7", size),
            at("min", small),
        ];
        assert_eq!(written[..], boxes[..]);
        let ascent =
            |size: f32| with_pen(|pen| pen.fonts.get(Family::Sans).unwrap().ascent(size, 1.0));
        let baseline = boxes[0][0].y + ascent(size);
        for unit in [boxes[1], boxes[3]] {
            assert!(
                (unit[0].y + ascent(small) - baseline).abs() < 0.01,
                "{unit:?}"
            );
            assert!(unit[0].y > boxes[0][0].y, "{unit:?} under {:?}", boxes[0]);
        }
    }

    /// From where it is set, to its start, its middle or its end, with
    /// less than a word's space between its two pieces, and none in one
    /// piece alone.
    #[test]
    fn a_span_is_as_wide_as_it_is_drawn() {
        use crate::testing::{OVERHANG, with_pen};
        let (size, small) = (20.0, UNIT_SIZE * 20.0);
        let span = Span::of(2 * 3600 + 7 * 60);
        let width = with_pen(|pen| pen.span_width(Family::Sans, &span, size));
        let aligned = [
            (Align::Start, 100.0),
            (Align::Middle, 100.0 - width / 2.0),
            (Align::End, 100.0 - width),
        ];
        for (align, start) in aligned {
            let (_, boxes) = span_written(Point::new(100.0, 40.0), align, Rgba::from_hex(0, 1.0));
            let (first, last) = (boxes[0][0].x, boxes[3][1].x);
            assert!(
                (first - start).abs() <= 1.0,
                "{align:?}: {first} for {start}"
            );
            let end = start + width;
            assert!(
                (end - 1.0..=end + OVERHANG).contains(&last),
                "{align:?}: {last} for {end}"
            );
            for pair in boxes.windows(2) {
                assert!(pair[0][1].x <= pair[1][0].x + 1.0, "{pair:?}");
            }
        }
        let (parts, space, text, one) = with_pen(|pen| {
            let parts = pen.width("2", size)
                + pen.width("h", small)
                + pen.width("7", size)
                + pen.width("min", small);
            let one = pen.width("42", size) + pen.width("s", small);
            (parts, pen.width(" ", size), pen.width("2h 7min", size), one)
        });
        assert!((width - parts - SPAN_GAP * space).abs() < 0.01, "{width}");
        assert!(width < text, "{width} for {text}");
        let alone = with_pen(|pen| pen.span_width(Family::Sans, &Span::of(42), size));
        assert!((alone - one).abs() < 0.01, "{alone} for {one}");
    }

    #[test]
    fn a_line_lies_along_a_bar_on_the_top_and_across_one_down_a_side() {
        let along = Fit::new(Orientation::Horizontal, 28.0);
        let (k, length) = along.text(40.0, 12.0, 6.0);
        assert_eq!((k, length), (1.0, 52.0));
        let down = Fit::new(Orientation::Vertical, 28.0);
        let (k, length) = down.text(40.0, 12.0, 6.0);
        assert_eq!(k, 24.0 / 40.0, "as wide as the room inside the margins");
        assert!((length - (12.0 * 1.3 + 12.0) * k).abs() < 1e-4);
    }

    // ── The spacers numbered by width ────────────────────────────────────────

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    /// The width each place in `lists` stands for on the bar: a spacer's
    /// kind's in `widths`, and none for a widget.
    fn room(lists: &[Vec<String>; 3], widths: [f32; 3]) -> Vec<Vec<Option<f32>>> {
        (lists.iter())
            .map(|list| {
                list.iter()
                    .map(|n| spacer_kind(n).map(|k| widths[k]))
                    .collect()
            })
            .collect()
    }

    /// The user's bar: nine of Spacer 1, at 29, among widgets, with Spacer 2
    /// at 21 and Spacer 3 at 32 unused.
    #[test]
    fn spacers_are_numbered_by_width_and_each_keeps_its_width() {
        let lists = [
            names(&["os", "spacer", "workspaces", "spacer", "spacer", "layout"]),
            names(&["spacer", "clock", "spacer"]),
            names(&["spacer", "sound", "spacer", "spacer", "power", "spacer"]),
        ];
        let sorted = sort_spacers(&lists, [29.0, 21.0, 32.0]).expect("out of order");
        assert_eq!(sorted.widths, [21.0, 29.0, 32.0]);
        assert_eq!(sorted.renumbered, [1, 0, 2]);
        let renamed = lists.each_ref().map(|list| {
            (list.iter())
                .map(|n| if n == SPACER { "spacer2" } else { n.as_str() })
                .map(str::to_owned)
                .collect::<Vec<_>>()
        });
        assert_eq!(sorted.lists, renamed);
        let spacers = sorted.lists.iter().flatten().filter(|n| is_spacer(n));
        assert_eq!(spacers.count(), 9);
    }

    #[test]
    fn kinds_already_in_order_are_left_as_they_are() {
        let lists = [
            names(&["spacer", "spacer2"]),
            Vec::new(),
            names(&["spacer3"]),
        ];
        for widths in [[16.0, 24.0, 32.0], [20.0, 20.0, 20.0], [10.0, 20.0, 20.0]] {
            assert_eq!(sort_spacers(&lists, widths), None, "{widths:?}");
        }
    }

    /// Each of the 27 ways of giving the three kinds 10, 20 or 30, over
    /// lists with each kind twice and widgets between them.
    #[test]
    fn every_order_of_widths_sorts_to_rising_widths_and_keeps_every_spacer_s_width() {
        let lists = [
            names(&["spacer", "os", "spacer2"]),
            names(&["spacer3", "clock", "spacer"]),
            names(&["spacer2", "spacer3", "power"]),
        ];
        let each = [10.0, 20.0, 30.0];
        for (a, b, c) in every_three(each) {
            let widths = [a, b, c];
            let Some(sorted) = sort_spacers(&lists, widths) else {
                assert!(widths.is_sorted(), "{widths:?}");
                continue;
            };
            assert!(sorted.widths.is_sorted(), "{widths:?}: {:?}", sorted.widths);
            assert_eq!(
                room(&sorted.lists, sorted.widths),
                room(&lists, widths),
                "{widths:?}"
            );
            // Kinds as wide as each other keep their order.
            for p in 0..3 {
                for q in p + 1..3 {
                    if widths[p] == widths[q] {
                        let (np, nq) = (sorted.renumbered[p], sorted.renumbered[q]);
                        assert!(np < nq, "{widths:?}: {p} and {q}");
                    }
                }
            }
            assert_eq!(sort_spacers(&sorted.lists, sorted.widths), None);
        }
    }

    /// Every way of picking one of `each` for each of three.
    fn every_three(each: [f32; 3]) -> impl Iterator<Item = (f32, f32, f32)> {
        each.into_iter().flat_map(move |a| {
            (each.into_iter()).flat_map(move |b| each.into_iter().map(move |c| (a, b, c)))
        })
    }
}
