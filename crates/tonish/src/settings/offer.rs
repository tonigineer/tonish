//! The settings as the launcher's command line offers them: every row with
//! a value to type, read from the window's own tables, with what it takes,
//! so that a setting in the window is one on the command line with it, and
//! every widget's Part of the Bar, which the command line's `widget` sets.

use super::areas::{AREAS, Check, Control, Row, Slider, clock_hours};
use super::field::{escape, unescape};
use super::paints::{self, BACKGROUNDS};
use super::search::{UNDER, place};
use crate::changes::{Changes, Value};
use crate::config::{self, Config, Role, parse_paint};
use crate::widgets::KINDS;

/// A setting the command line offers.
#[derive(Clone, Debug)]
pub struct Offer {
    pub path: &'static str,
    pub label: &'static str,
    /// Where its row is in the window, as the search titles what it finds:
    /// "Area › Part › Group".
    pub place: String,
    /// Its value now, as it is typed after it.
    pub now: String,
    /// Whether the window or the command line set it, which `reset` drops,
    /// and every setting it drops: those a preset sets, for one.
    pub set: bool,
    pub paths: Vec<&'static str>,
    value: Value,
    takes: Takes,
}

/// What a setting takes, by its row's control.
#[derive(Clone, Debug)]
enum Takes {
    Number(Slider),
    /// A time of day, as "HH:MM", which its slider holds in hours after
    /// midnight: typed as the settings file writes it, not as 7.5.
    Time(Slider),
    Switch,
    /// Each option by the word the window shows and the value the settings
    /// write.
    Options(Vec<(&'static str, &'static str)>),
    /// The rest of the line, which the row's check passes or says what is
    /// wrong with.
    Text(Check),
    /// The scheme's colour for its place, one of the scheme's by its role,
    /// or one of its own. The scheme's backgrounds only where the row
    /// colours what lies `behind`, as its sheet offers them.
    Paint {
        behind: bool,
    },
    Font,
    Scheme,
}

/// A value a setting takes: as it is typed, what it sets, and what the row
/// that offers it says of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub text: String,
    pub value: Value,
    pub about: String,
}

/// A widget the bar can hold, as `widget` offers it: by the name the
/// settings write, the part that holds it now, and the path of its row,
/// Part of the Bar, which `widget` sets as the window does.
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub name: &'static str,
    pub title: &'static str,
    pub part: &'static str,
    pub path: &'static str,
}

/// The parts `widget` puts a widget on, as typed, in Part of the Bar's
/// order.
pub const PARTS: [&str; 4] = ["off", "left", "center", "right"];

/// Every setting with a value to type, with the settings as `config` has
/// them and `changes` sets them: not the Bar's lists, which are dragged,
/// nor a widget's Part of the Bar, which `widget` sets, nor an NZXT
/// preset's curves, colours and what its screen shows, which are set where
/// they show, nor a setting's few values, which its own row offers, nor
/// the boards, the previews, the clock's codes, the buttons and the NZXT
/// presets' switch, which set nothing.
pub fn offer(config: &Config, changes: &Changes) -> Vec<Offer> {
    let mut all = Vec::new();
    for area in &AREAS {
        for part in area.parts {
            let at = place(area, part);
            for group in part.groups {
                for row in group.rows {
                    let Some(offer) = Offer::of(row, config) else {
                        continue;
                    };
                    all.push(Offer {
                        place: format!("{at}{UNDER}{}", group.title),
                        set: row.set_here(changes),
                        ..offer
                    });
                }
            }
        }
    }
    all
}

/// Every widget with a Part of the Bar, in the order the bar's kinds come
/// in, with the bar as `config` has it.
pub fn widgets(config: &Config) -> Vec<Widget> {
    let parts = config.widgets.parts();
    let mut all: Vec<Widget> = (super::areas::rows())
        .filter_map(|row| {
            let Control::Place(name) = row.control else {
                return None;
            };
            let on = (parts.iter()).position(|p| p.iter().any(|n| n == name));
            Some(Widget {
                name,
                title: crate::widgets::title(name),
                part: on.map_or(PARTS[0], |i| PARTS[i + 1]),
                path: row.path,
            })
        })
        .collect();
    all.sort_by_key(|w| KINDS.iter().position(|k| k.name == w.name));
    all
}

fn takes(row: &Row) -> Option<Takes> {
    Some(match row.control {
        Control::Slider(s) if s.clock => Takes::Time(s),
        Control::Slider(s) => Takes::Number(s),
        Control::Toggle => Takes::Switch,
        Control::Choice(_) | Control::Colors(_) | Control::Presets(_) => {
            Takes::Options(row.control.options())
        }
        Control::Picker(kind) => Takes::Options(
            (0..kind.count())
                .map(|i| (kind.option_name(i), kind.option_value(i)))
                .collect(),
        ),
        Control::Text(check) | Control::Path(check, _) | Control::Command(check) => {
            Takes::Text(check)
        }
        Control::Paint(role) => Takes::Paint {
            behind: paints::behind(role),
        },
        Control::Override { role, .. } => Takes::Paint {
            behind: paints::behind(role.word()),
        },
        Control::Badge(_) => Takes::Paint { behind: false },
        Control::Font => Takes::Font,
        Control::Scheme => Takes::Scheme,
        Control::Nzxt(super::nzxt::Block::Effect(_)) => Takes::Options(
            (crate::config::NzxtEffect::ALL.iter())
                .map(|e| (e.title(), e.value()))
                .collect(),
        ),
        // A curve, the colours and a picture are set where they show, a few
        // values of a setting by the setting's own row, and a button sets
        // nothing.
        Control::Board(_)
        | Control::Preview(_)
        | Control::Arrange
        | Control::Place(_)
        | Control::Codes(_)
        | Control::Offers(..)
        | Control::Button(..)
        | Control::AddOverride { .. }
        | Control::Nzxt(_) => {
            return None;
        }
    })
}

/// `value` as the command line types it.
fn typed(value: &Value) -> String {
    match value {
        Value::Number(n) => number(*n),
        Value::Bool(true) => "on".into(),
        Value::Bool(false) => "off".into(),
        Value::Text(_) => escape(value).into_iter().collect(),
        Value::List(names) => names.join(" "),
        Value::Map(_) | Value::Points(_) => String::new(),
    }
}

/// As few places as `n` needs: 26, 0.08.
fn number(n: f32) -> String {
    format!("{n}")
}

/// `options`' words, as a list in prose: "light, dark or auto".
fn either(options: &[&str]) -> String {
    match options {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

impl Offer {
    /// Row `row`'s, with the settings as `config` has them, where it has a
    /// value to type, as [`offer`] has it but in no place and set by
    /// nothing: the card that describes a row in the window says its
    /// shipped value and what it takes as the command line does.
    pub(super) fn of(row: &'static Row, config: &Config) -> Option<Offer> {
        let takes = takes(row)?;
        let value = (row.get)(config);
        let now = match takes {
            Takes::Time(s) => s.show(value.number()),
            _ => typed(&value),
        };
        Some(Offer {
            path: row.path,
            label: row.label,
            place: String::new(),
            now,
            set: false,
            paths: row.paths(),
            value,
            takes,
        })
    }

    /// Whether it is on or off, which `toggle` turns over.
    pub fn switch(&self) -> bool {
        matches!(self.takes, Takes::Switch)
    }

    /// Its value now as the window shows it, such as "26 px".
    pub fn shown(&self) -> String {
        match &self.takes {
            Takes::Number(s) => match self.now.parse::<f32>() {
                Ok(v) if s.fills && v > 0.0 => format!("{} {}", self.now, s.unit),
                Ok(v) => s.show(v),
                Err(_) => self.now.clone(),
            },
            Takes::Options(options) => (options.iter())
                .find(|(_, value)| *value == self.now)
                .map_or_else(|| self.now.clone(), |(word, _)| (*word).to_owned()),
            _ => self.now.clone(),
        }
    }

    /// What it takes, in words, for the row that offers its value now.
    pub fn takes(&self) -> String {
        match &self.takes {
            Takes::Number(s) if s.fills => format!("A length in {}, or 0 for the whole", s.unit),
            Takes::Number(s) => {
                let unit = if s.unit.is_empty() {
                    String::new()
                } else {
                    format!(" {}", s.unit)
                };
                let zero = s.zero.map_or(String::new(), |z| format!(", 0 for {z}"));
                format!("From {} to {}{unit}{zero}", number(s.min), number(s.max))
            }
            Takes::Time(_) => "A time of day as HH:MM".into(),
            Takes::Switch => "On or off".into(),
            Takes::Options(options) => {
                let values: Vec<&str> = options.iter().map(|(_, v)| *v).collect();
                format!("One of {}", either(&values))
            }
            Takes::Text(_) => "The rest of the line".into(),
            Takes::Paint { .. } => "scheme, a role or a colour as #rrggbb".into(),
            Takes::Font => "A font family".into(),
            Takes::Scheme => "A colour scheme".into(),
        }
    }

    /// The values it takes for `typed`, what is typed after it: those that
    /// go on from it, or for a number, a time or a text, it alone where it
    /// is one to take. With nothing typed, a number's, a time's and a
    /// text's value now, which says what it takes.
    pub fn values(&self, typed: &str) -> Vec<Entry> {
        let lower = typed.to_lowercase();
        let starts = |text: &str| text.to_lowercase().starts_with(&lower);
        let now = |text: &str| text == self.now;
        let entry = |text: &str, value: Value, about: String| Entry {
            text: text.to_owned(),
            value,
            about,
        };
        let marked = |text: &str, about: &str| match (now(text), about) {
            (false, _) => about.to_owned(),
            (true, "") => "Now".to_owned(),
            (true, _) => format!("{about} · now"),
        };
        let current = || {
            let about = format!("Now · {}", self.takes());
            vec![entry(&self.now, self.value.clone(), about)]
        };
        match &self.takes {
            Takes::Number(_) | Takes::Time(_) | Takes::Text(_) if typed.is_empty() => current(),
            Takes::Number(s) => match self.read(typed) {
                Ok(v) => {
                    let n = v.number();
                    let shown = if s.fills && n > 0.0 {
                        format!("{typed} {}", s.unit)
                    } else {
                        s.show(n)
                    };
                    vec![entry(typed, v, shown)]
                }
                // Out of range, or on the way into it, as the 3 of a 30 is:
                // the range, rather than a list gone empty under the typing.
                Err(_) => current(),
            },
            Takes::Time(s) => match self.read(typed) {
                Ok(v) => {
                    let shown = s.show(v.number());
                    vec![entry(typed, v, shown)]
                }
                Err(_) => current(),
            },
            Takes::Text(check) => match self.read(typed) {
                Ok(v) => {
                    let about = check(v.text()).unwrap_or_default();
                    vec![entry(typed, v, about)]
                }
                Err(_) => Vec::new(),
            },
            Takes::Switch => (["on", "off"].into_iter())
                .filter(|w| starts(w))
                .map(|w| entry(w, Value::Bool(w == "on"), marked(w, "")))
                .collect(),
            Takes::Options(options) => (options.iter())
                .filter(|(word, value)| starts(value) || starts(word))
                .map(|(word, value)| {
                    entry(value, Value::Text((*value).into()), marked(value, word))
                })
                .collect(),
            Takes::Paint { behind } => {
                let roles = (Role::ALL.iter()).filter(|r| *behind || !BACKGROUNDS.contains(r));
                let words = std::iter::once("scheme").chain(roles.map(|r| r.word()));
                let mut all: Vec<Entry> = words
                    .filter(|w| starts(w))
                    .map(|w| entry(w, Value::Text(w.into()), marked(w, "")))
                    .collect();
                if typed.starts_with('#') && self.read(typed).is_ok() {
                    all.push(entry(typed, Value::Text(typed.into()), marked(typed, "")));
                }
                all
            }
            Takes::Font => {
                let families = crate::fonts::families();
                let (first, then): (Vec<&String>, Vec<&String>) = (families.iter())
                    .filter(|f| f.to_lowercase().contains(&lower))
                    .partition(|f| starts(f));
                (first.into_iter().chain(then))
                    .map(|f| entry(f, Value::Text(f.clone()), marked(f, "")))
                    .collect()
            }
            Takes::Scheme => {
                let schemes = crate::theme::schemes::all();
                (schemes.iter())
                    .filter(|s| s.name.to_lowercase().contains(&lower))
                    .map(|s| entry(&s.name, Value::Text(s.name.clone()), marked(&s.name, "")))
                    .collect()
            }
        }
    }

    /// `text`, as typed after it, as a value it takes, or what it takes.
    pub fn read(&self, text: &str) -> Result<Value, String> {
        let wrong = || Err(self.takes());
        match &self.takes {
            Takes::Number(s) => {
                let Ok(v) = text.parse::<f32>() else {
                    return wrong();
                };
                let within = if s.fills {
                    v >= 0.0
                } else {
                    (s.min..=s.max).contains(&v)
                };
                if within && v.is_finite() {
                    Ok(Value::Number(v))
                } else {
                    wrong()
                }
            }
            Takes::Time(_) => match config::parse_time(text) {
                Some(t) => Ok(Value::Number(clock_hours(t))),
                None => wrong(),
            },
            Takes::Switch => match text {
                "on" | "true" => Ok(Value::Bool(true)),
                "off" | "false" => Ok(Value::Bool(false)),
                _ => wrong(),
            },
            Takes::Options(options) => match options.iter().find(|(_, v)| *v == text) {
                Some((_, v)) => Ok(Value::Text((*v).into())),
                None => wrong(),
            },
            Takes::Text(check) => {
                let text = unescape(&text.chars().collect::<Vec<_>>());
                check(&text).map(|_| Value::Text(text))
            }
            Takes::Paint { .. } => match parse_paint(text) {
                Some(_) => Ok(Value::Text(text.into())),
                None => wrong(),
            },
            Takes::Font => match crate::fonts::families().iter().find(|f| *f == text) {
                Some(f) => Ok(Value::Text(f.clone())),
                None => wrong(),
            },
            Takes::Scheme => {
                let schemes = crate::theme::schemes::all();
                match schemes.iter().find(|s| s.name == text) {
                    Some(s) => Ok(Value::Text(s.name.clone())),
                    None => wrong(),
                }
            }
        }
    }
}
