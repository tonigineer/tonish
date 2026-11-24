//! The updates' settings, which a click on them on the Bar page shows: how
//! the bar shows the count, what the widget checks and how often, and the
//! panel's colours.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;
use crate::config::{self, CountStyle};

const COUNTS: &[(&str, &str)] = &[
    ("Corner", "corner"),
    ("Beside", "beside"),
    ("Hidden", "hidden"),
];

const RULE_BAR: Row = rule("updates.~bar", "Bar");

const ROW_CAPSULE: Row = Row {
    path: "updates.capsule",
    about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
    set: |c, v| c.updates.capsule = *v == Value::Bool(true),
    label: "Capsule",
    control: Control::Toggle,
    get: |c| Value::Bool(c.updates.capsule),
};

const ROW_COUNT: Row = Row {
    path: "updates.count",
    about: "How the bar shows how many packages have updates: small on the box's corner, after the box as large as the bar's text, or hidden, the box in the accent alone saying that some wait.",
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
};

const ROW_COLOR: Row = Row {
    path: "updates.color",
    about: "The count's colour on the bar: the scheme's accent first, which a click goes back to, then a button that opens colours to pick its own from.",
    set: |c, v| c.updates.color = config::parse_paint(v.text()).unwrap_or(c.updates.color),
    label: "Count Colour",
    control: Control::Paint("accent"),
    get: |c| Value::Text(config::paint_text(c.updates.color)),
};

const RULE_CHECKING: Row = rule("updates.~checking", "Checking");

const ROW_NEWS: Row = Row {
    path: "updates.news",
    about: "Whether the widget reads Arch's news, which shows as a dot on the box while some is unread, and on a page of the panel of its own. Off, the panel shows the packages alone.",
    set: |c, v| c.updates.news = *v == Value::Bool(true),
    label: "News",
    control: Control::Toggle,
    get: |c| Value::Bool(c.updates.news),
};

const ROW_EVERY: Row = Row {
    path: "updates.every",
    about: "How many minutes pass between two checks for updates. The panel's button checks at once.",
    set: |c, v| c.updates.every = v.number(),
    label: "Check Every",
    control: slider(5.0, 720.0, 5.0, "min"),
    get: |c| Value::Number(c.updates.every),
};

const ROW_AUR: Row = Row {
    path: "updates.aur",
    about: "Whether the widget checks the AUR's packages too, with paru or yay, whichever is installed.",
    set: |c, v| c.updates.aur = *v == Value::Bool(true),
    label: "AUR",
    control: Control::Toggle,
    get: |c| Value::Bool(c.updates.aur),
};

const RULE_PANEL: Row = rule("updates.~panel", "Panel");

const ROW_COLORS_CUSTOM: Row = Row {
    path: "updates.colors.custom",
    about: "Whether the panel's colours for how much an update changes are its own rather than the colour scheme's: its bad colour for a major version, its so-so colour for a minor one, its good colour for a patch, and its text, faint, for a rebuild of the same version. On, a row for each shows the scheme's colour first, which a click goes back to, then a button that opens colours to pick its own from.",
    set: |c, v| c.updates.colors.custom = *v == Value::Bool(true),
    label: "Own Colours",
    control: Control::Toggle,
    get: |c| Value::Bool(c.updates.colors.custom),
};

const ROW_COLORS_MAJOR: Row = Row {
    path: "updates.colors.major",
    about: "A major version's colour: the dot of its group's heading, and the part of a new version that changes.",
    set: |c, v| {
        c.updates.colors.major = config::parse_paint(v.text()).unwrap_or(c.updates.colors.major);
        c.updates.colors.custom = true;
    },
    label: "Major",
    control: Control::Paint("bad"),
    get: |c| Value::Text(config::paint_text(c.updates.colors.major)),
};

const ROW_COLORS_MINOR: Row = Row {
    path: "updates.colors.minor",
    about: "A minor version's colour, as Major's.",
    set: |c, v| {
        c.updates.colors.minor = config::parse_paint(v.text()).unwrap_or(c.updates.colors.minor);
        c.updates.colors.custom = true;
    },
    label: "Minor",
    control: Control::Paint("alert"),
    get: |c| Value::Text(config::paint_text(c.updates.colors.minor)),
};

const ROW_COLORS_PATCH: Row = Row {
    path: "updates.colors.patch",
    about: "A patch's colour, as Major's.",
    set: |c, v| {
        c.updates.colors.patch = config::parse_paint(v.text()).unwrap_or(c.updates.colors.patch);
        c.updates.colors.custom = true;
    },
    label: "Patch",
    control: Control::Paint("good"),
    get: |c| Value::Text(config::paint_text(c.updates.colors.patch)),
};

const ROW_COLORS_REBUILD: Row = Row {
    path: "updates.colors.rebuild",
    about: "The colour of a rebuild, the same version built again, as Major's.",
    set: |c, v| {
        c.updates.colors.rebuild =
            config::parse_paint(v.text()).unwrap_or(c.updates.colors.rebuild);
        c.updates.colors.custom = true;
    },
    label: "Rebuild",
    control: Control::Paint("text"),
    get: |c| Value::Text(config::paint_text(c.updates.colors.rebuild)),
};

/// Every row, for what goes through every setting.
pub(in crate::settings) const ROWS: &[Row] = &[
    RULE_BAR,
    ROW_CAPSULE,
    ROW_COUNT,
    ROW_COLOR,
    RULE_CHECKING,
    ROW_NEWS,
    ROW_EVERY,
    ROW_AUR,
    RULE_PANEL,
    ROW_COLORS_CUSTOM,
    ROW_COLORS_MAJOR,
    ROW_COLORS_MINOR,
    ROW_COLORS_PATCH,
    ROW_COLORS_REBUILD,
];

/// The rows as the page shows them: the levels' colours only while they
/// are the panel's own, as the scheme's apply otherwise.
pub(in crate::settings) fn rows(custom: bool) -> &'static [Row] {
    const PLAIN: &[Row] = &[
        RULE_BAR,
        ROW_CAPSULE,
        ROW_COUNT,
        ROW_COLOR,
        RULE_CHECKING,
        ROW_NEWS,
        ROW_EVERY,
        ROW_AUR,
        RULE_PANEL,
        ROW_COLORS_CUSTOM,
    ];
    if custom { ROWS } else { PLAIN }
}
