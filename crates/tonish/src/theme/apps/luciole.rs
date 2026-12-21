//! Luciole: it reads its palette from `colors.toml` by that fixed name,
//! with nothing in its config to point at another file, so tonish writes
//! that file itself, over one of the user's. There is no reload, as Luciole
//! 1.2.0 watches the folder that holds the file and reads it again 100 ms
//! after it last changed, a rename included (`src/app/palette_watcher.cpp`).

use std::fs;

use super::{Put, Target};

pub(super) const APP: Target = Target {
    name: "luciole",
    on: |a| a.luciole,
    folders: &["luciole"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/luciole/colors.toml");

fn put(p: &mut Put) {
    p.file(&p.path("luciole/colors.toml"), TEMPLATE);
}

/// A running Luciole takes its built-in palette at once. A `colors.toml`
/// that doesn't open with tonish's comment is the user's, or another
/// generator's, and stays.
fn take_back(p: &mut Put) {
    let path = p.path("luciole/colors.toml");
    if fs::read_to_string(&path).is_ok_and(|text| text.starts_with(mark())) {
        p.remove(&path);
    }
}

/// The template's first line, tonish's comment, which tells tonish's file
/// from one of the user's.
fn mark() -> &'static str {
    TEMPLATE
        .lines()
        .next()
        .expect("the template opens with tonish's comment")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::super::{Colours, colours, hex, side_hex};
    use super::*;
    use crate::testing::Folder;

    /// Every key of Luciole 1.2.0's palette (`kSlots` in
    /// `src/ui/palette_file.cpp`), for which it takes its own default
    /// where a table leaves it out.
    const KEYS: [&str; 28] = [
        "primary",
        "on_primary",
        "primary_container",
        "on_primary_container",
        "secondary",
        "on_secondary",
        "secondary_container",
        "on_secondary_container",
        "tertiary",
        "on_tertiary",
        "tertiary_container",
        "on_tertiary_container",
        "error",
        "on_error",
        "error_container",
        "on_error_container",
        "surface",
        "surface_container_low",
        "surface_container",
        "surface_container_high",
        "surface_container_highest",
        "on_surface",
        "on_surface_variant",
        "outline_variant",
        "hover",
        "on_hover",
        "shadow",
        "scrim",
    ];

    /// The tables of the `colors.toml` tonish writes in `home` with `c`,
    /// each with its keys and their values, the quotes kept.
    fn written(home: &Folder, c: &Colours) -> BTreeMap<String, BTreeMap<String, String>> {
        fs::create_dir_all(home.path().join("luciole")).unwrap();
        let mut p = Put::new("luciole", home.path(), c, "sans-serif");
        put(&mut p);
        assert!(p.wrote);
        let text = fs::read_to_string(home.path().join("luciole/colors.toml")).unwrap();
        let mut tables = BTreeMap::new();
        let mut table = None;
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                table = Some(name.to_owned());
                continue;
            }
            let (key, value) = line.split_once(" = ").expect(line);
            let table = table.clone().expect("a key before any table");
            let old = (tables.entry(table).or_insert_with(BTreeMap::new))
                .insert(key.to_owned(), value.to_owned());
            assert!(old.is_none(), "{key} twice");
        }
        tables
    }

    #[test]
    fn luciole_s_colours_set_every_role_luciole_reads_in_each_table() {
        let home = Folder::new("luciole-keys");
        let tables = written(&home, &colours("Nord"));
        let names: Vec<_> = tables.keys().map(String::as_str).collect();
        assert_eq!(names, ["colors", "dark", "light"]);
        let mut want = KEYS.to_vec();
        want.sort_unstable();
        for (name, table) in &tables {
            let keys: Vec<_> = table.keys().map(String::as_str).collect();
            assert_eq!(keys, want, "[{name}]");
            for (key, value) in table {
                let hex = value.strip_prefix("\"#").and_then(|v| v.strip_suffix('"'));
                let ok =
                    hex.is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
                assert!(ok, "[{name}] {key} = {value}");
            }
        }
    }

    #[test]
    fn luciole_s_automatic_takes_the_side_shown_and_dark_and_light_their_own() {
        let quoted = |hex: String| format!("\"{hex}\"");
        for shows_light in [false, true] {
            let home = Folder::new("luciole-sides");
            let c = Colours {
                shows_light,
                ..colours("Nord")
            };
            let tables = written(&home, &c);
            assert_eq!(tables["colors"]["primary"], quoted(hex(&c, "primary")));
            assert_eq!(tables["colors"]["surface"], quoted(hex(&c, "surface")));
            let dark = quoted(side_hex("Nord", false, "surface"));
            let light = quoted(side_hex("Nord", true, "surface"));
            assert_ne!(dark, light);
            assert_eq!(tables["dark"]["surface"], dark, "{shows_light}");
            assert_eq!(tables["light"]["surface"], light, "{shows_light}");
        }
    }

    /// As the switch asks, since Luciole reads no other file.
    #[test]
    fn luciole_writes_over_a_palette_of_the_user_s() {
        let home = Folder::new("luciole-over");
        let path = home.path().join("luciole/colors.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[colors]\nprimary = \"#ff0000\"\n").unwrap();
        let c = colours("Nord");
        written(&home, &c);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(mark()), "{text}");
        assert!(!text.contains("#ff0000"));
    }

    #[test]
    fn luciole_switched_off_loses_tonish_s_palette_but_keeps_one_of_the_user_s() {
        let home = Folder::new("luciole-take-back");
        let path = home.path().join("luciole/colors.toml");
        let c = colours("Nord");
        let take_back_in = || {
            let mut p = Put::new("luciole", home.path(), &c, "sans-serif");
            take_back(&mut p);
            p.wrote
        };
        written(&home, &c);
        assert!(take_back_in());
        assert!(!path.exists());
        assert!(!take_back_in(), "once");
        let theirs = "# Luciole's colours, by hand\n[colors]\nprimary = \"#ff0000\"\n";
        fs::write(&path, theirs).unwrap();
        assert!(!take_back_in());
        assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
    }
}
