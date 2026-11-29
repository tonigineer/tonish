//! The traffic's part of the Network area: what it shows on the bar and
//! on its panel, its ping, its colours, its values' font, and how often it
//! reads.

use super::super::areas::{Control, Group, Row, Slider, group, place, slider};
use crate::changes::Value;
use crate::config;

const PING_STYLES: &[(&str, &str)] = &[("Below", "below"), ("Behind", "behind"), ("Bars", "bars")];

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("net.~place", "net"),
            Row {
                path: "net.capsule",
                about: "",
                when: None,
                set: |c, v| c.net.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.net.capsule),
            },
            Row {
                path: "net.histogram",
                about: "",
                when: None,
                set: |c, v| c.net.histogram = *v == Value::Bool(true),
                label: "Histogram",
                control: Control::Toggle,
                get: |c| Value::Bool(c.net.histogram),
            },
            Row {
                path: "net.seconds",
                about: "",
                when: Some(|c| c.net.histogram),
                set: |c, v| c.net.seconds = v.number(),
                label: "Histogram Span",
                control: slider(4.0, 30.0, 1.0, "s"),
                get: |c| Value::Number(c.net.seconds),
            },
            Row {
                path: "net.rates",
                about: "",
                when: None,
                set: |c, v| c.net.rates = *v == Value::Bool(true),
                label: "Rates",
                control: Control::Toggle,
                get: |c| Value::Bool(c.net.rates),
            },
        ],
    },
    Group {
        title: group::PANEL,
        rows: &[Row {
            path: "net.graph",
            about: "",
            when: None,
            set: |c, v| c.net.graph = v.number(),
            label: "Graph Span",
            control: slider(20.0, 300.0, 10.0, "s"),
            get: |c| Value::Number(c.net.graph),
        }],
    },
    Group {
        title: "Ping",
        rows: &[
            Row {
                path: "net.ping",
                about: "Asks a host how quickly it answers.",
                when: None,
                set: |c, v| c.net.ping = *v == Value::Bool(true),
                label: "Ping",
                control: Control::Toggle,
                get: |c| Value::Bool(c.net.ping),
            },
            Row {
                path: "net.ping_style",
                about: "",
                when: Some(|c| c.net.ping),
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
                path: "net.ping_host",
                about: "",
                when: Some(|c| c.net.ping),
                set: |c, v| c.net.ping_host = v.text().into(),
                label: "Ping Host",
                control: Control::Text(pings),
                get: |c| Value::Text(c.net.ping_host.clone()),
            },
            Row {
                path: "net.ping_every",
                about: "",
                when: Some(|c| c.net.ping),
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
        ],
    },
    Group {
        title: "Colours",
        rows: &[
            Row {
                path: "net.colors.custom",
                about: "",
                when: None,
                set: |c, v| c.net.colors.custom = *v == Value::Bool(true),
                label: "Own Colours",
                control: Control::Toggle,
                get: |c| Value::Bool(c.net.colors.custom),
            },
            Row {
                path: "net.colors.up",
                about: "",
                when: Some(|c| c.net.colors.custom),
                set: |c, v| {
                    c.net.colors.up = config::parse_paint(v.text()).unwrap_or(c.net.colors.up);
                    c.net.colors.custom = true;
                },
                label: "Upload",
                control: Control::Paint("accent"),
                get: |c| Value::Text(config::paint_text(c.net.colors.up)),
            },
            Row {
                path: "net.colors.down",
                about: "",
                when: Some(|c| c.net.colors.custom),
                set: |c, v| {
                    c.net.colors.down = config::parse_paint(v.text()).unwrap_or(c.net.colors.down);
                    c.net.colors.custom = true;
                },
                label: "Download",
                control: Control::Paint("second"),
                get: |c| Value::Text(config::paint_text(c.net.colors.down)),
            },
            Row {
                path: "net.colors.good",
                about: "",
                when: Some(|c| c.net.colors.custom),
                set: |c, v| {
                    c.net.colors.good = config::parse_paint(v.text()).unwrap_or(c.net.colors.good);
                    c.net.colors.custom = true;
                },
                label: "Good",
                control: Control::Paint("good"),
                get: |c| Value::Text(config::paint_text(c.net.colors.good)),
            },
            Row {
                path: "net.colors.warn",
                about: "",
                when: Some(|c| c.net.colors.custom),
                set: |c, v| {
                    c.net.colors.warn = config::parse_paint(v.text()).unwrap_or(c.net.colors.warn);
                    c.net.colors.custom = true;
                },
                label: "Fair",
                control: Control::Paint("alert"),
                get: |c| Value::Text(config::paint_text(c.net.colors.warn)),
            },
            Row {
                path: "net.colors.bad",
                about: "",
                when: Some(|c| c.net.colors.custom),
                set: |c, v| {
                    c.net.colors.bad = config::parse_paint(v.text()).unwrap_or(c.net.colors.bad);
                    c.net.colors.custom = true;
                },
                label: "Bad",
                control: Control::Paint("bad"),
                get: |c| Value::Text(config::paint_text(c.net.colors.bad)),
            },
        ],
    },
    Group {
        title: "Text",
        rows: &[
            Row {
                path: "net.font.family",
                about: "",
                when: None,
                set: |c, v| c.net.font.family = v.text().into(),
                label: "Value Font",
                control: Control::Font,
                get: |c| Value::Text(c.net.font.family.clone()),
            },
            Row {
                path: "net.font.size",
                about: "",
                when: None,
                set: |c, v| c.net.font.size = v.number(),
                label: "Value Size",
                control: slider(6.0, 16.0, 0.5, "px"),
                get: |c| Value::Number(c.net.font.size),
            },
            Row {
                path: "net.font.weight",
                about: "",
                when: None,
                set: |c, v| c.net.font.weight = v.number().round().clamp(1.0, 1000.0) as u16,
                label: "Value Weight",
                control: slider(100.0, 900.0, 100.0, ""),
                get: |c| Value::Number(f32::from(c.net.font.weight)),
            },
        ],
    },
    Group {
        title: group::READINGS,
        rows: &[
            Row {
                path: "net.sample",
                about: "",
                when: None,
                set: |c, v| c.net.sample = v.number(),
                label: "Read Every",
                control: slider(0.25, 2.0, 0.25, "s"),
                get: |c| Value::Number(c.net.sample),
            },
            Row {
                path: "net.floor",
                about: "Below it a column stays empty, so an idle network shows nothing.",
                when: None,
                set: |c, v| c.net.floor = v.number(),
                label: "Floor",
                control: slider(0.0, 8192.0, 128.0, "B/s"),
                get: |c| Value::Number(c.net.floor),
            },
        ],
    },
];

fn pings(host: &str) -> Result<String, String> {
    if host.trim().is_empty() {
        Err("a host needs a name or an address".into())
    } else {
        Ok(format!("pings to {}", host.trim()))
    }
}
