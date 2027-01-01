//! The launcher's part of the Desktop area: its icon on the bar, where it
//! opens, its field and its list, then each of its modes.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{
    Config, Decimals, LauncherPosition, LauncherRoom, SumShow, WindowLine, WindowList, WindowMark,
};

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

const WINDOW_LISTS: &[(&str, &str)] = &[
    ("Mixed", "mixed"),
    ("Grouped", "grouped"),
    ("Under", "under"),
    ("After @", "sign"),
];

fn window_list(v: &Value) -> WindowList {
    match v.text() {
        "mixed" => WindowList::Mixed,
        "grouped" => WindowList::Grouped,
        "sign" => WindowList::Sign,
        _ => WindowList::Under,
    }
}

fn window_list_text(x: WindowList) -> &'static str {
    match x {
        WindowList::Mixed => "mixed",
        WindowList::Grouped => "grouped",
        WindowList::Under => "under",
        WindowList::Sign => "sign",
    }
}

const WINDOW_MARKS: &[(&str, &str)] = &[
    ("Workspace", "workspace"),
    ("Badge", "badge"),
    ("Both", "both"),
];

fn window_mark(v: &Value) -> WindowMark {
    match v.text() {
        "badge" => WindowMark::Badge,
        "both" => WindowMark::Both,
        _ => WindowMark::Workspace,
    }
}

fn window_mark_text(x: WindowMark) -> &'static str {
    match x {
        WindowMark::Workspace => "workspace",
        WindowMark::Badge => "badge",
        WindowMark::Both => "both",
    }
}

const WINDOW_LINES: &[(&str, &str)] = &[("Title", "title"), ("App", "app")];

fn window_line(v: &Value) -> WindowLine {
    match v.text() {
        "app" => WindowLine::App,
        _ => WindowLine::Title,
    }
}

fn window_line_text(x: WindowLine) -> &'static str {
    match x {
        WindowLine::Title => "title",
        WindowLine::App => "app",
    }
}

const SUM_SHOWS: &[(&str, &str)] = &[("Row", "row"), ("Large", "large"), ("Field", "field")];

fn sum_show(v: &Value) -> SumShow {
    match v.text() {
        "large" => SumShow::Large,
        "field" => SumShow::Field,
        _ => SumShow::Row,
    }
}

fn sum_show_text(x: SumShow) -> &'static str {
    match x {
        SumShow::Row => "row",
        SumShow::Large => "large",
        SumShow::Field => "field",
    }
}

const DECIMALS: &[(&str, &str)] = &[
    ("As Typed", "typed"),
    ("Comma", "comma"),
    ("Point", "point"),
];

fn decimals(v: &Value) -> Decimals {
    match v.text() {
        "comma" => Decimals::Comma,
        "point" => Decimals::Point,
        _ => Decimals::Typed,
    }
}

fn decimals_text(x: Decimals) -> &'static str {
    match x {
        Decimals::Typed => "typed",
        Decimals::Comma => "comma",
        Decimals::Point => "point",
    }
}

/// Whether the windows are found only after an `@`, in a mode of their own.
fn signed(c: &Config) -> bool {
    c.launcher.windows.list == WindowList::Sign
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
        title: "Windows",
        rows: &[
            Row {
                path: "launcher.windows.enabled",
                about: "The open windows, by app or title. Enter goes to one. Only on Hyprland.",
                when: None,
                set: |c, v| c.launcher.windows.enabled = *v == Value::Bool(true),
                label: "Find Windows",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.windows.enabled),
            },
            Row {
                path: "launcher.windows.list",
                about: "One list, two groups, each under its app, or apart, after an @.",
                when: Some(|c| c.launcher.windows.enabled),
                set: |c, v| c.launcher.windows.list = window_list(v),
                label: "List",
                control: Control::Choice(WINDOW_LISTS),
                get: |c| Value::Text(window_list_text(c.launcher.windows.list).into()),
            },
            Row {
                path: "launcher.windows.first",
                about: "Where they match alike, and chosen before their own app.",
                when: Some(|c| c.launcher.windows.enabled && !signed(c)),
                set: |c, v| c.launcher.windows.first = *v == Value::Bool(true),
                label: "Before Apps",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.windows.first),
            },
            Row {
                path: "launcher.windows.recent",
                about: "The windows used last, before anything is typed.",
                when: Some(|c| c.launcher.windows.enabled),
                set: |c, v| c.launcher.windows.recent = *v == Value::Bool(true),
                label: "Recent Windows",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.windows.recent),
            },
            Row {
                path: "launcher.windows.mark",
                about: "What tells a window from an app. Under its app, it has no badge.",
                when: Some(|c| c.launcher.windows.enabled),
                set: |c, v| c.launcher.windows.mark = window_mark(v),
                label: "Mark",
                control: Control::Choice(WINDOW_MARKS),
                get: |c| Value::Text(window_mark_text(c.launcher.windows.mark).into()),
            },
            Row {
                path: "launcher.windows.line",
                about: "",
                when: Some(|c| {
                    c.launcher.windows.enabled && c.launcher.windows.list != WindowList::Under
                }),
                set: |c, v| c.launcher.windows.line = window_line(v),
                label: "First Line",
                control: Control::Choice(WINDOW_LINES),
                get: |c| Value::Text(window_line_text(c.launcher.windows.line).into()),
            },
            Row {
                path: "launcher.windows.current",
                about: "The window you are on, listed last.",
                when: Some(|c| c.launcher.windows.enabled),
                set: |c, v| c.launcher.windows.current = *v == Value::Bool(true),
                label: "Current Window",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.windows.current),
            },
            Row {
                path: "launcher.windows.another",
                about: "Opens another window of the app.",
                when: Some(|c| c.launcher.windows.enabled),
                set: |c, v| c.launcher.windows.another = *v == Value::Bool(true),
                label: "Shift+Enter",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.windows.another),
            },
            Row {
                path: "launcher.windows.label",
                about: "",
                when: Some(|c| c.launcher.windows.enabled && signed(c)),
                set: |c, v| c.launcher.windows.label = v.text().into(),
                label: "Tag",
                control: Control::Text(labels),
                get: |c| Value::Text(c.launcher.windows.label.clone()),
            },
            Row {
                path: "launcher.windows.color",
                about: "",
                when: Some(|c| c.launcher.windows.enabled && signed(c)),
                set: |c, v| c.launcher.windows.color = v.text().into(),
                label: "Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.launcher.windows.color.clone()),
            },
        ],
    },
    Group {
        title: "Sums",
        rows: &[
            Row {
                path: "launcher.sums.enabled",
                about: "Such as 12*7,5 or 240*19%. Enter copies the result.",
                when: None,
                set: |c, v| c.launcher.sums.enabled = *v == Value::Bool(true),
                label: "Work Out Sums",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.sums.enabled),
            },
            Row {
                path: "launcher.sums.show",
                about: "In a row, in large figures, or in the field.",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.show = sum_show(v),
                label: "Result",
                control: Control::Choice(SUM_SHOWS),
                get: |c| Value::Text(sum_show_text(c.launcher.sums.show).into()),
            },
            Row {
                path: "launcher.sums.sign",
                about: "",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.sign = *v == Value::Bool(true),
                label: "Only After =",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.sums.sign),
            },
            Row {
                path: "launcher.sums.decimals",
                about: "The mark you typed, or always the same.",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.decimals = decimals(v),
                label: "Decimals",
                control: Control::Choice(DECIMALS),
                get: |c| Value::Text(decimals_text(c.launcher.sums.decimals).into()),
            },
            Row {
                path: "launcher.sums.close",
                about: "",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.close = *v == Value::Bool(true),
                label: "Close After Copying",
                control: Control::Toggle,
                get: |c| Value::Bool(c.launcher.sums.close),
            },
            Row {
                path: "launcher.sums.label",
                about: "",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.label = v.text().into(),
                label: "Tag",
                control: Control::Text(labels),
                get: |c| Value::Text(c.launcher.sums.label.clone()),
            },
            Row {
                path: "launcher.sums.color",
                about: "",
                when: Some(|c| c.launcher.sums.enabled),
                set: |c, v| c.launcher.sums.color = v.text().into(),
                label: "Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.launcher.sums.color.clone()),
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
