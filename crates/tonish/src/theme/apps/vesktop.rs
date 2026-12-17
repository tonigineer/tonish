//! Vesktop: its colours and tonish's font in the theme
//! `themes/tonish.theme.css`, which sets Discord's own custom properties
//! and which Vencord's `enabledThemes` lists first. A running Vesktop
//! takes every change at once, as Vencord watches its themes' folder and
//! reloads them all when a file in it changes (`watch(THEMES_DIR, …)` in
//! Vencord's `src/main/ipcMain.ts`).
//!
//! The theme is enabled, and disabled again once Vesktop is switched off,
//! only while no Vesktop runs: Vencord reads its settings as it starts,
//! keeps them in memory, and writes them all at its next change of them, so
//! that an edit made while it runs would be lost, and wouldn't show before
//! a restart anyway.

use std::ops::Range;

use serde_json::Value;
use tracing::info;

use super::{Put, Target};

pub(super) const APP: Target = Target {
    name: "vesktop",
    on: |a| a.vesktop,
    folders: &["vesktop"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/vesktop/tonish.theme.css");

/// As `enabledThemes` names it, from Vencord's themes' folder.
const THEME: &str = "tonish.theme.css";

/// The themes Noctalia's Discord template writes, which style the parts
/// tonish's does and would fight it, and which nothing keeps in step with
/// the scheme once tonish colours Vesktop in Noctalia's place.
const NOCTALIA: [&str; 3] = [
    "noctalia.theme.css",
    "noctalia-material.theme.css",
    "discord-system24.css",
];

fn put(p: &mut Put) {
    put_with(p, running);
}

/// As [`put`], with `running` for whether a Vesktop runs, which is asked
/// only where the settings need the edit.
fn put_with(p: &mut Put, running: impl FnOnce() -> bool) {
    if !p.file(&p.path("vesktop/themes/tonish.theme.css"), TEMPLATE) {
        return;
    }
    p.edit(&p.path("vesktop/settings/settings.json"), |text| {
        // A missing one is left so: Vesktop makes it on its first start.
        let Some(text) = text else {
            return Ok(None);
        };
        let Some(text) = enable(text)? else {
            return Ok(None);
        };
        if running() {
            info!("Vesktop runs, so its themes are left until it has closed");
            return Ok(None);
        }
        Ok(Some(text))
    });
}

fn take_back(p: &mut Put) {
    take_back_with(p, running);
}

/// As [`take_back`], with `running` for whether a Vesktop runs, which is
/// asked only where the settings need the edit. The theme's file stays
/// while the list still names it.
fn take_back_with(p: &mut Put, running: impl FnOnce() -> bool) {
    let mut waits = false;
    let out = p.take_out(&p.path("vesktop/settings/settings.json"), |text| {
        let Some(text) = text else {
            return Ok(None);
        };
        let Some(text) = disable(text)? else {
            return Ok(None);
        };
        if running() {
            info!("Vesktop runs, so its themes are left until it has closed");
            waits = true;
            return Ok(None);
        }
        Ok(Some(text))
    });
    if out && !waits {
        p.remove(&p.path("vesktop/themes/tonish.theme.css"));
    }
}

/// Vencord's settings with tonish's theme first in `enabledThemes`, and
/// Noctalia's left out, every other theme kept in its order; none where
/// they are so already. Only the list is written again, in the file's own
/// indentation, so that the rest stays as it was to the byte. Settings that
/// don't parse, or have no such list, are refused.
fn enable(text: &str) -> Result<Option<String>, String> {
    let settings: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(Value::Array(themes)) = settings.get("enabledThemes") else {
        return Err("it has no enabledThemes list".into());
    };
    let kept = (themes.iter()).filter(|t| {
        t.as_str()
            .is_none_or(|t| t != THEME && !NOCTALIA.contains(&t))
    });
    let wanted: Vec<Value> = std::iter::once(Value::from(THEME))
        .chain(kept.cloned())
        .collect();
    if &wanted == themes {
        return Ok(None);
    }
    relisted(text, &wanted).map(Some)
}

/// Vencord's settings without tonish's theme in `enabledThemes`, every
/// other theme kept in its order, written as [`enable`] writes the list;
/// none where it isn't there. Settings that hold its name but don't parse
/// are refused, as tonish can't tell whether they list it.
fn disable(text: &str) -> Result<Option<String>, String> {
    // Settings that don't name it hold nothing of tonish's, so those that
    // don't parse are no error, which every job would warn of while Vesktop
    // is switched off.
    if !text.contains(THEME) {
        return Ok(None);
    }
    let settings: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(Value::Array(themes)) = settings.get("enabledThemes") else {
        return Ok(None);
    };
    let tonish_s = |t: &Value| t.as_str() == Some(THEME);
    if !themes.iter().any(tonish_s) {
        return Ok(None);
    }
    let wanted: Vec<Value> = (themes.iter()).filter(|t| !tonish_s(t)).cloned().collect();
    relisted(text, &wanted).map(Some)
}

/// Vencord's settings `text` with `themes` as its `enabledThemes`, only the
/// list written again, in the file's own indentation, so that the rest
/// stays as it was to the byte.
fn relisted(text: &str, themes: &[Value]) -> Result<String, String> {
    let at = value_of(text, "enabledThemes")
        .ok_or("its enabledThemes is written in a way tonish can't find")?;
    let list = list(themes, indent(text, at.start));
    Ok(format!("{}{list}{}", &text[..at.start], &text[at.end..]))
}

/// The indentation of the line that holds offset `at` of `text`, where
/// only spaces come before it there; none where the line holds more, as in
/// JSON on one line, or nothing, as Vencord, which indents every key,
/// never writes it.
fn indent(text: &str, at: usize) -> Option<&str> {
    let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let key = text[line..at].find('"').map_or(at, |k| line + k);
    let before = &text[line..key];
    (!before.is_empty() && before.trim().is_empty()).then_some(before)
}

/// `themes` as a JSON list, one to a line set in one step further than
/// `indent`, the indentation of the key, as JSON.stringify writes it, or on
/// one line where the key has none, or the list is empty.
fn list(themes: &[Value], indent: Option<&str>) -> String {
    let each = themes.iter().map(Value::to_string);
    match indent {
        Some(indent) if !themes.is_empty() => {
            let items: Vec<String> = each.map(|t| format!("{indent}{indent}{t}")).collect();
            format!("[\n{}\n{indent}]", items.join(",\n"))
        }
        _ => format!("[{}]", each.collect::<Vec<_>>().join(",")),
    }
}

/// Where the value of `key`, a key of the object `text` holds, is in
/// `text`; none where `text` isn't such an object, or the object has no
/// such key written without escapes.
fn value_of(text: &str, key: &str) -> Option<Range<usize>> {
    let b = text.as_bytes();
    let mut i = space(b, 0);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    loop {
        i = space(b, i);
        if b.get(i) != Some(&b'"') {
            return None;
        }
        let name_end = string_end(b, i)?;
        let name = &text[i + 1..name_end - 1];
        i = space(b, name_end);
        if b.get(i) != Some(&b':') {
            return None;
        }
        let start = space(b, i + 1);
        let end = value_end(b, start)?;
        if name == key {
            return Some(start..end);
        }
        i = space(b, end);
        if b.get(i) != Some(&b',') {
            return None;
        }
        i += 1;
    }
}

/// The first offset at or after `i` that isn't JSON's white space.
fn space(b: &[u8], mut i: usize) -> usize {
    while b
        .get(i)
        .is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r'))
    {
        i += 1;
    }
    i
}

/// The offset after the string that opens at `i`.
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match b.get(j)? {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
}

/// The offset after the value that starts at `i`.
fn value_end(b: &[u8], i: usize) -> Option<usize> {
    match b.get(i)? {
        b'"' => string_end(b, i),
        b'[' | b'{' => {
            let mut depth = 0usize;
            let mut j = i;
            loop {
                match b.get(j)? {
                    b'"' => {
                        j = string_end(b, j)?;
                        continue;
                    }
                    b'[' | b'{' => depth += 1,
                    b']' | b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        _ => {
            let mut j = i;
            while b
                .get(j)
                .is_some_and(|c| !matches!(c, b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r'))
            {
                j += 1;
            }
            Some(j)
        }
    }
}

fn running() -> bool {
    super::runs("vesktop")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    /// Vencord's settings as Vesktop 1.7.2 writes them, four spaces in,
    /// with Noctalia's theme and the user's own after it.
    const SETTINGS: &str = r#"{
    "autoUpdate": true,
    "useQuickCss": true,
    "enabledThemes": [
        "noctalia.theme.css",
        "vesktop-overrides.css"
    ],
    "plugins": {
        "BadgeAPI": {
            "enabled": true
        }
    }
}"#;

    /// A config home with Vencord's settings holding `text`, or none.
    fn home(name: &str, text: Option<&str>) -> Folder {
        let home = Folder::new(name);
        fs::create_dir_all(home.path().join("vesktop/settings")).unwrap();
        if let Some(text) = text {
            fs::write(home.path().join("vesktop/settings/settings.json"), text).unwrap();
        }
        home
    }

    /// `put_with` into `home` in tonish's font `family`, with a Vesktop
    /// running where `runs`, and whether it wrote the theme and enabled it.
    fn put_in(home: &Folder, family: &str, runs: impl FnOnce() -> bool) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("vesktop", home.path(), &colours, family);
        put_with(&mut p, runs);
        (p.wrote, p.edited)
    }

    fn settings(home: &Folder) -> String {
        fs::read_to_string(home.path().join("vesktop/settings/settings.json")).unwrap()
    }

    fn themes(text: &str) -> Vec<String> {
        let settings: Value = serde_json::from_str(text).unwrap();
        serde_json::from_value(settings["enabledThemes"].clone()).unwrap()
    }

    /// Noctalia's style the parts tonish's does, and nothing keeps them in
    /// step; the user's own stay after tonish's, in their order.
    #[test]
    fn enabled_themes_starts_with_tonish_and_drops_noctalia_s() {
        let home = home("vesktop-enable", Some(SETTINGS));
        assert_eq!(put_in(&home, "sans-serif", || false), (true, true));
        assert_eq!(
            themes(&settings(&home)),
            ["tonish.theme.css", "vesktop-overrides.css"]
        );
        let all = r#"{"enabledThemes": ["discord-system24.css", "a.css", "noctalia.theme.css",
            "b.css", "noctalia-material.theme.css", "tonish.theme.css"]}"#;
        let want = ["tonish.theme.css", "a.css", "b.css"];
        assert_eq!(themes(&enable(all).unwrap().unwrap()), want);
    }

    /// Only the list is written again, in the file's own indentation, as
    /// Vencord's JSON.stringify writes it, or on one line where the file
    /// is. A key or a bracket in a string, or the same key in an object
    /// before it, isn't taken for it.
    #[test]
    fn the_rest_of_vesktop_s_settings_is_kept_byte_for_byte() {
        let home = home("vesktop-rest", Some(SETTINGS));
        put_in(&home, "sans-serif", || false);
        let list = "[\n        \"tonish.theme.css\",\n        \"vesktop-overrides.css\"\n    ]";
        let want = SETTINGS.replace(
            "[\n        \"noctalia.theme.css\",\n        \"vesktop-overrides.css\"\n    ]",
            list,
        );
        assert_eq!(settings(&home), want);

        let tricky = r#"{"quickCss":"a \"enabledThemes\": [ ] {","plugins":{"enabledThemes":{"x":"]"}}, "enabledThemes" : [ "noctalia.theme.css" ] ,"n":-1.5e3, "t":true}"#;
        let edited = enable(tricky).unwrap().unwrap();
        let want = tricky.replace(r#"[ "noctalia.theme.css" ]"#, r#"["tonish.theme.css"]"#);
        assert_eq!(edited, want);

        let tabbed = "{\n\t\"enabledThemes\": []\n}\n";
        let want = "{\n\t\"enabledThemes\": [\n\t\t\"tonish.theme.css\"\n\t]\n}\n";
        assert_eq!(enable(tabbed), Ok(Some(want.into())));
    }

    /// As for JSON on one line, rather than each theme on a line of its own
    /// without an indentation, which Vencord never writes.
    #[test]
    fn a_key_at_the_line_s_start_gets_its_list_on_one_line() {
        let text = "{\n\"enabledThemes\": [\"noctalia.theme.css\", \"a.css\"],\n\"useQuickCss\": true\n}\n";
        let edited = enable(text).unwrap().unwrap();
        let want =
            "{\n\"enabledThemes\": [\"tonish.theme.css\",\"a.css\"],\n\"useQuickCss\": true\n}\n";
        assert_eq!(edited, want);
        assert_eq!(themes(&edited), ["tonish.theme.css", "a.css"]);
    }

    /// With a warning, which `Put::edit` logs: a file that doesn't parse,
    /// or has no list of themes, is not tonish's to mend.
    #[test]
    fn vesktop_s_settings_that_don_t_parse_are_left_alone() {
        for text in [
            "{ \"enabledThemes\": [",
            "",
            "{\"useQuickCss\": true}",
            "{\"enabledThemes\": \"noctalia.theme.css\"}",
            "[\"enabledThemes\"]",
        ] {
            assert!(enable(text).is_err(), "{text:?}");
            let home = home("vesktop-broken", Some(text));
            assert_eq!(put_in(&home, "sans-serif", || false), (true, false));
            assert_eq!(settings(&home), text);
        }
    }

    /// Vesktop makes it on its first start, with what it needs beside the
    /// list.
    #[test]
    fn a_missing_vesktop_settings_file_is_not_made() {
        let home = home("vesktop-missing", None);
        assert_eq!(put_in(&home, "sans-serif", || false), (true, false));
        assert!(
            home.path()
                .join("vesktop/themes/tonish.theme.css")
                .is_file()
        );
        assert!(!home.path().join("vesktop/settings/settings.json").exists());
    }

    /// Nor is pgrep run for it, at every change of the colours.
    #[test]
    fn an_enabled_tonish_theme_is_not_enabled_again() {
        let home = home("vesktop-again", Some(SETTINGS));
        put_in(&home, "sans-serif", || false);
        let enabled = settings(&home);
        let asked = || panic!("asked whether Vesktop runs");
        assert_eq!(put_in(&home, "Monaspace Neon", asked), (true, false));
        assert_eq!(settings(&home), enabled);
    }

    /// Vencord would write its settings over the edit from memory, so the
    /// edit waits for a write once it has closed, while the theme, which
    /// it reloads, changes at once.
    #[test]
    fn while_vesktop_runs_only_the_theme_is_written() {
        let home = home("vesktop-running", Some(SETTINGS));
        assert_eq!(put_in(&home, "sans-serif", || true), (true, false));
        assert!(
            home.path()
                .join("vesktop/themes/tonish.theme.css")
                .is_file()
        );
        assert_eq!(settings(&home), SETTINGS);
        assert_eq!(put_in(&home, "sans-serif", || false), (false, true));
        assert_eq!(themes(&settings(&home))[0], THEME);
    }

    /// In each of Discord's own font stacks, before the fallbacks its own
    /// end in, so that a family the machine lacks falls back on them.
    #[test]
    fn vesktop_s_theme_is_in_tonish_s_font() {
        let home = home("vesktop-font", None);
        let font = |family: &str| {
            put_in(&home, family, || false);
            let theme = fs::read_to_string(home.path().join("vesktop/themes/tonish.theme.css"));
            let stacks: Vec<_> = (theme.unwrap().lines())
                .filter_map(|l| l.trim().strip_prefix("--font-"))
                .map(|l| {
                    l.split_once(": ")
                        .unwrap()
                        .1
                        .trim_end_matches(';')
                        .to_owned()
                })
                .collect();
            assert_eq!(stacks.len(), 3, "primary, display and headline");
            assert!(stacks.iter().all(|s| *s == stacks[0]), "{stacks:?}");
            stacks[0].clone()
        };
        assert_eq!(
            font("DejaVu Sans"),
            "'DejaVu Sans', \"Noto Sans\", sans-serif"
        );
        assert_eq!(font("sans-serif"), "sans-serif, \"Noto Sans\", sans-serif");
    }

    /// Every custom property the theme sets is one Discord's own
    /// stylesheets declare, as `discord-properties.txt` lists them, read
    /// from the CSS Discord served to Vesktop: one Discord doesn't read
    /// would do nothing.
    #[test]
    fn vesktop_s_theme_sets_only_discord_s_own_properties() {
        let list = include_str!("../../../../../assets/app-colours/vesktop/discord-properties.txt");
        let known: Vec<_> = list.lines().filter(|l| l.starts_with("--")).collect();
        assert!(known.len() > 600, "{}", known.len());
        let set: Vec<_> = (TEMPLATE.lines())
            .filter_map(|l| l.trim().split_once(':'))
            .map(|(name, _)| name)
            .filter(|name| name.starts_with("--"))
            .collect();
        assert!(set.len() > 60, "{}", set.len());
        for name in set {
            assert!(known.contains(&name), "{name}");
        }
    }

    /// `take_back_with` from `home`, with a Vesktop running where `runs`,
    /// and whether it removed the theme and disabled it.
    fn take_back_in(home: &Folder, runs: impl FnOnce() -> bool) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("vesktop", home.path(), &colours, "sans-serif");
        take_back_with(&mut p, runs);
        (p.wrote, p.edited)
    }

    /// The user's own themes stay, in their order, and the rest of the
    /// settings byte for byte. Settings that don't name tonish's theme are
    /// left without a word, though they don't parse.
    #[test]
    fn vesktop_switched_off_loses_its_theme_from_the_list_and_the_folder() {
        let home = home("vesktop-take-back", Some(SETTINGS));
        put_in(&home, "sans-serif", || false);
        assert_eq!(take_back_in(&home, || false), (true, true));
        let want = SETTINGS.replace(
            "[\n        \"noctalia.theme.css\",\n        \"vesktop-overrides.css\"\n    ]",
            "[\n        \"vesktop-overrides.css\"\n    ]",
        );
        assert_eq!(settings(&home), want);
        assert!(!home.path().join("vesktop/themes/tonish.theme.css").exists());
        let asked = || panic!("asked whether Vesktop runs");
        assert_eq!(take_back_in(&home, asked), (false, false), "once");
        let alone = "{\n    \"enabledThemes\": [\n        \"tonish.theme.css\"\n    ]\n}";
        let none = "{\n    \"enabledThemes\": []\n}";
        assert_eq!(disable(alone), Ok(Some(none.into())));
        assert_eq!(disable("{ \"enabledThemes\": ["), Ok(None));
        assert!(disable("{ \"enabledThemes\": [\"tonish.theme.css\"").is_err());
    }

    /// Vencord would write its settings over the edit from memory, and the
    /// theme stays while they list it.
    #[test]
    fn while_vesktop_runs_the_list_and_the_file_stay() {
        let home = home("vesktop-take-back-running", Some(SETTINGS));
        put_in(&home, "sans-serif", || false);
        let enabled = settings(&home);
        assert_eq!(take_back_in(&home, || true), (false, false));
        assert_eq!(settings(&home), enabled);
        let theme = home.path().join("vesktop/themes/tonish.theme.css");
        assert!(theme.is_file());
        assert_eq!(take_back_in(&home, || false), (true, true));
        assert!(!theme.exists());
    }
}
