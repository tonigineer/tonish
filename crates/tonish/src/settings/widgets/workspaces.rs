//! The workspaces' settings, which a click on them on the Bar page shows:
//! how a workspace is marked, in a look for each kind of mark; how the
//! special workspaces show; then the panel and the motion.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;

const MARKS: &[(&str, &str)] = &[("Dots", "dots"), ("Names", "names"), ("Apps", "apps")];
const DOTS: &[(&str, &str)] = &[
    ("Dots", "dots"),
    ("Pill", "pill"),
    ("Named", "named"),
    ("Dashes", "dashes"),
];
const NAMES: &[(&str, &str)] = &[
    ("Plain", "plain"),
    ("Tiles", "tiles"),
    ("Segments", "segments"),
    ("Pips", "pips"),
];
const APPS: &[(&str, &str)] = &[
    ("Icons", "icons"),
    ("Faces", "faces"),
    ("Map", "map"),
    ("Active", "active"),
];
const MONITORS: &[(&str, &str)] = &[("Own", "own"), ("All", "all"), ("Grouped", "grouped")];
const SPECIAL: &[(&str, &str)] = &[
    ("Chips", "chips"),
    ("Badge", "badge"),
    ("One", "one"),
    ("Stage", "stage"),
];
const TAG: &[(&str, &str)] = &[
    ("Icon", "icon"),
    ("Apps", "apps"),
    ("Initial", "initial"),
    ("Name", "name"),
];
const PANEL: &[(&str, &str)] = &[("Tiles", "tiles"), ("List", "list")];
const MOTION: &[(&str, &str)] = &[("Glide", "glide"), ("Stretch", "stretch"), ("None", "none")];

const ROW_CAPSULE: Row = Row {
    path: "workspaces.capsule",
    about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
    set: |c, v| c.workspaces.capsule = *v == Value::Bool(true),
    label: "Capsule",
    control: Control::Toggle,
    get: |c| Value::Bool(c.workspaces.capsule),
};

const ROW_MONITORS: Row = Row {
    path: "workspaces.monitors",
    about: "Which workspaces a bar shows: its own monitor's, every one with the other monitors' faint, or every one grouped by monitor.",
    set: |c, v| c.workspaces.monitors = v.text().into(),
    label: "Monitors",
    control: Control::Choice(MONITORS),
    get: |c| Value::Text(c.workspaces.monitors.clone()),
};

const RULE_BAR: Row = rule("workspaces.~bar", "Bar");

const ROW_MARKS: Row = Row {
    path: "workspaces.marks",
    about: "What marks a workspace: a dot, its name, or the apps on it, in the look the row under this picks for that kind.",
    set: |c, v| c.workspaces.marks = v.text().into(),
    label: "Marks",
    control: Control::Choice(MARKS),
    get: |c| Value::Text(c.workspaces.marks.clone()),
};

const ROW_DOTS: Row = Row {
    path: "workspaces.dots",
    about: "As dots: filled where windows are; the one in use stretched into a pill; each name in a circle; or dashes along the bar's edge.",
    set: |c, v| c.workspaces.dots = v.text().into(),
    label: "Dots",
    control: Control::Choice(DOTS),
    get: |c| Value::Text(c.workspaces.dots.clone()),
};

const ROW_NAMES: Row = Row {
    path: "workspaces.names",
    about: "As names: plain text; a rounded tile each; segments of one capsule; or a pip under the name for each window.",
    set: |c, v| c.workspaces.names = v.text().into(),
    label: "Names",
    control: Control::Choice(NAMES),
    get: |c| Value::Text(c.workspaces.names.clone()),
};

const ROW_APPS: Row = Row {
    path: "workspaces.apps",
    about: "As apps: the name and an icon for each window; the icons stacked in a square; the windows drawn small as they lie; or dots, but for the workspace in use, which shows its name and icons.",
    set: |c, v| c.workspaces.apps = v.text().into(),
    label: "Apps",
    control: Control::Choice(APPS),
    get: |c| Value::Text(c.workspaces.apps.clone()),
};

const RULE_SPECIAL: Row = rule("workspaces.~special", "Special Workspaces");

const ROW_SPECIAL: Row = Row {
    path: "workspaces.special",
    about: "How the special workspaces show: a chip each after a line; a badge on the workspace one covers while it shows; one chip for them all; or in front of the faded workspaces while one shows. A click on one shows or hides it.",
    set: |c, v| c.workspaces.special = v.text().into(),
    label: "Show",
    control: Control::Choice(SPECIAL),
    get: |c| Value::Text(c.workspaces.special.clone()),
};

const ROW_TAG: Row = Row {
    path: "workspaces.tag",
    about: "What marks a special workspace on its chip: an icon its name suggests, such as a speech bubble for one named communication, the apps on it, its initial, or its name.",
    set: |c, v| c.workspaces.tag = v.text().into(),
    label: "Mark",
    control: Control::Choice(TAG),
    get: |c| Value::Text(c.workspaces.tag.clone()),
};

const ROW_EMPTY: Row = Row {
    path: "workspaces.empty",
    about: "Special workspaces without a window, faint, where Hyprland's rules name them. Without, one shows once a window is on it.",
    set: |c, v| c.workspaces.empty = *v == Value::Bool(true),
    label: "Empty Ones",
    control: Control::Toggle,
    get: |c| Value::Bool(c.workspaces.empty),
};

const RULE_PANEL: Row = rule("workspaces.~panel", "Panel");

const ROW_PANEL: Row = Row {
    path: "workspaces.panel",
    about: "What a click beside the marks, or a middle click, opens: a tile for each workspace, or a list with the window last used on each.",
    set: |c, v| c.workspaces.panel = v.text().into(),
    label: "Panel",
    control: Control::Choice(PANEL),
    get: |c| Value::Text(c.workspaces.panel.clone()),
};

const ROW_MOTION: Row = Row {
    path: "workspaces.motion",
    about: "How the mark of the workspace in use moves to the next: it glides, or it stretches over as a drop does and lets go behind.",
    set: |c, v| c.workspaces.motion = v.text().into(),
    label: "Motion",
    control: Control::Choice(MOTION),
    get: |c| Value::Text(c.workspaces.motion.clone()),
};

/// Every row, for what goes through every setting.
pub(in crate::settings) const ROWS: &[Row] = &[
    RULE_BAR,
    ROW_CAPSULE,
    ROW_MONITORS,
    ROW_MARKS,
    ROW_DOTS,
    ROW_NAMES,
    ROW_APPS,
    ROW_MOTION,
    RULE_SPECIAL,
    ROW_SPECIAL,
    ROW_TAG,
    ROW_EMPTY,
    RULE_PANEL,
    ROW_PANEL,
];

/// The rows as the page shows them: of the three looks, only the one for
/// the kind of mark chosen, as the others change nothing then.
pub(in crate::settings) fn rows(marks: &str) -> &'static [Row] {
    const DOTS_ROWS: &[Row] = &[
        RULE_BAR,
        ROW_CAPSULE,
        ROW_MONITORS,
        ROW_MARKS,
        ROW_DOTS,
        ROW_MOTION,
        RULE_SPECIAL,
        ROW_SPECIAL,
        ROW_TAG,
        ROW_EMPTY,
        RULE_PANEL,
        ROW_PANEL,
    ];
    const NAMES_ROWS: &[Row] = &[
        RULE_BAR,
        ROW_CAPSULE,
        ROW_MONITORS,
        ROW_MARKS,
        ROW_NAMES,
        ROW_MOTION,
        RULE_SPECIAL,
        ROW_SPECIAL,
        ROW_TAG,
        ROW_EMPTY,
        RULE_PANEL,
        ROW_PANEL,
    ];
    const APPS_ROWS: &[Row] = &[
        RULE_BAR,
        ROW_CAPSULE,
        ROW_MONITORS,
        ROW_MARKS,
        ROW_APPS,
        ROW_MOTION,
        RULE_SPECIAL,
        ROW_SPECIAL,
        ROW_TAG,
        ROW_EMPTY,
        RULE_PANEL,
        ROW_PANEL,
    ];
    match marks {
        "dots" => DOTS_ROWS,
        "apps" => APPS_ROWS,
        _ => NAMES_ROWS,
    }
}
