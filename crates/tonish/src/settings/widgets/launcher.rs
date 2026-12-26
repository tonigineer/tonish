//! The launcher's part of the Desktop area: its icon on the bar, where it
//! opens, its field and its list, then each of its modes.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{LauncherPosition, LauncherRoom};

const POSITIONS: &[(&str, &str)] = &[("Bar", "bar"), ("Top", "top"), ("Center", "center")];
const SIDE_POSITIONS: &[(&str, &str)] = &[("Top", "top"), ("Center", "center")];

fn position(v: &Value) -> LauncherPosition {
    match v.text() {
        "top" => LauncherPosition::Top,
        "center" => LauncherPosition::Center,
        _ => LauncherPosition::Bar,
    }
}

fn position_text(p: LauncherPosition) -> &'static str {
    match p {
        LauncherPosition::Bar => "bar",
        LauncherPosition::Top => "top",
        LauncherPosition::Center => "center",
    }
}

const ROOMS: &[(&str, &str)] = &[("Over", "over"), ("Rest", "rest"), ("Part", "part")];

fn room(v: &Value) -> LauncherRoom {
    match v.text() {
        "over" => LauncherRoom::Over,
        "part" => LauncherRoom::Part,
        _ => LauncherRoom::Rest,
    }
}

fn room_text(r: LauncherRoom) -> &'static str {
    match r {
        LauncherRoom::Over => "over",
        LauncherRoom::Rest => "rest",
        LauncherRoom::Part => "part",
    }
}

/// The scheme's roles a mode can take its colour from here. A colour of its
/// own, such as "#7fa7d9", is set in config.luau.
const COLORS: &[(&str, &str)] = &[
    ("Accent", "accent"),
    ("Second", "second"),
    ("Alert", "alert"),
];
fn labels(t: &str) -> Result<String, String> {
    Ok(if t.trim().is_empty() {
        "no tag".into()
    } else {
        format!("the tag {}", t.trim())
    })
}

fn terminals(t: &str) -> Result<String, String> {
    Ok(if t.trim().is_empty() {
        "$TERMINAL".into()
    } else {
        t.trim().into()
    })
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("launcher.~place", "launcher"),
            Row {
                path: "launcher.capsule",
                about: "",
                when: None,
                set: |c, v| c.launcher.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.capsule),
            },
            Row {
                path: "launcher.icon",
                about: "Without it, only a key opens the launcher.",
                when: None,
                set: |c, v| c.launcher.icon = *v == Value::Bool(true),
                label: "Icon",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.icon),
            },
        ],
    },
    look_group!(launcher),
    Group {
        title: "Where it opens",
        rows: &[
            Row {
                path: "launcher.position.horizontal",
                about: "",
                when: None,
                set: |c, v| c.launcher.position.horizontal = position(v),
                label: "On a Top Bar",
                control: Control::Choice(POSITIONS),
                get: |c| Value::Text(position_text(c.launcher.position.horizontal).into()),
            },
            Row {
                path: "launcher.position.vertical",
                about: "",
                when: None,
                set: |c, v| c.launcher.position.vertical = position(v),
                label: "On a Side Bar",
                control: Control::Choice(SIDE_POSITIONS),
                get: |c| {
                    let p = match c.launcher.position.vertical {
                        LauncherPosition::Bar => LauncherPosition::Top,
                        p => p,
                    };
                    Value::Text(position_text(p).into())
                },
            },
            Row {
                path: "launcher.room",
                about: "Over: its full width, over what is in the way. Rest: the rest of its part. Part: its whole part.",
                when: Some(|c| c.launcher.position.horizontal == LauncherPosition::Bar),
                set: |c, v| c.launcher.room = room(v),
                label: "Room",
                control: Control::Choice(ROOMS),
                get: |c| Value::Text(room_text(c.launcher.room).into()),
            },
            Row {
                path: "launcher.width",
                about: "",
                when: None,
                set: |c, v| c.launcher.width = v.number(),
                label: "Width",
                control: slider(160.0, 800.0, 10.0, "px"),
                get: |c| Value::Number(c.launcher.width),
            },
        ],
    },
    Group {
        title: "Field",
        rows: &[
            Row {
                path: "launcher.placeholder",
                about: "",
                when: None,
                set: |c, v| c.launcher.placeholder = v.text().into(),
                label: "Placeholder",
                control: Control::Text(|t| Ok(format!("“{t}”"))),
                get: |c| Value::Text(c.launcher.placeholder.clone()),
            },
            Row {
                path: "launcher.border",
                about: "",
                when: None,
                set: |c, v| c.launcher.border = v.number(),
                label: "Border",
                control: slider(0.0, 4.0, 0.5, "px"),
                get: |c| Value::Number(c.launcher.border),
            },
            Row {
                path: "launcher.fill",
                about: "",
                when: None,
                set: |c, v| c.launcher.fill = v.number(),
                label: "Fill",
                control: slider(0.0, 0.3, 0.01, ""),
                get: |c| Value::Number(c.launcher.fill),
            },
        ],
    },
    Group {
        title: "Suggestion",
        rows: &[
            Row {
                path: "launcher.suggest",
                about: "The rest of the row chosen, faint after what is typed.",
                when: None,
                set: |c, v| c.launcher.suggest = *v == Value::Bool(true),
                label: "Suggestion",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.suggest),
            },
            Row {
                path: "launcher.accept.ctrl_f",
                about: "Takes the suggestion, or the row chosen where none shows.",
                when: Some(|c| c.launcher.suggest),
                set: |c, v| c.launcher.accept.ctrl_f = *v == Value::Bool(true),
                label: "Ctrl+F",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.accept.ctrl_f),
            },
            Row {
                path: "launcher.accept.right",
                about: "Takes the suggestion at the end of the line.",
                when: Some(|c| c.launcher.suggest),
                set: |c, v| c.launcher.accept.right = *v == Value::Bool(true),
                label: "Right Arrow",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.accept.right),
            },
            Row {
                path: "launcher.accept.tab",
                about: "Takes the suggestion, rather than stepping through the rows.",
                when: Some(|c| c.launcher.suggest),
                set: |c, v| c.launcher.accept.tab = *v == Value::Bool(true),
                label: "Tab",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.accept.tab),
            },
        ],
    },
    Group {
        title: "List",
        rows: &[
            Row {
                path: "launcher.descriptions",
                about: "",
                when: None,
                set: |c, v| c.launcher.descriptions = *v == Value::Bool(true),
                label: "Descriptions",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.descriptions),
            },
            Row {
                path: "launcher.tiles",
                about: "",
                when: None,
                set: |c, v| c.launcher.tiles = *v == Value::Bool(true),
                label: "Tiles",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.tiles),
            },
        ],
    },
    Group {
        title: "Apps",
        rows: &[
            Row {
                path: "launcher.apps.label",
                about: "",
                when: None,
                set: |c, v| c.launcher.apps.label = v.text().into(),
                label: "Tag",
                control: Control::Text(labels),
                get: |c| Value::Text(c.launcher.apps.label.clone()),
            },
            Row {
                path: "launcher.apps.color",
                about: "",
                when: None,
                set: |c, v| c.launcher.apps.color = v.text().into(),
                label: "Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.launcher.apps.color.clone()),
            },
            Row {
                path: "launcher.apps.results",
                about: "",
                when: None,
                set: |c, v| c.launcher.apps.results = v.number().round(),
                label: "Results",
                control: slider(1.0, 20.0, 1.0, ""),
                get: |c| Value::Number(c.launcher.apps.results),
            },
            Row {
                path: "launcher.apps.frequent",
                about: "Among apps that match alike, those started most and most lately.",
                when: None,
                set: |c, v| c.launcher.apps.frequent = *v == Value::Bool(true),
                label: "Most Used First",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.apps.frequent),
            },
            Row {
                path: "launcher.apps.loose",
                about: "An app matches by its name's letters in order too, as lw finds LibreOffice Writer.",
                when: None,
                set: |c, v| c.launcher.apps.loose = *v == Value::Bool(true),
                label: "Loose Matching",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.apps.loose),
            },
        ],
    },
    Group {
        title: "Run, after a !",
        rows: &[
            Row {
                path: "launcher.run.enabled",
                about: "",
                when: None,
                set: |c, v| c.launcher.run.enabled = *v == Value::Bool(true),
                label: "Run Commands",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.run.enabled),
            },
            Row {
                path: "launcher.run.label",
                about: "",
                when: Some(|c| c.launcher.run.enabled),
                set: |c, v| c.launcher.run.label = v.text().into(),
                label: "Tag",
                control: Control::Text(labels),
                get: |c| Value::Text(c.launcher.run.label.clone()),
            },
            Row {
                path: "launcher.run.color",
                about: "",
                when: Some(|c| c.launcher.run.enabled),
                set: |c, v| c.launcher.run.color = v.text().into(),
                label: "Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.launcher.run.color.clone()),
            },
            Row {
                path: "launcher.run.results",
                about: "",
                when: Some(|c| c.launcher.run.enabled),
                set: |c, v| c.launcher.run.results = v.number().round(),
                label: "Results",
                control: slider(1.0, 20.0, 1.0, ""),
                get: |c| Value::Number(c.launcher.run.results),
            },
            Row {
                path: "launcher.run.history",
                about: "",
                when: Some(|c| c.launcher.run.enabled),
                set: |c, v| c.launcher.run.history = v.number().round(),
                label: "History",
                control: slider(0.0, 1000.0, 10.0, ""),
                get: |c| Value::Number(c.launcher.run.history),
            },
            Row {
                path: "launcher.run.terminal",
                about: "For Shift+Enter. Blank takes $TERMINAL.",
                when: Some(|c| c.launcher.run.enabled),
                set: |c, v| c.launcher.run.terminal = v.text().into(),
                label: "Terminal",
                control: Control::Text(terminals),
                get: |c| Value::Text(c.launcher.run.terminal.clone()),
            },
        ],
    },
    Group {
        title: "Command line, after a :",
        rows: &[
            Row {
                path: "launcher.command.enabled",
                about: "",
                when: None,
                set: |c, v| c.launcher.command.enabled = *v == Value::Bool(true),
                label: "Command Line",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.command.enabled),
            },
            Row {
                path: "launcher.command.label",
                about: "",
                when: Some(|c| c.launcher.command.enabled),
                set: |c, v| c.launcher.command.label = v.text().into(),
                label: "Tag",
                control: Control::Text(labels),
                get: |c| Value::Text(c.launcher.command.label.clone()),
            },
            Row {
                path: "launcher.command.color",
                about: "",
                when: Some(|c| c.launcher.command.enabled),
                set: |c, v| c.launcher.command.color = v.text().into(),
                label: "Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.launcher.command.color.clone()),
            },
            Row {
                path: "launcher.command.results",
                about: "",
                when: Some(|c| c.launcher.command.enabled),
                set: |c, v| c.launcher.command.results = v.number().round(),
                label: "Results",
                control: slider(1.0, 20.0, 1.0, ""),
                get: |c| Value::Number(c.launcher.command.results),
            },
            Row {
                path: "launcher.command.history",
                about: "",
                when: Some(|c| c.launcher.command.enabled),
                set: |c, v| c.launcher.command.history = v.number().round(),
                label: "History",
                control: slider(0.0, 1000.0, 10.0, ""),
                get: |c| Value::Number(c.launcher.command.history),
            },
        ],
    },
];
