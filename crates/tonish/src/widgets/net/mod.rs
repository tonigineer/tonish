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
//! which the settings' demos make up instead.

mod adapters;
mod bar;
mod card;
mod figures;
mod traffic;

use std::cell::Cell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::{Fit, Pen, Pressed, Widget};
use crate::config::{self, PingStyle};
use crate::fonts::{self, Face, Fonts};
use crate::panel::Orientation;

pub(crate) use figures::human;
pub(crate) use traffic::Reading;

/// The rates the widest a rate is measured from, in four characters.
const WIDEST: [&str; 3] = ["999K", "9.9M", "999B"];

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
    colors: config::NetColors,
    /// The values' fontconfig pattern and size, and the widest a rate is in
    /// it, measured as the widget is made.
    face: String,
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
}

impl Net {
    /// Measures its rates in the values' font, `size` the bar's text. What
    /// it shows follows the settings [`follow`] was given, which the shell
    /// gives it, rather than `net`: a widget is made for the settings'
    /// demos too, which must not ping.
    pub fn new(net: &config::Net, fit: Fit, size: f32, fonts: &mut Fonts) -> Self {
        let face = fonts::pattern(&net.font.family, net.font.weight);
        let rate_w = (WIDEST.iter())
            .map(|t| fonts.measure(Face::Named(&face), t, net.font.size))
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
            colors: net.colors,
            face,
            value: net.font.size,
            rate_w,
            size,
            length: 0.0,
            k: fit.zoom,
            across: bar::ACROSS * fit.zoom,
            unit: fit.zoom,
            names_w: Cell::new(0.0),
        };
        out.fit(fit);
        out
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        v * self.size / super::clock::SHIPPED
    }

    /// The seconds its histogram on the bar and its panel's graph show.
    pub(crate) fn seconds(&self) -> (usize, usize) {
        (self.seconds, self.graph)
    }

    /// The widget on the bar as `r` has it rather than the counters: for
    /// the settings' demos, which make their figures up.
    pub(crate) fn draw_reading(
        &self,
        scene: &mut Scene,
        center: Point,
        pen: &mut Pen,
        r: &Reading,
    ) {
        self.draw_bar(scene, center, pen, r);
    }

    /// Its panel on the card `rect` as `r` has it, faded in by `fade`.
    pub(crate) fn draw_card_reading(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pen: &mut Pen,
        r: &Reading,
    ) {
        self.draw_card(scene, rect, fade, None, pen, r, false);
    }

    /// How the bar shows the ping, if it pings.
    fn style(&self) -> Option<PingStyle> {
        self.ping.then_some(self.style)
    }
}

/// Has the traffic gathered as `net` says, the settings of a bar that holds
/// the widget, or with none, for no bar holding it, not at all.
pub fn follow(net: Option<&config::Net>) {
    traffic::follow(net);
}

/// The bytes received and sent since boot by the cards in `dev`, as
/// `/proc/net/dev` lists them, summed as the traffic counts them by
/// default.
pub(crate) fn card_totals(dev: &str) -> (u64, u64) {
    let (rx, tx, _) = traffic::sum(dev, &[], traffic::look);
    (rx, tx)
}

/// Ends the `ping` the traffic runs, before a new build starts in this
/// process's place.
pub fn stop() {
    traffic::stop();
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
        self.draw_bar(scene, center, pen, &traffic::reading(self.seconds));
    }

    fn show(&self, _now: &Zoned) -> String {
        let r = traffic::reading(0);
        format!("down {} up {}", human(r.down, "B/s"), human(r.up, "B/s"))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    /// The ping, which the bar shows only as a bar: its rates it shows
    /// already.
    fn hover(&self, _now: &Zoned) -> Option<String> {
        self.ping
            .then(|| card::ping_text(traffic::reading(0).ping, "No answer", "Pinging"))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let reading = traffic::reading(self.graph);
        let open = adapters::is_open();
        self.draw_card(scene, rect, fade, pointer, pen, &reading, open);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2]) -> Pressed {
        self.press_card(at, rect, &traffic::interfaces())
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.card_pressable(at, rect, &traffic::interfaces())
    }

    /// For the graph's cursor and the list's lines under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        adapters::close();
    }

    /// Every tenth of a second, for the columns to scroll smoothly.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }
}
