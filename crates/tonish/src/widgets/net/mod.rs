//! Network traffic, as pleama's net widget shows it. On the bar, a
//! histogram of the last seconds, upload rising from its middle line and
//! download hanging from it, scrolling left a place a second, the two rates
//! level with their halves, each in its direction's colour, and how quickly
//! a ping is answered. Its panel has the rates large with their averages, a
//! graph of a longer while with its scales, the ping with a rating, the
//! packets lost and the totals since boot, and the interfaces counted,
//! which a click on them picks from a list.
//!
//! What it shows comes from the threads in `traffic.rs`, as a `Reading`,
//! which the tests make up instead.

mod adapters;
mod bar;
mod card;
mod figures;
mod traffic;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, Rgba, Scene};

use super::graph::Zoom;
use super::hover::{Mark, Tone};
use super::sheet::inside;
use super::{Card, Fit, Line, Pen, Pressed, Widget};
use crate::config::{self, PingStyle};
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::Symbol;
use crate::panel::Orientation;
use crate::units::human;

pub(crate) use traffic::Reading;

/// Upload's and download's colours, and a ping's from good to bad, as a
/// scheme has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub up: Rgba,
    pub down: Rgba,
    pub good: Rgba,
    pub warn: Rgba,
    pub bad: Rgba,
}

impl Default for Palette {
    fn default() -> Self {
        let hex = |h: u32| Rgba::from_hex(h, 1.0);
        Self {
            up: hex(0xc9a96e),
            down: hex(0x7fa7d9),
            good: hex(0x8fbf7f),
            warn: hex(0xd9b45a),
            bad: hex(0xd9665a),
        }
    }
}

/// The seconds a hover's columns show.
const MINUTE: usize = 60;

/// The rates the widest a rate is measured from, in four characters.
const WIDEST: [&str; 3] = ["999K", "9.9M", "999B"];

/// The rates' size on the bar, to the em, at the shipped text size and a
/// scale of 1, which the histogram's halves are as high as, and which the
/// panel's figures are laid out from: the size an older tonish shipped as
/// `net.font.size`, so that the widget keeps its shape.
const VALUE: f32 = 8.5;

/// [`VALUE`] as a share of the shipped text size, which an older tonish's
/// `net.font.size` comes to a scale of.
pub(crate) const RATES: f32 = VALUE / crate::fonts::SHIPPED;

#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    orientation: Orientation,
    histogram: bool,
    seconds: usize,
    rates: bool,
    graph: usize,
    floor: f32,
    ping: bool,
    style: PingStyle,
    host: String,
    /// The interfaces the settings count, none for every card.
    adapters: Vec<String>,
    paints: config::NetColors,
    /// `paints` as the scheme last drawn in has them.
    colors: Cell<Palette>,
    /// The rates' size on the bar, before it is scaled to fit, and the
    /// widest a rate is at it, measured as the widget is made.
    value: f32,
    rate_w: f32,
    /// The bar's text size, which the panel grows with, as the clock's.
    size: f32,
    length: f32,
    /// What fitting the bar scales it by, at most the fit's zoom: all of it
    /// on a bar along the top or the bottom, and the rates on one down a
    /// side, where the histogram takes the room there is, `across`, and
    /// the rest grows by the zoom, `unit`, alone.
    k: f32,
    across: f32,
    unit: f32,
    /// How wide the names of the interfaces counted are on the panel, as
    /// it was drawn last, for a press on them, which has no font.
    names_w: Cell<f32>,
    /// The panel's graph's.
    zoom: RefCell<Zoom>,
}

impl Net {
    /// Measures its rates in the font chosen, `size` the bar's text. What
    /// it shows follows the settings [`follow`] was given, which the shell
    /// gives it, rather than `net`: every monitor's bar makes a widget, and
    /// the one reader serves them all.
    pub fn new(net: &config::Net, fit: Fit, size: f32, fonts: &mut Fonts) -> Self {
        let value = size * RATES;
        let rate_w = (WIDEST.iter())
            .map(|t| fonts.measure(Family::Sans, t, value))
            .fold(0.0, f32::max)
            .ceil();
        let mut out = Self {
            orientation: fit.orientation,
            histogram: net.histogram,
            seconds: net.seconds as usize,
            rates: net.rates,
            graph: net.graph as usize,
            floor: net.floor,
            ping: net.ping,
            style: net.ping_style,
            host: net.ping_host.clone(),
            adapters: net.adapters.clone(),
            paints: net.colors,
            colors: Cell::new(Palette::default()),
            value,
            rate_w,
            size,
            length: 0.0,
            k: fit.zoom,
            across: bar::ACROSS * fit.zoom,
            unit: fit.zoom,
            names_w: Cell::new(0.0),
            zoom: RefCell::new(Zoom::new("net", net.graph as usize, 1.0, traffic::KEPT)),
        };
        out.fit(fit);
        out
    }

    /// Its colours in scheme `t`, or its own where the settings say so.
    fn palette(&self, t: &crate::theme::Theme) -> Palette {
        let p = &self.paints;
        if p.custom {
            Palette {
                up: p.up.resolve(t, t.primary),
                down: p.down.resolve(t, t.secondary),
                good: p.good.resolve(t, t.good),
                warn: p.warn.resolve(t, t.alert),
                bad: p.bad.resolve(t, t.bad),
            }
        } else {
            Palette {
                up: t.primary,
                down: t.secondary,
                good: t.good,
                warn: t.alert,
                bad: t.bad,
            }
        }
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// What its hover names in `r`: each way's rate and the ping, where it
    /// pings, each by its symbol and name, in the traffic's colours.
    fn figures(&self, r: &traffic::Reading) -> Vec<(Mark, Tone, &'static str, String)> {
        let c = self.colors.get();
        let rate = |bytes: f32| human(bytes, "B/s");
        let mut figures = vec![
            (
                Mark::Symbol(Symbol::Download),
                Tone::Own(c.down),
                "Download",
                rate(r.down),
            ),
            (
                Mark::Symbol(Symbol::Upload),
                Tone::Own(c.up),
                "Upload",
                rate(r.up),
            ),
        ];
        if self.ping {
            let tone = match r.ping {
                Some(Some(ms)) if ms < 50.0 => Tone::Own(c.good),
                Some(Some(ms)) if ms < 100.0 => Tone::Own(c.warn),
                Some(_) => Tone::Own(c.bad),
                None => Tone::Faint,
            };
            let ping = card::ping_text(r.ping, "lost", "…");
            figures.push((Mark::Symbol(Symbol::Ping), tone, "Ping", ping));
        }
        figures
    }

    /// Its hover's line in `r`, a reading with the last minute's seconds:
    /// each figure by its symbol alone, which names it.
    fn line_of(&self, r: &traffic::Reading) -> Line {
        (self.figures(r).into_iter()).fold(Line::new(), |line, (mark, tone, _, value)| {
            line.figure(mark, tone, "", value)
        })
    }

    /// Its hover's card in `r`: the figures, and what has passed each way
    /// since boot.
    fn card_of(&self, r: &traffic::Reading) -> Card {
        let card = (self.figures(r).into_iter())
            .fold(Card::new("Traffic"), |card, (mark, tone, label, value)| {
                card.row(mark, tone, label, value)
            });
        let (received, sent) = r.totals;
        if received == 0 && sent == 0 {
            return card;
        }
        let both = format!(
            "{} down · {} up",
            human(received as f32, "B"),
            human(sent as f32, "B")
        );
        card.row(Mark::Dot, Tone::Faint, "In all", both)
    }

    /// Its hover's card with pictures in `r`: the minute both ways, with
    /// each way's peak, over the figures.
    fn pictures_of(&self, r: &traffic::Reading) -> Card {
        let c = self.colors.get();
        let peak = |way: fn(&(f32, f32)) -> f32| {
            let most = r.seconds.iter().flatten().map(way).fold(0.0, f32::max);
            human(most, "B/s")
        };
        let peaks = [
            format!("peak down {}", peak(|s| s.0)),
            format!("peak up {}", peak(|s| s.1)),
        ];
        let tones = [Tone::Own(c.down), Tone::Own(c.up)];
        let card = Card::new("Traffic").traffic(r.seconds.clone(), r.taken, tones, peaks);
        (self.figures(r).into_iter()).fold(card, |card, (mark, tone, label, value)| {
            card.row(mark, tone, label, value)
        })
    }

    /// How the bar shows the ping, if it pings.
    fn style(&self) -> Option<PingStyle> {
        self.ping.then_some(self.style)
    }
}

/// Has the traffic gathered as `net` says, the settings of a bar that holds
/// the widget or of the monitor a card shows its panel on, or with none,
/// for neither, not at all.
pub fn follow(net: Option<&config::Net>) {
    traffic::follow(net);
}

/// The traffic's last ping, as its panel writes it, with its rating, or
/// `None` while the traffic doesn't ping, as while nothing gathers it or
/// `net.ping` is off.
pub(crate) fn ping() -> Option<(String, &'static str)> {
    let ping = traffic::last_ping()?;
    Some((card::ping_text(ping, "–", "–"), card::rate(ping).0))
}

/// Whether the panel's list of adapters is open, for the shell's tests.
#[cfg(test)]
pub(crate) fn listing() -> bool {
    adapters::is_open()
}

impl Widget for Net {
    fn name(&self) -> &'static str {
        "net"
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        self.colors.set(self.palette(pen.theme));
        self.draw_bar(scene, center, pen, &traffic::reading(self.seconds));
    }

    fn show(&self, _now: &Zoned) -> String {
        let r = traffic::reading(0);
        format!("down {} up {}", human(r.down, "B/s"), human(r.up, "B/s"))
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::PAIR_BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    // In each form, with the second sliding out, a minute of them.
    fn hover_line(&self, _now: &Zoned) -> Option<Line> {
        Some(self.line_of(&traffic::reading(MINUTE - 1)))
    }

    fn hover_card(&self, _now: &Zoned) -> Option<Card> {
        Some(self.card_of(&traffic::reading(MINUTE - 1)))
    }

    fn hover_pictures(&self, _now: &Zoned) -> Option<Card> {
        Some(self.pictures_of(&traffic::reading(MINUTE - 1)))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.colors.set(self.palette(pen.theme));
        let window = self.zoom.borrow_mut().window(Instant::now());
        let reading = traffic::reading_to(window.places, window.end);
        let open = adapters::is_open();
        self.draw_card(scene, rect, fade, pointer, pen, &reading, open, window);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        if self.on_live(at, rect) {
            self.zoom.borrow_mut().live();
            return Pressed::Redraw;
        }
        self.press_card(at, rect, &traffic::interfaces())
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.on_live(at, rect) || self.card_pressable(at, rect, &traffic::interfaces())
    }

    /// Over the graph, while the list of adapters is closed.
    fn zoom_panel(&self, at: Point, rect: [Point; 2], notches: f32) -> bool {
        let over = !adapters::is_open() && inside(self.graph_frame(rect), at);
        if over {
            self.zoom.borrow_mut().wheel(notches, at.x);
        }
        over
    }

    fn panel_moving(&self) -> bool {
        self.zoom.borrow().moving()
    }

    /// For the graph's lit column and the list's lines under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        adapters::close();
        self.zoom.borrow_mut().reset();
    }

    /// Every tenth of a second, for the columns to scroll smoothly.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        Some(super::graph::SLIDE_EVERY)
    }

    /// While a signal's bars sweep or blink after a ping, which at ten
    /// frames a second would be a jerk of five steps.
    fn moving(&self) -> bool {
        self.style() == Some(PingStyle::Bars)
            && traffic::answered_at().is_some_and(|at| at.elapsed().as_secs_f32() < bar::SWEEP)
    }
}
