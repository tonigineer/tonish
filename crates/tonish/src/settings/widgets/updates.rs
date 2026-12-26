//! The updates' part of the System area: how the bar shows the count, the
//! panel's colours, the update and the terminal it runs in, and what the
//! widget reads and how often.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{self, Config, CountStyle, TerminalSize, UpdateEnd, UpdateRun};

const COUNTS: &[(&str, &str)] = &[
    ("Corner", "corner"),
    ("Beside", "beside"),
    ("Hidden", "hidden"),
];

const RUNS: &[(&str, &str)] = &[("Panel", "panel"), ("Terminal", "terminal")];

const ENDS: &[(&str, &str)] = &[("Stay", "stay"), ("Back", "back"), ("Close", "close")];

const SIZES: &[(&str, &str)] = &[("Panel", "panel"), ("Own", "own")];

/// What the update's field runs, without asking which AUR helper is here,
/// which takes a program's run at every frame the field draws.
fn commands(c: &str) -> Result<String, String> {
    Ok(if c.trim().is_empty() {
        "paru, yay or pacman -Syu".into()
    } else {
        c.trim().into()
    })
}

fn on_panel(c: &Config) -> bool {
    c.updates.update.run == UpdateRun::Panel
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("updates.~place", "updates"),
            Row {
                path: "updates.capsule",
                about: "",
                when: None,
                set: |c, v| c.updates.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.capsule),
            },
            Row {
                path: "updates.count",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.count = match v.text() {
                        "beside" => CountStyle::Beside,
                        "hidden" => CountStyle::Hidden,
                        _ => CountStyle::Corner,
                    }
                },
                label: "Count",
                control: Control::Choice(COUNTS),
                get: |c| {
                    Value::Text(
                        match c.updates.count {
                            CountStyle::Corner => "corner",
                            CountStyle::Beside => "beside",
                            CountStyle::Hidden => "hidden",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "updates.color",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.color = config::parse_paint(v.text()).unwrap_or(c.updates.color)
                },
                label: "Count Colour",
                control: Control::Paint("accent"),
                get: |c| Value::Text(config::paint_text(c.updates.color)),
            },
        ],
    },
    look_group!(updates),
    Group {
        title: "Colours",
        rows: &[
            Row {
                path: "updates.colors.custom",
                about: "",
                when: None,
                set: |c, v| c.updates.colors.custom = *v == Value::Bool(true),
                label: "Own Colours",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.colors.custom),
            },
            Row {
                path: "updates.colors.major",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.major =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.major);
                    c.updates.colors.custom = true;
                },
                label: "Major",
                control: Control::Paint("bad"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.major)),
            },
            Row {
                path: "updates.colors.minor",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.minor =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.minor);
                    c.updates.colors.custom = true;
                },
                label: "Minor",
                control: Control::Paint("alert"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.minor)),
            },
            Row {
                path: "updates.colors.patch",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.patch =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.patch);
                    c.updates.colors.custom = true;
                },
                label: "Patch",
                control: Control::Paint("good"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.patch)),
            },
            Row {
                path: "updates.colors.rebuild",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.rebuild =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.rebuild);
                    c.updates.colors.custom = true;
                },
                label: "Rebuild",
                control: Control::Paint("text"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.rebuild)),
            },
        ],
    },
    Group {
        title: "Update",
        rows: &[
            Row {
                path: "updates.update.command",
                about: "Blank alone skips the packages left out.",
                when: None,
                set: |c, v| c.updates.update.command = v.text().into(),
                label: "Command",
                control: Control::Text(commands),
                get: |c| Value::Text(c.updates.update.command.clone()),
            },
            Row {
                path: "updates.update.confirm",
                about: "Asks before it installs, as pacman does.",
                when: Some(|c| c.updates.update.command.trim().is_empty()),
                set: |c, v| c.updates.update.confirm = *v == Value::Bool(true),
                label: "Confirm",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.update.confirm),
            },
            Row {
                path: "updates.update.run",
                about: "Terminal opens the launcher's terminal app.",
                when: None,
                set: |c, v| {
                    c.updates.update.run = match v.text() {
                        "terminal" => UpdateRun::Terminal,
                        _ => UpdateRun::Panel,
                    }
                },
                label: "Run In",
                control: Control::Choice(RUNS),
                get: |c| {
                    Value::Text(
                        match c.updates.update.run {
                            UpdateRun::Panel => "panel",
                            UpdateRun::Terminal => "terminal",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "updates.update.ended",
                about: "Once it went well; one that failed stays.",
                when: Some(on_panel),
                set: |c, v| {
                    c.updates.update.ended = match v.text() {
                        "back" => UpdateEnd::Back,
                        "close" => UpdateEnd::Close,
                        _ => UpdateEnd::Stay,
                    }
                },
                label: "When It Ends",
                control: Control::Choice(ENDS),
                get: |c| {
                    Value::Text(
                        match c.updates.update.ended {
                            UpdateEnd::Stay => "stay",
                            UpdateEnd::Back => "back",
                            UpdateEnd::Close => "close",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "updates.update.notify",
                about: "",
                when: Some(on_panel),
                set: |c, v| c.updates.update.notify = *v == Value::Bool(true),
                label: "Notify",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.update.notify),
            },
        ],
    },
    Group {
        title: "Terminal",
        rows: &[
            Row {
                path: "updates.terminal.font.family",
                about: "",
                when: None,
                // A blank family is the shell's for a widget's look alone.
                set: |c, v| {
                    if !v.text().trim().is_empty() {
                        c.updates.terminal.font.family = v.text().into();
                    }
                },
                label: "Font",
                control: Control::Font,
                get: |c| Value::Text(c.updates.terminal.font.family.clone()),
            },
            Row {
                path: "updates.terminal.font.size",
                about: "",
                when: None,
                set: |c, v| c.updates.terminal.font.size = v.number(),
                label: "Font Size",
                control: slider(7.0, 18.0, 0.5, "px"),
                get: |c| Value::Number(c.updates.terminal.font.size),
            },
            Row {
                path: "updates.terminal.background",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.terminal.background =
                        config::parse_paint(v.text()).unwrap_or(c.updates.terminal.background)
                },
                label: "Background",
                control: Control::Paint("raised"),
                get: |c| Value::Text(config::paint_text(c.updates.terminal.background)),
            },
            Row {
                path: "updates.terminal.opacity",
                about: "",
                when: None,
                set: |c, v| c.updates.terminal.opacity = v.number(),
                label: "Opacity",
                control: slider(0.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.updates.terminal.opacity),
            },
            Row {
                path: "updates.terminal.color",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.terminal.color =
                        config::parse_paint(v.text()).unwrap_or(c.updates.terminal.color)
                },
                label: "Text",
                control: Control::Paint("text"),
                get: |c| Value::Text(config::paint_text(c.updates.terminal.color)),
            },
            Row {
                path: "updates.terminal.size",
                about: "Panel keeps the size it had at the press.",
                when: None,
                set: |c, v| {
                    c.updates.terminal.size = match v.text() {
                        "own" => TerminalSize::Own,
                        _ => TerminalSize::Panel,
                    }
                },
                label: "Size",
                control: Control::Choice(SIZES),
                get: |c| {
                    Value::Text(
                        match c.updates.terminal.size {
                            TerminalSize::Panel => "panel",
                            TerminalSize::Own => "own",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "updates.terminal.width",
                about: "",
                when: Some(|c| c.updates.terminal.size == TerminalSize::Own),
                set: |c, v| c.updates.terminal.width = v.number().round(),
                label: "Width",
                control: slider(300.0, 1000.0, 10.0, "px"),
                get: |c| Value::Number(c.updates.terminal.width),
            },
            Row {
                path: "updates.terminal.height",
                about: "",
                when: Some(|c| c.updates.terminal.size == TerminalSize::Own),
                set: |c, v| c.updates.terminal.height = v.number().round(),
                label: "Height",
                control: slider(200.0, 800.0, 10.0, "px"),
                get: |c| Value::Number(c.updates.terminal.height),
            },
            Row {
                path: "updates.terminal.lines",
                about: "",
                when: None,
                set: |c, v| c.updates.terminal.lines = v.number().round(),
                label: "Lines Kept",
                control: slider(50.0, 5000.0, 50.0, ""),
                get: |c| Value::Number(c.updates.terminal.lines),
            },
        ],
    },
    Group {
        title: "Sources",
        rows: &[
            Row {
                path: "updates.news",
                about: "Arch's news, as a dot on the box and a page of the panel.",
                when: None,
                set: |c, v| c.updates.news = *v == Value::Bool(true),
                label: "News",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.news),
            },
            Row {
                path: "updates.aur",
                about: "With paru or yay.",
                when: None,
                set: |c, v| c.updates.aur = *v == Value::Bool(true),
                label: "AUR",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.aur),
            },
        ],
    },
    Group {
        title: group::READINGS,
        rows: &[Row {
            path: "updates.every",
            about: "",
            when: None,
            set: |c, v| c.updates.every = v.number(),
            label: "Read Every",
            control: slider(5.0, 720.0, 5.0, "min"),
            get: |c| Value::Number(c.updates.every),
        }],
    },
];
