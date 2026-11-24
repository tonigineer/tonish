//! The widget's panel, laid out as pleama's card: the heading every panel
//! has, with the interfaces counted under its title, which open their list
//! at a click; upload and
//! download large, with their averages; a graph of the last while, upload
//! above its middle line and download below on the same scale, with the
//! rates along its side, its seconds under it, and with the pointer on it
//! the second under it lit and read under it; and a line each for the
//! ping, the packets lost and the totals since boot.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::adapters::{self, Interface};
use super::figures::{level, value_at};
use super::{Net, Reading};
use crate::fonts::Face;
use crate::icons::symbols::Symbol;
use crate::units::{human, millis, short};
use crate::widgets::graph::{self, Graph, Series, Under};
use crate::widgets::sheet::{self, Sheet};
pub(super) use crate::widgets::sheet::{INSET, WIDTH};
use crate::widgets::{Align, Pen, Pressed};

/// Where its lines are from its top at the shipped size: the interfaces
/// counted, which are the heading's subtitle, the names of upload and
/// download, their figures and their averages, the graph's frame, which
/// leaves the room under it for the graph's seconds and the line under
/// them, the rule, and the first of the lines below it, each `ROW` apart,
/// with `FOOT` under the last.
pub(super) const HEADING: f32 = 46.0;
const NAME: f32 = 76.0;
const FIGURE: f32 = 98.0;
const AVERAGE: f32 = 118.0;
const GRAPH: (f32, f32) = (134.0, 202.0);
const RULE: f32 = 240.0;
const ROWS: f32 = 260.0;
const ROW: f32 = 24.0;
const FOOT: f32 = 22.0;

impl Net {
    pub(super) fn card_size(&self) -> (f32, f32) {
        let rows = if self.ping { 3.0 } else { 1.0 };
        let height = ROWS + ROW * (rows - 1.0) + FOOT;
        (self.grown(WIDTH), self.grown(height))
    }

    /// The names of the interfaces counted, the heading's subtitle: a
    /// button.
    pub(super) fn names_rect(&self, [p0, _]: [Point; 2]) -> [Point; 2] {
        let g = |v| self.grown(v);
        let x = p0.x + g(INSET + 36.0 + 12.0);
        let w = self.names_w.get().max(g(20.0));
        let y = p0.y + g(HEADING);
        [
            Point::new(x - g(6.0), y - g(9.0)),
            Point::new(x + w + g(6.0), y + g(9.0)),
        ]
    }

    /// The panel on the card `rect` as `r` has it, faded in by `fade`, the
    /// pointer at `pointer`, with the list of adapters over it if `open`.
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
    ) {
        if fade <= 0.0 {
            return;
        }
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let g = |v: f32| self.grown(v);
        let face = Face::Named(&self.face);
        let c = self.colors.get();
        let (left, right) = (p0.x + g(INSET), p0.x + g(WIDTH - INSET));
        let at = |x: f32, y: f32| Point::new(x, p0.y + g(y));

        // The sheet borrows the scene and the pen, so it is made anew for
        // each piece, between the ones the card draws itself.
        let size = self.size;

        // The heading, with the interfaces counted as a button under its
        // title, as far as the room there goes.
        let up = r.counted_up(&self.adapters);
        let names = if up.is_empty() {
            "no adapter".to_owned()
        } else {
            up.join("  ")
        };
        let room = right - g(18.0) - (left + g(48.0));
        self.names_w.set(pen.width(&names, g(10.0)).min(room));
        let names_rect = self.names_rect(rect);
        let lit = open || pointer.is_some_and(|p| inside(names_rect, p));
        scene.push(RoundedRect {
            p0: names_rect[0],
            p1: names_rect[1],
            radii: [g(6.0); 4],
            color: ink(if lit { 0.09 } else { 0.045 }),
        });
        let primary = pen.theme.primary;
        let words = ("Network", names.as_str());
        sheet::heading(
            scene,
            pen,
            p0,
            g,
            (left, right),
            Symbol::Wired,
            words,
            primary,
            fade,
        );

        // Upload and download, each with its average over the graph's while.
        let known: Vec<(f32, f32)> = r.seconds.iter().skip(1).flatten().copied().collect();
        let mean = |pick: fn(&(f32, f32)) -> f32| {
            if known.is_empty() {
                0.0
            } else {
                known.iter().map(pick).sum::<f32>() / known.len() as f32
            }
        };
        let half = (right - left) / 2.0;
        let columns = [
            ("Upload", r.up, mean(|s| s.1), c.up),
            ("Download", r.down, mean(|s| s.0), c.down),
        ];
        for (i, (name, rate, average, color)) in columns.into_iter().enumerate() {
            let x = left + half * i as f32;
            Sheet::new(scene, pen, p0, size, fade).named(x, NAME, name, color);
            let figure = human(rate, "B/s");
            let big = g(2.0 * self.value);
            pen.write_in(
                face,
                scene,
                &figure,
                at(x, FIGURE),
                Align::Start,
                big,
                color.faded(fade),
            );
            let average = format!("avg {}", human(average, "B/s"));
            Sheet::new(scene, pen, p0, size, fade).under(x, AVERAGE, &average, half);
        }

        // Upload and download on one scale, so that their columns compare.
        let (top, bottom) = (p0.y + g(GRAPH.0), p0.y + g(GRAPH.1));
        let frame = [Point::new(left, top), Point::new(right, bottom)];
        let peak = highest(&r.seconds[1.min(r.seconds.len())..]);
        let full = peak.0.max(peak.1);
        let n = r.seconds.len().saturating_sub(1);
        let levels: Vec<Option<(f32, f32)>> = (r.seconds.iter())
            .map(|s| {
                s.map(|(down, up)| (level(up, full, self.floor), level(down, full, self.floor)))
            })
            .collect();
        let rates = [0.5, 1.0].map(|l| short(value_at(l, full, self.floor)));
        let scale = [(0.0, "0"), (0.5, &rates[0]), (1.0, &rates[1])];
        let marks = if full > self.floor.max(1.0) {
            &scale[..]
        } else {
            &scale[..1]
        };
        let graph = Graph {
            frame,
            series: Series::Mirrored(&levels),
            marks,
            under: Under::Times { span: n as f32 },
            colors: [c.up, c.down],
            shift: Some(r.shift),
            taken: r.taken,
        };
        let mut s = Sheet::new(scene, pen, p0, size, fade);
        let lit = graph.draw(&mut s, pointer.filter(|_| !open));

        // A column of several seconds is as high as the fastest of them, so
        // the line under it tells that one, with the newest one's age.
        let (said, (down, up)) = match &lit {
            Some(k) => {
                let ago = (n + 1 - k.end) as f32 + r.shift;
                (graph::ago(ago), highest(&r.seconds[k.clone()]))
            }
            None => (format!("last {n} s"), peak),
        };
        let values = [(human(up, "B/s"), c.up), (human(down, "B/s"), c.down)];
        graph::readout(&mut s, frame, &said, &values, face, lit.is_none());

        Sheet::new(scene, pen, p0, size, fade).rule(RULE);

        // A line each for the ping, the packets lost and the totals.
        let row = g(12.0 * self.value / 8.5).min(g(14.0));
        let mut y = ROWS;
        if self.ping {
            let w = Sheet::new(scene, pen, p0, size, fade).row_name(y, "Ping");
            let host = at(left + w + g(8.0), y);
            pen.write(scene, &self.host, host, Align::Start, g(10.0), ink(0.35));
            let (rating, color) = self.rating(r.ping, on);
            let value = ping_text(r.ping, "–", "–");
            let vw = pen.width_in(face, &value, row);
            pen.write_in(
                face,
                scene,
                &value,
                at(right, y),
                Align::End,
                row,
                color.faded(fade),
            );
            let pw = pen.width(rating, g(9.0)) + g(14.0);
            let px = right - vw - g(10.0) - pw;
            scene.push(RoundedRect {
                p0: at(px, y - 8.0),
                p1: at(px + pw, y + 8.0),
                radii: [g(8.0); 4],
                color: color.faded(0.16 * fade),
            });
            let mid = at(px + pw / 2.0, y);
            pen.write(scene, rating, mid, Align::Middle, g(9.0), color.faded(fade));
            y += ROW;

            Sheet::new(scene, pen, p0, size, fade).row_name(y, "Packet loss");
            let (text, color) = match self.loss(r) {
                Some((share, color)) => (format!("{share:.0} %"), color),
                None => ("–".to_owned(), on),
            };
            pen.write_in(
                face,
                scene,
                &text,
                at(right, y),
                Align::End,
                row,
                color.faded(fade),
            );
            y += ROW;
        }
        Sheet::new(scene, pen, p0, size, fade).row_name(y, "Since boot");
        let received = human(r.totals.0 as f32, "B");
        let sent = human(r.totals.1 as f32, "B");
        // The dots at the middle of the figures' digits, not of their line.
        let lift = (pen.fonts.face(face)).map_or(0.0, |f| f.capitals(row));
        let mut x = right;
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

    /// A ping's rating, as pleama gives one, and its colour.
    fn rating(&self, ping: Option<Option<f32>>, ink: Rgba) -> (&'static str, Rgba) {
        let c = self.colors.get();
        match ping {
            Some(Some(ms)) if ms < 20.0 => ("excellent", c.good),
            Some(Some(ms)) if ms < 50.0 => ("good", c.good),
            Some(Some(ms)) if ms < 100.0 => ("fair", c.warn),
            Some(Some(_)) => ("poor", c.bad),
            Some(None) => ("lost", c.bad),
            None => ("waiting", ink),
        }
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

/// The ping as the panel and the hover say it, `lost` while it goes
/// unanswered and `waiting` before the first answer.
pub(super) fn ping_text(ping: Option<Option<f32>>, lost: &str, waiting: &str) -> String {
    match ping {
        Some(Some(ms)) => millis(ms),
        Some(None) => lost.into(),
        None => waiting.into(),
    }
}

/// The fastest of `seconds` down and up, each apart.
fn highest(seconds: &[Option<(f32, f32)>]) -> (f32, f32) {
    (seconds.iter().flatten()).fold((0.0, 0.0), |p, s| (p.0.max(s.0), p.1.max(s.1)))
}

pub(super) fn inside([p0, p1]: [Point; 2], at: Point) -> bool {
    (p0.x..p1.x).contains(&at.x) && (p0.y..p1.y).contains(&at.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Paint, Role};
    use crate::panel::Orientation;
    use crate::testing::with_pen;
    use crate::widgets::Fit;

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

    /// Over its last minute, then the upload and, with `ping`, the ping.
    #[test]
    fn the_traffic_s_hover_leads_with_the_download() {
        let r = Reading::example(super::super::MINUTE - 1, 7.3, true);
        let h = net(true).hover_of(&r);
        let rate = |bytes: f32| human(bytes, "B/s");
        let (down, up) = (rate(r.down), rate(r.up));
        let ping = ping_text(r.ping, "lost", "…");
        assert_eq!(
            h.figures(),
            [
                ("Download", down.as_str()),
                ("Upload", up.as_str()),
                ("Ping", ping.as_str())
            ]
        );
        let downs: Vec<_> = r.seconds.iter().map(|s| s.map(|(down, _)| down)).collect();
        assert_eq!(downs.len(), 60);
        assert_eq!(h.minute(), Some((&downs[..], r.taken)));
        assert_eq!(net(false).hover_of(&r).figures().len(), 2, "no ping");
    }

    #[test]
    fn the_panel_is_shorter_without_the_ping_s_lines() {
        let (w, with) = net(true).card_size();
        let (_, without) = net(false).card_size();
        assert_eq!(w, WIDTH);
        assert_eq!(with - without, 2.0 * ROW);
    }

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
            with_pen(|pen| n.draw_card(&mut scene, rect, 1.0, pointer, pen, &r, open));
            assert!(scene.shapes.len() > 100);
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
