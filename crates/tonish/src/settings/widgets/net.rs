//! The traffic widget's settings, which a click on it on the Bar page
//! shows: what it shows on the bar and on its panel, how often it reads,
//! its ping, its colours and its values' font.

use super::super::pages::{Control, Row, Slider, rule, slider};
use crate::changes::Value;
use crate::config;

const PING_STYLES: &[(&str, &str)] = &[("Below", "below"), ("Behind", "behind"), ("Bars", "bars")];

/// `text` as a colour of the widget's own, or none for the scheme's;
/// `old` where it is neither.
fn paint(text: &str, old: Option<renderer::Rgba>) -> Option<renderer::Rgba> {
    if text == "scheme" {
        return None;
    }
    config::parse_color(text).map_or(old, Some)
}

const RULE_BAR: Row = rule("net.~bar", "Bar");

const ROW_CAPSULE: Row = Row {
    path: "net.capsule",
    about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
    set: |c, v| c.net.capsule = *v == Value::Bool(true),
    label: "Capsule",
    control: Control::Toggle,
    get: |c| Value::Bool(c.net.capsule),
};

const ROW_HISTOGRAM: Row = Row {
    path: "net.histogram",
    about: "Whether the bar shows the last seconds' traffic as columns, upload rising from a middle line and download hanging from it.",
    set: |c, v| c.net.histogram = *v == Value::Bool(true),
    label: "Histogram",
    control: Control::Toggle,
    get: |c| Value::Bool(c.net.histogram),
};

const ROW_SECONDS: Row = Row {
    path: "net.seconds",
    about: "How many seconds the histogram on the bar shows, a column each.",
    set: |c, v| c.net.seconds = v.number(),
    label: "Histogram Seconds",
    control: slider(4.0, 30.0, 1.0, "s"),
    get: |c| Value::Number(c.net.seconds),
};

const ROW_RATES: Row = Row {
    path: "net.rates",
    about: "Whether the bar shows the rates up and down, each in its colour.",
    set: |c, v| c.net.rates = *v == Value::Bool(true),
    label: "Rates",
    control: Control::Toggle,
    get: |c| Value::Bool(c.net.rates),
};

const ROW_PING: Row = Row {
    path: "net.ping",
    about: "Whether the widget asks a host how quickly it answers, as a thin bar under its histogram, the fuller and the greener the quicker, red while unanswered.",
    set: |c, v| c.net.ping = *v == Value::Bool(true),
    label: "Ping",
    control: Control::Toggle,
    get: |c| Value::Bool(c.net.ping),
};

const ROW_PING_STYLE: Row = Row {
    path: "net.ping_style",
    about: "How the bar shows the ping: as a thin bar below the histogram, as an upright bar behind the rates, or as a signal's bars after them; the fuller or the more lit, the quicker.",
    set: |c, v| {
        c.net.ping_style = match v.text() {
            "behind" => config::PingStyle::Behind,
            "bars" => config::PingStyle::Bars,
            _ => config::PingStyle::Below,
        }
    },
    label: "Ping Style",
    control: Control::Choice(PING_STYLES),
    get: |c| {
        Value::Text(
            match c.net.ping_style {
                config::PingStyle::Below => "below",
                config::PingStyle::Behind => "behind",
                config::PingStyle::Bars => "bars",
            }
            .into(),
        )
    },
};

const RULE_PANEL: Row = rule("net.~panel", "Panel");

const ROW_GRAPH: Row = Row {
    path: "net.graph",
    about: "How many seconds the graph on the widget's panel shows.",
    set: |c, v| c.net.graph = v.number(),
    label: "Graph Seconds",
    control: slider(20.0, 300.0, 10.0, "s"),
    get: |c| Value::Number(c.net.graph),
};

const RULE_READINGS: Row = rule("net.~readings", "Readings");

const ROW_SAMPLE: Row = Row {
    path: "net.sample",
    about: "How often the rates are read from the network cards. Shorter follows the traffic more closely; longer smooths it.",
    set: |c, v| c.net.sample = v.number(),
    label: "Read Every",
    control: slider(0.25, 2.0, 0.25, "s"),
    get: |c| Value::Number(c.net.sample),
};

const ROW_FLOOR: Row = Row {
    path: "net.floor",
    about: "The bytes a second below which a column stays empty, so that the trickle of an idle network doesn't show.",
    set: |c, v| c.net.floor = v.number(),
    label: "Floor",
    control: slider(0.0, 8192.0, 128.0, "B/s"),
    get: |c| Value::Number(c.net.floor),
};

const ROW_PING_HOST: Row = Row {
    path: "net.ping_host",
    about: "Whom the widget pings, by name or address, such as 1.1.1.1. Enter sets it, Escape leaves it as it was.",
    set: |c, v| c.net.ping_host = v.text().into(),
    label: "Ping Host",
    control: Control::Text(pings),
    get: |c| Value::Text(c.net.ping_host.clone()),
};

const ROW_PING_EVERY: Row = Row {
    path: "net.ping_every",
    about: "How many seconds pass between two pings.",
    set: |c, v| c.net.ping_every = v.number(),
    label: "Ping Every",
    control: Control::Slider(Slider {
        min: 1.0,
        max: 60.0,
        step: 1.0,
        unit: "s",
        zero: None,
        fills: false,
        corners: None,
    }),
    get: |c| Value::Number(c.net.ping_every),
};

const RULE_COLOURS: Row = rule("net.~colours", "Colours");

const ROW_COLORS_CUSTOM: Row = Row {
    path: "net.colors.custom",
    about: "Whether the widget has colours of its own rather than the colour scheme's: its accent for upload, its second colour for download, and its good, so-so and bad colours for the ping. On, a row for each shows the scheme's colour first, which a click goes back to, then a button that opens colours to pick its own from.",
    set: |c, v| c.net.colors.custom = *v == Value::Bool(true),
    label: "Custom colours",
    control: Control::Toggle,
    get: |c| Value::Bool(c.net.colors.custom),
};

const ROW_COLORS_UP: Row = Row {
    path: "net.colors.up",
    about: "Upload's colour: its columns, its rate and its figures on the panel.",
    set: |c, v| {
        c.net.colors.up = paint(v.text(), c.net.colors.up);
        c.net.colors.custom = true;
    },
    label: "Upload",
    control: Control::Paint("accent"),
    get: |c| Value::Text(config::paint_text(c.net.colors.up)),
};

const ROW_COLORS_DOWN: Row = Row {
    path: "net.colors.down",
    about: "Download's colour: its columns, its rate and its figures on the panel.",
    set: |c, v| {
        c.net.colors.down = paint(v.text(), c.net.colors.down);
        c.net.colors.custom = true;
    },
    label: "Download",
    control: Control::Paint("second"),
    get: |c| Value::Text(config::paint_text(c.net.colors.down)),
};

const ROW_COLORS_GOOD: Row = Row {
    path: "net.colors.good",
    about: "A quick ping's colour, under 50 ms on the panel, and a packet loss of none.",
    set: |c, v| {
        c.net.colors.good = paint(v.text(), c.net.colors.good);
        c.net.colors.custom = true;
    },
    label: "Good",
    control: Control::Paint("good"),
    get: |c| Value::Text(config::paint_text(c.net.colors.good)),
};

const ROW_COLORS_WARN: Row = Row {
    path: "net.colors.warn",
    about: "A so-so ping's colour, under 100 ms on the panel, and a packet loss under 5%.",
    set: |c, v| {
        c.net.colors.warn = paint(v.text(), c.net.colors.warn);
        c.net.colors.custom = true;
    },
    label: "Fair",
    control: Control::Paint("alert"),
    get: |c| Value::Text(config::paint_text(c.net.colors.warn)),
};

const ROW_COLORS_BAD: Row = Row {
    path: "net.colors.bad",
    about: "A slow or lost ping's colour, and a packet loss of 5% or more.",
    set: |c, v| {
        c.net.colors.bad = paint(v.text(), c.net.colors.bad);
        c.net.colors.custom = true;
    },
    label: "Bad",
    control: Control::Paint("bad"),
    get: |c| Value::Text(config::paint_text(c.net.colors.bad)),
};

const RULE_TEXT: Row = rule("net.~text", "Text");

const ROW_FONT_FAMILY: Row = Row {
    path: "net.font.family",
    about: "The family of the rates on the bar and of the figures on the panel. A monospaced family keeps the rates from shifting as their digits change.",
    set: |c, v| c.net.font.family = v.text().into(),
    label: "Value Font",
    control: Control::Font,
    get: |c| Value::Text(c.net.font.family.clone()),
};

const ROW_FONT_SIZE: Row = Row {
    path: "net.font.size",
    about: "How large the rates on the bar are, in pixels. The panel's large figures are twice as large.",
    set: |c, v| c.net.font.size = v.number(),
    label: "Value Size",
    control: slider(6.0, 16.0, 0.5, "px"),
    get: |c| Value::Number(c.net.font.size),
};

const ROW_FONT_WEIGHT: Row = Row {
    path: "net.font.weight",
    about: "How heavy the rates and the figures are, from 100, thin, to 900, black.",
    set: |c, v| c.net.font.weight = v.number().round().clamp(1.0, 1000.0) as u16,
    label: "Value Weight",
    control: slider(100.0, 900.0, 100.0, ""),
    get: |c| Value::Number(f32::from(c.net.font.weight)),
};

/// Every row, for what goes through every setting.
pub(in crate::settings) const ROWS: &[Row] = &[
    RULE_BAR,
    ROW_CAPSULE,
    ROW_HISTOGRAM,
    ROW_SECONDS,
    ROW_RATES,
    ROW_PING,
    ROW_PING_STYLE,
    RULE_PANEL,
    ROW_GRAPH,
    RULE_READINGS,
    ROW_SAMPLE,
    ROW_FLOOR,
    ROW_PING_HOST,
    ROW_PING_EVERY,
    RULE_COLOURS,
    ROW_COLORS_CUSTOM,
    ROW_COLORS_UP,
    ROW_COLORS_DOWN,
    ROW_COLORS_GOOD,
    ROW_COLORS_WARN,
    ROW_COLORS_BAD,
    RULE_TEXT,
    ROW_FONT_FAMILY,
    ROW_FONT_SIZE,
    ROW_FONT_WEIGHT,
];

/// The rows as the page shows them: the colours only while the widget has
/// colours of its own, as the scheme's apply otherwise.
pub(in crate::settings) fn rows(custom: bool) -> &'static [Row] {
    const PLAIN: &[Row] = &[
        RULE_BAR,
        ROW_CAPSULE,
        ROW_HISTOGRAM,
        ROW_SECONDS,
        ROW_RATES,
        ROW_PING,
        ROW_PING_STYLE,
        RULE_PANEL,
        ROW_GRAPH,
        RULE_READINGS,
        ROW_SAMPLE,
        ROW_FLOOR,
        ROW_PING_HOST,
        ROW_PING_EVERY,
        RULE_COLOURS,
        ROW_COLORS_CUSTOM,
        RULE_TEXT,
        ROW_FONT_FAMILY,
        ROW_FONT_SIZE,
        ROW_FONT_WEIGHT,
    ];
    if custom { ROWS } else { PLAIN }
}

fn pings(host: &str) -> Result<String, String> {
    if host.trim().is_empty() {
        Err("a host needs a name or an address".into())
    } else {
        Ok(format!("pings to {}", host.trim()))
    }
}
