//! The traffic widget's settings, which a click on it on the Bar page
//! shows: what it shows on the bar and on its panel, how often it reads,
//! its ping, its colours and its values' font.

use super::super::pages::{Control, Row, Slider, slider};
use crate::changes::Value;
use crate::config;

const PING_STYLES: &[(&str, &str)] = &[("Below", "below"), ("Behind", "behind"), ("Bars", "bars")];

/// The colours each of the widget's offers: its own five and two more.
const COLORS: &[(&str, &str)] = &[
    ("Sand", "#c9a96e"),
    ("Sky", "#7fa7d9"),
    ("Sage", "#8fbf7f"),
    ("Amber", "#d9b45a"),
    ("Coral", "#d9665a"),
    ("Lilac", "#b39ddb"),
    ("Cream", "#e8e3d8"),
];

fn color(text: &str, old: renderer::Rgba) -> renderer::Rgba {
    config::parse_color(text).unwrap_or(old)
}

pub(in crate::settings) const ROWS: &[Row] = &[
    Row {
        path: "net.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.net.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.net.capsule),
    },
    Row {
        path: "net.histogram",
        about: "Whether the bar shows the last seconds' traffic as columns, upload rising from a middle line and download hanging from it.",
        set: |c, v| c.net.histogram = *v == Value::Bool(true),
        label: "Histogram",
        control: Control::Toggle,
        get: |c| Value::Bool(c.net.histogram),
    },
    Row {
        path: "net.seconds",
        about: "How many seconds the histogram on the bar shows, a column each.",
        set: |c, v| c.net.seconds = v.number(),
        label: "Histogram Seconds",
        control: slider(4.0, 30.0, 1.0, "s"),
        get: |c| Value::Number(c.net.seconds),
    },
    Row {
        path: "net.rates",
        about: "Whether the bar shows the rates up and down, each in its colour.",
        set: |c, v| c.net.rates = *v == Value::Bool(true),
        label: "Rates",
        control: Control::Toggle,
        get: |c| Value::Bool(c.net.rates),
    },
    Row {
        path: "net.graph",
        about: "How many seconds the graph on the widget's panel shows.",
        set: |c, v| c.net.graph = v.number(),
        label: "Graph Seconds",
        control: slider(20.0, 300.0, 10.0, "s"),
        get: |c| Value::Number(c.net.graph),
    },
    Row {
        path: "net.sample",
        about: "How often the rates are read from the network cards. Shorter follows the traffic more closely; longer smooths it.",
        set: |c, v| c.net.sample = v.number(),
        label: "Read Every",
        control: slider(0.25, 2.0, 0.25, "s"),
        get: |c| Value::Number(c.net.sample),
    },
    Row {
        path: "net.floor",
        about: "The bytes a second below which a column stays empty, so that the trickle of an idle network doesn't show.",
        set: |c, v| c.net.floor = v.number(),
        label: "Floor",
        control: slider(0.0, 8192.0, 128.0, "B/s"),
        get: |c| Value::Number(c.net.floor),
    },
    Row {
        path: "net.ping",
        about: "Whether the widget asks a host how quickly it answers, as a thin bar under its histogram, the fuller and the greener the quicker, red while unanswered.",
        set: |c, v| c.net.ping = *v == Value::Bool(true),
        label: "Ping",
        control: Control::Toggle,
        get: |c| Value::Bool(c.net.ping),
    },
    Row {
        path: "net.ping_host",
        about: "Whom the widget pings, by name or address, such as 1.1.1.1. Enter sets it, Escape leaves it as it was.",
        set: |c, v| c.net.ping_host = v.text().into(),
        label: "Ping Host",
        control: Control::Text {
            examples: HOSTS,
            check: pings,
        },
        get: |c| Value::Text(c.net.ping_host.clone()),
    },
    Row {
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
    },
    Row {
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
    },
    Row {
        path: "net.colors.up",
        about: "Upload's colour: its columns, its rate and its figures on the panel.",
        set: |c, v| c.net.colors.up = color(v.text(), c.net.colors.up),
        label: "Upload",
        control: Control::Colors(COLORS),
        get: |c| Value::Text(config::color_text(c.net.colors.up)),
    },
    Row {
        path: "net.colors.down",
        about: "Download's colour: its columns, its rate and its figures on the panel.",
        set: |c, v| c.net.colors.down = color(v.text(), c.net.colors.down),
        label: "Download",
        control: Control::Colors(COLORS),
        get: |c| Value::Text(config::color_text(c.net.colors.down)),
    },
    Row {
        path: "net.colors.good",
        about: "A quick ping's colour, under 50 ms on the panel, and a packet loss of none.",
        set: |c, v| c.net.colors.good = color(v.text(), c.net.colors.good),
        label: "Good",
        control: Control::Colors(COLORS),
        get: |c| Value::Text(config::color_text(c.net.colors.good)),
    },
    Row {
        path: "net.colors.warn",
        about: "A so-so ping's colour, under 100 ms on the panel, and a packet loss under 5%.",
        set: |c, v| c.net.colors.warn = color(v.text(), c.net.colors.warn),
        label: "Fair",
        control: Control::Colors(COLORS),
        get: |c| Value::Text(config::color_text(c.net.colors.warn)),
    },
    Row {
        path: "net.colors.bad",
        about: "A slow or lost ping's colour, and a packet loss of 5% or more.",
        set: |c, v| c.net.colors.bad = color(v.text(), c.net.colors.bad),
        label: "Bad",
        control: Control::Colors(COLORS),
        get: |c| Value::Text(config::color_text(c.net.colors.bad)),
    },
    Row {
        path: "net.font.family",
        about: "The family of the rates on the bar and of the figures on the panel. A monospaced family keeps the rates from shifting as their digits change.",
        set: |c, v| c.net.font.family = v.text().into(),
        label: "Value Font",
        control: Control::Font,
        get: |c| Value::Text(c.net.font.family.clone()),
    },
    Row {
        path: "net.font.size",
        about: "How large the rates on the bar are, in pixels. The panel's large figures are twice as large.",
        set: |c, v| c.net.font.size = v.number(),
        label: "Value Size",
        control: slider(6.0, 16.0, 0.5, "px"),
        get: |c| Value::Number(c.net.font.size),
    },
    Row {
        path: "net.font.weight",
        about: "How heavy the rates and the figures are, from 100, thin, to 900, black.",
        set: |c, v| c.net.font.weight = v.number().round().clamp(1.0, 1000.0) as u16,
        label: "Value Weight",
        control: slider(100.0, 900.0, 100.0, ""),
        get: |c| Value::Number(f32::from(c.net.font.weight)),
    },
];

const HOSTS: &[(&str, &str)] = &[("Cloudflare", "1.1.1.1"), ("Google", "8.8.8.8")];

fn pings(host: &str) -> Result<String, String> {
    if host.trim().is_empty() {
        Err("a host needs a name or an address".into())
    } else {
        Ok(format!("pings to {}", host.trim()))
    }
}
