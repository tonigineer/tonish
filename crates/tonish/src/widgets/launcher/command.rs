//! The command line after `:`, which controls the shell: the commands it
//! offers, and finding them by what is typed.

use std::collections::HashSet;

use super::history::Past;
use crate::changes::Value;

/// What the command line asks of the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Sets settings, as the settings' window does.
    Set(Vec<(&'static str, Value)>),
    Hud,
    DrawAlways,
    CpuOnly,
    Settings,
    About,
    /// Opens the brightness's panel.
    Brightness,
    /// Switches to the profile of this name.
    Profile(String),
}

/// A command the command line offers, with what it does, and when it was
/// used last, if it is one used before.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hint {
    pub text: String,
    pub about: String,
    pub act: Act,
    pub used: Option<i64>,
}

fn hint(text: impl Into<String>, about: impl Into<String>, act: Act) -> Hint {
    Hint {
        text: text.into(),
        about: about.into(),
        act,
        used: None,
    }
}

fn set(path: &'static str, value: Value) -> Act {
    Act::Set(vec![(path, value)])
}

fn text(t: &str) -> Value {
    Value::Text(t.into())
}

/// Every command, for a bar down a side where `vertical`, with a scheme
/// command for each of `schemes`, and one for each of `profiles` to switch
/// to.
pub(super) fn commands(vertical: bool, schemes: &[&str], profiles: &[String]) -> Vec<Hint> {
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
    all.extend(profiles.iter().map(|p| {
        hint(
            format!("profile {p}"),
            format!("Switch to the profile {p}"),
            Act::Profile(p.clone()),
        )
    }));
    all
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

/// The commands of `all` that match `typed`, best first: a number after
/// fps or scale as it is, then those used before, newest first, then those
/// that start with it, then those with a word starting with each of its
/// words, as "sch cat" is "scheme Catppuccin". All of them, the used first,
/// for nothing typed.
pub(super) fn hints(typed: &str, limit: usize, used: &[Past], all: &[Hint]) -> Vec<Hint> {
    let q = typed.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let starts = |text: &str| text.to_lowercase().starts_with(&q);
    let worded = |text: &str| {
        let t = text.to_lowercase();
        let tw: Vec<&str> = t.split_whitespace().collect();
        words.iter().all(|w| tw.iter().any(|x| x.starts_with(w)))
    };
    let mut out: Vec<Hint> = parametric(&q).into_iter().collect();
    for p in used.iter().rev() {
        if !starts(&p.command) && !worded(&p.command) {
            continue;
        }
        // A command used before as it is now, which a number typed then
        // or a scheme since removed may no longer be.
        let now =
            (parametric(&p.command)).or_else(|| all.iter().find(|h| h.text == p.command).cloned());
        if let Some(mut h) = now {
            h.used = Some(p.at);
            out.push(h);
        }
    }
    out.extend(all.iter().filter(|h| starts(&h.text)).cloned());
    out.extend(
        (all.iter())
            .filter(|h| !starts(&h.text) && worded(&h.text))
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

    #[test]
    fn a_word_typed_finds_the_commands_that_start_with_it_then_those_with_such_a_word() {
        let all = commands(false, &["Catppuccin", "Nord"], &[]);
        let found = hints("the", 20, &[], &all);
        assert_eq!(texts(&found), ["theme light", "theme dark", "theme auto"]);
        let found = hints("sch cat", 20, &[], &all);
        assert_eq!(texts(&found), ["scheme Catppuccin"]);
        let found = hints("top", 20, &[], &all);
        assert_eq!(texts(&found), ["bar top", "launcher top"]);
    }

    #[test]
    fn those_used_before_come_first_newest_first_with_when() {
        let all = commands(false, &[], &[]);
        let before = used(&["hud", "theme dark", "gone away"]);
        let found = hints("", 4, &before, &all);
        assert_eq!(
            texts(&found),
            ["theme dark", "hud", "theme light", "theme auto"]
        );
        assert_eq!(found[0].used, Some(101));
        assert_eq!(found[2].used, None);
    }

    #[test]
    fn a_number_after_fps_or_scale_is_a_command_of_its_own() {
        let all = commands(false, &[], &[]);
        let found = hints("fps 75", 5, &[], &all);
        assert_eq!(found[0].text, "fps 75");
        assert_eq!(
            found[0].act,
            Act::Set(vec![("animation.max_fps", Value::Number(75.0))])
        );
        assert_eq!(hints("scale 9", 5, &[], &all).len(), 0);
        let again = hints("fps", 5, &used(&["fps 75"]), &all);
        assert_eq!(again[0].text, "fps 75");
        assert_eq!(again[0].used, Some(100));
    }

    #[test]
    fn brightness_is_a_command_that_opens_its_panel() {
        let all = commands(false, &[], &[]);
        let found = hints("bri", 5, &[], &all);
        assert_eq!(texts(&found), ["brightness"]);
        assert_eq!(found[0].act, Act::Brightness);
    }

    #[test]
    fn a_bar_down_a_side_offers_no_field_on_the_bar() {
        let side = commands(true, &[], &[]);
        assert!(!texts(&side).contains(&"launcher bar"));
        let top = side.iter().find(|h| h.text == "launcher top").unwrap();
        assert_eq!(
            top.act,
            Act::Set(vec![("launcher.position.vertical", text("top"))])
        );
        assert!(texts(&commands(false, &[], &[])).contains(&"launcher bar"));
    }
}
