//! Zed: its colours in `themes/tonish.json`, the themes "tonish" and
//! "tonish Transparent", which a running Zed takes at once, as it watches
//! its themes' folder (Zed's "Watch the themes directory for changes",
//! #7173). Zed's `settings.json` is left alone, as the user's choice of
//! theme is theirs: they pick tonish's in Zed's theme selector.
//!
//! Both themes are of the side the desktop shows, rather than a dark and a
//! light one for Zed's own mode, so that the one theme picked follows
//! tonish's light and dark, as kitty does. The transparent one is for a
//! compositor that blurs what is behind a window: its background tinted,
//! the surfaces on it clear, so that one tint shows through rather than
//! several stacked, and the popups nearly solid, to stay readable. A
//! see-through copy made of the solid theme would be undone at tonish's
//! next write.

use super::{Put, Target};

pub(super) const APP: Target = Target {
    name: "zed",
    on: |a| a.zed,
    folders: &["zed"],
    put,
    take_back,
    reload: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/zed/tonish.json");

fn put(p: &mut Put) {
    p.file(&p.path("zed/themes/tonish.json"), TEMPLATE);
}

/// Zed's settings may still name tonish's theme, which Zed then can't
/// find: tonish never edits them.
fn take_back(p: &mut Put) {
    p.remove(&p.path("zed/themes/tonish.json"));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use serde_json::Value;

    use super::super::{Colours, colours, hex};
    use super::*;
    use crate::testing::Folder;

    /// `put` into a throwaway config home with Zed's folder, the light side
    /// shown where `shows_light`, and the theme file it wrote, parsed.
    fn written(shows_light: bool) -> Value {
        let home = Folder::new("zed-theme");
        fs::create_dir_all(home.path().join("zed")).unwrap();
        let colours = Colours {
            shows_light,
            ..colours("Nord")
        };
        let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert!(p.wrote);
        let text = fs::read_to_string(home.path().join("zed/themes/tonish.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// A theme's style, every value by its path, as `players[0].cursor`.
    fn style(theme: &Value) -> BTreeMap<String, Value> {
        fn walk(path: &str, v: &Value, out: &mut BTreeMap<String, Value>) {
            match v {
                Value::Object(map) => {
                    for (k, v) in map {
                        let path = if path.is_empty() {
                            k.clone()
                        } else {
                            format!("{path}.{k}")
                        };
                        walk(&path, v, out);
                    }
                }
                Value::Array(list) => {
                    for (i, v) in list.iter().enumerate() {
                        walk(&format!("{path}[{i}]"), v, out);
                    }
                }
                v => {
                    out.insert(path.to_owned(), v.clone());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk("", &theme["style"], &mut out);
        out
    }

    /// Both of the side shown, which a template's `default` is, and every
    /// colour in either a colour Zed reads, `#rrggbb` or with its alpha.
    #[test]
    fn zed_s_theme_is_valid_json_with_two_themes_of_the_shown_mode() {
        for (shows_light, mode) in [(false, "dark"), (true, "light")] {
            let theme = written(shows_light);
            assert_eq!(theme["name"], "tonish");
            let themes = theme["themes"].as_array().unwrap();
            let names: Vec<_> = themes.iter().map(|t| t["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["tonish", "tonish Transparent"]);
            let shown = Colours {
                shows_light,
                ..colours("Nord")
            };
            assert_eq!(themes[0]["style"]["background"], hex(&shown, "surface"));
            for t in themes {
                assert_eq!(t["appearance"], mode);
                for (path, value) in style(t) {
                    let Some(colour) = value.as_str().and_then(|v| v.strip_prefix('#')) else {
                        continue;
                    };
                    let hex = colour.chars().all(|c| c.is_ascii_hexdigit());
                    assert!(hex && matches!(colour.len(), 6 | 8), "{path}: {value}");
                }
            }
        }
    }

    /// zed-glass's look, which a compositor's blur shows through: the
    /// same theme as the solid one but for the alphas.
    #[test]
    fn the_transparent_theme_is_blurred_and_clears_the_surfaces() {
        let theme = written(false);
        let (solid, clear) = (style(&theme["themes"][0]), style(&theme["themes"][1]));
        assert_eq!(
            solid.keys().collect::<Vec<_>>(),
            clear.keys().collect::<Vec<_>>()
        );
        assert_eq!(solid["background.appearance"], "opaque");
        assert_eq!(clear["background.appearance"], "blurred");
        let mut alphas = BTreeMap::from([
            ("background", "b3"),
            ("tab.active_background", "66"),
            ("editor.subheader.background", "66"),
            ("elevated_surface.background", "e6"),
            ("panel.overlay_background", "e6"),
        ]);
        for key in [
            "surface.background",
            "editor.background",
            "editor.gutter.background",
            "panel.background",
            "terminal.background",
            "toolbar.background",
            "tab_bar.background",
            "tab.inactive_background",
            "title_bar.background",
            "title_bar.inactive_background",
            "status_bar.background",
            "scrollbar.track.background",
        ] {
            alphas.insert(key, "00");
        }
        for (key, value) in &solid {
            if key == "background.appearance" {
                continue;
            }
            let want = match alphas.get(key.as_str()) {
                Some(alpha) => Value::from(format!("{}{alpha}", value.as_str().unwrap())),
                None => value.clone(),
            };
            assert_eq!(clear[key], want, "{key}");
        }
    }

    /// Zed's settings, which may name it, stay as they are.
    #[test]
    fn zed_switched_off_loses_its_theme_file() {
        let home = Folder::new("zed-take-back");
        let settings = home.path().join("zed/settings.json");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let text = "{\n  \"theme\": { \"dark\": \"tonish\" }\n}\n";
        fs::write(&settings, text).unwrap();
        let colours = colours("Nord");
        let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
        put(&mut p);
        let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
        take_back(&mut p);
        assert_eq!((p.wrote, p.edited), (true, false));
        assert!(!home.path().join("zed/themes/tonish.json").exists());
        assert_eq!(fs::read_to_string(&settings).unwrap(), text);
        let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
        take_back(&mut p);
        assert!(!p.wrote, "once");
    }

    /// The user's choice of theme is theirs, in Zed's theme selector.
    #[test]
    fn zed_s_settings_are_never_written() {
        let home = Folder::new("zed-settings");
        let settings = home.path().join("zed/settings.json");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let text = "{\n  \"theme\": { \"dark\": \"Vague\" }\n}\n";
        fs::write(&settings, text).unwrap();
        let colours = colours("Nord");
        let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert_eq!((p.wrote, p.edited), (true, false));
        assert_eq!(fs::read_to_string(&settings).unwrap(), text);
        let mut names: Vec<_> = (fs::read_dir(home.path().join("zed")).unwrap())
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["settings.json", "themes"]);
    }
}
