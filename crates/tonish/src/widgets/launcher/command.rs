//! The command line after `:`, which controls the shell: the commands it
//! offers, a word at a time, and finding them by what is typed. Beside its
//! own commands it offers every message `tonish msg` sends but the video's
//! that need a word after them, and every setting, as `set`, `toggle` and
//! `reset`, each read from its one home: clap's, and the settings window's
//! rows, which the shell hands over as the launcher opens.

use std::collections::HashSet;

use clap::ValueEnum;

use super::history::Past;
use crate::changes::Value;
use crate::hyprland::Client;
use crate::ipc::{self, VideoAction};
use crate::profiles;
use crate::settings::{Offer, PARTS, Widget};

/// What the launcher asks of the shell: a command of its command line, or
/// to go to a window.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Sets settings, as the settings' window does: a row's setting stands
    /// for all its control sets, as a radius's for its corners.
    Set(Vec<(&'static str, Value)>),
    /// Drops what was set for these settings, and what is inside each, so
    /// that the user's file decides again.
    Unset(Vec<&'static str>),
    Hud,
    DrawAlways,
    CpuOnly,
    Settings,
    About,
    /// Opens the brightness's panel.
    Brightness,
    /// Switches to a profile, or makes, renames or deletes one.
    Profile(profiles::Act),
    /// Runs this line as `tonish msg` sends it.
    Message(String),
    /// Goes to a window, from its row in the list.
    Show(Client),
}

/// A command the command line offers, with what it does, and when it was
/// used last, if it is one used before.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hint {
    pub text: String,
    pub about: String,
    pub act: Act,
    pub used: Option<i64>,
    /// More words it is found by than its own, as a setting by its label.
    pub words: String,
    /// It still lacks a word, which Enter, a click and the suggestion add
    /// a space for, for the list to move on to that word, rather than run
    /// it, so that its `act` is never asked for.
    pub more: bool,
    /// Why it can't do what it says now, which crosses its row out and
    /// says so in place of `about`; Enter and a click then run nothing.
    pub barred: Option<String>,
}

impl Hint {
    /// One that still lacks a word.
    fn more(self) -> Self {
        Self { more: true, ..self }
    }
}

/// What the command line offers beyond its own commands, which the shell
/// hands over as the launcher opens, from the settings as they are then.
#[derive(Clone, Debug, Default)]
pub struct With {
    pub settings: Vec<Offer>,
    pub widgets: Vec<Widget>,
    /// The active profile, none without a settings file to keep profiles
    /// beside, and the others, which the command line switches to and
    /// deletes.
    pub active: Option<String>,
    pub profiles: Vec<String>,
    /// What a message's row says in place of its help, by its line, as the
    /// NZXT's modes say what they run now.
    pub abouts: Vec<(String, String)>,
    /// Why a message can't do what it says now, by its line, which crosses
    /// its row out, as the NZXT's modes while the game mode's wins.
    pub barred: Vec<(String, String)>,
}

fn hint(text: impl Into<String>, about: impl Into<String>, act: Act) -> Hint {
    Hint {
        text: text.into(),
        about: about.into(),
        act,
        used: None,
        words: String::new(),
        more: false,
        barred: None,
    }
}

fn set(path: &'static str, value: Value) -> Act {
    Act::Set(vec![(path, value)])
}

fn text(t: &str) -> Value {
    Value::Text(t.into())
}

/// Every command, for a bar down a side where `vertical`, with a scheme
/// command for each of `schemes`, and those of the profiles `with` has.
pub(super) fn commands(vertical: bool, schemes: &[&str], with: &With) -> Vec<Hint> {
    let mut all = vec![
        hint(
            "theme light",
            "The scheme's light side",
            set("theme.mode", text("light")),
        ),
        hint(
            "theme dark",
            "The scheme's dark side",
            set("theme.mode", text("dark")),
        ),
        hint(
            "theme auto",
            "Light or dark as the desktop prefers",
            set("theme.mode", text("auto")),
        ),
        hint("hud", "Show or hide the figures in the corner", Act::Hud),
        hint(
            "draw always",
            "Draw every surface again and again, or stop",
            Act::DrawAlways,
        ),
        hint(
            "cpu only",
            "Draw on the CPU alone, or start the GPU again",
            Act::CpuOnly,
        ),
        hint("settings", "Open the settings", Act::Settings),
        close_command(with),
        hint(
            "about",
            "Open the settings on About: the build, frames and memory",
            Act::About,
        ),
        hint(
            "brightness",
            "Set each monitor's brightness",
            Act::Brightness,
        ),
        youtube_command(),
        hint(
            "set",
            "Set a setting, as the settings window does",
            Act::Set(Vec::new()),
        )
        .more(),
        hint(
            "toggle",
            "Turn an on-or-off setting over",
            Act::Set(Vec::new()),
        )
        .more(),
        hint(
            "reset",
            "Drop what was set, for config.luau to decide again",
            Act::Unset(Vec::new()),
        )
        .more(),
        hint(
            "widget",
            "Put a widget on a part of the bar, or take it off",
            Act::Set(Vec::new()),
        )
        .more(),
        hint(
            "bar top",
            "The bar along the top",
            set("bar.orientation", text("horizontal")),
        ),
        hint(
            "bar left",
            "The bar down the left",
            set("bar.orientation", text("vertical")),
        ),
    ];
    // The launcher's position for the bar as it runs now. A bar down a side
    // has no room for the field along it.
    let (path, side) = if vertical {
        ("launcher.position.vertical", "on a bar down a side")
    } else {
        ("launcher.position.horizontal", "on a bar along the top")
    };
    if !vertical {
        all.push(hint(
            "launcher bar",
            format!("The launcher's field along the bar, {side}"),
            set(path, text("bar")),
        ));
    }
    all.push(hint(
        "launcher top",
        format!("The launcher drops from the top, {side}"),
        set(path, text("top")),
    ));
    all.push(hint(
        "launcher center",
        format!("The launcher floats in the middle, {side}"),
        set(path, text("center")),
    ));
    all.extend([0.0, 60.0, 120.0, 144.0].map(fps));
    all.extend([1.0, 1.25, 1.5].map(scale));
    all.extend(schemes.iter().map(|s| {
        hint(
            format!("scheme {s}"),
            "The colours of this scheme",
            set("theme.scheme", text(s)),
        )
    }));
    all.extend(profile_commands(with));
    // After the command line's own, since the rows keep the first of each
    // line, and a message of the same words, as hud, would otherwise take
    // its place.
    let by_line = |of: &[(String, String)], line: &str| {
        (of.iter())
            .find(|(l, _)| l == line)
            .map(|(_, said)| said.clone())
    };
    // The video's actions that take a word answer alone with an error, as
    // `video play` does without a link, which `youtube` offers it with.
    let alone: Vec<String> = (VideoAction::value_variants().iter())
        .filter(|a| a.takes_words())
        .map(|&a| video(a, None))
        .collect();
    let messages = (ipc::commands().iter()).filter(|(line, _)| !alone.contains(line));
    all.extend(messages.map(|(line, help)| {
        let about = by_line(&with.abouts, line).unwrap_or_else(|| help.clone());
        Hint {
            barred: by_line(&with.barred, line),
            ..hint(line.clone(), about, Act::Message(line.clone()))
        }
    }));
    all
}

/// The line of a message to the video, as `tonish msg` sends it.
fn video(action: VideoAction, link: Option<String>) -> String {
    let what = link.into_iter().collect();
    ipc::Message::Video { action, what }.line()
}

/// `youtube` alone, which opens the video's card with nothing new in it.
fn youtube_command() -> Hint {
    let open = video(VideoAction::Open, None);
    hint("youtube", "Open the video card", Act::Message(open))
}

/// The row after `youtube`, for `rest` typed after it: a link, one word
/// that goes on past `http://` or `https://`, or a file that exists, by
/// its full path or from `~`, which plays in the video's card; nothing for
/// other words. A relative path offers nothing, since tonish would read it
/// from whatever folder it was started in.
fn youtube(rest: &str) -> Vec<Hint> {
    let rest = rest.trim();
    if rest.is_empty() {
        return vec![youtube_command()];
    }
    let web = (["http://", "https://"].iter())
        .any(|s| rest.strip_prefix(s).is_some_and(|r| !r.is_empty()))
        && !rest.contains(char::is_whitespace);
    let link = if web {
        Some(rest.to_owned())
    } else {
        (crate::xdg::expand(rest))
            .filter(|p| p.is_absolute() && p.is_file())
            .and_then(|p| p.to_str().map(str::to_owned))
    };
    let Some(link) = link else {
        return Vec::new();
    };
    let act = Act::Message(video(VideoAction::Play, Some(link)));
    vec![hint(
        format!("youtube {rest}"),
        "Play this in the video card",
        act,
    )]
}

/// A switch to each profile but the active one, and the commands that
/// make, rename and delete one: none without profiles.
fn profile_commands(with: &With) -> Vec<Hint> {
    let Some(active) = &with.active else {
        return Vec::new();
    };
    let mut all: Vec<Hint> = (with.profiles.iter())
        .map(|p| {
            let about = format!("Switch to the profile {p}");
            let act = Act::Profile(profiles::Act::Switch(p.clone()));
            hint(format!("profile {p}"), about, act)
        })
        .collect();
    all.push(hint(
        "profile new",
        format!("A copy of {active}, switched to"),
        Act::Profile(profiles::Act::New),
    ));
    // Each lacks the name it acts on, and runs only with it.
    all.push(
        hint(
            "profile rename",
            format!("Give {active} another name"),
            Act::Set(Vec::new()),
        )
        .more(),
    );
    if !with.profiles.is_empty() {
        all.push(
            hint(
                "profile delete",
                "Delete a profile but the active one",
                Act::Set(Vec::new()),
            )
            .more(),
        );
    }
    all
}

/// `q`, which closes the settings window as vim's `:q` closes a window,
/// while `quit` ends tonish. It runs the message, so that the window closes
/// the same way from the terminal, and is crossed out as that message's
/// row is.
fn close_command(with: &With) -> Hint {
    let action = ipc::SettingsAction::Close;
    let close = ipc::Message::Settings { action }.line();
    let barred = (with.barred.iter()).find(|(line, _)| *line == close);
    Hint {
        barred: barred.map(|(_, why)| why.clone()),
        ..hint("q", "Close the settings window", Act::Message(close))
    }
}

fn fps(v: f32) -> Hint {
    let about = if v == 0.0 {
        "Every frame the monitor shows".into()
    } else {
        format!("At most {v} frames a second, everywhere")
    };
    hint(
        format!("fps {v}"),
        about,
        set("animation.max_fps", Value::Number(v)),
    )
}

fn scale(v: f32) -> Hint {
    hint(
        format!("scale {v}"),
        format!("Draw everything {v} times as large"),
        set("scale", Value::Number(v)),
    )
}

/// A number after fps or scale, as typed, within what the settings take.
fn parametric(q: &str) -> Option<Hint> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let [name, n] = words.as_slice() else {
        return None;
    };
    let v = n.parse::<f32>().ok()?;
    match *name {
        "fps" if (0.0..=1000.0).contains(&v) => Some(fps(v)),
        "scale" if (0.5..=3.0).contains(&v) => Some(scale(v)),
        _ => None,
    }
}

/// The rows for `typed`, what follows the `:`, best first and at most
/// `limit`, for a bar down a side where `vertical`: the commands, or after
/// a word that takes another, the next word's, as the settings after
/// `set`. Those of `used` come first, as they would run now.
pub(super) fn offer(
    typed: &str,
    limit: usize,
    used: &[Past],
    vertical: bool,
    with: &With,
) -> Vec<Hint> {
    let typed = spaced(typed);
    let schemes = crate::theme::schemes::all();
    let names: Vec<&str> = schemes.iter().map(|s| s.name.as_str()).collect();
    let top = commands(vertical, &names, with);
    let all = next_word(&typed, with).unwrap_or_else(|| {
        let mut all: Vec<Hint> = parametric(&typed.to_lowercase()).into_iter().collect();
        all.extend(top.iter().cloned());
        all
    });
    // A command used before as it would run now, which a number typed then,
    // a scheme since removed or a setting's range may no longer let it.
    let again = |line: &str| -> Option<Hint> {
        let line = line.trim();
        let found = next_word(line, with).unwrap_or_else(|| parametric(line).into_iter().collect());
        let runs = |h: &&Hint| h.text == line && !h.more;
        (found.iter().find(runs).cloned()).or_else(|| top.iter().find(runs).cloned())
    };
    hints(&typed, limit, used, &all, again)
}

/// `typed` with an `=` after the setting `set` sets read as a space, as
/// vim reads `:set ts=4`.
fn spaced(typed: &str) -> String {
    let Some(rest) = typed.trim_start().strip_prefix("set ") else {
        return typed.to_owned();
    };
    let rest = rest.trim_start();
    let setting = rest.split(char::is_whitespace).next().unwrap_or_default();
    match setting.split_once('=') {
        Some((path, value)) => format!("set {path} {value}{}", &rest[setting.len()..]),
        None => typed.to_owned(),
    }
}

/// The rows of the word being typed after a command that takes another,
/// or `None` where `typed` is still its first word.
fn next_word(typed: &str, with: &With) -> Option<Vec<Hint>> {
    let (verb, rest) = typed.trim_start().split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    let settings = with.settings.iter();
    let about = |o: &Offer| format!("{} · {} · {}", o.label, o.place, o.shown());
    let named = |verb: &str, o: &Offer, act: Act| Hint {
        words: o.label.to_owned(),
        ..hint(format!("{verb} {}", o.path), about(o), act)
    };
    Some(match verb {
        "set" => match rest.split_once(char::is_whitespace) {
            None => settings
                .map(|o| named(verb, o, Act::Set(Vec::new())).more())
                .collect(),
            Some((path, value)) => {
                let Some(o) = with.settings.iter().find(|o| o.path == path) else {
                    return Some(Vec::new());
                };
                let value = value.trim();
                // Found by the value typed too, so that the row a number out
                // of range gets, its value now and its range, stays listed.
                (o.values(value).into_iter())
                    .map(|e| Hint {
                        words: value.to_owned(),
                        ..hint(
                            format!("set {path} {}", e.text),
                            e.about,
                            set(o.path, e.value),
                        )
                    })
                    .collect()
            }
        },
        "toggle" => settings
            .filter(|o| o.switch())
            .map(|o| {
                let on = o.now == "on";
                named(verb, o, set(o.path, Value::Bool(!on)))
            })
            .collect(),
        "reset" => settings
            .filter(|o| o.set)
            .map(|o| named(verb, o, Act::Unset(o.paths.clone())))
            .collect(),
        "widget" => widget(rest, &with.widgets),
        "profile" => profile(rest, with),
        "youtube" => youtube(rest),
        _ => return None,
    })
}

/// The rows after `widget`, for `rest` typed after it: the widgets, by
/// their names, then the parts each is not on.
fn widget(rest: &str, widgets: &[Widget]) -> Vec<Hint> {
    let Some((name, _)) = rest.split_once(char::is_whitespace) else {
        return (widgets.iter())
            .map(|w| {
                let on = match w.part {
                    "off" => "Not on the bar".to_owned(),
                    part => format!("On the bar's {part} part"),
                };
                let about = format!("{} · {on}", w.title);
                let found = hint(format!("widget {}", w.name), about, Act::Set(Vec::new()));
                Hint {
                    words: w.title.to_owned(),
                    ..found.more()
                }
            })
            .collect();
    };
    let Some(w) = widgets.iter().find(|w| w.name == name) else {
        return Vec::new();
    };
    (PARTS.iter())
        .filter(|&&part| part != w.part)
        .map(|&part| {
            let about = match part {
                "off" => format!("Take the {} off the bar", w.title),
                part => format!("Put the {} at the end of the bar's {part} part", w.title),
            };
            let act = set(w.path, text(part));
            hint(format!("widget {} {part}", w.name), about, act)
        })
        .collect()
}

/// The rows after `profile`, for `rest` typed after it: the profiles to
/// switch to and the commands that manage them, or after `rename`, the
/// active profile's new name, and after `delete`, the profiles but the
/// active one.
fn profile(rest: &str, with: &With) -> Vec<Hint> {
    let Some(active) = &with.active else {
        return Vec::new();
    };
    if let Some(name) = rest.strip_prefix("rename ") {
        let name = name.trim();
        let taken = (with.profiles.iter()).any(|p| p.eq_ignore_ascii_case(name));
        if name.is_empty() || taken || profiles::check(name).is_err() {
            return Vec::new();
        }
        let act = profiles::Act::Rename {
            from: active.clone(),
            to: name.to_owned(),
        };
        let about = format!("Rename {active} to {name}");
        return vec![hint(
            format!("profile rename {name}"),
            about,
            Act::Profile(act),
        )];
    }
    if rest.starts_with("delete ") {
        return (with.profiles.iter())
            .map(|p| {
                let act = Act::Profile(profiles::Act::Delete(p.clone()));
                hint(
                    format!("profile delete {p}"),
                    format!("Delete the profile {p}"),
                    act,
                )
            })
            .collect();
    }
    profile_commands(with)
}

/// The commands of `all` that match `typed`, best first: what is typed as
/// it runs, as a number after fps, or as a word that takes another, as
/// `set`, which Enter then completes, so that `settings` doesn't open the
/// window over it; then those of `used`, newest first, as
/// `again` has them run now, then those that start with it, then those
/// with a word starting with each of its words, as "sch cat" is "scheme
/// Catppuccin", where a word is also a part of one between dots,
/// underscores and dashes, so that "thick" finds `bar.thickness` and
/// "saver" finds `powermode power-saver`. All of them, the used first, for
/// nothing typed.
pub(super) fn hints(
    typed: &str,
    limit: usize,
    used: &[Past],
    all: &[Hint],
    again: impl Fn(&str) -> Option<Hint>,
) -> Vec<Hint> {
    let q = typed.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let starts = |text: &str| text.to_lowercase().starts_with(&q);
    let worded = |text: &str, more: &str| {
        let t = format!("{text} {more}").to_lowercase();
        let tw: Vec<&str> = (t.split_whitespace())
            .flat_map(|w| std::iter::once(w).chain(w.split(['.', '_', '-'])))
            .collect();
        words.iter().all(|w| tw.iter().any(|x| x.starts_with(w)))
    };
    let mut out: Vec<Hint> = (all.iter())
        .filter(|h| !q.is_empty() && h.text.to_lowercase() == q)
        .cloned()
        .collect();
    for p in used.iter().rev() {
        if !starts(&p.command) && !worded(&p.command, "") {
            continue;
        }
        if let Some(mut h) = again(&p.command) {
            h.used = Some(p.at);
            out.push(h);
        }
    }
    out.extend(all.iter().filter(|h| starts(&h.text)).cloned());
    out.extend(
        (all.iter())
            .filter(|h| !starts(&h.text) && worded(&h.text, &h.words))
            .cloned(),
    );
    let mut seen = HashSet::new();
    out.retain(|h| seen.insert(h.text.clone()));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Changes;
    use crate::config::Config;

    fn texts(hints: &[Hint]) -> Vec<&str> {
        hints.iter().map(|h| h.text.as_str()).collect()
    }

    fn used(commands: &[&str]) -> Vec<Past> {
        (commands.iter().enumerate())
            .map(|(i, c)| Past {
                command: (*c).into(),
                at: 100 + i as i64,
                terminal: false,
            })
            .collect()
    }

    /// What the shell hands over with `config`, nothing set from the window
    /// or the command line, and the profiles `others` beside the active
    /// one, Default.
    fn with(config: &Config, others: &[&str]) -> With {
        With {
            settings: crate::settings::offer(config, &Changes::default()),
            widgets: crate::settings::widgets(config),
            active: Some("Default".into()),
            profiles: others.iter().map(|p| (*p).to_owned()).collect(),
            ..With::default()
        }
    }

    fn shipped() -> With {
        with(&Config::default(), &[])
    }

    /// The rows for `typed`, as many as there are, on a bar along the top.
    fn found(typed: &str, with: &With) -> Vec<Hint> {
        offer(typed, 100, &[], false, with)
    }

    /// A word is also a part of one between underscores, as of an action's
    /// name.
    #[test]
    fn a_word_typed_finds_the_commands_that_start_with_it_then_those_with_such_a_word() {
        let all = commands(false, &["Catppuccin", "Nord"], &With::default());
        let found = hints("the", 20, &[], &all, |_| None);
        assert_eq!(
            texts(&found),
            [
                "theme light",
                "theme dark",
                "theme auto",
                "power sleep_then_hibernate"
            ]
        );
        let found = hints("sch cat", 20, &[], &all, |_| None);
        assert_eq!(texts(&found), ["scheme Catppuccin"]);
        let found = hints("top", 20, &[], &all, |_| None);
        assert_eq!(texts(&found), ["bar top", "launcher top"]);
    }

    #[test]
    fn those_used_before_come_first_newest_first_with_when() {
        let before = used(&["hud", "theme dark", "gone away"]);
        let found = offer("", 4, &before, false, &With::default());
        assert_eq!(
            texts(&found),
            ["theme dark", "hud", "theme light", "theme auto"]
        );
        assert_eq!(found[0].used, Some(101));
        assert_eq!(found[2].used, None);
    }

    #[test]
    fn a_number_after_fps_or_scale_is_a_command_of_its_own() {
        let none = With::default();
        let found = offer("fps 75", 5, &[], false, &none);
        assert_eq!(found[0].text, "fps 75");
        assert_eq!(
            found[0].act,
            Act::Set(vec![("animation.max_fps", Value::Number(75.0))])
        );
        assert_eq!(offer("scale 9", 5, &[], false, &none).len(), 0);
        let again = offer("fps", 5, &used(&["fps 75"]), false, &none);
        assert_eq!(again[0].text, "fps 75");
        assert_eq!(again[0].used, Some(100));
    }

    /// Before the messages to the brightness, which open its panel on the
    /// focused monitor rather than the launcher's.
    #[test]
    fn brightness_is_a_command_that_opens_its_panel() {
        let found = found("bri", &With::default());
        assert_eq!(found[0].text, "brightness");
        assert_eq!(found[0].act, Act::Brightness);
    }

    /// As vim's `:q` closes a window: by the message `tonish msg settings
    /// close` sends, and crossed out with that message's row, for the
    /// reason the shell gives.
    #[test]
    fn q_closes_the_settings_window() {
        let found = found("q", &With::default());
        assert_eq!(found[0].text, "q");
        assert_eq!(found[0].act, Act::Message("settings close".into()));
        assert_eq!(found[0].barred, None);
        let why = "The settings window isn't open";
        let with = With {
            barred: vec![("settings close".into(), why.into())],
            ..With::default()
        };
        let all = offer("", usize::MAX, &[], false, &with);
        let crossed: Vec<&str> = (all.iter())
            .filter(|h| h.barred.as_deref() == Some(why))
            .map(|h| h.text.as_str())
            .collect();
        assert_eq!(crossed, ["q", "settings close"]);
    }

    /// Typed alone, the first row, before `quit`, which ends tonish, though
    /// `quit` was used since.
    #[test]
    fn q_comes_before_quit() {
        let none = With::default();
        let rows = found_texts("q", &none);
        assert_eq!(rows[0], "q");
        assert!(rows.iter().any(|r| r == "quit"), "{rows:?}");
        let again = offer("q", 100, &used(&["quit"]), false, &none);
        assert_eq!(texts(&again)[..2], ["q", "quit"]);
    }

    #[test]
    fn a_bar_down_a_side_offers_no_field_on_the_bar() {
        let none = With::default();
        let side = commands(true, &[], &none);
        assert!(!texts(&side).contains(&"launcher bar"));
        let top = side.iter().find(|h| h.text == "launcher top").unwrap();
        assert_eq!(
            top.act,
            Act::Set(vec![("launcher.position.vertical", text("top"))])
        );
        assert!(texts(&commands(false, &[], &none)).contains(&"launcher bar"));
    }

    // ── Messages ─────────────────────────────────────────────────────────────

    /// By a word of each, as the commands are, and run as `tonish msg`
    /// sends them, but where the command line has a command of the same
    /// words, which stays.
    #[test]
    fn a_message_s_words_find_it() {
        let none = With::default();
        let found = found("clock tog", &none);
        assert_eq!(found[0].text, "clock toggle");
        assert_eq!(found[0].act, Act::Message("clock toggle".into()));
        let dnd = found_texts("notif dnd", &none);
        assert_eq!(
            dnd,
            [
                "notifications dnd",
                "notifications dnd-on",
                "notifications dnd-off"
            ]
        );
        let hud = self::found("hud", &none);
        assert_eq!(texts(&hud), ["hud"]);
        assert_eq!(hud[0].act, Act::Hud);
    }

    fn found_texts(typed: &str, with: &With) -> Vec<String> {
        found(typed, with).into_iter().map(|h| h.text).collect()
    }

    /// As a part between dots or underscores is, so that a mode's last
    /// word finds it.
    #[test]
    fn a_word_after_a_dash_finds_its_command() {
        let none = With::default();
        assert_eq!(
            found_texts("powermode saver", &none),
            ["powermode power-saver"]
        );
        assert_eq!(found_texts("notif on", &none), ["notifications dnd-on"]);
    }

    /// After the panel's actions, as the power mode's own messages list
    /// theirs, each a message that `tonish msg` sends as it is.
    #[test]
    fn the_nzxt_offers_its_modes() {
        let found = found("nzxt ", &With::default());
        assert_eq!(
            texts(&found),
            [
                "nzxt open",
                "nzxt close",
                "nzxt toggle",
                "nzxt next",
                "nzxt quiet",
                "nzxt normal",
                "nzxt full"
            ]
        );
        assert_eq!(found[4].act, Act::Message("nzxt quiet".into()));
    }

    /// In place of its help, while every other row keeps its own.
    #[test]
    fn a_message_s_row_says_what_the_shell_hands_over_for_it() {
        let said = "Normal: pump 76% · fan 64% at 43 °C";
        let with = With {
            abouts: vec![("nzxt normal".into(), said.into())],
            ..With::default()
        };
        let found = found("nzxt ", &with);
        let about = |line: &str| {
            let row = found.iter().find(|h| h.text == line).unwrap();
            row.about.clone()
        };
        assert_eq!(about("nzxt normal"), said);
        let help = |line: &str| {
            (crate::ipc::commands().iter()).find_map(|(l, a)| (l == line).then(|| a.clone()))
        };
        assert_eq!(about("nzxt full"), help("nzxt full").unwrap());
        assert_eq!(about("nzxt toggle"), help("nzxt toggle").unwrap());
    }

    /// The row found by its words, and the one used before, which comes
    /// first; the others not.
    #[test]
    fn a_command_that_can_t_run_is_crossed_out_with_why() {
        let why = "Hyprland isn't running";
        let with = With {
            barred: vec![("layout".into(), why.into())],
            ..With::default()
        };
        let found = found("layout", &with);
        assert_eq!(found[0].text, "layout");
        assert_eq!(found[0].barred.as_deref(), Some(why));
        let all = offer("", usize::MAX, &[], false, &with);
        let crossed: Vec<&str> = (all.iter())
            .filter(|h| h.barred.is_some())
            .map(|h| h.text.as_str())
            .collect();
        assert_eq!(crossed, ["layout"]);
        let again = offer("lay", 100, &used(&["layout"]), false, &with);
        assert_eq!(
            (again[0].text.as_str(), again[0].used),
            ("layout", Some(100))
        );
        assert_eq!(again[0].barred.as_deref(), Some(why));
        let none = self::found("layout", &With::default());
        assert_eq!(none[0].barred, None);
    }

    // ── Settings ─────────────────────────────────────────────────────────────

    /// Each a row that still lacks its value, which says what the setting
    /// is, where the window has it, and its value now.
    #[test]
    fn after_set_the_list_holds_the_settings_that_match() {
        let found = found("set bar.thi", &shipped());
        assert_eq!(texts(&found), ["set bar.thickness"]);
        assert!(found[0].more);
        assert_eq!(
            found[0].about,
            "Thickness · Bar › Size & Position › Placement · 44 px"
        );
        let with = shipped();
        let all = offer("set ", 1000, &[], false, &with);
        assert_eq!(all.len(), with.settings.len());
        assert!(all.iter().all(|h| h.text.starts_with("set ") && h.more));
    }

    /// One word, since the next is the value.
    #[test]
    fn a_setting_is_found_by_a_word_of_its_name_or_its_label() {
        let with = shipped();
        let finds = |typed: &str, path: &str| found_texts(typed, &with).contains(&path.into());
        assert!(finds("set thick", "set bar.thickness"));
        assert!(finds("set fps", "set animation.max_fps"));
        assert!(finds("set used", "set launcher.apps.frequent"));
        assert!(!finds("set used", "set bar.thickness"));
    }

    /// Its options, as the settings file writes them, narrowed by what is
    /// typed; and for a number, what is typed, with its value now before
    /// anything is.
    #[test]
    fn after_a_setting_the_list_holds_its_values() {
        let with = shipped();
        assert_eq!(
            found_texts("set hover.style ", &with),
            [
                "set hover.style drop",
                "set hover.style underlined",
                "set hover.style outlined"
            ]
        );
        let outlined = found("set hover.style out", &with);
        assert_eq!(texts(&outlined), ["set hover.style outlined"]);
        assert_eq!(
            outlined[0].act,
            Act::Set(vec![("hover.style", text("outlined"))])
        );
        let switch = found("set sound.indicator ", &with);
        assert_eq!(
            texts(&switch),
            ["set sound.indicator on", "set sound.indicator off"]
        );
        assert_eq!(switch[0].about, "Now");
        let now = found("set bar.radius ", &with);
        assert_eq!(texts(&now), ["set bar.radius 0"]);
        assert!(
            now[0].about.starts_with("Now · From 0 to"),
            "{}",
            now[0].about
        );
        let thirty = found("set bar.thickness 30", &with);
        assert_eq!(texts(&thirty), ["set bar.thickness 30"]);
        assert_eq!(
            thirty[0].act,
            Act::Set(vec![("bar.thickness", Value::Number(30.0))])
        );
    }

    /// Nor anything for a setting that is none, so that Enter does nothing.
    #[test]
    fn a_number_out_of_its_range_offers_the_value_now_and_the_range() {
        let with = shipped();
        assert_eq!(
            found_texts("set bar.thickness 30", &with),
            ["set bar.thickness 30"]
        );
        // Below, past and on the way into the range, as the 3 of a 30.
        for typed in ["9", "65", "3", "thick"] {
            let found = found(&format!("set bar.thickness {typed}"), &with);
            assert_eq!(texts(&found), ["set bar.thickness 44"], "{typed}");
            assert_eq!(found[0].about, "Now · From 10 to 64 px", "{typed}");
        }
        assert!(found("set bar.thicknes 30", &with).is_empty());
    }

    /// So that `:set` and Enter go on to the settings rather than open the
    /// window, as `settings`, which starts with it, would.
    #[test]
    fn a_command_typed_whole_comes_first_though_it_takes_another_word() {
        let with = shipped();
        let found = found("set", &with);
        assert_eq!((found[0].text.as_str(), found[0].more), ("set", true));
        assert_eq!(found[1].text, "settings");
    }

    #[test]
    fn an_equals_sign_reads_as_a_space() {
        let with = shipped();
        let found = found("set bar.thickness=30", &with);
        assert_eq!(texts(&found), ["set bar.thickness 30"]);
        assert_eq!(
            found_texts("set hover.style=out", &with),
            ["set hover.style outlined"]
        );
    }

    /// Only an on-or-off setting, to the side it is not on.
    #[test]
    fn toggle_turns_an_on_or_off_setting_over() {
        let mut config = Config::default();
        let toggle = |config: &Config| found("toggle sound.ind", &with(config, &[]));
        let on = toggle(&config);
        // The levels' switches begin with the same words, and come after it.
        assert_eq!(texts(&on)[0], "toggle sound.indicator");
        assert!(texts(&on).contains(&"toggle sound.indicator_brightness"));
        assert!(!on[0].more);
        assert_eq!(
            on[0].act,
            Act::Set(vec![("sound.indicator", Value::Bool(false))])
        );
        config.sound.indicator = false;
        let off = toggle(&config);
        assert_eq!(
            off[0].act,
            Act::Set(vec![("sound.indicator", Value::Bool(true))])
        );
        assert!(found("toggle bar.thick", &shipped()).is_empty());
    }

    /// Those the window or the command line set, each with every setting
    /// its row sets, as a preset's springs, which a spring's own row drops
    /// alone.
    #[test]
    fn reset_offers_what_was_set() {
        let config = Config::default();
        let mut changes = Changes::default();
        changes.set("bar.thickness", Value::Number(30.0));
        changes.set("animation.wobble.amount", Value::Number(2.0));
        let with = With {
            settings: crate::settings::offer(&config, &changes),
            ..With::default()
        };
        let found = found("reset ", &with);
        assert_eq!(
            texts(&found),
            [
                "reset animation",
                "reset animation.wobble",
                "reset animation.wobble.amount",
                "reset bar.thickness"
            ]
        );
        assert_eq!(found[3].act, Act::Unset(vec!["bar.thickness"]));
        let Act::Unset(springs) = &found[0].act else {
            panic!("{:?}", found[0].act);
        };
        assert!(springs.len() > 1 && springs.contains(&"animation.wobble.amount"));
        assert_eq!(found[2].act, Act::Unset(vec!["animation.wobble.amount"]));
    }

    // ── The bar and the profiles ─────────────────────────────────────────────

    /// The clock, on the bar's right as shipped, by its name and its title.
    #[test]
    fn a_widget_is_offered_the_parts_it_is_not_on() {
        let with = shipped();
        let clock = found("widget clo", &with);
        assert_eq!(clock[0].text, "widget clock");
        assert!(clock[0].more);
        assert_eq!(clock[0].about, "Clock · On the bar's right part");
        assert!(found_texts("widget disks", &with).contains(&"widget disks".into()));
        let parts = found("widget clock ", &with);
        assert_eq!(
            texts(&parts),
            [
                "widget clock off",
                "widget clock left",
                "widget clock center"
            ]
        );
        assert_eq!(parts[1].act, Act::Set(vec![("clock.~place", text("left"))]));
        assert!(found("widget nothing ", &with).is_empty());
    }

    #[test]
    fn youtube_alone_opens_the_video_card() {
        let none = With::default();
        let open = Act::Message("video open".into());
        let alone = found("youtube", &none);
        assert_eq!((alone[0].text.as_str(), &alone[0].act), ("youtube", &open));
        let spaced = found("youtube  ", &none);
        assert_eq!(texts(&spaced), ["youtube"]);
        assert_eq!(spaced[0].act, open);
    }

    /// A file by its full path, which the message names as it is, as tonish
    /// reads it from no folder of the terminal's.
    #[test]
    fn a_link_after_youtube_offers_to_play_it() {
        let none = With::default();
        let link = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42";
        let web = found(&format!("youtube {link}"), &none);
        assert_eq!(texts(&web), [format!("youtube {link}")]);
        assert_eq!(web[0].act, Act::Message(format!("video play {link}")));
        let plain = found_texts("youtube http://example.com/a.webm", &none);
        assert_eq!(plain, ["youtube http://example.com/a.webm"]);
        let folder = crate::testing::Folder::new("youtube-file");
        let file = folder.path().join("clip.mkv");
        std::fs::write(&file, b"").unwrap();
        let file = file.to_str().unwrap();
        let local = found(&format!("youtube {file}"), &none);
        assert_eq!(local[0].act, Act::Message(format!("video play {file}")));
    }

    #[test]
    fn words_after_youtube_that_are_no_link_offer_nothing() {
        let none = With::default();
        let folder = crate::testing::Folder::new("youtube-words");
        let missing = folder.path().join("gone.mkv");
        for typed in [
            "youtube cats playing piano".to_owned(),
            "youtube https://".into(),
            "youtube https://example.com/a b".into(),
            "youtube ftp://example.com/a.webm".into(),
            "youtube clip.mkv".into(),
            format!("youtube {}", missing.display()),
            format!("youtube {}", folder.path().display()),
        ] {
            assert!(found(&typed, &none).is_empty(), "{typed}");
        }
    }

    /// Which answers with an error, as it plays a link: `youtube` offers it
    /// with one. Nor are the others that need a word after them, the
    /// seconds, the volume or the speed. The video's other messages stay.
    #[test]
    fn video_play_is_not_offered_without_a_link() {
        let all = found_texts("video", &With::default());
        for line in ["video play", "video seek", "video volume", "video speed"] {
            assert!(!all.iter().any(|t| t == line), "{line} in {all:?}");
        }
        for line in ["video open", "video pause", "video stop"] {
            assert!(all.iter().any(|t| t == line), "{line} in {all:?}");
        }
    }

    /// And a new one, and the active one renamed to a name no other has.
    #[test]
    fn the_profiles_but_the_active_one_can_be_deleted() {
        let two = with(&Config::default(), &["Home", "Work"]);
        let delete = found("profile delete ", &two);
        assert_eq!(
            texts(&delete),
            ["profile delete Home", "profile delete Work"]
        );
        assert_eq!(
            delete[0].act,
            Act::Profile(profiles::Act::Delete("Home".into()))
        );
        let alone = found_texts("profile ", &shipped());
        assert_eq!(alone, ["profile new", "profile rename"]);
        let rename = found("profile rename Play", &two);
        assert_eq!(
            rename[0].act,
            Act::Profile(profiles::Act::Rename {
                from: "Default".into(),
                to: "Play".into()
            })
        );
        assert!(found("profile rename work", &two).is_empty());
        let none = With::default();
        assert!(
            !found_texts("profile", &none)
                .iter()
                .any(|t| t.starts_with("profile"))
        );
    }
}
