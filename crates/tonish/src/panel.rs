//! A panel on a monitor, such as the bar, and what it holds. Apart from the
//! shell, so that the frame and the settings, which lay out the bar too,
//! need nothing of the shell.

use engine::{Layer, Side, SurfaceSpec};
use renderer::{Point, Rgba, RoundedRect, Scene, Shape};
use serde::Deserialize;

use crate::config::{self, Config};
use crate::fonts::Fonts;
use crate::frame::Frame;
use crate::hang::{self, Edges};
use crate::icons::symbols::Symbols;
use crate::widgets::stats::Meters;
use crate::widgets::{Clock, Fit, Launcher, Net, Os, Pen, Stats, Widget, launcher};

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

pub struct Panel {
    pub anchor: Anchor,
    pub orientation: Orientation,
    /// Logical pixels across the panel.
    pub thickness: f32,
    /// Logical pixels along the panel. `None` spans the monitor along an
    /// edge, and fits the components anywhere else.
    pub length: Option<f32>,
    /// Logical pixels between the panel and its edge.
    pub gap: f32,
    pub edges: Edges,
    pub components: Vec<Component>,
    /// The part of the panel each component is in, one for each.
    pub parts: Vec<Part>,
    /// The shape of the box round each component that
    /// [`capsuled`](Self::capsuled) marks.
    pub capsule: Option<config::Capsule>,
    /// Whether each component has a capsule round it, one for each.
    pub capsuled: Vec<bool>,
    /// The frame it sits inside, which draws its body and keeps its room,
    /// so that the two curve into each other.
    pub frame: Option<Frame>,
}

/// Where along the panel a component goes: in from its start, round its
/// middle, or in from its end, each part in the order its components come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Room along the bar, this long.
    Spacer(f32),
}

/// The shortest a bar gets, as a share of the monitor's length along it: a
/// shorter one holds hardly anything, and every panel would stretch it far
/// beyond what it is.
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
    }
}

/// The layout stays in code until the settings describe it; they only shape
/// the one panel. Each orientation goes to an edge it lies along, so that
/// the panel reserves its room and windows stay clear of it.
/// A monitor `screen` large, in logical pixels.
pub fn layout(config: &Config, screen: (f32, f32), fonts: &mut Fonts) -> Vec<Panel> {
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
    let frame = Frame::new(config);
    let inset = frame.filter(|_| bar.gap > 0.0).map_or(0.0, |f| f.width);
    let room = along - 2.0 * inset;
    let mut panel = Panel {
        anchor,
        orientation: bar.orientation,
        thickness: bar.thickness,
        length: bar_length(&bar, along, room),
        gap: bar.gap,
        edges: bar_edges(config),
        components: Vec::new(),
        parts: Vec::new(),
        capsule: Some(config.widgets.capsule),
        capsuled: Vec::new(),
        frame,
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
            let capsuled = name != crate::widgets::SPACER
                && (widgets.capsule.show || own_capsule(name, config));
            if let Some(mut c) = component(name, config, fit, fonts) {
                if let Component::Launcher(l) = &mut c {
                    l.toward = part;
                    l.takes_room = true;
                    launcher::configure(&config.launcher, fit);
                }
                panel.components.push(c);
                panel.parts.push(part);
                panel.capsuled.push(capsuled);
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
        _ => false,
    }
}

/// Widget `name` as `config` has it, fitted to `fit`, or none for a name
/// that is no widget.
pub fn component(name: &str, config: &Config, fit: Fit, fonts: &mut Fonts) -> Option<Component> {
    let size = config.font.size;
    let symbols = Symbols::from_config(config);
    match name {
        crate::widgets::SPACER => Some(Component::Spacer(config.spacer.width * fit.zoom)),
        "os" => Some(Component::Os(Os::new(&config.os, &symbols, size, fit))),
        "tray" => Some(Component::Tray(crate::widgets::tray::Tray::new(
            &config.tray,
            &symbols,
            size,
            fit,
        ))),
        "network" => Some(Component::Network(crate::widgets::network::Network::new(
            &config.network,
            &symbols,
            size,
            fit,
        ))),
        "bluetooth" => Some(Component::Bluetooth(
            crate::widgets::bluetooth::Bluetooth::new(&config.bluetooth, &symbols, size, fit),
        )),
        "updates" => Some(Component::Updates(crate::widgets::updates::Updater::new(
            &config.updates,
            &symbols,
            size,
            fit,
        ))),
        "notifications" => Some(Component::Notifications(
            crate::widgets::notifications::Bell::new(&config.notifications, &symbols, size, fit),
        )),
        "power" => Some(Component::Power(crate::widgets::power::Power::new(
            &config.power,
            &symbols,
            size,
            fit,
            crate::widgets::power::least_height(config, fonts),
        ))),
        "workspaces" => Some(Component::Workspaces(
            crate::widgets::workspaces::Workspaces::new(&config.workspaces, size, fit),
        )),
        "layout" => Some(Component::Layout(crate::widgets::layout::Layout::new(
            &config.layout,
            &symbols,
            size,
            fit,
            fonts,
        ))),
        "sound" => Some(Component::Sound(crate::widgets::sound::Sound::new(
            &config.sound,
            &symbols,
            size,
            fit,
            fonts,
        ))),
        "brightness" => Some(Component::Brightness(
            crate::widgets::brightness::Brightness::new(
                &config.brightness,
                &symbols,
                size,
                fit,
                fonts,
            ),
        )),
        "net" => Some(Component::Net(Net::new(&config.net, fit, size, fonts))),
        "system" => Some(Component::Stats(Stats::system(
            &config.system,
            &symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "gpu" => Some(Component::Stats(Stats::gpu(
            &config.gpu,
            &symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "disks" => Some(Component::Stats(Stats::disks(
            &config.disks,
            &symbols,
            &Meters::from_config(&config.widgets),
            fit,
            size,
            fonts,
        ))),
        "launcher" => Some(Component::Launcher(Launcher::new(
            &config.launcher,
            &symbols,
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

    /// Room at each end of the surface for the concave corners.
    pub fn room(&self) -> f32 {
        if self.hangs() {
            self.edges.inverse_radius
        } else {
            0.0
        }
    }

    /// How far in from the monitor's edges the frame puts it: by the
    /// frame's width when a gap keeps it off the frame, and not at all
    /// without a gap, where it takes the frame's place along its edge.
    pub fn inset(&self) -> f32 {
        self.frame
            .filter(|_| self.gap > 0.0)
            .map_or(0.0, |f| f.width)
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
                f.inverse_radius.min(self.gap / 2.0)
            } else {
                f.inverse_radius + f.width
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

    /// The surface's size: the panel, and the room for its concave corners.
    pub fn size(&self, screen: (f32, f32)) -> (f32, f32) {
        let inside = 2.0 * self.inset();
        let length = if self.spans() {
            self.orientation.along(screen) - inside
        } else {
            self.length.unwrap_or_else(|| self.content()) + 2.0 * self.room()
        };
        self.orientation.size(length, self.thickness)
    }

    /// Its surface on the monitor, by its top-left and bottom-right corners.
    pub fn rect(&self, screen: (f32, f32)) -> [Point; 2] {
        let (x, y) = self.origin(screen);
        let (w, h) = self.size(screen);
        [Point::new(x, y), Point::new(x + w, y + h)]
    }

    /// Where the compositor puts the panel's surface on the monitor, as its
    /// top-left corner: against its edge, past its gap and the frame, and
    /// centred along it as wlroots centres a surface anchored to one edge,
    /// in whole pixels. Another program's surface keeping room on the same
    /// edge would move the panel without this knowing.
    pub fn origin(&self, screen: (f32, f32)) -> (f32, f32) {
        let (w, h) = self.size(screen);
        let (w, h) = (w as u32 as i32, h as u32 as i32);
        let (sw, sh) = (screen.0 as i32, screen.1 as i32);
        let centre = |total: i32, length: i32| ((total - length) / 2) as f32;
        let (x, y) = (centre(sw, w), centre(sh, h));
        let (i, g) = (self.inset(), self.gap);
        let g = i + g;
        match self.anchor {
            Anchor::Top => (x, g),
            Anchor::Bottom => (x, (sh - h) as f32 - g),
            Anchor::Left => (g, y),
            Anchor::Right => ((sw - w) as f32 - g, y),
            Anchor::Center => (x, y),
        }
    }

    pub fn surface(&self, screen: (f32, f32)) -> SurfaceSpec {
        let (t, b, l, r) = (
            engine::Anchor::TOP,
            engine::Anchor::BOTTOM,
            engine::Anchor::LEFT,
            engine::Anchor::RIGHT,
        );
        let edge = engine::Anchor::from(self.anchor);
        let (w, h) = self.size(screen);
        let (anchor, size) = match (self.spans(), self.orientation) {
            (true, Orientation::Horizontal) => (edge | l | r, (0, h as u32)),
            (true, Orientation::Vertical) => (edge | t | b, (w as u32, 0)),
            (false, _) => (edge, (w as u32, h as u32)),
        };
        // The compositor adds the margin to the room the panel reserves.
        // Inside a frame, the frame's rooms keep it, and the panel keeps none,
        // so that no room another surface keeps first can move it.
        let exclusive = match (self.frame, self.along_edge()) {
            (Some(_), _) => -1,
            (None, true) => self.thickness as i32,
            (None, false) => 0,
        };
        let g = (self.gap + self.inset()) as i32;
        let ends = if self.spans() { self.inset() as i32 } else { 0 };
        let margin = match self.anchor {
            Anchor::Top => (g, ends, 0, ends),
            Anchor::Right => (ends, g, ends, 0),
            Anchor::Bottom => (0, ends, g, ends),
            Anchor::Left => (ends, 0, ends, g),
            Anchor::Center => (0, 0, 0, 0),
        };
        SurfaceSpec {
            name: "panel",
            layer: Layer::Top,
            anchor,
            size,
            exclusive,
            margin,
            input: true,
            // Inside a frame, its body is part of the frame's shape, which
            // the CPU draws.
            gpu: self.frame.is_none(),
        }
    }

    pub fn draw(&self, scene: &mut Scene, size: (f32, f32), pen: &mut Pen) {
        let t = pen.theme;
        // Spanning, its ends lie on the monitor's sides, and touching its
        // edge, its back on that edge: past them by the line's width, the
        // surface cuts off the line that would run along them.
        let ends = self.room() - if self.spans() { self.edges.border } else { 0.0 };
        let (mut p0, mut p1) = match self.orientation {
            Orientation::Horizontal => (Point::new(ends, 0.0), Point::new(size.0 - ends, size.1)),
            Orientation::Vertical => (Point::new(0.0, ends), Point::new(size.0, size.1 - ends)),
        };
        let back = self.back_past();
        match self.side() {
            Side::Below => p0.y -= back,
            Side::Above => p1.y += back,
            Side::Right => p0.x -= back,
            Side::Left => p1.x += back,
        }
        if self.frame.is_none() {
            hang::draw(
                scene,
                [p0, p1],
                self.side(),
                self.hangs(),
                self.edges,
                0.0,
                t.surface,
                t.outline,
            );
        }
        self.draw_contents(scene, size, Point::new(0.0, 0.0), pen);
    }

    /// What it holds, on a surface `size` large, its own at `origin` on
    /// the one drawn on.
    pub fn draw_contents(&self, scene: &mut Scene, size: (f32, f32), origin: Point, pen: &mut Pen) {
        for (k, c) in self.components.iter().enumerate() {
            let (x, y) = self.middle(k, size);
            let center = Point::new(origin.x + x, origin.y + y);
            // A launcher without its icon takes no room, and has nothing
            // to hold.
            let shown = c.length() > 0.0;
            if let Some(capsule) = self.capsule.filter(|_| self.capsuled[k] && shown) {
                self.draw_capsule(scene, center, (self.span(k), c.across()), capsule, pen);
            }
            c.draw(scene, center, pen);
        }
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
        self.orientation.size(along, self.thickness / 2.0)
    }

    /// The part component `k` is in: one without one, as in a panel made by
    /// hand, goes at the end.
    fn part(&self, k: usize) -> Part {
        self.parts.get(k).copied().unwrap_or(Part::End)
    }

    /// The component at `at` on the panel's surface, `size` large.
    pub fn component_at(&self, at: (f32, f32), size: (f32, f32)) -> Option<usize> {
        (0..self.components.len()).find(|&k| {
            let middle = self.middle(k, size);
            let half = self.span(k) / 2.0;
            let o = self.orientation;
            (o.along(at) - o.along(middle)).abs() <= half
        })
    }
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
            Component::Spacer(_) => {}
        }
    }
}
