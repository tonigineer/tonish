//! The game mode's part of the Power area: the switch itself, and
//! everything the game mode does while it is on, which the widget on the
//! bar has no panel for. A change while it is on applies at once, as the
//! shell follows the settings.

use super::super::areas::{Board, Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{Animations, Config};
use crate::widgets::powermode::Mode;

/// The holds power-profiles-daemon takes, by the words the chips show and
/// the names the settings write.
const HOLDS: &[(&str, &str)] = &[
    ("Off", "off"),
    ("Saver", "power-saver"),
    ("Performance", "performance"),
];

const PRESETS: &[(&str, &str)] = &[
    ("Saver", "power-saver"),
    ("Balanced", "balanced"),
    ("Performance", "performance"),
];

const ANIMATIONS: &[(&str, &str)] = &[("As Set", "as-set"), ("Faster", "faster"), ("Off", "off")];

fn animations(v: &Value) -> Animations {
    match v.text() {
        "as-set" => Animations::AsSet,
        "faster" => Animations::Faster,
        _ => Animations::Off,
    }
}

fn animations_text(a: Animations) -> &'static str {
    match a {
        Animations::AsSet => "as-set",
        Animations::Faster => "faster",
        Animations::Off => "off",
    }
}

/// What a command's field shows: the command, or that there is none.
fn command(t: &str) -> Result<String, String> {
    Ok(match t.trim() {
        "" => "no command".into(),
        command => command.into(),
    })
}

/// Whether row `path` sets what would do nothing here: Hyprland's looks
/// outside Hyprland, and the NZXT preset without a Kraken or with
/// `nzxt.control` off. The window leaves it out, as it does a row whose
/// `when` says it doesn't apply, but it hangs on no other row, which
/// `when` would set it in under.
pub(in crate::settings) fn lacking(path: &str, config: &Config) -> bool {
    match path {
        "gamemode.nzxt" => !config.nzxt.control || !crate::widgets::nzxt::kraken(),
        _ => path.starts_with("gamemode.hyprland.") && !crate::hyprland::present(),
    }
}

/// A switch for one of Hyprland's looks, which the game mode turns off.
macro_rules! hyprland {
    ($field:ident, $label:expr) => {
        Row {
            path: concat!("gamemode.hyprland.", stringify!($field)),
            about: "",
            when: None,
            set: |c, v| c.gamemode.hyprland.$field = *v == Value::Bool(true),
            label: $label,
            control: Control::Toggle,
            get: |c| Value::Bool(c.gamemode.hyprland.$field),
        }
    };
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("gamemode.~place", "gamemode"),
            Row {
                path: "gamemode.capsule",
                about: "",
                when: None,
                set: |c, v| c.gamemode.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.gamemode.capsule),
            },
        ],
    },
    look_group!(gamemode),
    Group {
        title: "Game Mode",
        rows: &[
            // The game mode itself holds while tonish runs, as the widget's
            // click and its message turn it, and goes to no file.
            Row {
                path: "session.gamemode",
                about: "Also a click on the widget, or tonish msg gamemode toggle.",
                when: None,
                set: |_, _| {},
                label: "Game Mode",
                control: Control::Toggle,
                get: |_| Value::Bool(crate::gamemode::on()),
            },
            Row {
                path: "gamemode.~state",
                label: "",
                about: "",
                when: None,
                control: Control::Board(Board::Gamemode),
                get: |_| Value::Text(String::new()),
                set: |_, _| {},
            },
            Row {
                path: "gamemode.games",
                about: "As gamemoderun starts one, until the last ends.",
                when: None,
                set: |c, v| c.gamemode.games = *v == Value::Bool(true),
                label: "On for GameMode's Games",
                control: Control::Toggle,
                get: |c| Value::Bool(c.gamemode.games),
            },
        ],
    },
    Group {
        title: "While It's On",
        rows: &[
            Row {
                path: "gamemode.power",
                about: "The mode power-profiles-daemon holds.",
                when: None,
                set: |c, v| c.gamemode.power = Mode::from_name(v.text()),
                label: "Power Mode",
                control: Control::Choice(HOLDS),
                get: |c| Value::Text(c.gamemode.power.map_or("off", Mode::name).into()),
            },
            Row {
                path: "gamemode.nzxt",
                about: "The power mode whose preset the Kraken follows.",
                when: None,
                set: |c, v| {
                    c.gamemode.nzxt = Mode::from_name(v.text()).unwrap_or(Mode::Performance)
                },
                label: "NZXT Preset",
                control: Control::Choice(PRESETS),
                get: |c| Value::Text(c.gamemode.nzxt.name().into()),
            },
            Row {
                path: "gamemode.dnd",
                about: "",
                when: None,
                set: |c, v| c.gamemode.dnd = *v == Value::Bool(true),
                label: "Do Not Disturb",
                control: Control::Toggle,
                get: |c| Value::Bool(c.gamemode.dnd),
            },
            Row {
                path: "gamemode.awake",
                about: "",
                when: None,
                set: |c, v| c.gamemode.awake = *v == Value::Bool(true),
                label: "Stay Awake",
                control: Control::Toggle,
                get: |c| Value::Bool(c.gamemode.awake),
            },
            Row {
                path: "gamemode.animations",
                about: "How panels, hovers and notifications come and go.",
                when: None,
                set: |c, v| c.gamemode.animations = animations(v),
                label: "tonish's Animations",
                control: Control::Choice(ANIMATIONS),
                get: |c| Value::Text(animations_text(c.gamemode.animations).into()),
            },
            Row {
                path: "gamemode.speed",
                about: "How many times as fast Faster plays them.",
                when: Some(|c| c.gamemode.animations == Animations::Faster),
                set: |c, v| c.gamemode.speed = v.number(),
                label: "Speed",
                control: slider(1.0, 4.0, 0.25, "×"),
                get: |c| Value::Number(c.gamemode.speed),
            },
        ],
    },
    Group {
        title: "Hyprland",
        rows: &[
            hyprland!(animations, "No Animations"),
            hyprland!(gaps, "No Gaps"),
            hyprland!(borders, "No Borders"),
            hyprland!(rounding, "No Rounding"),
            hyprland!(shadows, "No Shadows"),
            hyprland!(blur, "No Blur"),
        ],
    },
    Group {
        title: "Commands",
        rows: &[
            Row {
                path: "gamemode.on_command",
                about: "A line sh runs as it turns on.",
                when: None,
                set: |c, v| c.gamemode.on_command = v.text().into(),
                label: "On",
                control: Control::Command(command),
                get: |c| Value::Text(c.gamemode.on_command.clone()),
            },
            Row {
                path: "gamemode.off_command",
                about: "A line sh runs as it turns off.",
                when: None,
                set: |c, v| c.gamemode.off_command = v.text().into(),
                label: "Off",
                control: Control::Command(command),
                get: |c| Value::Text(c.gamemode.off_command.clone()),
            },
        ],
    },
];
