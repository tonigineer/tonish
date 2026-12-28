//! The tab: on a scrolling workspace with columns out of view, a low badge
//! hanging from the bar under the layout's picture, with a dash in it for
//! each column, those in view in the accent, as the workspaces' dashes
//! look. It comes out of the bar as columns go out of view, stays while any
//! is, and goes back in once every one is in view again. It is a surface of
//! its own rather than a part of the bar, so that the picture keeps its
//! place on the bar as the tab comes and goes.
//!
//! The shell decides when it shows and lists its surface; this module lays
//! it out, moves it and draws it.

use std::time::Instant;

use engine::{Anchor, Layer, Side, SurfaceSpec};
use renderer::{Point, Rgba, RoundedRect, Scene, Window};

use super::Layout;
use crate::config::{Animation, Config, Motion, Shadow};
use crate::hang::{Edges, Pulse};
use crate::hyprland::Columns;
use crate::landing;
use crate::liquid::Edge;
use crate::liquid::badge::{self, Badge};
use crate::motion::{Spring, smoothstep};
use crate::widgets::Pen;
use crate::widgets::hover::DROP_TEXT;

/// The dashes at the shipped size: how thick they are, and the room
/// between them and at either end of their row.
const DASH: f32 = 1.2;
const DASH_GAP: f32 = 1.0;
/// How many dashes fill the picture's side, which sets how long every dash
/// is. More columns make the tab longer rather than the dashes shorter,
/// which past three were too short to be seen.
const FILL: usize = 3;
/// The most dashes in the row. Past it, the row shows the columns round
/// the view, and a dash at an end where more lie beyond is shorter and
/// fainter.
const MOST: usize = 7;
/// The room round the row at the shipped size: across the bar, on either
/// side of it, and along, past either end.
const ACROSS: f32 = 2.0;
const ALONG: f32 = 2.0;

// ── Showing ──────────────────────────────────────────────────────────────────

/// The tab on a monitor, from the moment it comes out until it has gone
/// back in.
#[derive(Clone, Debug)]
pub(crate) struct Tab {
    /// The columns it shows, kept as it goes back in, so that the dashes go
    /// in with it.
    columns: Columns,
    /// How far it is out, from 0 to 1, and past 1 as it overshoots.
    spring: Spring,
    /// When its last frame was drawn, while it moves.
    drawn: Option<Instant>,
    popout: Motion,
    fold: Motion,
}

impl Tab {
    /// Coming out with `columns`, as `anim`, the motion its monitor plays,
    /// has the panels come out.
    pub(crate) fn new(columns: Columns, anim: &Animation) -> Self {
        let mut tab = Self {
            columns,
            spring: Spring::new(0.0),
            drawn: None,
            popout: anim.popout,
            fold: anim.fold,
        };
        tab.show(columns);
        tab
    }

    /// Comes out and goes back in as `anim` has the panels do, from its
    /// next motion on.
    pub(crate) fn retune(&mut self, anim: &Animation) {
        (self.popout, self.fold) = (anim.popout, anim.fold);
    }

    /// Out with `columns`, still or again where it was going back in.
    /// Returns whether that changes what it shows.
    pub(crate) fn show(&mut self, columns: Columns) -> bool {
        let changed = self.columns != columns || self.going_back();
        self.columns = columns;
        if self.spring.target != 1.0 {
            let m = self.popout;
            self.spring.aim(1.0, m.stiffness, m.damping);
        }
        changed
    }

    /// Back into the bar. Returns whether it was out.
    pub(crate) fn back(&mut self) -> bool {
        if self.going_back() {
            return false;
        }
        let m = self.fold;
        self.spring.aim(0.0, m.stiffness, m.damping);
        true
    }

    fn going_back(&self) -> bool {
        self.spring.target == 0.0
    }

    /// How many dashes its row holds, which its length follows.
    pub(crate) fn dashes(&self) -> usize {
        self.columns.count.min(MOST)
    }

    /// Steps it to `time`, the time of the frame it is drawn in.
    pub(crate) fn step(&mut self, time: Instant) {
        let dt = (self.drawn).map_or(1.0 / 60.0, |t| time.duration_since(t).as_secs_f32());
        self.spring.step(dt);
        self.drawn = self.moving().then_some(time);
    }

    pub(crate) fn moving(&self) -> bool {
        !self.spring.settled()
    }

    /// Back in, for its surface to go.
    pub(crate) fn gone(&self) -> bool {
        self.going_back() && !self.moving()
    }
}

// ── Where it hangs ───────────────────────────────────────────────────────────

/// What the tab's shape and size come from: the layout widget it hangs
/// under, the settings of its monitor, and how many dashes it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// The widget's scale, which the dashes and the room round them grow
    /// with, so that they keep to the picture's size.
    k: f32,
    /// How long a dash is: as long as when [`FILL`] of them fill the
    /// picture's side.
    dash: f32,
    /// The row's length along the bar: the picture's side, or longer where
    /// more than [`FILL`] dashes need it.
    row: f32,
    /// How far the picture's middle is along the bar from the widget's.
    offset: f32,
    /// Its far corners and the concave ones it hangs from the bar with, as
    /// the hovers' badges have them, and the bar's line, which runs on round
    /// it outside what it holds, cut to its depth: the whole shape's, as
    /// [`Edges::outside`] has them.
    edges: Edges,
    /// `scale`, at which its surface lands.
    zoom: f32,
    /// The shadow the bar and the panels cast, which the tab casts too,
    /// and its surface makes room for.
    shadow: Shadow,
}

impl Look {
    pub(crate) fn new(c: &Config, layout: &Layout, tab: &Tab) -> Self {
        let k = layout.k;
        let edges = Edges {
            radii: [c.hover.radius; 4],
            inverse_radius: c.hover.inverse_radius,
            border: c.border,
            border_color: c.border_color,
            glow: c.border_glow,
            gradient: c.border_gradient,
            pulse: Pulse::of(&c.border_pulse),
            reach: c.line_reach(),
        };
        let depth = (2.0 * ACROSS + DASH) * k;
        let side = layout.side * k;
        let fill = FILL as f32;
        let dash = ((side - (fill + 1.0) * DASH_GAP * k) / fill).max(0.0);
        let n = tab.dashes() as f32;
        Self {
            k,
            dash,
            row: side.max(n * dash + (n + 1.0) * DASH_GAP * k),
            offset: layout.picture_offset(),
            // Its corners are all alike, so any side cuts them the same.
            edges: edges.fit(depth, Side::Below).outside(),
            zoom: c.scale,
            shadow: c.shadow,
        }
    }

    fn depth(&self) -> f32 {
        (2.0 * ACROSS + DASH) * self.k
    }

    fn length(&self) -> f32 {
        self.row + 2.0 * ALONG * self.k
    }

    /// Along and across the bar, its line and the concave corners beside
    /// it included.
    pub(crate) fn size(&self) -> (f32, f32) {
        let b = self.edges.border;
        (
            self.length() + 2.0 * badge::beside(&self.edges),
            self.depth() + b,
        )
    }
}

/// Where the tab hangs: from the bar's inner edge, its middle `middle`
/// along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hang {
    edge: Edge,
    middle: f32,
}

impl Hang {
    /// From `edge`, under the picture of the widget whose middle is
    /// `widget` along it, but no nearer the bar's ends than its concave
    /// corners need, or from the bar's middle where the bar is too short
    /// for that.
    pub(crate) fn new(edge: Edge, widget: f32, look: &Look) -> Self {
        let (lo, hi) = edge.straight;
        let half = look.size().0 / 2.0;
        let middle = if lo + half <= hi - half {
            (widget + look.offset).clamp(lo + half, hi - half)
        } else {
            (lo + hi) / 2.0
        };
        Hang {
            edge: Edge { bar: None, ..edge },
            middle,
        }
    }

    /// The ends along the edge of what the tab holds, inside its line.
    fn ends(&self, look: &Look) -> (f32, f32) {
        let half = look.length() / 2.0;
        (self.middle - half, self.middle + half)
    }

    /// The surface's box on the monitor: the tab, its line, its concave
    /// corners beside it along the bar, and the bar's line it covers where
    /// they join.
    fn surface_box(&self, look: &Look) -> [Point; 2] {
        let (a0, a1) = self.ends(look);
        let (inv, b) = (badge::beside(&look.edges), look.edges.border);
        let rect = (self.edge).rect((a0 - inv, -self.edge.overlap), (a1 + inv, look.depth() + b));
        landing::covering(rect, look.zoom)
    }

    /// As it is on a surface whose top left is at `at` on the monitor and
    /// that is `size` large.
    fn on_surface(&self, at: Point, size: (f32, f32)) -> Hang {
        let e = &self.edge;
        let (along, across) = match e.side {
            Side::Below | Side::Above => (at.x, at.y),
            Side::Left | Side::Right => (at.y, at.x),
        };
        Hang {
            edge: Edge {
                edge: e.edge - across,
                straight: (e.straight.0 - along, e.straight.1 - along),
                screen: size,
                ..*e
            },
            middle: self.middle - along,
        }
    }
}

/// The tab's surface on its monitor, hanging as `hang` says. On the top
/// layer, as the bar is, so that the hovers and the panels that hang from
/// the bar come out over it, and taking no pointer, as it has nothing to
/// press. On the CPU, which draws it in microseconds, while an EGL window
/// would hold its buffers for as long as columns are out of view.
pub(crate) fn surface(look: &Look, hang: &Hang) -> SurfaceSpec {
    let [p0, p1] = hang.surface_box(look);
    let (anchor, margin) = (Anchor::TOP | Anchor::LEFT, (p0.y as i32, 0, 0, p0.x as i32));
    SurfaceSpec {
        name: "layout-tab",
        layer: Layer::Top,
        anchor,
        size: ((p1.x - p0.x) as u32, (p1.y - p0.y).max(1.0) as u32),
        exclusive: -1,
        margin,
        shade: look.edges.band(&look.shadow, anchor, margin),
        input: false,
        through: None,
        gpu: false,
        logical: false,
    }
}

// ── Drawing ──────────────────────────────────────────────────────────────────

/// The tab as it is now, on its surface `size` large, in `fill`, the
/// colour of the bar it hangs from: a box melted into the bar's edge, which
/// reaches out of it by as far as it has come, as a hover's drop does, its
/// line round it no wider than it is deep, with its dashes laid out at its
/// full depth and cut to where the box shows.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &Pen,
    tab: &Tab,
    look: &Look,
    hang: &Hang,
    size: (f32, f32),
    fill: Rgba,
) {
    // From where the surface's corner lands, as the bar's edge it hangs
    // from has, as the notifications' column does.
    let [p0, _] = hang.surface_box(look);
    let hang = hang.on_surface(landing::point(p0, look.zoom), size);
    let edge = &hang.edge;
    let (a0, a1) = hang.ends(look);
    let grow = tab.spring.value;
    let deep = look.depth() * grow.max(0.0);
    let badge = Badge::lined(&look.edges, (a0, a1), 0.0, deep);
    let lit = look.edges.lit(pen.pulse);
    let outline = lit.line(pen.theme, pen.place);
    // Faded in as it comes out, as a hover's is.
    badge.shadow(scene, edge, &look.shadow.faded(grow.clamp(0.0, 1.0)));
    if let Some(glow) = lit.glow(pen.theme, pen.place) {
        badge.glow(scene, edge, &glow.faded(grow));
    }
    badge.draw(scene, edge, look.edges.border, -edge.overlap, fill, outline);
    let fade = smoothstep(DROP_TEXT.0, DROP_TEXT.1, grow);
    if fade <= 0.0 {
        return;
    }
    let before = scene.set_window(Some(Window::new(edge.rect((a0, 0.0), (a1, deep)))));
    let start = hang.middle - look.row / 2.0;
    dashes(scene, pen, tab, edge, start, look, fade);
    scene.set_window(before);
}

/// A dash for each column of a scrolling row, those in view in the accent,
/// along `edge` from `start`, faded in by `fade`.
fn dashes(
    scene: &mut Scene,
    pen: &Pen,
    tab: &Tab,
    edge: &Edge,
    start: f32,
    look: &Look,
    fade: f32,
) {
    let k = look.k;
    let (columns, count) = (tab.columns, tab.dashes());
    let from = (columns.first)
        .saturating_sub(MOST.saturating_sub(columns.shown) / 2)
        .min(columns.count - count);
    let view = columns.first..columns.first + columns.shown;
    // A pixel at the least, which a small picture would otherwise thin
    // past, at the cost of the room between them.
    let least = 1.0 / pen.scale;
    let (n, span) = (count as f32, look.row - 2.0 * DASH_GAP * k);
    let long = look.dash.max(least);
    let gap = if count > 1 {
        ((span - n * long) / (n - 1.0)).clamp(0.0, DASH_GAP * k)
    } else {
        0.0
    };
    // Fewer than fill the picture's side keep together in its middle.
    let start = start + (span - n * long - (n - 1.0) * gap) / 2.0;
    let (near, thick) = (ACROSS * k, DASH * k);
    for i in 0..count {
        let color = if view.contains(&(from + i)) {
            pen.theme.primary
        } else {
            pen.theme.on_surface.alpha(0.3)
        };
        let beyond = (i == 0 && from > 0) || (i + 1 == count && from + count < columns.count);
        let (len, color) = if beyond {
            ((long / 2.0).max(least), color.faded(0.5))
        } else {
            (long, color)
        };
        let along = start + DASH_GAP * k + i as f32 * (long + gap) + (long - len) / 2.0;
        let [p0, p1] = edge.rect((along, near), (along + len, near + thick));
        scene.push(RoundedRect {
            p0,
            p1,
            radii: [thick.min(len) / 2.0; 4],
            color: color.faded(fade),
        });
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::hyprland::{self, Desktop};
    use crate::icons::symbols::{Symbols, drawn};
    use crate::panel::Orientation;
    use crate::testing::{self, with_pen};
    use crate::theme::Theme;
    use crate::widgets::{Fit, Widget};

    /// The inner edge of a bar 44 thick along the top of a monitor
    /// 1920 × 1080.
    fn edge() -> Edge {
        Edge {
            side: Side::Below,
            edge: 44.0,
            overlap: 0.0,
            screen: (1920.0, 1080.0),
            straight: (0.0, 1920.0),
            bar: None,
        }
    }

    /// Where the widget's middle is along the bar.
    const WIDGET: f32 = 600.0;

    /// The shipped widget on DP-1's bar, with its name after the picture
    /// where `label` says, on a scrolling workspace, for the name's room.
    fn layout(label: bool) -> Layout {
        let mut d = Desktop::sample();
        d.monitors[0].name = "DP-1".into();
        for w in &mut d.workspaces {
            w.layout = "scrolling".into();
        }
        hyprland::stand_in(d);
        let mut c = Config::default();
        c.layout.label = label;
        let symbols = Symbols::from_config(&c);
        let fit = Fit::new(Orientation::Horizontal, 44.0);
        let mut l = with_pen(|pen| Layout::new(&c.layout, &symbols, c.font.size, fit, pen.fonts));
        l.set_monitor("DP-1");
        l
    }

    fn columns(count: usize, first: usize, shown: usize) -> Columns {
        Columns {
            count,
            first,
            shown,
        }
    }

    /// All the way out and at rest, with `columns`.
    fn out(columns: Columns) -> Tab {
        let mut t = Tab::new(columns, &Config::default().animation);
        t.spring = Spring::new(1.0);
        t
    }

    /// [`placed_in`] under the shipped settings.
    fn placed(l: &Layout, t: &Tab) -> (Look, Hang, SurfaceSpec) {
        placed_in(&Config::default(), l, t)
    }

    /// Its look under the settings `config`, where it hangs under widget
    /// `l` in the middle of which is [`WIDGET`] along the bar, and its
    /// surface. It covers the bar's line where they join, as the shell hangs
    /// it.
    fn placed_in(config: &Config, l: &Layout, t: &Tab) -> (Look, Hang, SurfaceSpec) {
        let look = Look::new(config, l, t);
        let bar = Edge {
            overlap: config.border.ceil(),
            ..edge()
        };
        let hang = Hang::new(bar, WIDGET, &look);
        (look, hang, surface(&look, &hang))
    }

    /// [`drawing_in`] under the shipped settings.
    fn drawing(l: &Layout, t: &Tab) -> (Scene, Picture) {
        drawing_in(&Config::default(), l, t)
    }

    /// What the tab draws on its surface under the settings `config`, and
    /// what the CPU draws of it.
    fn drawing_in(config: &Config, l: &Layout, t: &Tab) -> (Scene, Picture) {
        let (look, hang, spec) = placed_in(config, l, t);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        let mut scene = Scene::new();
        let fill = Theme::builtin().surface;
        with_pen(|pen| draw(&mut scene, pen, t, &look, &hang, size, fill));
        let p = Picture::paint(size, 1.0, &scene.shapes);
        (scene, p)
    }

    /// Its dashes, every shape but its box and the box's shadow, which are
    /// melted into the bar's edge, each its box and its colour.
    fn dashes_of(scene: &Scene) -> Vec<([Point; 2], Rgba)> {
        (scene.shapes.iter())
            .filter(|s| s.sdf().is_none_or(|d| d.melt.is_none()))
            .map(|s| (s.bounds(), s.color()))
            .collect()
    }

    fn lengths(dashes: &[([Point; 2], Rgba)]) -> Vec<f32> {
        dashes.iter().map(|([a, b], _)| b.x - a.x).collect()
    }

    /// The second and the third of four in view, along one row across.
    #[test]
    fn a_dash_for_each_column_the_ones_in_view_in_the_accent() {
        let t = Theme::builtin();
        let (scene, _) = drawing(&layout(false), &out(columns(4, 1, 2)));
        let dashes = dashes_of(&scene);
        let colors: Vec<_> = dashes.iter().map(|d| d.1).collect();
        let faint = t.on_surface.alpha(0.3);
        assert_eq!(colors, [faint, t.primary, t.primary, faint]);
        let starts: Vec<_> = dashes.iter().map(|([a, _], _)| a.x).collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
        assert!(dashes.iter().all(|([a, _], _)| a.y == dashes[0].0[0].y));
    }

    /// Seven round the view, and at an end with more beyond, a shorter,
    /// fainter dash: at both ends in the middle of the row, and at one
    /// near either end of it.
    #[test]
    fn past_seven_columns_the_ends_say_there_are_more() {
        let t = Theme::builtin();
        let l = layout(false);
        for (first, lit, beyond) in [
            (5, [2, 3], [true, true]),
            (0, [0, 1], [false, true]),
            (10, [5, 6], [true, false]),
        ] {
            let (scene, _) = drawing(&l, &out(columns(12, first, 2)));
            let dashes = dashes_of(&scene);
            assert_eq!(dashes.len(), 7, "from {first}");
            for i in lit {
                assert_eq!(dashes[i].1, t.primary, "{i} from {first}");
            }
            let len = lengths(&dashes);
            for (end, next, more) in [(0, 1, beyond[0]), (6, 5, beyond[1])] {
                let shorter = len[end] < len[next] - 0.01;
                let fainter = dashes[end].1.a < dashes[next].1.a;
                assert_eq!(shorter, more, "{len:?} from {first}");
                assert_eq!(fainter, more && !lit.contains(&end), "from {first}");
            }
        }
    }

    /// In the widget's middle, and with the name after the picture, at its
    /// start, under the picture either way; from the bar's edge.
    #[test]
    fn the_tab_hangs_centred_under_the_picture() {
        for label in [false, true] {
            let l = layout(label);
            let at = Point::new(WIDGET, 22.0);
            let ((), icons) = drawn(|| with_pen(|pen| l.draw(&mut Scene::new(), at, pen)));
            let picture = icons[0].center.x;
            assert_eq!(picture == WIDGET, !label, "the picture at {picture}");
            let (_, _, spec) = placed(&l, &out(columns(4, 1, 2)));
            let middle = spec.margin.3 as f32 + spec.size.0 as f32 / 2.0;
            assert!((middle - picture).abs() <= 1.0, "{middle} under {picture}");
            assert_eq!(spec.margin.0, 44, "from the bar's edge");
        }
    }

    /// As long as the picture for three, longer for each column more, up
    /// to seven, its dashes as long as for three.
    #[test]
    fn past_three_columns_the_tab_grows_and_the_dashes_keep_their_length() {
        let l = layout(false);
        let length = |count| placed(&l, &out(columns(count, 0, 1))).0.size().0;
        let dash = |count| lengths(&dashes_of(&drawing(&l, &out(columns(count, 0, 1))).0))[1];
        for (fewer, more) in [(3, 4), (4, 5), (5, 7)] {
            assert!(length(more) > length(fewer), "{more} over {fewer}");
        }
        assert_eq!(length(8), length(7));
        for count in [4, 5, 7] {
            assert!((dash(count) - dash(3)).abs() < 0.01, "{count}");
        }
    }

    /// And their dashes keep together in its middle.
    #[test]
    fn two_columns_keep_the_tab_as_long_as_the_picture() {
        let l = layout(false);
        let (two, _, spec) = placed(&l, &out(columns(2, 0, 1)));
        let (three, ..) = placed(&l, &out(columns(3, 0, 1)));
        assert_eq!(two.size(), three.size());
        let dashes = dashes_of(&drawing(&l, &out(columns(2, 0, 1))).0);
        assert_eq!(dashes.len(), 2);
        let middle = (dashes[0].0[0].x + dashes[1].0[1].x) / 2.0;
        let under = WIDGET - spec.margin.3 as f32;
        assert!((middle - under).abs() < 0.01, "{middle} under {under}");
    }

    /// Its concave corners are arcs of one shape with its box, so that the
    /// bar's edge runs on into it without a seam: opaque along the box, and
    /// fading only toward the corners' tips.
    #[test]
    fn the_tab_is_one_shape_with_the_bar() {
        let l = layout(false);
        let t = out(columns(4, 1, 2));
        let (scene, p) = drawing(&l, &t);
        assert_eq!(testing::melted(&scene).len(), 1);
        let (look, hang, spec) = placed(&l, &t);
        let blend = look.edges.inverse_radius.min(look.depth());
        assert!(blend >= 2.0, "{blend}");
        let alpha = |x: usize| testing::at(&p.px, p.w as usize, (x, 0))[3];
        let (a0, a1) = hang.ends(&look);
        let left = spec.margin.3 as f32;
        let (start, end) = ((a0 - left).ceil() as usize, (a1 - left).floor() as usize);
        for x in start..end {
            assert_eq!(alpha(x), 255, "along the box at {x}");
        }
        let fading = |xs: Vec<usize>| {
            let alphas: Vec<_> = xs.iter().map(|&x| alpha(x)).collect();
            assert!(alphas.windows(2).all(|w| w[0] >= w[1]), "{alphas:?}");
            assert!(alphas[alphas.len() / 2] > 0, "{alphas:?}");
        };
        let blend = blend as usize;
        fading((start - blend..start).rev().collect());
        fading((end..end + blend).collect());
    }

    /// Outside what it holds, across its far side and round both its ends,
    /// where its concave corners turn into its far ones, half its depth
    /// out, round the fill, which covers the bar's line where the tab joins
    /// the bar: with square corners too, which leave the fill nothing to
    /// melt into the bar with, deep as the line is.
    #[test]
    fn with_a_border_the_bar_s_line_runs_round_the_tab() {
        let opaque = |c: Rgba| [c.r, c.g, c.b, 255];
        let theme = Theme::builtin();
        let (outline, fill) = (opaque(theme.outline), opaque(theme.surface));
        let (l, t) = (layout(false), out(columns(4, 1, 2)));
        let shipped = Config::default().hover;
        for (radius, inverse) in [(shipped.radius, shipped.inverse_radius), (0.0, 0.0)] {
            let mut c = Config {
                border: 2.0,
                ..Config::default()
            };
            (c.hover.radius, c.hover.inverse_radius) = (radius, inverse);
            let (_, p) = drawing_in(&c, &l, &t);
            let (look, hang, spec) = placed_in(&c, &l, &t);
            let (a0, a1) = hang.ends(&look);
            let (left, deep) = (spec.margin.3 as f32, look.depth());
            // Across from the bar's edge, as far down the surface as the
            // bar's line it covers.
            let at = |along: f32, across: f32| {
                let (x, y) = (
                    (along - left) as usize,
                    (across + hang.edge.overlap) as usize,
                );
                testing::at(&p.px, p.w as usize, (x, y))
            };
            let middle = (a0 + a1) / 2.0;
            assert_eq!(at(middle, deep + 1.0), outline, "its far side, {radius}");
            assert_eq!(at(middle, deep - 1.0), fill, "inside it, {radius}");
            for along in [a0 - 1.0, a1 + 1.0] {
                let px = at(along, deep / 2.0);
                assert_eq!(px, outline, "its end at {along}, {radius}");
            }
            for along in [a0 + 1.0, a1 - 1.0] {
                let px = at(along, deep / 2.0);
                assert_eq!(px, fill, "inside its end at {along}, {radius}");
            }
            for across in [-1.5, -0.5, 0.5] {
                for along in [a0 + 3.0, middle, a1 - 3.0] {
                    let px = at(along, across);
                    assert_eq!(px, fill, "{along}, {across}, {radius}");
                }
            }
        }
    }

    #[test]
    fn the_tab_s_line_takes_the_border_colour() {
        let gold = Rgba::from_hex(0xffc40b, 1.0);
        let c = Config {
            border: 2.0,
            border_color: crate::config::Paint::Own(gold),
            ..Config::default()
        };
        let (l, t) = (layout(false), out(columns(4, 1, 2)));
        let (_, p) = drawing_in(&c, &l, &t);
        let (look, hang, spec) = placed_in(&c, &l, &t);
        let (a0, a1) = hang.ends(&look);
        let left = spec.margin.3 as f32;
        let at = |along: f32, across: f32| {
            let (x, y) = (
                (along - left) as usize,
                (across + hang.edge.overlap) as usize,
            );
            crate::testing::at(&p.px, p.w as usize, (x, y))
        };
        let gold = [gold.r, gold.g, gold.b, 255];
        assert_eq!(at((a0 + a1) / 2.0, look.depth() + 1.0), gold);
        assert_eq!(at(a0 - 1.0, look.depth() / 2.0), gold);
    }

    /// At a `scale`, its surface lands up to half a logical pixel from
    /// where it was asked for, and it covers the bar's line wherever it
    /// lands, drawn from where it lands. At 1.25, under a bar 22 thick with
    /// a line of 2, a surface asked for from 22 landed on 22.4, and a row of
    /// the line ran across the tab, one physical pixel high on a monitor at
    /// scale 2.
    #[test]
    fn at_a_scale_the_tab_and_the_bar_meet_without_a_seam() {
        let (zoom, factor) = (1.25, 2.5);
        let c = Config {
            scale: zoom,
            border: 2.0,
            ..Config::default()
        };
        let (l, t) = (layout(false), out(columns(4, 1, 2)));
        let look = Look::new(&c, &l, &t);
        let bar = Edge {
            edge: 24.0,
            overlap: 2.0,
            ..edge()
        };
        let hang = Hang::new(bar, WIDGET, &look);
        let spec = surface(&look, &hang);
        let (x, y) = (spec.margin.3 as f32, spec.margin.0 as f32);
        let (w, h) = (spec.size.0 as f32, spec.size.1 as f32);
        let [p0, p1] =
            [(x, y), (x + w, y + h)].map(|(x, y)| landing::point(Point::new(x, y), zoom));
        assert!(p0.y <= 22.0, "its surface lands from {}", p0.y);
        let size = (p1.x - p0.x, p1.y - p0.y);
        let mut scene = Scene::new();
        let fill = Theme::builtin().surface;
        with_pen(|pen| {
            pen.scale = factor;
            draw(&mut scene, pen, &t, &look, &hang, size, fill);
        });
        let p = Picture::paint(size, factor, &scene.shapes);
        let column = ((WIDGET - p0.x) * factor) as usize;
        let rows = ((22.0 - p0.y) * factor) as usize..((24.0 - p0.y) * factor) as usize;
        for row in rows {
            let px = crate::testing::at(&p.px, p.w as usize, (column, row));
            assert_eq!(px, [fill.r, fill.g, fill.b, 255], "row {row}");
        }
    }

    /// Its box swells out of the bar first, and the dashes fade in once it
    /// is nearly out, as a hover's text does, though half out its box would
    /// show them; going back in, they go with it.
    #[test]
    fn its_dashes_show_only_once_it_has_come_out() {
        let l = layout(false);
        let mut t = Tab::new(columns(4, 1, 2), &Config::default().animation);
        let at = |t: &mut Tab, grow: f32| {
            t.spring.value = grow;
            dashes_of(&drawing(&l, t).0)
        };
        assert!(at(&mut t, 0.0).is_empty(), "its box alone");
        assert!(at(&mut t, 0.5).is_empty(), "half out");
        let fading = at(&mut t, 0.75);
        let shown = at(&mut t, 1.0);
        assert_eq!((fading.len(), shown.len()), (4, 4));
        assert!(
            fading[1].1.a < shown[1].1.a,
            "{:?} {:?}",
            fading[1].1,
            shown[1].1
        );
        assert!(t.back());
        assert!(at(&mut t, 0.5).is_empty(), "going back in");
    }

    /// Into the band round its surface, below it and beside it, and none
    /// on the band's rows over the bar, which casts its own.
    #[test]
    fn the_tab_casts_its_shadow_past_the_bar_s_edge() {
        let (l, t) = (layout(false), out(columns(4, 1, 2)));
        let (scene, _) = drawing(&l, &t);
        let (look, hang, spec) = placed(&l, &t);
        let (px, w) = testing::banded(&spec, &scene);
        let (top, _, _, left) = spec.shade;
        assert_eq!((top, left), (7, 7));
        let (a0, a1) = hang.ends(&look);
        let at = |along: f32, across: f32| {
            let x = (along - spec.margin.3 as f32) as usize + left as usize;
            testing::at(&px, w, (x, (across as usize) + top as usize))
        };
        let far = look.depth() + look.edges.border;
        for (along, across) in [((a0 + a1) / 2.0, far + 2.0), (a0 - 3.0, far / 2.0)] {
            let px = at(along, across);
            assert!(testing::shaded(px), "at ({along}, {across}): {px:?}");
        }
        for y in 0..top as usize {
            for x in 0..w {
                let px = testing::at(&px, w, (x, y));
                assert_eq!(px, [0; 4], "over the bar at ({x}, {y})");
            }
        }
    }
}
