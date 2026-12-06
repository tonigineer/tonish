//! The parts of the Notifications area: the bell on the bar and how the
//! notifications come out, then Do not disturb.

use jiff::Zoned;

use super::super::areas::{
    Control, Group, Row, Slider, clock_hours, clock_time, group, place, slider,
};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{self, Config, Drains, NotificationsFrom, Rule, TimeLeft};
use crate::widgets::notifications::{dnd, server};

const FROM: &[(&str, &str)] = &[
    ("Bell", "bell"),
    ("Middle", "middle"),
    ("Start", "start"),
    ("End", "end"),
];

fn from(v: &Value) -> NotificationsFrom {
    match v.text() {
        "middle" => NotificationsFrom::Middle,
        "start" => NotificationsFrom::Start,
        "end" => NotificationsFrom::End,
        _ => NotificationsFrom::Bell,
    }
}

fn from_text(f: NotificationsFrom) -> &'static str {
    match f {
        NotificationsFrom::Bell => "bell",
        NotificationsFrom::Middle => "middle",
        NotificationsFrom::Start => "start",
        NotificationsFrom::End => "end",
    }
}

const RULES: &[(&str, &str)] = &[("Show", "show"), ("Quietly", "quietly"), ("Never", "never")];

fn rule(v: &Value) -> Rule {
    match v.text() {
        "quietly" => Rule::Quietly,
        "never" => Rule::Never,
        _ => Rule::Show,
    }
}

fn rule_text(r: Rule) -> &'static str {
    match r {
        Rule::Show => "show",
        Rule::Quietly => "quietly",
        Rule::Never => "never",
    }
}

const LOOKS: &[(&str, &str)] = &[
    ("Line", "line"),
    ("Pill", "pill"),
    ("Edge", "edge"),
    ("Soft", "soft"),
    ("Glow", "glow"),
    ("Rim", "rim"),
];

fn time_left_look(v: &Value) -> TimeLeft {
    match v.text() {
        "line" => TimeLeft::Line,
        "pill" => TimeLeft::Pill,
        "soft" => TimeLeft::Soft,
        "glow" => TimeLeft::Glow,
        "rim" => TimeLeft::Rim,
        _ => TimeLeft::Edge,
    }
}

fn time_left_look_text(l: TimeLeft) -> &'static str {
    match l {
        TimeLeft::Line => "line",
        TimeLeft::Pill => "pill",
        TimeLeft::Edge => "edge",
        TimeLeft::Soft => "soft",
        TimeLeft::Glow => "glow",
        TimeLeft::Rim => "rim",
    }
}

const DRAINS: &[(&str, &str)] = &[("Start", "start"), ("Middle", "middle"), ("End", "end")];

fn drains(v: &Value) -> Drains {
    match v.text() {
        "middle" => Drains::Middle,
        "end" => Drains::End,
        _ => Drains::Start,
    }
}

fn drains_text(d: Drains) -> &'static str {
    match d {
        Drains::Start => "start",
        Drains::Middle => "middle",
        Drains::End => "end",
    }
}

/// Whether the rows that shape the line draining along a notification's
/// lower edge apply: while tonish shows the notifications, and the line
/// drains on them. Look and Thickness shape a critical one's line too,
/// which shows with `show` off, so they keep to `serve` alone.
fn time_left_shows(c: &Config) -> bool {
    c.notifications.serve && c.notifications.time_left.show
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("notifications.~place", "notifications"),
            Row {
                path: "notifications.capsule",
                about: "",
                when: None,
                set: |c, v| c.notifications.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.capsule),
            },
        ],
    },
    look_group!(notifications),
    Group {
        title: "Notifications",
        rows: &[
            Row {
                path: "notifications.serve",
                about: "Off leaves them to another program, such as mako.",
                when: None,
                set: |c, v| c.notifications.serve = *v == Value::Bool(true),
                label: "Show Notifications",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.serve),
            },
            Row {
                path: "notifications.~test",
                about: "Comes out as an app's would, so Do not disturb keeps it quiet too.",
                when: Some(|c| c.notifications.serve),
                set: |_, _| {},
                label: "Test Notification",
                // The row shows only while `serve` is on, so the test fails
                // only while another program shows them or no bus answered,
                // which the bell's hover and `tonish msg notifications` say.
                control: Control::Button("Send a Test", || {
                    let _ = server::test();
                }),
                get: |_| Value::Text(String::new()),
            },
            Row {
                path: "notifications.timeout",
                about: "Where the app leaves it to tonish. Critical ones stay.",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.timeout = v.number(),
                label: "Shows For",
                control: slider(1.0, 30.0, 0.5, "s"),
                get: |c| Value::Number(c.notifications.timeout),
            },
            Row {
                path: "notifications.shown",
                about: "",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.shown = v.number(),
                label: "At Once",
                control: slider(1.0, 5.0, 1.0, ""),
                get: |c| Value::Number(c.notifications.shown),
            },
            Row {
                path: "notifications.history",
                about: "",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.history = v.number(),
                label: "Kept",
                control: slider(0.0, 200.0, 5.0, ""),
                get: |c| Value::Number(c.notifications.history),
            },
            Row {
                path: "notifications.from",
                about: "Under the bell, or else from the middle of the bar.",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.from = from(v),
                label: "Come Out From",
                control: Control::Choice(FROM),
                get: |c| Value::Text(from_text(c.notifications.from).into()),
            },
            Row {
                path: "notifications.low",
                about: "Quietly sends them to the bell's panel alone. Never keeps them.",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.low = rule(v),
                label: "Low Urgency",
                control: Control::Choice(RULES),
                get: |c| Value::Text(rule_text(c.notifications.low).into()),
            },
        ],
    },
    Group {
        title: "As They Show",
        rows: &[
            Row {
                path: "notifications.width",
                about: "",
                when: None,
                set: |c, v| c.notifications.width = v.number(),
                label: "Width",
                control: slider(300.0, 520.0, 10.0, "px"),
                get: |c| Value::Number(c.notifications.width),
            },
            Row {
                path: "notifications.lines",
                about: "Of the body, under the summary.",
                when: None,
                set: |c, v| c.notifications.lines = v.number(),
                label: "Lines",
                control: slider(1.0, 6.0, 1.0, ""),
                get: |c| Value::Number(c.notifications.lines),
            },
            Row {
                path: "notifications.pictures",
                about: "An image the app sends, beside the text.",
                when: None,
                set: |c, v| c.notifications.pictures = *v == Value::Bool(true),
                label: "Pictures",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.pictures),
            },
            Row {
                path: "notifications.time_left.show",
                about: "A line along the bottom that drains as it goes.",
                when: None,
                set: |c, v| c.notifications.time_left.show = *v == Value::Bool(true),
                label: "Time Left",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.time_left.show),
            },
            Row {
                path: "notifications.time_left.look",
                about: "",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.time_left.look = time_left_look(v),
                label: "Look",
                control: Control::Choice(LOOKS),
                get: |c| Value::Text(time_left_look_text(c.notifications.time_left.look).into()),
            },
            Row {
                path: "notifications.time_left.color",
                about: "",
                when: Some(time_left_shows),
                set: |c, v| {
                    c.notifications.time_left.color =
                        config::parse_paint(v.text()).unwrap_or(c.notifications.time_left.color)
                },
                label: "Colour",
                control: Control::Paint("accent"),
                get: |c| Value::Text(config::paint_text(c.notifications.time_left.color)),
            },
            Row {
                path: "notifications.time_left.strength",
                about: "",
                when: Some(time_left_shows),
                set: |c, v| c.notifications.time_left.strength = v.number(),
                label: "Strength",
                control: slider(10.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.notifications.time_left.strength),
            },
            Row {
                path: "notifications.time_left.thickness",
                about: "Times the look's own thickness.",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.time_left.thickness = v.number(),
                label: "Thickness",
                control: slider(0.5, 3.0, 0.05, "×"),
                get: |c| Value::Number(c.notifications.time_left.thickness),
            },
            Row {
                path: "notifications.time_left.track",
                about: "A faint line under it where the time has gone. Pill always has one.",
                when: Some(time_left_shows),
                set: |c, v| c.notifications.time_left.track = *v == Value::Bool(true),
                label: "Track",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.time_left.track),
            },
            Row {
                path: "notifications.time_left.drains",
                about: "",
                when: Some(time_left_shows),
                set: |c, v| c.notifications.time_left.drains = drains(v),
                label: "Drains Toward",
                control: Control::Choice(DRAINS),
                get: |c| Value::Text(drains_text(c.notifications.time_left.drains).into()),
            },
            Row {
                path: "notifications.time_left.warn",
                about: "Its colour turns to the scheme's alert as its last 30 % goes.",
                when: Some(time_left_shows),
                set: |c, v| c.notifications.time_left.warn = *v == Value::Bool(true),
                label: "Warns at the End",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.time_left.warn),
            },
        ],
    },
];

/// Do not disturb's part, which is no widget's: the switch, and what it
/// holds back.
pub(in crate::settings) const DND_GROUPS: &[Group] = &[Group {
    title: "Do Not Disturb",
    rows: &[
        // Do not disturb itself holds while tonish runs, as the bell's panel
        // and the messages turn it, and goes to no file.
        Row {
            path: "session.dnd",
            about: "Also on the bell's panel, or tonish msg notifications dnd.",
            when: None,
            set: |_, _| {},
            label: "Do Not Disturb",
            control: Control::Toggle,
            get: |_| Value::Bool(dnd(&Zoned::now()).is_some()),
        },
        Row {
            path: "notifications.dnd.fullscreen",
            about: "On Hyprland, holds them back while a window fills the monitor.",
            when: None,
            set: |c, v| c.notifications.dnd.fullscreen = *v == Value::Bool(true),
            label: "Over Fullscreen Windows",
            control: Control::Toggle,
            get: |c| Value::Bool(c.notifications.dnd.fullscreen),
        },
        Row {
            path: "notifications.dnd.critical",
            about: "Critical ones come out under Do not disturb and over fullscreen windows.",
            when: None,
            set: |c, v| c.notifications.dnd.critical = *v == Value::Bool(true),
            label: "Let Critical Through",
            control: Control::Toggle,
            get: |c| Value::Bool(c.notifications.dnd.critical),
        },
        Row {
            path: "notifications.dnd.morning",
            about: "When the bell panel's morning button ends it.",
            when: None,
            set: |c, v| c.notifications.dnd.morning = clock_time(v.number()),
            label: "Morning",
            control: Control::Slider(Slider {
                min: 0.0,
                max: 23.5,
                step: 0.5,
                unit: "",
                zero: None,
                fills: false,
                corners: None,
                clock: true,
            }),
            get: |c| Value::Number(clock_hours(c.notifications.dnd.morning)),
        },
    ],
}];
