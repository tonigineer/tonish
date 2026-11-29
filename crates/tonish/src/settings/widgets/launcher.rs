//! The launcher's settings, which a click on it on the Bar page shows: how
//! it looks and where it opens, then each of its modes.

use super::super::pages::{Control, Row, rule, slider};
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

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("launcher.~bar", "Bar"),
    Row {
        path: "launcher.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.launcher.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.capsule),
    },
    Row {
        path: "launcher.icon",
        about: "Its icon on the bar. Without it, the launcher takes no room there, and only a message opens it, such as tonish msg launcher open from a key binding; on the bar, its field unrolls from the left.",
        set: |c, v| c.launcher.icon = *v == Value::Bool(true),
        label: "Icon",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.icon),
    },
    Row {
        path: "launcher.position.horizontal",
        about: "Where it opens on a bar along the top: its field along the bar with the list hanging from it, a card that drops from the middle of the bar, or one in the middle of the monitor, the field in either.",
        set: |c, v| c.launcher.position.horizontal = position(v),
        label: "Position, Top Bar",
        control: Control::Choice(POSITIONS),
        get: |c| Value::Text(position_text(c.launcher.position.horizontal).into()),
    },
    Row {
        path: "launcher.position.vertical",
        about: "Where it opens on a bar down a side, which has no room for the field along it: a card that drops from the top of the monitor, or one in its middle, the field in either.",
        set: |c, v| c.launcher.position.vertical = position(v),
        label: "Position, Side Bar",
        control: Control::Choice(SIDE_POSITIONS),
        get: |c| {
            let p = match c.launcher.position.vertical {
                LauncherPosition::Bar => LauncherPosition::Top,
                p => p,
            };
            Value::Text(position_text(p).into())
        },
    },
    rule("launcher.~field", "Field"),
    Row {
        path: "launcher.room",
        about: "How far the field grows as it opens on the bar, over the widgets in its way, which fade out under it while nothing moves: its full width over whatever comes after it, over the rest of its own part up to the next, or over the whole of its part.",
        set: |c, v| c.launcher.room = room(v),
        label: "Room",
        control: Control::Choice(ROOMS),
        get: |c| Value::Text(room_text(c.launcher.room).into()),
    },
    Row {
        path: "launcher.width",
        about: "How long the field is, where its room doesn't make it shorter or longer, and how wide the list of what matches.",
        set: |c, v| c.launcher.width = v.number(),
        label: "Width",
        control: slider(160.0, 800.0, 10.0, "px"),
        get: |c| Value::Number(c.launcher.width),
    },
    Row {
        path: "launcher.placeholder",
        about: "What the empty field says.",
        set: |c, v| c.launcher.placeholder = v.text().into(),
        label: "Placeholder",
        control: Control::Text(|t| Ok(format!("“{t}”"))),
        get: |c| Value::Text(c.launcher.placeholder.clone()),
    },
    Row {
        path: "launcher.border",
        about: "The line round the field, in the mode's colour. 0 draws none.",
        set: |c, v| c.launcher.border = v.number(),
        label: "Border",
        control: slider(0.0, 4.0, 0.5, "px"),
        get: |c| Value::Number(c.launcher.border),
    },
    Row {
        path: "launcher.fill",
        about: "How much of the mode's colour fills the field: 0 leaves it clear.",
        set: |c, v| c.launcher.fill = v.number(),
        label: "Fill",
        control: slider(0.0, 0.3, 0.01, ""),
        get: |c| Value::Number(c.launcher.fill),
    },
    rule("launcher.~list", "List"),
    Row {
        path: "launcher.descriptions",
        about: "Whether each row shows what it is under its name, which makes every row taller.",
        set: |c, v| c.launcher.descriptions = *v == Value::Bool(true),
        label: "Descriptions",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.descriptions),
    },
    Row {
        path: "launcher.tiles",
        about: "Whether each app has its icon before its name, from the desktop's icon theme, or where the theme has none, a tile with its first letter in a colour of its own.",
        set: |c, v| c.launcher.tiles = *v == Value::Bool(true),
        label: "Tiles",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.tiles),
    },
    rule("launcher.~apps", "Apps"),
    Row {
        path: "launcher.apps.label",
        about: "The tag at the field's end while it finds apps. Blank shows none.",
        set: |c, v| c.launcher.apps.label = v.text().into(),
        label: "Tag",
        control: Control::Text(labels),
        get: |c| Value::Text(c.launcher.apps.label.clone()),
    },
    Row {
        path: "launcher.apps.color",
        about: "The colour of finding apps: the field, its tag and the row chosen. config.luau takes one of its own too.",
        set: |c, v| c.launcher.apps.color = v.text().into(),
        label: "Colour",
        control: Control::Choice(COLORS),
        get: |c| Value::Text(c.launcher.apps.color.clone()),
    },
    Row {
        path: "launcher.apps.results",
        about: "The most apps the list shows, best match first.",
        set: |c, v| c.launcher.apps.results = v.number().round(),
        label: "Results",
        control: slider(1.0, 20.0, 1.0, ""),
        get: |c| Value::Number(c.launcher.apps.results),
    },
    rule("launcher.~run", "Run, after a !"),
    Row {
        path: "launcher.run.enabled",
        about: "Whether a ! first runs a command with bash. Off, a ! is only text.",
        set: |c, v| c.launcher.run.enabled = *v == Value::Bool(true),
        label: "On",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.run.enabled),
    },
    Row {
        path: "launcher.run.label",
        about: "The tag at the field's end after a !. Blank shows none.",
        set: |c, v| c.launcher.run.label = v.text().into(),
        label: "Tag",
        control: Control::Text(labels),
        get: |c| Value::Text(c.launcher.run.label.clone()),
    },
    Row {
        path: "launcher.run.color",
        about: "The colour of running a command.",
        set: |c, v| c.launcher.run.color = v.text().into(),
        label: "Colour",
        control: Control::Choice(COLORS),
        get: |c| Value::Text(c.launcher.run.color.clone()),
    },
    Row {
        path: "launcher.run.results",
        about: "The most rows the list shows: the command typed, and those run before that hold it.",
        set: |c, v| c.launcher.run.results = v.number().round(),
        label: "Results",
        control: slider(1.0, 20.0, 1.0, ""),
        get: |c| Value::Number(c.launcher.run.results),
    },
    Row {
        path: "launcher.run.history",
        about: "How many commands run are kept, in ~/.local/state/tonish/commands. 0 keeps none.",
        set: |c, v| c.launcher.run.history = v.number().round(),
        label: "History",
        control: slider(0.0, 1000.0, 10.0, ""),
        get: |c| Value::Number(c.launcher.run.history),
    },
    Row {
        path: "launcher.run.terminal",
        about: "What runs a command with Shift+Enter, and an app that wants a terminal, with -e and its command. Blank takes $TERMINAL.",
        set: |c, v| c.launcher.run.terminal = v.text().into(),
        label: "Terminal",
        control: Control::Text(terminals),
        get: |c| Value::Text(c.launcher.run.terminal.clone()),
    },
    rule("launcher.~command", "Command line, after a :"),
    Row {
        path: "launcher.command.enabled",
        about: "Whether a : first is the shell's command line, which tonish msg vim opens. Off, a : is only text.",
        set: |c, v| c.launcher.command.enabled = *v == Value::Bool(true),
        label: "On",
        control: Control::Toggle,
        get: |c| Value::Bool(c.launcher.command.enabled),
    },
    Row {
        path: "launcher.command.label",
        about: "The tag at the field's end after a :. Blank shows none.",
        set: |c, v| c.launcher.command.label = v.text().into(),
        label: "Tag",
        control: Control::Text(labels),
        get: |c| Value::Text(c.launcher.command.label.clone()),
    },
    Row {
        path: "launcher.command.color",
        about: "The colour of the command line.",
        set: |c, v| c.launcher.command.color = v.text().into(),
        label: "Colour",
        control: Control::Choice(COLORS),
        get: |c| Value::Text(c.launcher.command.color.clone()),
    },
    Row {
        path: "launcher.command.results",
        about: "The most commands the list shows: those used before first, then the rest.",
        set: |c, v| c.launcher.command.results = v.number().round(),
        label: "Results",
        control: slider(1.0, 20.0, 1.0, ""),
        get: |c| Value::Number(c.launcher.command.results),
    },
    Row {
        path: "launcher.command.history",
        about: "How many commands used are kept, in ~/.local/state/tonish/command-line. 0 keeps none.",
        set: |c, v| c.launcher.command.history = v.number().round(),
        label: "History",
        control: slider(0.0, 1000.0, 10.0, ""),
        get: |c| Value::Number(c.launcher.command.history),
    },
];
