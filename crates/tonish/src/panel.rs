//! A panel on a monitor, such as the bar, and what it holds. Apart from the
//! shell, so that the frame, which is shaped round the bar, and the
//! settings' window, whose sliders keep to the bar's lengths, need nothing
//! of the shell.

use engine::{Layer, Side, SurfaceSpec};
use renderer::{Point, Rgba, RoundedRect, Scene, Shape};
use serde::Deserialize;

use crate::config::{self, Config, LauncherRoom};
use crate::fonts::Fonts;
use crate::frame::Frame;
use crate::hang::{self, Edges, Pulse};
use crate::motion::smoothstep;
use crate::widgets::look::Own;
use crate::widgets::sheet::clip;
use crate::widgets::stats::Meters;
use crate::widgets::{Clock, Fit, Launcher, Net, Os, Pen, Stats, Widget};

/// Logical pixels along the panel before its first component and after its
/// last.
pub const END: f32 = 8.0;
/// How far a capsule keeps from the panel's edges across it.
pub const CAPSULE_INSET: f32 = 4.0;
/// How far a capsule keeps from the bar's edges at the least, where its
/// padding would reach past them.
const CAPSULE_EDGE: f32 = 2.0;

/// Logical pixels along the panel between two components.
pub const GAP: f32 = 4.0;

/// How deep the surface a hidden bar leaves at the monitor's edge is, in
/// tonish's pixels: an edge that shows nothing and that a pointer pushed to
/// the monitor's edge finds, as the sound's edge is, too thin to take a
/// click meant for a window.
pub const EDGE: f32 = 2.0;

/// How far the bar has hidden, which `Shell::thin` writes from what the
/// bar's hiding asks. Its default is the bar as the layout makes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thinning {
    /// It keeps only the hidden bar's room for windows.
    pub room: bool,
    /// Its surface is only the hidden bar's edge.
    pub surface: bool,
    /// How far it is drawn toward hidden, from 0, its own thickness, to 1,
    /// the hidden depth, on a surface of either depth.
    pub drawn: f32,
}

pub struct Panel {
    pub anchor: Anchor,
    pub orientation: Orientation,
    /// Logical pixels across the panel, inside its line.
    pub thickness: f32,
    /// Logical pixels along the panel, inside its line. `None` spans the
    /// monitor along an edge, and fits the components anywhere else.
    pub length: Option<f32>,
    /// Logical pixels between its edge and the outside of the panel's line.
    pub gap: f32,
    pub edges: Edges,
    /// The one the settings give the bar and every panel, which it casts
    /// on its own surface, past its box.
    pub shadow: config::Shadow,
    pub components: Vec<Component>,
    /// The part of the panel each component is in, one for each.
    pub parts: Vec<Part>,
    /// The shape of the box round each component that
    /// [`capsuled`](Self::capsuled) marks.
    pub capsule: Option<config::Capsule>,
    /// Whether each component has a capsule round it, one for each.
    pub capsuled: Vec<bool>,
    /// What each component draws with, one for each; one without draws
    /// with the shell's pen, as in a panel made by hand.
    pub looks: Vec<Own>,
    /// The frame it sits inside, which draws its body and keeps its room,
    /// so that the two curve into each other.
    pub frame: Option<Frame>,
    /// Only the bar's ever hides. The room it keeps changes apart from its
    /// surface, so that a peek over a window, which keeps the hidden bar's
    /// room, lays no window out again.
    pub thinning: Thinning,
}

/// Where along the panel a component goes: in from its start, round its
/// middle, or in from its end, each part in the order its components come,
/// and the parts in the order they come along the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Start,
    Middle,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Top,
    Left,
    Right,
    Bottom,
    Center,
}

impl Orientation {
    pub fn along(self, (w, h): (f32, f32)) -> f32 {
        match self {
            Orientation::Horizontal => w,
            Orientation::Vertical => h,
        }
    }

    pub fn across(self, (w, h): (f32, f32)) -> f32 {
        match self {
            Orientation::Horizontal => h,
            Orientation::Vertical => w,
        }
    }

    /// The width and the height of what is `along` long along a panel of
    /// this orientation and `across` thick across it.
    pub fn size(self, along: f32, across: f32) -> (f32, f32) {
        match self {
            Orientation::Horizontal => (along, across),
            Orientation::Vertical => (across, along),
        }
    }
}

impl From<Anchor> for engine::Anchor {
    fn from(anchor: Anchor) -> Self {
        match anchor {
            Anchor::Top => engine::Anchor::TOP,
            Anchor::Bottom => engine::Anchor::BOTTOM,
            Anchor::Left => engine::Anchor::LEFT,
            Anchor::Right => engine::Anchor::RIGHT,
            Anchor::Center => engine::Anchor::empty(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Clock(Clock),
    Net(Net),
    Stats(Stats),
    Launcher(Launcher),
    Os(Os),
    Sound(crate::widgets::sound::Sound),
    Brightness(crate::widgets::brightness::Brightness),
    Tray(crate::widgets::tray::Tray),
    Workspaces(crate::widgets::workspaces::Workspaces),
    Layout(crate::widgets::layout::Layout),
    Network(crate::widgets::network::Network),
    Bluetooth(crate::widgets::bluetooth::Bluetooth),
    Updates(crate::widgets::updates::Updater),
    Notifications(crate::widgets::notifications::Bell),
    Power(crate::widgets::power::Power),
    Battery(crate::widgets::battery::Battery),
    PowerMode(crate::widgets::powermode::PowerMode),
    Nzxt(crate::widgets::nzxt::Nzxt),
    Gamemode(crate::widgets::gamemode::Gamemode),
    Video(crate::widgets::video::Video),
    Player(crate::widgets::player::NowPlaying),
    /// Room along the bar, this long.
    Spacer(f32),
}

/// The shortest a bar gets, as a share of the monitor's length along it: a
/// shorter one holds hardly anything, and would grow far beyond what it is
/// for every panel.
pub const SHORTEST: f32 = 0.05;

/// How far short of its room a bar may fall and still span it, in
/// tonish's pixels. A length written to three places, as `changes.luau` writes
/// one, or by hand from a monitor's rounded size, falls short of a monitor
/// whose length at the zoom is a fraction by less than this, and half a
/// pixel split over both ends of a centred bar doesn't show.
pub(crate) const SPANS_WITHIN: f32 = 0.5;

/// How long a bar is on an edge `along` long with `room` for it there: one
/// as long as the room, or longer, or within [`SPANS_WITHIN`] of it, spans
/// the edge, which is `None`.
pub(crate) fn bar_length(bar: &config::Bar, along: f32, room: f32) -> Option<f32> {
    (bar.length > 0.0 && bar.length < room - SPANS_WITHIN)
        .then_some(bar.length.max(SHORTEST * along))
}

/// The bar's corners and its line, before they are fitted to its thickness.
pub(crate) fn bar_edges(config: &Config) -> Edges {
    Edges {
        radii: config.bar.radius,
        inverse_radius: config.bar.inverse_radius,
        border: config.border,
        border_color: config.border_color,
        glow: config.border_glow,
        gradient: config.border_gradient,
        pulse: Pulse::of(&config.border_pulse),
        reach: config.line_reach(),
    }
}

/// The layout stays in code until the settings describe it; they only shape
/// the one panel. Each orientation goes to an edge it lies along, so that
/// the panel reserves its room and windows stay clear of it.
/// A monitor `screen` large, in logical pixels, at `scale` physical pixels
/// to one, exactly.
pub fn layout(config: &Config, screen: (f32, f32), scale: f32, fonts: &mut Fonts) -> Vec<Panel> {
    let bar = config.bar;
    // Measured in the settings' font, as they will be drawn.
    fonts.choose(&config.font);
    let anchor = match bar.orientation {
        Orientation::Horizontal => Anchor::Top,
        Orientation::Vertical => Anchor::Left,
    };
    // The room along its edge is inside the frame where a gap keeps it off
    // the frame.
    let along = bar.orientation.along(screen);
    let frame = Frame::new(config, scale);
    let inset = frame
        .filter(|_| bar.gap > 0.0)
        .map_or(0.0, |f| f.inner_edge());
    let room = along - 2.0 * inset;
    let mut panel = Panel {
        anchor,
        orientation: bar.orientation,
        thickness: bar.thickness,
        length: bar_length(&bar, along, room),
        gap: bar.gap,
        edges: bar_edges(config),
        shadow: config.shadow,
        components: Vec::new(),
        parts: Vec::new(),
        capsule: Some(config.widgets.capsule),
        capsuled: Vec::new(),
        looks: Vec::new(),
        frame,
        thinning: Thinning::default(),
    };
    let widgets = &config.widgets;
    // A widget has the bar's room in a capsule as without one: the capsule
    // fits round it.
    let fit = Fit::new(bar.orientation, bar.thickness);
    for (part, names) in [
        (Part::Start, &widgets.left),
        (Part::Middle, &widgets.center),
        (Part::End, &widgets.right),
    ] {
        for name in names {
            // Room needs no box round it, which would show it as a widget.
            let capsuled = !crate::widgets::is_spacer(name)
                && (widgets.capsule.show || own_capsule(name, config));
            if let Some(mut c) = component(name, config, fit, fonts) {
                if let Component::Launcher(l) = &mut c {
                    l.hold(&config.launcher);
                }
                panel.components.push(c);
                panel.parts.push(part);
                panel.capsuled.push(capsuled);
                panel.looks.push(Own::of(name, config));
            }
        }
    }
    panel.edges = panel.edges.fit(bar.thickness, panel.side());
    vec![panel]
}

/// Whether widget `name`'s own settings give it a capsule.
fn own_capsule(name: &str, config: &Config) -> bool {
    match name {
        "net" => config.net.capsule,
        "system" => config.system.capsule,
        "gpu" => config.gpu.capsule,
        "disks" => config.disks.capsule,
        "launcher" => config.launcher.capsule,
        "clock" => config.clock.capsule,
        "os" => config.os.capsule,
        "sound" => config.sound.capsule,
        "brightness" => config.brightness.capsule,
        "tray" => config.tray.capsule,
        "workspaces" => config.workspaces.capsule,
        "layout" => config.layout.capsule,
        "network" => config.network.capsule,
        "bluetooth" => config.bluetooth.capsule,
        "updates" => config.updates.capsule,
        "notifications" => config.notifications.capsule,
        "power" => config.power.capsule,
        "battery" => config.battery.capsule,
        "powermode" => config.powermode.capsule,
        "nzxt" => config.nzxt.capsule,
        "gamemode" => config.gamemode.capsule,
        "video" => config.video.capsule,
        "player" => config.player.capsule,
        _ => false,
    }
}

/// Widget `name` as `config` has it, fitted to `fit`, or none for a name
/// that is no widget. Made in its own look, in its font, since it measures
/// its text as it is made, so that laying out the bar needs none.
pub fn component(name: &str, config: &Config, fit: Fit, fonts: &mut Fonts) -> Option<Component> {
    let own = Own::of(name, config);
    own.measure(fonts, |fonts| made(name, config, &own, fonts, own.fit(fit)))
}

/// As [`component`], once its look's font is chosen and its fit scaled.
fn made(name: &str, config: &Config, own: &Own, fonts: &mut Fonts, fit: Fit) -> Option<Component> {
    if let Some(k) = crate::widgets::spacer_kind(name) {
        return Some(Component::Spacer(config.spacers()[k].width * fit.zoom));
    }
    let size = config.font.size;
    let symbols = &own.symbols;
    match name {
        "os" => Some(Component::Os(Os::new(&config.os, symbols, size, fit))),
        "tray" => Some(Component::Tray(crate::widgets::tray::Tray::new(
            &config.tray,
            symbols,
            size,
            fit,
        ))),
        "network" => Some(Component::Network(crate::widgets::network::Network::new(
            &config.network,
            symbols,
            size,
            fit,
        ))),
        "bluetooth" => Some(Component::Bluetooth(
            crate::widgets::bluetooth::Bluetooth::new(&config.bluetooth, symbols, size, fit),
        )),
        "updates" => Some(Component::Updates(crate::widgets::updates::Updater::new(
            &config.updates,
            symbols,
            size,
            fit,
            &config.launcher.run.terminal,
        ))),
        "notifications" => Some(Component::Notifications(
            crate::widgets::notifications::Bell::new(&config.notifications, symbols, size, fit),
        )),
        "power" => Some(Component::Power(crate::widgets::power::Power::new(
            &config.power,
            symbols,
            size,
            fit,
            crate::widgets::power::least_height(config, fonts),
        ))),
        "battery" => Some(Component::Battery(crate::widgets::battery::Battery::new(
            &config.battery,
            symbols,
            size,
            fit,
            fonts,
        ))),
        "powermode" => Some(Component::PowerMode(
            crate::widgets::powermode::PowerMode::new(symbols, size, fit),
        )),
        "gamemode" => Some(Component::Gamemode(
            crate::widgets::gamemode::Gamemode::new(symbols, size, fit),
        )),
        "video" => Some(Component::Video(crate::widgets::video::Video::new(
            &config.video,
            symbols,
            size,
            fit,
            config.panel.radius,
        ))),
        "player" => Some(Component::Player(crate::widgets::player::NowPlaying::new(
            symbols, size, fit,
        ))),
        "nzxt" => Some(Component::Nzxt(crate::widgets::nzxt::Nzxt::new(
            &config.nzxt,
            symbols,
            size,
            fit,
            fonts,
        ))),
        "workspaces" => Some(Component::Workspaces(
            crate::widgets::workspaces::Workspaces::new(&config.workspaces, size, fit),
        )),
        "layout" => Some(Component::Layout(crate::widgets::layout::Layout::new(
            &config.layout,
            symbols,
            size,
            fit,
            fonts,
        ))),
        "sound" => Some(Component::Sound(crate::widgets::sound::Sound::new(
            &config.sound,
            symbols,
            size,
            fit,
            fonts,
        ))),
        "brightness" => Some(Component::Brightness(
            crate::widgets::brightness::Brightness::new(
                &config.brightness,
                symbols,
                size,
                fit,
                fonts,
            ),
        )),
        "net" => Some(Component::Net(Net::new(&config.net, fit, size, fonts))),
        "system" => Some(Component::Stats(Stats::system(
            &config.system,
            symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "gpu" => Some(Component::Stats(Stats::gpu(
            &config.gpu,
            symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "disks" => Some(Component::Stats(Stats::disks(
            &config.disks,
            symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "launcher" => Some(Component::Launcher(Launcher::new(
            &config.launcher,
            symbols,
            size,
            fit,
        ))),
        "clock" => Some(Component::Clock(Clock::new(
            &config.clock,
            size,
            fonts,
            fit,
        ))),
        _ => None,
    }
}

/// A capsule `w` by `h` round a widget whose middle is `center`, round as
/// `c` has it but no rounder than half its height, in `ink`.
pub fn draw_capsule(
    scene: &mut Scene,
    center: Point,
    (w, h): (f32, f32),
    c: config::Capsule,
    ink: Rgba,
) {
    let r = c.radius.min(w.min(h) / 2.0);
    let body = RoundedRect {
        p0: Point::new(center.x - w / 2.0, center.y - h / 2.0),
        p1: Point::new(center.x + w / 2.0, center.y + h / 2.0),
        radii: [r; 4],
        color: ink.alpha(0.06),
    };
    scene.push(body);
    if c.border > 0.0 {
        let line = ink.alpha(0.22);
        scene.push(
            RoundedRect {
                color: line,
                ..body
            }
            .outline(c.border, line),
        );
    }
}

impl Panel {
    /// Along the edge it is anchored to, as a bar is, rather than across
    /// it or in the middle of the monitor. Only such a panel reserves room,
    /// because layer-shell only lets a surface anchored to an edge do so.
    pub fn along_edge(&self) -> bool {
        match self.anchor {
            Anchor::Top | Anchor::Bottom => self.orientation == Orientation::Horizontal,
            Anchor::Left | Anchor::Right => self.orientation == Orientation::Vertical,
            Anchor::Center => false,
        }
    }

    pub fn spans(&self) -> bool {
        self.along_edge() && self.length.is_none()
    }

    /// Against its edge, with no gap: its side there lies on the monitor's
    /// edge, where a line would show as a stripe along it.
    pub fn touches(&self) -> bool {
        self.along_edge() && self.gap == 0.0
    }

    /// How far past the monitor's edge its back reaches, which cuts off
    /// its line there: the line's width where it touches its edge but has
    /// no concave corners there, which would hide that line already.
    pub fn back_past(&self) -> f32 {
        if self.touches() && !self.hangs() {
            self.edges.border
        } else {
            0.0
        }
    }

    /// Touching its edge without spanning it, so that its corners there
    /// curve out into the edge.
    pub fn hangs(&self) -> bool {
        self.along_edge() && !self.spans() && self.gap == 0.0 && self.edges.inverse_radius > 0.0
    }

    /// The side of its edge the panel is on.
    pub fn side(&self) -> Side {
        match (self.anchor, self.orientation) {
            (Anchor::Bottom, _) => Side::Above,
            (Anchor::Right, _) => Side::Left,
            (Anchor::Left, _) | (Anchor::Center, Orientation::Vertical) => Side::Right,
            (Anchor::Top, _) | (Anchor::Center, Orientation::Horizontal) => Side::Below,
        }
    }

    /// Room at each end of the surface, beside its fill: for its line, and
    /// where it hangs, for the concave corners, whose line lies inside the
    /// fill's curve.
    pub fn room(&self) -> f32 {
        if self.spans() {
            return 0.0;
        }
        let concave = if self.hangs() {
            self.edges.inverse_radius
        } else {
            0.0
        };
        concave.max(self.edges.border)
    }

    /// How far its line takes it from its edge, before its thickness: the
    /// line's width where it shows one on its back, and 0 against its edge,
    /// where it shows none.
    fn back_line(&self) -> f32 {
        if self.touches() {
            0.0
        } else {
            self.edges.border
        }
    }

    /// Across, its surface's depth: its own, or the hidden bar's edge while
    /// its surface is the edge's. Cards, the notifications' column and the
    /// frame hang from where it ends.
    pub fn depth(&self) -> f32 {
        if self.thinning.surface {
            self.edge_depth()
        } else {
            self.own_depth()
        }
    }

    /// Across, the room it keeps for windows: its own depth, or the hidden
    /// depth while it keeps only that.
    pub fn room_depth(&self) -> f32 {
        if self.thinning.room {
            self.hidden_depth()
        } else {
            self.own_depth()
        }
    }

    /// Across, its thickness and its line on either side where it shows
    /// one. On whole pixels, as the surface's size is, so that what hangs
    /// from it hangs from where the surface ends: past a 22 px bar's line
    /// of 1.5, from 23.5, a card's concave corners left a row bare beside
    /// the bar's line, which the surface cut off at 23.
    pub fn own_depth(&self) -> f32 {
        (self.thickness + self.edges.border + self.back_line()).floor()
    }

    /// Across, how deep it is drawn once hidden, on whole pixels as
    /// [`Panel::own_depth`] is: nothing, or against a frame without a gap,
    /// the frame's edge, which is its body there and which anything less
    /// would leave a step in; never deeper than the panel itself.
    pub fn hidden_depth(&self) -> f32 {
        let frame = (self.frame)
            .filter(|_| self.gap == 0.0)
            .map_or(0.0, |f| f.inner_edge());
        frame.floor().min(self.own_depth())
    }

    /// Across, its surface's depth once hidden: the hidden depth, and at
    /// least [`EDGE`], which brings it back.
    fn edge_depth(&self) -> f32 {
        self.hidden_depth().max(EDGE).min(self.own_depth())
    }

    /// Hidden all the way into its edge, with no frame to keep its body: its
    /// surface lies on the monitor's edge whatever its gap, where a pointer
    /// pushed against the edge finds it rather than a line some pixels in.
    fn gone(&self) -> bool {
        self.thinning.surface && self.frame.is_none()
    }

    /// How far its surface lies from its edge: past its gap and the frame,
    /// or not at all once it has gone.
    fn off_edge(&self) -> f32 {
        if self.gone() {
            0.0
        } else {
            self.inset() + self.gap
        }
    }

    /// Across, how deep it is drawn now, its line included, on its way
    /// between its own depth and the hidden one.
    fn drawn_depth(&self) -> f32 {
        let own = self.own_depth();
        own + (self.hidden_depth() - own) * self.thinning.drawn
    }

    /// Its thickness inside its line as it is drawn now: thinner by as much
    /// as it is drawn less deep, and none once only its line is left, which
    /// folds away last.
    fn drawn_thickness(&self) -> f32 {
        (self.thickness - (self.own_depth() - self.drawn_depth())).max(0.0)
    }

    /// What it draws of its components: every one, and none once hidden.
    pub fn shown_components(&self) -> impl Iterator<Item = &Component> {
        let hidden = self.thinning.drawn >= 1.0;
        (self.components.iter()).filter(move |_| !hidden)
    }

    /// Whether `at` on its surface is on it as it is drawn now: while it
    /// hides or grows, its surface reaches past it, and takes the pointer
    /// there all the same. Hidden, the whole edge it leaves is.
    pub fn on_drawn(&self, at: (f32, f32)) -> bool {
        if self.thinning.surface {
            return true;
        }
        let across = self.orientation.across(at);
        match self.side() {
            Side::Below | Side::Right => across < self.drawn_depth(),
            Side::Above | Side::Left => across >= self.depth() - self.drawn_depth(),
        }
    }

    /// The depth of its surface `size` large, which it is drawn on: the
    /// hidden edge's where the surface is nearer that than its own. The
    /// first frame after [`Thinning::surface`] has changed comes at the
    /// size from before, until the compositor has the surface's new one,
    /// and a frame drawn for the size the panel asks for would show the
    /// whole bar for it.
    fn surface_depth(&self, size: (f32, f32)) -> f32 {
        let (own, edge) = (self.own_depth(), self.edge_depth());
        if self.orientation.across(size) < (own + edge) / 2.0 {
            edge
        } else {
            own
        }
    }

    /// Where its fill starts across its surface, `size` large, from the
    /// surface's top or left, whichever side of it is on. What
    /// [`Panel::own_depth`] leaves off goes from its back, where a touching
    /// bar shows no line, so that its line on its inner side keeps its
    /// width and ends at the surface's edge. Its back stays where it is as
    /// it thins, and its inner side moves.
    fn fill_start(&self, size: (f32, f32)) -> f32 {
        match self.side() {
            Side::Below | Side::Right => self.own_depth() - self.thickness - self.edges.border,
            Side::Above | Side::Left => {
                self.edges.border + (self.surface_depth(size) - self.drawn_depth())
            }
        }
    }

    /// Its fill on the monitor, `screen` large, by its top-left and
    /// bottom-right corners: its thickness and its length, inside its line.
    pub fn fill_on(&self, screen: (f32, f32)) -> [Point; 2] {
        let (x, y) = self.origin(screen);
        self.fill(self.size(screen))
            .map(|p| Point::new(x + p.x, y + p.y))
    }

    /// As [`Panel::fill_on`], on its surface, `size` large: on a surface
    /// deeper than [`Panel::depth`], as a zoom can land it, on to its inner
    /// end, inside its line, where it is drawn as deep as its surface.
    fn fill(&self, size: (f32, f32)) -> [Point; 2] {
        let (room, start) = (self.room(), self.fill_start(size));
        let length = self.orientation.along(size);
        // At a zoom the engine lands the surface's inner end, where the room
        // it keeps for windows ends, on a whole logical pixel, which can lie
        // past the thickness, as `crate::landing` describes: 22 pixels at
        // 1.25 are 27.5 logical ones, and the room 28. The fill reaches it,
        // up to its line, rather than leave what lies behind the surface
        // showing between it and a window. `size` is the box that landed, so
        // the edge isn't worked out again here. Drawn thinner than its
        // surface, as it thins or grows, it stops where it is drawn to.
        let whole = self.drawn_depth() >= self.surface_depth(size);
        let inner = match self.side() {
            Side::Below | Side::Right if whole => self.orientation.across(size) - self.edges.border,
            _ => 0.0,
        };
        let (a0, a1, c0, c1) = (
            room,
            length - room,
            start,
            (start + self.drawn_thickness()).max(inner),
        );
        match self.orientation {
            Orientation::Horizontal => [Point::new(a0, c0), Point::new(a1, c1)],
            Orientation::Vertical => [Point::new(c0, a0), Point::new(c1, a1)],
        }
    }

    /// How far in from the monitor's edges the frame puts it: by the
    /// frame's width when a gap keeps it off the frame, and not at all
    /// without a gap, where it takes the frame's place along its edge.
    pub fn inset(&self) -> f32 {
        self.frame
            .filter(|_| self.gap > 0.0)
            .map_or(0.0, |f| f.inner_edge())
    }

    /// Inside a frame, without a gap, and no thicker than the frame: its
    /// inner edge runs on into the frame's as one straight edge, and a card
    /// docks along all of it.
    pub fn merges(&self) -> bool {
        self.frame
            .is_some_and(|f| self.gap == 0.0 && !self.spans() && self.thickness <= f.width + 0.5)
    }

    /// How far in from its ends, along its far side, what hangs from it
    /// stops: past its rounded corners there, or, spanning a frame, past the
    /// frame's sides and the curves into them, which a gap keeps to half its
    /// width, as [`frame::Layout`](crate::frame::Layout) does. In the order
    /// along the edge, as the monitor counts along it.
    pub fn far_corners(&self) -> (f32, f32) {
        if let Some(f) = self.frame
            && self.spans()
        {
            let end = if self.gap > 0.0 {
                f.inner_radius().min(self.gap / 2.0)
            } else {
                f.inner_radius() + f.inner_edge()
            };
            return (end, end);
        }
        let [a, b] = hang::far(self.side()).map(|i| self.edges.radii[i]);
        (a, b)
    }

    /// Its corners on its back, along what it is anchored to, in the order
    /// along its edge, as [`Panel::far_corners`] gives those on its far
    /// side.
    pub fn back_corners(&self) -> (f32, f32) {
        let [a, b] = hang::near(self.side()).map(|i| self.edges.radii[i]);
        (a, b)
    }

    pub fn content(&self) -> f32 {
        let lengths: f32 = (0..self.components.len()).map(|k| self.span(k)).sum();
        let gaps = GAP * self.components.len().saturating_sub(1) as f32;
        END + lengths + gaps + END
    }

    /// The surface's size: the panel, its line, and the room for its
    /// concave corners.
    pub fn size(&self, screen: (f32, f32)) -> (f32, f32) {
        let inside = 2.0 * self.inset();
        let length = if self.spans() {
            self.orientation.along(screen) - inside
        } else {
            self.length.unwrap_or_else(|| self.content()) + 2.0 * self.room()
        };
        self.orientation.size(length, self.depth())
    }

    /// Its surface on the monitor, by its top-left and bottom-right corners.
    pub fn rect(&self, screen: (f32, f32)) -> [Point; 2] {
        let (x, y) = self.origin(screen);
        let (w, h) = self.size(screen);
        [Point::new(x, y), Point::new(x + w, y + h)]
    }

    /// Where the panel's surface lies on the monitor, as its top-left
    /// corner: against its edge, past its gap and the frame, and centred
    /// along it in whole pixels, as wlroots centres a surface anchored to
    /// one edge and as [`surface`](Self::surface) places it inside a frame.
    /// Without a frame, another program's surface keeping room on the same
    /// edge would move the panel without this knowing.
    pub fn origin(&self, screen: (f32, f32)) -> (f32, f32) {
        let (w, h) = self.size(screen);
        let (w, h) = (w as u32 as i32, h as u32 as i32);
        let (sw, sh) = (screen.0 as i32, screen.1 as i32);
        let centre = |total: i32, length: i32| ((total - length) / 2) as f32;
        let (x, y) = (centre(sw, w), centre(sh, h));
        // On whole pixels, as `surface` gives the margin.
        let g = self.off_edge().floor();
        match self.anchor {
            Anchor::Top => (x, g),
            Anchor::Bottom => (x, (sh - h) as f32 - g),
            Anchor::Left => (g, y),
            Anchor::Right => ((sw - w) as f32 - g, y),
            Anchor::Center => (x, y),
        }
    }

    /// On a frame's [grid](Frame::grid), the bar's is grown out onto it.
    pub fn surface(&self, screen: (f32, f32)) -> SurfaceSpec {
        let spec = self.boxed(screen);
        match self.frame {
            Some(f) if f.gridded() && self.along_edge() => f.on_grid(spec, screen),
            _ => spec,
        }
    }

    /// Its surface as its box and its shadow alone, in tonish's pixels.
    pub fn boxed(&self, screen: (f32, f32)) -> SurfaceSpec {
        let (t, b, l, r) = (
            engine::Anchor::TOP,
            engine::Anchor::BOTTOM,
            engine::Anchor::LEFT,
            engine::Anchor::RIGHT,
        );
        let edge = engine::Anchor::from(self.anchor);
        let (w, h) = self.size(screen);
        // Inside a frame, a shorter bar is placed from the monitor's start
        // along its edge, where `origin` has it, rather than centred by the
        // compositor, so that its ends land where the frame's tiles beside
        // it start. At a zoom its length in logical pixels can leave half a
        // pixel to centre, which Hyprland 0.57 rounds up on a monitor right
        // of the origin and down on one left of it, leaving a pixel of the
        // wallpaper between the bar and a tile. Without a frame the bar
        // keeps room, which a surface anchored to a corner can't.
        let placed = self.frame.is_some() && self.along_edge() && !self.spans();
        let start = match self.orientation {
            Orientation::Horizontal => l,
            Orientation::Vertical => t,
        };
        let (anchor, size) = match (self.spans(), self.orientation) {
            (true, Orientation::Horizontal) => (edge | l | r, (0, h as u32)),
            (true, Orientation::Vertical) => (edge | t | b, (w as u32, 0)),
            (false, _) if placed => (edge | start, (w as u32, h as u32)),
            (false, _) => (edge, (w as u32, h as u32)),
        };
        // The compositor adds the margin to the room the panel reserves.
        // Inside a frame, the frame's rooms keep it, and the panel keeps none,
        // so that no room another surface keeps first can move it.
        let exclusive = match (self.frame, self.along_edge()) {
            (Some(_), _) => -1,
            (None, true) => self.room_depth() as i32,
            (None, false) => 0,
        };
        let g = self.off_edge() as i32;
        let ends = if self.spans() { self.inset() as i32 } else { 0 };
        let (x, y) = self.origin(screen);
        let (x, y) = if placed {
            (x as i32, y as i32)
        } else {
            (ends, ends)
        };
        let margin = match self.anchor {
            Anchor::Top => (g, ends, 0, x),
            Anchor::Right => (y, g, ends, 0),
            Anchor::Bottom => (0, ends, g, x),
            Anchor::Left => (y, 0, ends, g),
            Anchor::Center => (0, 0, 0, 0),
        };
        SurfaceSpec {
            name: "panel",
            layer: Layer::Top,
            anchor,
            size,
            exclusive,
            margin,
            shade: self.shade(anchor, margin),
            input: true,
            through: None,
            // Inside a frame, its body is part of the frame's shape, which
            // the CPU draws.
            gpu: self.frame.is_none(),
            logical: false,
        }
    }

    /// The band for its shadow and its glow, as [`Edges::band`] sizes it: a
    /// bar against its edge gets none there, one that spans it none at its
    /// ends, and a shorter bar the same at both ends. Inside a frame, none:
    /// the frame's tiles draw its body under its surface, over which its
    /// shadow would fall, and its glow beside it.
    fn shade(&self, anchor: engine::Anchor, margin: (i32, i32, i32, i32)) -> (u32, u32, u32, u32) {
        if self.frame.is_some() {
            return (0, 0, 0, 0);
        }
        self.edges.band(&self.shadow, anchor, margin)
    }

    pub fn draw(&self, scene: &mut Scene, size: (f32, f32), pen: &mut Pen) {
        let t = pen.theme;
        // Hidden, it leaves only an edge that shows nothing, shadow and all.
        if self.frame.is_none() && self.drawn_depth() > 0.0 {
            // Spanning, its ends lie on the monitor's sides, and touching its
            // edge, its back on that edge: its line runs past them, where the
            // surface cuts it off.
            let (side, hangs) = (self.side(), self.hangs());
            let away = match side {
                Side::Below => Point::new(0.0, 1.0),
                Side::Above => Point::new(0.0, -1.0),
                Side::Right => Point::new(1.0, 0.0),
                Side::Left => Point::new(-1.0, 0.0),
            };
            // Once only its line is left, the line folds into the edge
            // too, rather than stay a border's width deep around a fill of
            // none until the bar has gone.
            let past = (self.own_depth() - self.drawn_depth() - self.thickness).max(0.0);
            let whole = hang::grown(self.fill(size), side, hangs, self.edges.border)
                .map(|p| Point::new(p.x - away.x * past, p.y - away.y * past));
            // Fitted to how thick it is drawn, as `layout` fits them to its
            // thickness: as it folds, a shorter bar's concave corners would
            // hang past it, and round corners overlap.
            let edges = (self.edges).fit(self.drawn_thickness(), side).outside();
            // Its last pixels fade their shadow with them: at full strength
            // under a body less than a pixel deep, the shadow alone would
            // show as a thin bar along the edge.
            let reach = self.shadow.reach(away).max(1) as f32;
            let shadow = self.shadow.faded(self.drawn_depth() / reach);
            if shadow.casts() {
                hang::shadow(scene, whole, side, hangs, edges, 0.0, &shadow);
            }
            // Its glow fades with its last pixels too, as its shadow does.
            let lit = self.edges.lit(pen.pulse);
            if let Some(glow) = lit.glow(t, pen.place) {
                let glow = glow.faded(self.drawn_depth() / glow.width.max(1.0));
                hang::glow(scene, whole, side, hangs, edges, 0.0, &glow);
            }
            hang::draw(
                scene,
                whole,
                side,
                hangs,
                edges,
                0.0,
                t.surface,
                lit.line(t, pen.place),
            );
        }
        // The widgets fade out early as it hides, and in late as it grows,
        // once there is room for them.
        let shown = smoothstep(0.45, 1.0, 1.0 - self.thinning.drawn);
        if shown > 0.0 {
            let from = scene.shapes.len();
            self.draw_contents(scene, size, Point::new(0.0, 0.0), pen);
            if shown < 1.0 {
                scene.fade(from, shown);
            }
        }
    }

    /// What it holds, on a surface `size` large, its own at `origin` on
    /// the one drawn on.
    pub fn draw_contents(&self, scene: &mut Scene, size: (f32, f32), origin: Point, pen: &mut Pen) {
        let field = self.open_field(size);
        // What the field covers fades out early in its opening, and in again
        // late in its closing, so that the field's edge never runs into a
        // widget at its full strength.
        let shown = field.map_or(1.0, |f| 1.0 - smoothstep(0.05, 0.45, f.opened));
        // Resting while the body folds round them, they would show past it.
        let outer = (self.folds_round() && self.thinning.drawn > 0.0).then(|| {
            let [p0, p1] = self.fill(size);
            let at = |p: Point| Point::new(origin.x + p.x, origin.y + p.y);
            clip(scene, [at(p0), at(p1)], [0.0; 4])
        });
        // The field last, so that it lies over what it covers.
        let order = (0..self.components.len())
            .filter(|&k| field.is_none_or(|f| f.k != k))
            .chain(field.map(|f| f.k));
        for k in order {
            let c = &self.components[k];
            let (x, y) = self.middle(k, size);
            let center = Point::new(origin.x + x, origin.y + y);
            let from = scene.shapes.len();
            // A launcher without its icon takes no room, and has nothing
            // to hold.
            let held = c.length() > 0.0;
            if let Some(capsule) = self.capsule.filter(|_| self.capsuled[k] && held) {
                self.draw_capsule(scene, center, (self.span(k), c.across()), capsule, pen);
            }
            self.as_own(k, pen, |pen| match (c, field) {
                // Its capsule, which the field takes the place of, fades
                // with what the field covers.
                (Component::Launcher(l), Some(f)) if f.k == k => {
                    scene.fade(from, shown);
                    l.draw_on_bar(scene, center, f.room, f.opened, pen);
                }
                _ => {
                    c.draw(scene, center, pen);
                    if field.is_some_and(|f| self.covered(k, f, size)) {
                        scene.fade(from, shown);
                    }
                }
            });
        }
        if let Some(outer) = outer {
            scene.set_window(outer);
        }
    }

    /// Runs `draw` with the pen component `k` draws with on the bar.
    fn as_own(&self, k: usize, pen: &mut Pen, draw: impl FnOnce(&mut Pen)) {
        match self.looks.get(k) {
            Some(own) => own.on_bar(pen, draw),
            None => draw(pen),
        }
    }

    /// The bar's own launcher, while its field is open along the panel.
    fn open_field(&self, size: (f32, f32)) -> Option<Field> {
        let (k, l) = self
            .components
            .iter()
            .enumerate()
            .find_map(|(k, c)| match c {
                Component::Launcher(l) => Some((k, l)),
                _ => None,
            })?;
        let opened = l.opened();
        if opened <= 0.0 {
            return None;
        }
        let room = self.field_room(k, size)?;
        Some(Field { k, room, opened })
    }

    /// The ends of the field of component `k`, the bar's own launcher,
    /// fully open, in logical pixels along the panel from the launcher's
    /// middle, on a surface `size` large; none where the field doesn't open
    /// along the panel.
    ///
    /// Worked out from where everything is now rather than once with the
    /// layout, since the workspaces, the tray and the updates change their
    /// lengths as they go, and the parts' ends with them.
    pub fn field_room(&self, k: usize, size: (f32, f32)) -> Option<(f32, f32)> {
        let Component::Launcher(l) = self.components.get(k)? else {
            return None;
        };
        let room = l.room_on_bar()?;
        let o = self.orientation;
        let middle = o.along(self.middle(k, size));
        let half = l.length() / 2.0;
        let (a, b) = (middle - half, middle + half);
        let length = o.along(size);
        let (start, end) = (self.room() + END, length - self.room() - END);
        // Spacers count among what the other parts hold, since the room one
        // keeps at a part's edge is room the user asked for; what takes no
        // room doesn't.
        let part = self.part(k);
        let others = (0..self.components.len()).filter(|&i| self.span(i) > 0.0);
        let (mut before, mut after) = (start, end);
        for i in others {
            let m = o.along(self.middle(i, size));
            let h = self.span(i) / 2.0;
            match self.part(i).cmp(&part) {
                std::cmp::Ordering::Less => before = before.max(m + h + GAP),
                std::cmp::Ordering::Greater => after = after.min(m - h - GAP),
                std::cmp::Ordering::Equal => {}
            }
        }
        let reach = l.reach();
        // In the middle part, round its middle where it fits, and otherwise
        // moved toward the room there is rather than cut short on one side.
        let centred = |lo: f32, hi: f32| {
            let w = reach.min(hi - lo).max(0.0);
            let s = (middle - w / 2.0).clamp(lo, (hi - w).max(lo));
            (s, s + w)
        };
        let (r0, r1) = match (room, part) {
            (LauncherRoom::Over, Part::Start) => (a, (a + reach).min(end)),
            (LauncherRoom::Over, Part::End) => ((b - reach).max(start), b),
            (LauncherRoom::Over, Part::Middle) => centred(start, end),
            (LauncherRoom::Rest, Part::Start) => (a, (a + reach).min(after)),
            (LauncherRoom::Rest, Part::End) => ((b - reach).max(before), b),
            (LauncherRoom::Rest, Part::Middle) => centred(before, after),
            (LauncherRoom::Part, Part::Start) => (start, after),
            (LauncherRoom::Part, Part::End) => (before, end),
            (LauncherRoom::Part, Part::Middle) => (before, after),
        };
        // Never shorter than the widget, even where the next part leaves no
        // room: the field opens out of the glass, so it covers that at
        // least.
        Some((r0.min(a) - middle, r1.max(b) - middle))
    }

    /// Whether the open `field` covers component `k`, which then fades out
    /// under it and takes no clicks.
    fn covered(&self, k: usize, field: Field, size: (f32, f32)) -> bool {
        if k == field.k || self.span(k) <= 0.0 {
            return false;
        }
        let o = self.orientation;
        let at = o.along(self.middle(field.k, size));
        let (r0, r1) = (at + field.room.0, at + field.room.1);
        let m = o.along(self.middle(k, size));
        let h = self.span(k) / 2.0;
        m + h > r0 && m - h < r1
    }

    /// How far along the panel from the middle of the widget named `name`
    /// the middle of its field's room is, on a surface `size` large. Only
    /// the bar's own launcher has a field, and only where it opens along
    /// the panel.
    pub fn field_middle(&self, name: &str, size: (f32, f32)) -> Option<f32> {
        let k =
            (self.components.iter()).position(|c| c.widget().is_some_and(|w| w.name() == name))?;
        let (r0, r1) = self.field_room(k, size)?;
        Some((r0 + r1) / 2.0)
    }

    /// How much of the panel's length component `k` takes: its own, and the
    /// capsule's padding either side.
    fn span(&self, k: usize) -> f32 {
        let pad = (self.capsule)
            .filter(|_| self.capsuled.get(k).copied().unwrap_or(false))
            .map_or(0.0, |c| c.padding);
        self.components[k].length() + 2.0 * pad
    }

    /// The capsule round a component whose middle is `center`, which takes
    /// `span` along the panel and `inside` across it: its padding all round
    /// what it holds, but clear of the bar's edges.
    fn draw_capsule(
        &self,
        scene: &mut Scene,
        center: Point,
        (span, inside): (f32, f32),
        c: config::Capsule,
        pen: &Pen,
    ) {
        let room = self.thickness - 2.0 * CAPSULE_EDGE;
        let across = (inside + 2.0 * c.padding).min(room).max(4.0);
        let size = self.orientation.size(span, across);
        draw_capsule(scene, center, size, c, pen.theme.on_surface);
    }

    /// The middle of component `k` on the panel's surface, `size` large:
    /// the logo from its start, and the rest from its end, as a clock
    /// usually is, each in the order they come in.
    pub fn middle(&self, k: usize, size: (f32, f32)) -> (f32, f32) {
        let length = self.orientation.along(size);
        let room = self.room();
        let part = self.part(k);
        let taken = |range: std::ops::Range<usize>| -> f32 {
            range
                .filter(|&i| self.part(i) == part)
                .map(|i| self.span(i) + GAP)
                .sum()
        };
        let half = self.span(k) / 2.0;
        let along = match part {
            Part::Start => room + END + taken(0..k) + half,
            Part::End => length - room - END - taken(k + 1..self.components.len()) - half,
            Part::Middle => {
                let all = taken(0..self.components.len()) - GAP;
                length / 2.0 - all / 2.0 + taken(0..k) + half
            }
        };
        // Against its edge, it rides with its inner edge as it hides, which
        // its back stays behind on the sides where the fill starts at the
        // back, as if it slid out from behind the monitor's edge. Off it,
        // where the body folds into its own back, it stays where it rests,
        // and the body grows round it: riding there, it would slide across
        // the body with the popout's bounce.
        let ride = match self.side() {
            _ if self.folds_round() => 0.0,
            Side::Below | Side::Right => self.thickness - self.drawn_thickness(),
            Side::Above | Side::Left => 0.0,
        };
        self.orientation
            .size(along, self.rest_start(size) + self.thickness / 2.0 - ride)
    }

    /// Off its edge, its body folds into its own back as it hides, round
    /// components that stay where they rest, rather than into the
    /// monitor's edge with them.
    fn folds_round(&self) -> bool {
        !self.touches()
    }

    /// Where its fill starts across its surface, `size` large, as
    /// [`Panel::fill_start`] gives it, but where it rests off its edge
    /// however thin it is drawn.
    fn rest_start(&self, size: (f32, f32)) -> f32 {
        match self.side() {
            Side::Above | Side::Left if self.folds_round() => {
                self.edges.border + (self.surface_depth(size) - self.own_depth())
            }
            _ => self.fill_start(size),
        }
    }

    /// The part component `k` is in: one without one, as in a panel made by
    /// hand, goes at the end.
    fn part(&self, k: usize) -> Part {
        self.parts.get(k).copied().unwrap_or(Part::End)
    }

    /// The component at `at` on the panel's surface, `size` large: the
    /// launcher anywhere on its open field, and none on a widget the field
    /// covers, which shows faded or not at all.
    pub fn component_at(&self, at: (f32, f32), size: (f32, f32)) -> Option<usize> {
        let o = self.orientation;
        let field = self.open_field(size);
        if let Some(f) = field {
            let d = o.along(at) - o.along(self.middle(f.k, size));
            if (f.room.0..=f.room.1).contains(&d) {
                return Some(f.k);
            }
        }
        let k = (0..self.components.len()).find(|&k| {
            let middle = self.middle(k, size);
            let half = self.span(k) / 2.0;
            (o.along(at) - o.along(middle)).abs() <= half
        })?;
        (!field.is_some_and(|f| self.covered(k, f, size))).then_some(k)
    }
}

/// The bar's own launcher with its field open along the panel.
#[derive(Clone, Copy, Debug)]
struct Field {
    k: usize,
    /// As [`Panel::field_room`] gives it.
    room: (f32, f32),
    /// From 0, shut, to 1.
    opened: f32,
}

impl Component {
    /// How far across the bar it reaches, for the capsule round it.
    pub fn across(&self) -> f32 {
        match self {
            Component::Clock(c) => c.across(),
            Component::Net(n) => n.across(),
            Component::Stats(s) => s.across(),
            Component::Launcher(l) => l.across(),
            Component::Os(o) => o.across(),
            Component::Sound(s) => s.across(),
            Component::Brightness(b) => b.across(),
            Component::Tray(t) => t.across(),
            Component::Workspaces(w) => w.across(),
            Component::Layout(l) => l.across(),
            Component::Network(n) => n.across(),
            Component::Bluetooth(b) => b.across(),
            Component::Updates(u) => u.across(),
            Component::Notifications(b) => b.across(),
            Component::Power(p) => p.across(),
            Component::Battery(b) => b.across(),
            Component::PowerMode(p) => p.across(),
            Component::Nzxt(n) => n.across(),
            Component::Gamemode(g) => g.across(),
            Component::Video(v) => v.across(),
            Component::Player(p) => p.across(),
            Component::Spacer(_) => 0.0,
        }
    }

    pub fn length(&self) -> f32 {
        match self {
            Component::Clock(c) => c.length(),
            Component::Net(n) => n.length(),
            Component::Stats(s) => s.length(),
            Component::Launcher(l) => l.length(),
            Component::Os(o) => o.length(),
            Component::Sound(s) => s.length(),
            Component::Brightness(b) => b.length(),
            Component::Tray(t) => t.length(),
            Component::Workspaces(w) => w.length(),
            Component::Layout(l) => l.length(),
            Component::Network(n) => n.length(),
            Component::Bluetooth(b) => b.length(),
            Component::Updates(u) => u.length(),
            Component::Notifications(b) => b.length(),
            Component::Power(p) => p.length(),
            Component::Battery(b) => b.length(),
            Component::PowerMode(p) => p.length(),
            Component::Nzxt(n) => n.length(),
            Component::Gamemode(g) => g.length(),
            Component::Video(v) => v.length(),
            Component::Player(p) => p.length(),
            Component::Spacer(length) => *length,
        }
    }

    pub fn widget(&self) -> Option<&dyn Widget> {
        match self {
            Component::Spacer(_) => None,
            Component::Clock(c) => Some(c),
            Component::Net(n) => Some(n),
            Component::Stats(s) => Some(s),
            Component::Launcher(l) => Some(l),
            Component::Os(o) => Some(o),
            Component::Sound(s) => Some(s),
            Component::Brightness(b) => Some(b),
            Component::Tray(t) => Some(t),
            Component::Workspaces(w) => Some(w),
            Component::Layout(l) => Some(l),
            Component::Network(n) => Some(n),
            Component::Bluetooth(b) => Some(b),
            Component::Updates(u) => Some(u),
            Component::Notifications(b) => Some(b),
            Component::Power(p) => Some(p),
            Component::Battery(b) => Some(b),
            Component::PowerMode(p) => Some(p),
            Component::Nzxt(n) => Some(n),
            Component::Gamemode(g) => Some(g),
            Component::Video(v) => Some(v),
            Component::Player(p) => Some(p),
        }
    }

    pub fn moving(&self) -> bool {
        self.widget().is_some_and(Widget::moving)
    }

    pub fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        match self {
            Component::Clock(c) => c.draw(scene, center, pen),
            Component::Net(n) => n.draw(scene, center, pen),
            Component::Stats(s) => s.draw(scene, center, pen),
            Component::Launcher(l) => l.draw(scene, center, pen),
            Component::Os(o) => o.draw(scene, center, pen),
            Component::Sound(s) => s.draw(scene, center, pen),
            Component::Brightness(b) => b.draw(scene, center, pen),
            Component::Tray(t) => t.draw(scene, center, pen),
            Component::Workspaces(w) => w.draw(scene, center, pen),
            Component::Layout(l) => l.draw(scene, center, pen),
            Component::Network(n) => n.draw(scene, center, pen),
            Component::Bluetooth(b) => b.draw(scene, center, pen),
            Component::Updates(u) => u.draw(scene, center, pen),
            Component::Notifications(b) => b.draw(scene, center, pen),
            Component::Power(p) => p.draw(scene, center, pen),
            Component::Battery(b) => b.draw(scene, center, pen),
            Component::PowerMode(p) => p.draw(scene, center, pen),
            Component::Nzxt(n) => n.draw(scene, center, pen),
            Component::Gamemode(g) => g.draw(scene, center, pen),
            Component::Video(v) => v.draw(scene, center, pen),
            Component::Player(p) => p.draw(scene, center, pen),
            Component::Spacer(_) => {}
        }
    }
}
