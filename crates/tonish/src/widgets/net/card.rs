//! The widget's panel, laid out as the system's and the GPU's are
//! (`Sheet::band`): its title, with the interfaces counted under it, which
//! open their list at a click, beside upload and download, large, with
//! their averages; a graph of the last while, upload above its middle line
//! and download below on the same scale, with the rates along its side, its
//! seconds under it, and with the pointer on it the second under it lit and
//! read under it; and under a rule, rows two to a line: the ping, the
//! packets lost and the totals since boot.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::adapters::{self, Interface};
use super::figures::MIN_FULL;
use super::{Net, Reading, VALUE};
use crate::fonts::{Face, Family};
use crate::icons::symbols::Symbol;
use crate::units::{human, millis, short};
use crate::widgets::graph::{self, Graph, Series, Under};
use crate::widgets::rates::{full, highest, level, value_at};
pub(super) use crate::widgets::sheet::{INSET, PAIR_UNDER, PAIR_WIDTH, inside};
use crate::widgets::sheet::{
    PAIR_FOOT, PAIR_ROW, PAIR_ROWS, PAIR_RULE, PAIR_TITLE_W, Sheet, pair_graph,
};
use crate::widgets::{Align, Pen, Pressed};

/// At the shipped size, the room between two of the interfaces counted
/// under the title, and how far out from them the pill they light on
/// reaches, which keeps clear of the title's picture.
const NAMES_APART: f32 = 8.0;
const NAMES_PAD: f32 = 5.0;

impl Net {
    pub(super) fn card_size(&self) -> (f32, f32) {
        // The ping and the packets lost on one line, the totals on the next.
        let lines = if self.ping { 2.0 } else { 1.0 };
        let height = PAIR_ROWS + PAIR_ROW * (lines - 1.0) + PAIR_FOOT;
        (self.grown(PAIR_WIDTH), self.grown(height))
    }

    /// The graph's frame on the card `rect`.
    pub(super) fn graph_frame(&self, [p0, _]: [Point; 2]) -> [Point; 2] {
        pair_graph(p0, self.size)
    }

    /// Whether `at` on the card `rect` is on the graph's Live button, which
    /// shows while the graph doesn't follow now and the list of adapters
    /// is closed.
    pub(super) fn on_live(&self, at: Point, rect: [Point; 2]) -> bool {
        !adapters::is_open()
            && !self.zoom.borrow().following()
            && inside(graph::live_button(self.graph_frame(rect), self.size), at)
    }

    /// The names of the interfaces counted, under the title: a button.
    pub(super) fn names_rect(&self, [p0, _]: [Point; 2]) -> [Point; 2] {
        let g = |v| self.grown(v);
        let x = p0.x + g(INSET);
        let w = self.names_w.get().max(g(20.0));
        let y = p0.y + g(PAIR_UNDER);
        let pad = g(NAMES_PAD);
        [
            Point::new(x - pad, y - g(8.0)),
            Point::new(x + w + pad, y + g(8.0)),
        ]
    }

    /// The panel on the card `rect` as `r` has it, faded in by `fade`, the
    /// pointer at `pointer`, with the list of adapters over it if `open`,
    /// its graph the `window` its zoom draws, which `r` has the seconds of.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_card(
        &self,
        scene: &mut Scene,
        rect @ [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
        r: &Reading,
        open: bool,
        window: graph::Span,
    ) {
        if fade <= 0.0 {
            return;
        }
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let g = |v: f32| self.grown(v);
        let face = Face::Of(Family::Sans);
        let c = self.colors.get();
        let at = |x: f32, y: f32| Point::new(x, p0.y + g(y));

        // The sheet borrows the scene and the pen, so it is made anew for
        // each piece, between the ones the card draws itself.
        let size = self.size;

        // Upload and download, each with its average over the graph's
        // while, beside the title.
        let known: Vec<(f32, f32)> = r.seconds.iter().skip(1).flatten().copied().collect();
        let mean = |pick: fn(&(f32, f32)) -> f32| {
            if known.is_empty() {
                0.0
            } else {
                known.iter().map(pick).sum::<f32>() / known.len() as f32
            }
        };
        let figures = [human(r.up, "B/s"), human(r.down, "B/s")];
        let averages = [
            format!("avg {}", human(mean(|s| s.1), "B/s")),
            format!("avg {}", human(mean(|s| s.0), "B/s")),
        ];
        let pair = [
            ("Upload", figures[0].as_str(), averages[0].as_str(), c.up),
            (
                "Download",
                figures[1].as_str(),
                averages[1].as_str(),
                c.down,
            ),
        ];
        Sheet::new(scene, pen, p0, size, fade)
            .wide(PAIR_WIDTH)
            .band(
                (Symbol::Wired, "Network", None),
                &pair,
                face,
                g(2.0 * VALUE),
            );

        self.draw_names(scene, pen, rect, pointer, fade, r, open);

        // Upload and download on one scale, so that their columns compare.
        let frame = self.graph_frame(rect);
        let shown = &r.seconds[1.min(r.seconds.len())..];
        let peak = highest(shown);
        let full = full(shown, MIN_FULL);
        let n = r.seconds.len().saturating_sub(1);
        let levels: Vec<Option<(f32, f32)>> = (r.seconds.iter())
            .map(|s| {
                s.map(|(down, up)| (level(up, full, self.floor), level(down, full, self.floor)))
            })
            .collect();
        let rates = [0.5, 1.0].map(|l| short(value_at(l, full)));
        let scale = [(0.0, "0"), (0.5, &rates[0]), (1.0, &rates[1])];
        let marks = if full > self.floor.max(1.0) {
            &scale[..]
        } else {
            &scale[..1]
        };
        let (view, end) = (window.view, window.end.of(r.taken));
        let (behind, ago) = window.behind(r.taken, r.shift);
        let graph = Graph {
            frame,
            series: Series::Mirrored(&levels),
            marks,
            under: Under::Times {
                span: n as f32,
                ago,
            },
            colors: [c.up, c.down],
            shift: view.live.then_some(r.shift),
            wash: true,
            taken: end,
            view: Some(view),
        };
        let mut s = Sheet::new(scene, pen, p0, size, fade).wide(PAIR_WIDTH);
        let across = graph.across(&mut s);
        self.zoom.borrow_mut().drawn(r.taken, across);
        let lit = graph.draw(&mut s, pointer.filter(|_| !open));

        // A column of several seconds is as high as the fastest of them, so
        // the line under it tells that one, with the newest one's age.
        let (said, (down, up)) = match &lit {
            Some(k) => {
                let ago = (n + 1 - k.end) as f32 + behind + r.shift;
                (graph::ago(ago), highest(&r.seconds[k.clone()]))
            }
            None => (graph::spanned(n as f32, ago), peak),
        };
        let values = [(human(up, "B/s"), c.up), (human(down, "B/s"), c.down)];
        graph::readout(&mut s, frame, &said, &[], &values, face, lit.is_none());
        s.rule(PAIR_RULE);

        // The ping and the packets lost on one line, the totals since boot
        // on the next, two to a line as the system's rows are.
        let row = g(12.0);
        let cell = |scene: &mut Scene, pen: &mut Pen, k: usize, name: &str| {
            let mut s = Sheet::new(scene, pen, p0, size, fade).wide(PAIR_WIDTH);
            let (xs, y) = s.pair_cell(k, PAIR_ROWS);
            let w = s.cell_name(xs[0], y, name);
            (xs, y, w)
        };
        let mut k = 0;
        if self.ping {
            let (rating, color) = self.rating(r.ping, on);
            let ([x0, x1], y, w) = cell(scene, pen, k, "Ping");
            let value = ping_text(r.ping, "–", "–");
            let vw = pen.width_in(face, &value, row);
            pen.write_in(
                face,
                scene,
                &value,
                at(x1, y),
                Align::End,
                row,
                color.faded(fade),
            );
            let pw = pen.width(rating, g(9.0)) + g(14.0);
            let px = x1 - vw - g(8.0) - pw;
            scene.push(RoundedRect {
                p0: at(px, y - 8.0),
                p1: at(px + pw, y + 8.0),
                radii: [g(8.0); 4],
                color: color.faded(0.16 * fade),
            });
            let mid = at(px + pw / 2.0, y);
            pen.write(scene, rating, mid, Align::Middle, g(9.0), color.faded(fade));
            // The host in the room the rating leaves it, cut short.
            let hx = x0 + w + g(6.0);
            let host = pen.fit_in(Family::Sans, &self.host, px - g(6.0) - hx, g(10.0));
            pen.write(scene, &host, at(hx, y), Align::Start, g(10.0), ink(0.35));
            k += 1;

            let ([_, x1], y, _) = cell(scene, pen, k, "Packet loss");
            let (text, color) = match self.loss(r) {
                Some((share, color)) => (format!("{share:.0} %"), color),
                None => ("–".to_owned(), on),
            };
            pen.write_in(
                face,
                scene,
                &text,
                at(x1, y),
                Align::End,
                row,
                color.faded(fade),
            );
            k += 1;
        }
        // The totals, last and alone on their line, take all of it: in a
        // column, two figures and the dots before them leave their name no
        // room.
        let (x1, y) = {
            let mut s = Sheet::new(scene, pen, p0, size, fade).wide(PAIR_WIDTH);
            let ([x0, _], y) = s.pair_cell(k, PAIR_ROWS);
            s.cell_name(x0, y, "Since boot");
            (s.right(), y)
        };
        let received = human(r.totals.0 as f32, "B");
        let sent = human(r.totals.1 as f32, "B");
        // The dots at the middle of the figures' digits, not of their line.
        let lift = (pen.fonts.face(face)).map_or(0.0, |f| f.capitals(row));
        let mut x = x1;
        for (text, color) in [(received, c.down), (sent, c.up)] {
            let w = pen.width_in(face, &text, row);
            pen.write_in(
                face,
                scene,
                &text,
                at(x, y),
                Align::End,
                row,
                color.faded(fade),
            );
            scene.push(Circle {
                center: Point::new(x - w - g(6.0), p0.y + g(y) + lift),
                r: g(2.5),
                color: color.faded(fade),
            });
            x -= w + g(20.0);
        }

        if open {
            self.draw_menu(scene, pen, rect, pointer, fade, r);
        }
    }

    /// The interfaces counted, at the panel's left under the title's
    /// picture, level with the lines under the figures: each with its
    /// kind's picture, as the list has it, as far as the title's column
    /// goes, and a chevron, as a button that opens a list has. Bare, lit on
    /// a pill while the pointer is on it or the list is open.
    #[allow(clippy::too_many_arguments)]
    fn draw_names(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        rect @ [p0, _]: [Point; 2],
        pointer: Option<Point>,
        fade: f32,
        r: &Reading,
        open: bool,
    ) {
        let g = |v: f32| self.grown(v);
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let (text, picture, chevron) = (ink(0.6), ink(0.5), ink(0.4));
        let (small, side, gap) = (g(9.5), g(11.0), g(4.0));
        let x0 = p0.x + g(INSET);
        let y = p0.y + g(PAIR_UNDER);
        let lift = pen.capitals(y, small);
        let room = g(PAIR_TITLE_W) - gap - side;
        // Each as far as it fits, with how many more there are after the
        // last that does.
        let up = r.counted_up(&self.adapters);
        let mut pieces: Vec<(Option<Symbol>, String)> = Vec::new();
        let mut x = x0;
        for (k, i) in up.iter().enumerate() {
            let w = side + gap + pen.width(&i.name, small);
            let more = format!("+{}", up.len() - k);
            let after = if k + 1 < up.len() {
                g(NAMES_APART) + pen.width(&more, small)
            } else {
                0.0
            };
            if x + w + after > x0 + room && k > 0 {
                pieces.push((None, more));
                break;
            }
            pieces.push((Some(i.kind.symbol()), i.name.clone()));
            x += w + g(NAMES_APART);
        }
        if up.is_empty() {
            pieces.push((None, "no adapter".to_owned()));
        }
        let width = |pen: &mut Pen, (symbol, name): &(Option<Symbol>, String)| {
            symbol.map_or(0.0, |_| side + gap) + pen.width(name, small)
        };
        let names: f32 = (pieces.iter()).map(|p| width(pen, p)).sum::<f32>()
            + g(NAMES_APART) * pieces.len().saturating_sub(1) as f32;
        self.names_w.set(names + gap + side);
        let names_rect = self.names_rect(rect);
        if open || pointer.is_some_and(|p| inside(names_rect, p)) {
            scene.push(RoundedRect {
                p0: names_rect[0],
                p1: names_rect[1],
                radii: [g(6.0); 4],
                color: ink(0.08),
            });
        }
        let mut x = x0;
        for piece @ (symbol, name) in &pieces {
            let w = width(pen, piece);
            if let Some(symbol) = symbol {
                pen.icon(
                    scene,
                    *symbol,
                    Point::new(x + side / 2.0, lift),
                    side,
                    picture,
                );
                let at = Point::new(x + side + gap, y);
                pen.write(scene, name, at, Align::Start, small, text);
            } else {
                pen.write(scene, name, Point::new(x, y), Align::Start, small, text);
            }
            x += w + g(NAMES_APART);
        }
        let at = Point::new(x0 + names + gap + side / 2.0, lift);
        pen.icon(scene, Symbol::ChevronsUpDown, at, side, chevron);
    }

    /// A ping's rating, and its colour.
    fn rating(&self, ping: Option<Option<f32>>, ink: Rgba) -> (&'static str, Rgba) {
        let c = self.colors.get();
        let (rating, grade) = rate(ping);
        let color = match grade {
            Some(Grade::Good) => c.good,
            Some(Grade::Fair) => c.warn,
            Some(Grade::Bad) => c.bad,
            None => ink,
        };
        (rating, color)
    }

    /// The share of the pings kept that went unanswered, in percent, and
    /// its colour: good for none, so-so below 5 %.
    fn loss(&self, r: &Reading) -> Option<(f32, Rgba)> {
        (r.asked > 0).then(|| {
            let share = 100.0 * r.lost as f32 / r.asked as f32;
            let color = match share {
                0.0 => self.colors.get().good,
                s if s < 5.0 => self.colors.get().warn,
                _ => self.colors.get().bad,
            };
            (share, color)
        })
    }

    /// A left press at `at` on the card `rect`: on the names, the list of
    /// `every` interface opens or closes; in it, a line picks.
    pub(super) fn press_card(&self, at: Point, rect: [Point; 2], every: &[Interface]) -> Pressed {
        let on_names = inside(self.names_rect(rect), at);
        match (adapters::is_open(), on_names) {
            (true, true) => {
                adapters::close();
                Pressed::Redraw
            }
            (true, false) => self.press_menu(at, rect, every),
            (false, true) => {
                adapters::open();
                Pressed::Redraw
            }
            (false, false) => Pressed::Nothing,
        }
    }

    pub(super) fn card_pressable(&self, at: Point, rect: [Point; 2], every: &[Interface]) -> bool {
        inside(self.names_rect(rect), at)
            || adapters::is_open() && self.menu_pressable(at, rect, every)
    }
}

/// How good a ping is, which its rating's colour says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grade {
    Good,
    Fair,
    Bad,
}

/// A ping's rating, as pleama gives one, and its grade, none before the
/// first answer.
pub(super) fn rate(ping: Option<Option<f32>>) -> (&'static str, Option<Grade>) {
    match ping {
        Some(Some(ms)) if ms < 20.0 => ("excellent", Some(Grade::Good)),
        Some(Some(ms)) if ms < 50.0 => ("good", Some(Grade::Good)),
        Some(Some(ms)) if ms < 100.0 => ("fair", Some(Grade::Fair)),
        Some(Some(_)) => ("poor", Some(Grade::Bad)),
        Some(None) => ("lost", Some(Grade::Bad)),
        None => ("waiting", None),
    }
}

/// The ping as the panel and the hover say it, `lost` while it goes
/// unanswered and `waiting` before the first answer.
pub(super) fn ping_text(ping: Option<Option<f32>>, lost: &str, waiting: &str) -> String {
    match ping {
        Some(Some(ms)) => millis(ms),
        Some(None) => lost.into(),
        None => waiting.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Paint, Role};
    use crate::panel::Orientation;
    use crate::testing::with_pen;
    use crate::widgets::{Fit, Widget};

    fn net(ping: bool) -> Net {
        let mut c = Config::default().net;
        c.ping = ping;
        with_pen(|pen| Net::new(&c, Fit::new(Orientation::Horizontal, 28.0), 13.0, pen.fonts))
    }

    /// The traffic takes the scheme's colours, and its own once the
    /// settings say so.
    #[test]
    fn the_colours_are_the_scheme_s_or_custom_ones() {
        let t = crate::theme::Theme::builtin();
        let mut c = Config::default().net;
        let n =
            with_pen(|pen| Net::new(&c, Fit::new(Orientation::Horizontal, 28.0), 13.0, pen.fonts));
        let p = n.palette(&t);
        assert_eq!(
            [p.up, p.down, p.good, p.warn, p.bad],
            [t.primary, t.secondary, t.good, t.alert, t.bad]
        );
        c.colors.custom = true;
        let own = renderer::Rgba::from_hex(0xd9665a, 1.0);
        c.colors.up = Paint::Own(own);
        let n =
            with_pen(|pen| Net::new(&c, Fit::new(Orientation::Horizontal, 28.0), 13.0, pen.fonts));
        assert_eq!(n.palette(&t).up, own);
        assert_eq!(n.palette(&t).down, t.secondary, "one without its own");
    }

    /// A colour set to one of the scheme's by its word is that colour in
    /// whatever scheme the traffic is drawn in, rather than a copy of it.
    #[test]
    fn a_role_follows_the_scheme_as_it_changes() {
        let mut c = Config::default().net;
        c.colors.custom = true;
        c.colors.up = Paint::Role(Role::Bad);
        c.colors.down = Paint::Role(Role::Accent);
        let n =
            with_pen(|pen| Net::new(&c, Fit::new(Orientation::Horizontal, 28.0), 13.0, pen.fonts));
        let one = crate::theme::Theme::builtin();
        let other = crate::theme::Theme {
            primary: renderer::Rgba::from_hex(0x112233, 1.0),
            bad: renderer::Rgba::from_hex(0x445566, 1.0),
            ..one.clone()
        };
        for t in [one, other] {
            let p = n.palette(&t);
            assert_eq!((p.up, p.down), (t.bad, t.primary));
        }
    }

    /// Each way's rate by its picture, which names it, and with `ping`, the
    /// ping, but without it nothing in its place.
    #[test]
    fn the_traffic_s_line_leaves_out_the_ping_when_it_is_off() {
        let r = Reading::example(super::super::MINUTE - 1, 7.3, true);
        let rate = |bytes: f32| human(bytes, "B/s");
        let (down, up) = (rate(r.down), rate(r.up));
        let ping = ping_text(r.ping, "lost", "…");
        let with = [("", down.as_str()), ("", up.as_str()), ("", ping.as_str())];
        assert_eq!(net(true).line_of(&r).figures(), with);
        assert_eq!(net(false).line_of(&r).figures(), with[..2]);
    }

    /// Under its name, the download, the upload, the ping where it pings,
    /// and what has passed each way since boot, which a reading before
    /// the first count leaves out.
    #[test]
    fn the_traffic_s_card_names_each_way_and_what_passed_in_all() {
        let r = Reading::example(super::super::MINUTE - 1, 7.3, true);
        let card = net(true).card_of(&r);
        assert_eq!(card.heading(), ("Traffic", ""));
        let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, ["Download", "Upload", "Ping", "In all"]);
        let (received, sent) = r.totals;
        let both = format!(
            "{} down · {} up",
            human(received as f32, "B"),
            human(sent as f32, "B")
        );
        assert_eq!(card.rows()[3].1, both);
        let none = Reading {
            totals: (0, 0),
            ..r
        };
        let labels: Vec<_> = (net(false).card_of(&none).rows().into_iter())
            .map(|(label, _)| label.to_owned())
            .collect();
        assert_eq!(labels, ["Download", "Upload"]);
    }

    /// The minute both ways over the rates, and the ping where it pings;
    /// a minute too young for columns leaves the rows alone.
    #[test]
    fn the_traffic_s_pictures_draw_its_minute_both_ways_over_the_figures() {
        let r = Reading::example(super::super::MINUTE - 1, 7.3, true);
        let card = net(true).pictures_of(&r);
        assert_eq!(card.kinds(), ["traffic", "row", "row", "row"]);
        let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, ["Download", "Upload", "Ping"]);
        let young = Reading {
            seconds: vec![None; r.seconds.len()],
            ..r
        };
        assert_eq!(net(false).pictures_of(&young).kinds(), ["row", "row"]);
    }

    #[test]
    fn the_panel_is_shorter_without_the_ping_s_line() {
        let (w, with) = net(true).card_size();
        let (_, without) = net(false).card_size();
        assert_eq!(w, PAIR_WIDTH);
        assert_eq!(with - without, PAIR_ROW);
    }

    /// The open list's shadow too, which falls on the panel.
    #[test]
    fn the_panel_draws_on_its_card_with_the_cursor_and_with_the_list_open() {
        let n = net(true);
        let (w, h) = n.card_size();
        let rect = [Point::new(50.0, 40.0), Point::new(50.0 + w, 40.0 + h)];
        let r = Reading::example(n.graph, 7.3, true);
        for (pointer, open) in [
            (None, false),
            (Some(Point::new(200.0, 190.0)), false),
            (Some(Point::new(250.0, 120.0)), true),
        ] {
            let mut scene = Scene::new();
            let window = n.zoom.borrow_mut().window(std::time::Instant::now());
            with_pen(|pen| n.draw_card(&mut scene, rect, 1.0, pointer, pen, &r, open, window));
            assert!(scene.shapes.len() > 100);
            let shadows = scene.shapes.iter().filter(|s| s.soft() > 0.0);
            assert_eq!(shadows.count(), usize::from(open), "{pointer:?}");
            for s in &scene.shapes {
                let [a, b] = s.bounds();
                let on = a.x >= rect[0].x
                    && a.y >= rect[0].y - 2.0
                    && b.x <= rect[1].x
                    && b.y <= rect[1].y;
                assert!(on, "{pointer:?} {open}: {a:?} {b:?}");
            }
        }
    }

    /// The panel on its card at the corner, drawn once as the shell draws
    /// it, with made-up seconds 5000 s in, which tells its zoom how many
    /// there are and where the graph's columns are.
    fn drawn_panel() -> (Net, [Point; 2]) {
        let n = net(true);
        let (w, h) = n.card_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let window = n.zoom.borrow_mut().window(std::time::Instant::now());
        let r = Reading::example(window.places, 5000.0, true);
        let mut scene = Scene::new();
        with_pen(|pen| n.draw_card(&mut scene, rect, 1.0, None, pen, &r, false, window));
        (n, rect)
    }

    fn middle([p0, p1]: [Point; 2]) -> Point {
        Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
    }

    /// Over its graph alone, round the second under the pointer, from
    /// 30 s out to the hour it keeps.
    #[test]
    fn the_traffic_s_graph_zooms_as_the_system_s() {
        let (n, rect) = drawn_panel();
        let frame @ [f0, _] = n.graph_frame(rect);
        let band = Point::new(middle(frame).x, f0.y - 10.0);
        assert!(!n.zoom_panel(band, rect, -1.0));
        assert!(!n.panel_moving());
        assert!(n.zoom_panel(middle(frame), rect, -1.0));
        assert!(n.panel_moving() && !n.zoom.borrow().following());
        assert_eq!(n.zoom.borrow_mut().rest().places, 44);
        n.zoom_panel(middle(frame), rect, -20.0);
        assert_eq!(n.zoom.borrow_mut().rest().places, 30);
        n.zoom_panel(middle(frame), rect, 40.0);
        let w = n.zoom.borrow_mut().rest();
        assert_eq!((w.places, w.end), (3600, graph::End::Behind(0)));
        n.panel_closed();
        let w = n.zoom.borrow_mut().window(std::time::Instant::now());
        assert_eq!(
            (w.places, w.end),
            (60, graph::End::Behind(0)),
            "as it opens"
        );
    }

    /// The Live button, at the graph's top right, follows now; the names
    /// of the interfaces under the title open their list, over which
    /// neither the wheel nor Live does anything.
    #[test]
    fn a_press_on_live_beside_the_adapters_button_follows_now() {
        let (n, rect) = drawn_panel();
        let frame = n.graph_frame(rect);
        let live = middle(graph::live_button(frame, n.size));
        let left = engine::Button::Left;
        assert!(!n.pressable(live, rect), "none while it follows now");
        n.zoom_panel(middle(frame), rect, -1.0);
        assert!(n.pressable(live, rect));
        assert_eq!(n.press_panel(live, rect, left), Pressed::Redraw);
        assert!(n.zoom.borrow().following() && !adapters::is_open());

        n.zoom_panel(middle(frame), rect, -1.0);
        assert_eq!(
            n.press_panel(middle(n.names_rect(rect)), rect, left),
            Pressed::Redraw
        );
        assert!(adapters::is_open());
        assert!(!n.zoom_panel(middle(frame), rect, -1.0), "under the list");
        assert!(!n.on_live(live, rect));
        n.panel_closed();
        assert!(!adapters::is_open());
    }

    #[test]
    fn the_loss_is_good_for_none_and_bad_from_five_percent() {
        let n = net(true);
        let c = n.colors.get();
        let loss = |asked, lost| {
            n.loss(&Reading {
                asked,
                lost,
                ..Reading::default()
            })
        };
        assert_eq!(loss(0, 0), None);
        assert_eq!(loss(40, 0), Some((0.0, c.good)));
        assert_eq!(loss(40, 1), Some((2.5, c.warn)));
        assert_eq!(loss(40, 2), Some((5.0, c.bad)));
    }

    #[test]
    fn a_ping_reads_as_its_time_or_as_lost_or_waiting() {
        assert_eq!(ping_text(Some(Some(13.4)), "lost", "waiting"), "13 ms");
        assert_eq!(ping_text(Some(None), "lost", "waiting"), "lost");
        assert_eq!(ping_text(None, "lost", "waiting"), "waiting");
    }
}
