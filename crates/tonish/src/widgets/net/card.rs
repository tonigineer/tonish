//! The widget's panel, laid out as pleama's card: the heading every panel
//! has, with the interfaces counted under its title, which open their list
//! at a click; upload and
//! download large, with their averages; a graph of the last while, upload
//! above its middle line and download below on the same scale, with the
//! rates along its side, its seconds under it, and with the pointer on it a
//! cursor that reads the second under it; and a line each for the ping, the
//! packets lost and the totals since boot.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::adapters::{self, Interface};
use super::bar::{Columns, bar};
use super::figures::value_at;
use super::{Net, Reading};
use crate::fonts::Face;
use crate::icons::symbols::Symbol;
use crate::units::{human, millis, short};
use crate::widgets::sheet::{self, Sheet};
pub(super) use crate::widgets::sheet::{INSET, WIDTH};
use crate::widgets::{Align, Pen, Pressed};

/// Where its lines are from its top at the shipped size: the interfaces
/// counted, which are the heading's subtitle, the names of upload and
/// download, their figures and their averages, the graph's frame, its
/// seconds, the line under it, the rule, and the first of the lines below
/// it, each `ROW` apart, with `FOOT` under the last.
pub(super) const HEADING: f32 = 46.0;
const NAME: f32 = 76.0;
const FIGURE: f32 = 98.0;
const AVERAGE: f32 = 118.0;
const GRAPH: (f32, f32) = (134.0, 202.0);
const SECONDS: f32 = 210.0;
const UNDER: f32 = 226.0;
const RULE: f32 = 240.0;
const ROWS: f32 = 260.0;
const ROW: f32 = 24.0;
const FOOT: f32 = 22.0;
/// The graph's rates take this much of its frame's left side.
const SCALE_W: f32 = 34.0;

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

        // The graph, in a faint frame, with the same scale up and down so
        // that their columns compare.
        let (top, bottom) = (p0.y + g(GRAPH.0), p0.y + g(GRAPH.1));
        let frame = [Point::new(left, top), Point::new(right, bottom)];
        scene.push(RoundedRect {
            p0: frame[0],
            p1: frame[1],
            radii: [g(8.0); 4],
            color: ink(0.035),
        });
        let middle = (top + bottom) / 2.0;
        let (gl, gr) = (left + g(SCALE_W), right - g(8.0));
        let peak = (known.iter()).fold((0.0f32, 0.0f32), |p, s| (p.0.max(s.0), p.1.max(s.1)));
        let full = peak.0.max(peak.1);
        let n = r.seconds.len().saturating_sub(1);
        let step = (gr - gl) / (n as f32 + 1.6);
        let columns = Columns {
            x: gl,
            step,
            w: (step * 0.6).max(0.75),
            middle,
            half: (bottom - top) / 2.0 - g(6.0),
            stub: None,
            unit: 1.0,
        };
        let (tiny, faint) = (g(7.5), ink(0.35));
        // Its rates along its left side, at the top of each half and half
        // way up, with a faint line across at each.
        let scale_x = gl - g(6.0);
        pen.write(
            scene,
            "0",
            Point::new(scale_x, middle),
            Align::End,
            tiny,
            faint,
        );
        if full > self.floor.max(1.0) {
            for l in [1.0, 0.5] {
                let v = short(value_at(l, full, self.floor));
                let dy = 0.5 + columns.half * l;
                for y in [middle - dy, middle + dy] {
                    scene.push(bar(gl, y - 0.5, gr - gl, 1.0, ink(0.045)));
                    pen.write(scene, &v, Point::new(scale_x, y), Align::End, tiny, faint);
                }
            }
        }
        // Its seconds under it, which stay put as the columns scroll past.
        for ago in (0..=n).step_by(tick(n)) {
            let x = gl + (n + 1 - ago) as f32 * step + columns.w / 2.0;
            if ago > 0 {
                scene.push(bar(
                    x - 0.5,
                    top + g(4.0),
                    1.0,
                    bottom - top - g(8.0),
                    ink(0.045),
                ));
            }
            let label = match ago {
                0 => "now".to_owned(),
                a if a >= 120 && a % 60 == 0 => format!("{}m", a / 60),
                a => format!("{a}s"),
            };
            pen.write(scene, &label, at(x, SECONDS), Align::Middle, tiny, faint);
        }
        scene.push(bar(gl, middle - 0.5, gr - gl, 1.0, ink(0.1)));
        columns.draw(scene, r, (full, full), self.floor, (c.down, c.up), fade);

        // Under the graph, its while and its peaks, or with the pointer on
        // it, the second under the pointer.
        let small = g(9.5);
        let cursor = (pointer.filter(|p| !open && inside(frame, *p)))
            .map(|p| column_at(&columns, p.x, r.shift, n));
        let (label, values) = match cursor {
            Some(k) => {
                let x = columns.x(k, r.shift) + columns.w / 2.0;
                scene.push(bar(
                    x - 0.5,
                    top + g(4.0),
                    1.0,
                    bottom - top - g(8.0),
                    ink(0.45),
                ));
                let ago = (n - k) as f32 + r.shift;
                (format!("{ago:.0} s ago"), r.seconds[k].unwrap_or_default())
            }
            None => (format!("last {n} s"), peak),
        };
        let y = p0.y + g(UNDER);
        pen.write(
            scene,
            &label,
            Point::new(left, y),
            Align::Start,
            small,
            ink(0.4),
        );
        let (pu, pd) = (human(values.1, "B/s"), human(values.0, "B/s"));
        let mut x = right;
        let wd = pen.width_in(face, &pd, small);
        pen.write_in(
            face,
            scene,
            &pd,
            Point::new(x, y),
            Align::End,
            small,
            c.down.faded(fade),
        );
        x -= wd + g(8.0);
        let wu = pen.width_in(face, &pu, small);
        pen.write_in(
            face,
            scene,
            &pu,
            Point::new(x, y),
            Align::End,
            small,
            c.up.faded(fade),
        );
        x -= wu + g(6.0);
        if cursor.is_none() {
            pen.write(scene, "peak", Point::new(x, y), Align::End, small, ink(0.4));
        }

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

/// Every how many seconds the graph of `n` marks: as often as leaves six
/// marks at the most, on a round number.
fn tick(n: usize) -> usize {
    [5, 10, 15, 30, 60, 120, 300]
        .into_iter()
        .find(|t| n / t <= 5)
        .unwrap_or(300)
}

/// The column of `columns` under `x`, scrolled `shift`, of `n` and the one
/// sliding out, which the cursor never reads.
fn column_at(columns: &Columns, x: f32, shift: f32, n: usize) -> usize {
    let k = ((x - columns.x - columns.w / 2.0) / columns.step - 1.0 + shift).round();
    k.clamp(1.0, n as f32) as usize
}

pub(super) fn inside([p0, p1]: [Point; 2], at: Point) -> bool {
    (p0.x..p1.x).contains(&at.x) && (p0.y..p1.y).contains(&at.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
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
        c.colors.up = Some(renderer::Rgba::from_hex(0xd9665a, 1.0));
        let n =
            with_pen(|pen| Net::new(&c, Fit::new(Orientation::Horizontal, 28.0), 13.0, pen.fonts));
        assert_eq!(Some(n.palette(&t).up), c.colors.up);
        assert_eq!(n.palette(&t).down, t.secondary, "one without its own");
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
        let downs: Vec<_> = r.seconds.iter().map(|s| s.unwrap().0).collect();
        assert_eq!(downs.len(), 60);
        assert_eq!(h.trend_values(), Some(&downs[..]));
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
    fn the_graph_marks_six_times_at_the_most_on_round_seconds() {
        assert_eq!(tick(20), 5);
        assert_eq!(tick(60), 15);
        assert_eq!(tick(90), 30);
        assert_eq!(tick(300), 60);
        for n in [20, 45, 60, 120, 200, 300] {
            assert!(n / tick(n) < 6, "{n}");
        }
    }

    #[test]
    fn the_cursor_reads_the_column_under_it_but_never_the_one_sliding_out() {
        let c = Columns {
            x: 0.0,
            step: 4.0,
            w: 2.0,
            middle: 0.0,
            half: 10.0,
            stub: None,
            unit: 1.0,
        };
        for k in 1..=60 {
            let x = c.x(k, 0.3) + 1.0;
            assert_eq!(column_at(&c, x, 0.3, 60), k);
        }
        assert_eq!(column_at(&c, -50.0, 0.3, 60), 1);
        assert_eq!(column_at(&c, 900.0, 0.3, 60), 60);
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
