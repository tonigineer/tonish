//! Zed: its colours in `themes/tonish.json`, the family "tonish" of six
//! themes, tonish, tonish Transparent and tonish Modern, each as "… Dark"
//! and "… Light", rendered from its own side, which a running Zed takes at
//! once, as it watches its themes' folder (Zed's "Watch the themes
//! directory for changes", #7173). Zed's `settings.json` is left alone, as
//! the user's choice of theme is theirs: they name a dark and a light one
//! of tonish's, with `"mode": "system"`, and Zed follows the desktop's light
//! or dark, as GTK's switch, `theme.apps.gtk`, sets it.
//!
//! Unlike Code, Zed needs neither the side shown written into the file nor
//! a second write once it has switched sides: at each change of a file in
//! that folder, it reads the whole family and puts every theme of it into
//! its registry, the side it doesn't show too, and a switch of side takes
//! the theme from there by its name (Zed 1.32.0's `watch_themes` in
//! `crates/zed/src/main.rs`, and `load_user_theme` and `configured_theme`
//! in `crates/theme_settings`).
//!
//! Transparent and Modern are made from the plain theme, the template
//! rendered in a side, by a list of its colour keys each, rather than from
//! templates of their own, so that a colour changed in the template changes
//! in all three. The transparent ones are zed-glass's look, for a
//! compositor that blurs what is behind a window: the background tinted,
//! the surfaces on it clear, and the popups nearly solid. A see-through
//! copy the user made of the solid theme would be undone at tonish's next
//! write.

use serde_json::{Map, Value};
use tracing::warn;

use super::kinds::Kind;
use super::{Put, Target};
use crate::config::{color_text, parse_color};

pub(super) const APP: Target = Target {
    name: "zed",
    on: |a| a.zed,
    folders: &["zed"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

/// The family "tonish" with one theme, whose `appearance` is the side it
/// is rendered in.
const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/zed/tonish.json");

/// Every kind in both sides, dark first, in the order of the family.
const THEMES: [(Kind, bool); 6] = [
    (Kind::Normal, false),
    (Kind::Normal, true),
    (Kind::Transparent, false),
    (Kind::Transparent, true),
    (Kind::Modern, false),
    (Kind::Modern, true),
];

/// zed-glass's alphas, by the keys they go after: the background seven
/// tenths opaque, the surfaces on it clear, the active tab and the
/// excerpts' headers faint, and the popups nine tenths opaque.
const GLASS: [(&str, &str); 17] = [
    ("background", "b3"),
    ("tab.active_background", "66"),
    ("editor.subheader.background", "66"),
    ("elevated_surface.background", "e6"),
    ("panel.overlay_background", "e6"),
    ("surface.background", "00"),
    ("editor.background", "00"),
    ("editor.gutter.background", "00"),
    ("panel.background", "00"),
    ("terminal.background", "00"),
    ("toolbar.background", "00"),
    ("tab_bar.background", "00"),
    ("tab.inactive_background", "00"),
    ("title_bar.background", "00"),
    ("title_bar.inactive_background", "00"),
    ("status_bar.background", "00"),
    ("scrollbar.track.background", "00"),
];

/// The backgrounds of the window's parts, which Modern gives the editor's
/// own, the active tab's included. Zed marks the active tab by its label,
/// in `text` against the others' `text.muted`, the colours of every label
/// in Zed, and its themes have no colour for the active tab's text, or for
/// a line on it, alone (Zed 1.32.0's `crates/ui/src/components/tab.rs`,
/// and `TabContentParams::text_color` in `crates/workspace/src/item.rs`).
/// The popups, `elevated_surface` and `panel.overlay_background`, and the
/// excerpts' headers keep their own.
const PARTS: [&str; 13] = [
    "background",
    "surface.background",
    "panel.background",
    "status_bar.background",
    "title_bar.background",
    "title_bar.inactive_background",
    "toolbar.background",
    "tab_bar.background",
    "tab.active_background",
    "tab.inactive_background",
    "editor.gutter.background",
    "terminal.background",
    "scrollbar.track.background",
];

/// The lines around and between the window's parts, which Modern gives
/// the editor's background, so that they vanish. Zed draws the edges of
/// the docks and the panes, every tab's sides, the bottom line of every
/// tab but the active one and a few controls' edges, such as toggle
/// buttons', all in `border` (`workspace`'s `pane.rs` and `dock.rs`, and
/// `ui`'s `tab.rs` and `tab_bar.rs`). `pane_group.border` is the line
/// between split panes, and `scrollbar.track.border` the line along the
/// editor's scrollbar track, which Zed's `auto` scrollbars show whenever
/// the file has diff hunks, search results or diagnostics (`editor`'s
/// `element.rs`). A key left out would take Zed's own default rather than
/// nothing. The popups' outline, `border.variant`, and the focus and
/// selection borders, `border.focused`, `border.selected` and the panes'
/// and panels' `focused_border`, keep the template's, so that the popups
/// stand out and focus still shows.
const BORDERS: [&str; 3] = ["border", "pane_group.border", "scrollbar.track.border"];

/// The alpha of Modern's hover, a tint of the theme's `text` colour over
/// what is hovered. Zed has no colour for hovered text, so a hovered row
/// shows by its background alone, `element.hover`, which about 45 places
/// share, the project panel's rows, the git panel and the debugger's lists
/// among them. Zed's own default is a tint too, of about a tenth
/// (`crates/theme/src/default_colors.rs`); this is quieter.
const HOVER: f32 = 15.0 / 255.0;

fn put(p: &mut Put) {
    if let Some(text) = family(p) {
        p.write(&p.path("zed/themes/tonish.json"), &text);
    }
}

/// Zed's settings may still name tonish's themes, which Zed then can't
/// find: tonish never edits them.
fn take_back(p: &mut Put) {
    p.remove(&p.path("zed/themes/tonish.json"));
}

/// The family's text with every kind of theme in both sides: the
/// template's one theme, rendered in each side and made each kind. None,
/// logged, where the template doesn't fill.
fn family(p: &Put) -> Option<String> {
    let mut sides = Vec::new();
    for light in [false, true] {
        let text = p.render_side(TEMPLATE, light)?;
        let family: Value = match serde_json::from_str(&text) {
            Ok(family) => family,
            Err(e) => {
                warn!(app = p.app, "cannot read an app's template as JSON: {e}");
                return None;
            }
        };
        sides.push(family);
    }
    let themes = THEMES.map(|(kind, light)| {
        let mut theme = sides[usize::from(light)]["themes"][0].clone();
        theme["name"] = Value::from(kind.name(light));
        if let Some(style) = theme.get_mut("style").and_then(Value::as_object_mut) {
            make(style, kind);
        }
        theme
    });
    let mut family = sides.swap_remove(0);
    family["themes"] = Value::Array(themes.into());
    Some(format!("{family:#}\n"))
}

/// `style`, a theme's colours by their keys, made `kind`.
fn make(style: &mut Map<String, Value>, kind: Kind) {
    match kind {
        Kind::Normal => {}
        Kind::Transparent => {
            style.insert("background.appearance".into(), Value::from("blurred"));
            for (key, alpha) in GLASS {
                if let Some(Value::String(colour)) = style.get_mut(key) {
                    // The template's `#rrggbb`, which the alpha follows.
                    colour.truncate(7);
                    colour.push_str(alpha);
                }
            }
        }
        Kind::Modern => {
            let colour = |key| style.get(key).and_then(Value::as_str).map(str::to_owned);
            let editor = colour("editor.background");
            let text = colour("text").as_deref().and_then(parse_color);
            let overlay = colour("panel.overlay_background")
                .as_deref()
                .and_then(parse_color);
            if let Some(editor) = editor {
                set(style, &PARTS, &editor);
                set(style, &BORDERS, &editor);
            }
            let Some(text) = text else {
                return;
            };
            style.insert("element.hover".into(), color_text(text.alpha(HOVER)).into());
            // The project panel's sticky rows float over the rows scrolled
            // beneath them, and their hover takes the place of their
            // `panel.overlay_background` (Zed 1.32.0's `get_item_color` in
            // `crates/project_panel`), so a tint with an alpha would show
            // those rows through. The tint is laid over that background
            // here instead, as Zed's own default is opaque.
            if let Some(overlay) = overlay {
                let hover = color_text(overlay.mix(text, HOVER));
                style.insert("panel.overlay_hover".into(), hover.into());
            }
        }
    }
}

/// `keys` of `style`, a theme's colours by their keys, set to `value`, and
/// added where the template has none.
fn set(style: &mut Map<String, Value>, keys: &[&str], value: &str) {
    for key in keys {
        style.insert((*key).to_owned(), Value::from(value));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use serde_json::Value;

    use super::super::{Colours, colours, faint, side_hex};
    use super::*;
    use crate::testing::Folder;
    use crate::theme::roles::contrast;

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

    /// The theme of the family named `name`.
    fn theme<'a>(family: &'a Value, name: &str) -> &'a Value {
        (family["themes"].as_array().unwrap().iter())
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }

    /// In the order the editors list them, each of its own side whichever
    /// side is shown, for Zed's `"mode": "system"`, and every colour one
    /// Zed reads, `#rrggbb` or with its alpha.
    #[test]
    fn zed_s_family_holds_six_themes_each_of_its_own_side() {
        for shows_light in [false, true] {
            let family = written(shows_light);
            assert_eq!(family["name"], "tonish");
            let themes = family["themes"].as_array().unwrap();
            let names: Vec<_> = themes.iter().map(|t| t["name"].as_str().unwrap()).collect();
            let want: Vec<_> = THEMES.iter().map(|&(k, l)| k.name(l)).collect();
            assert_eq!(names, want);
            for (t, &(_, light)) in themes.iter().zip(&THEMES) {
                assert_eq!(t["appearance"], if light { "light" } else { "dark" });
                for (path, value) in style(t) {
                    let Some(colour) = value.as_str().and_then(|v| v.strip_prefix('#')) else {
                        continue;
                    };
                    let hex = colour.chars().all(|c| c.is_ascii_hexdigit());
                    assert!(hex && matches!(colour.len(), 6 | 8), "{path}: {value}");
                }
            }
            let dark = theme(&family, "tonish Dark");
            let light = theme(&family, "tonish Light");
            assert_eq!(
                dark["style"]["background"],
                side_hex("Nord", false, "surface")
            );
            assert_eq!(
                light["style"]["background"],
                side_hex("Nord", true, "surface")
            );
        }
    }

    /// zed-glass's look, which a compositor's blur shows through, in both
    /// sides: the same theme as the solid one of its side but for the
    /// alphas.
    #[test]
    fn the_transparent_theme_is_blurred_and_clears_the_surfaces() {
        let family = written(false);
        for light in [false, true] {
            let solid = style(theme(&family, &Kind::Normal.name(light)));
            let clear = style(theme(&family, &Kind::Transparent.name(light)));
            assert_eq!(
                solid.keys().collect::<Vec<_>>(),
                clear.keys().collect::<Vec<_>>()
            );
            assert_eq!(solid["background.appearance"], "opaque");
            assert_eq!(clear["background.appearance"], "blurred");
            assert_eq!(solid["background"], side_hex("Nord", light, "surface"));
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
    }

    /// One background everywhere, the tabs' included, with no lines between
    /// the parts, a faint tint for a hovered row, and the rest as the plain
    /// theme of its side: the popups' outline and background, focus, and
    /// the text that marks the active tab.
    #[test]
    fn zed_s_modern_has_one_background_no_lines_and_a_faint_hover() {
        let family = written(true);
        for light in [false, true] {
            let plain = style(theme(&family, &Kind::Normal.name(light)));
            let modern = style(theme(&family, &Kind::Modern.name(light)));
            let editor = modern["editor.background"].as_str().unwrap().to_owned();
            assert_eq!(editor, side_hex("Nord", light, "surface"));
            assert_ne!(plain["surface.background"], editor, "the template's own");
            for key in PARTS.iter().chain(&BORDERS) {
                assert_eq!(modern[*key], editor, "{key}");
            }
            assert_eq!(
                modern["border.variant"],
                side_hex("Nord", light, "outline_variant")
            );
            assert_ne!(modern["border.variant"], editor);
            let text = plain["text"].as_str().unwrap();
            assert_eq!(modern["element.hover"], format!("{text}0f"));
            let overlay = plain["panel.overlay_background"].as_str().unwrap();
            let hover = modern["panel.overlay_hover"].as_str().unwrap();
            let channels = |c: &str| {
                (0..3)
                    .map(|i| i32::from_str_radix(&c[1 + 2 * i..3 + 2 * i], 16).unwrap())
                    .collect::<Vec<_>>()
            };
            let (o, t, h) = (channels(overlay), channels(text), channels(hover));
            assert_eq!(hover.len(), 7, "opaque: {hover}");
            assert_ne!(hover, overlay);
            for i in 0..3 {
                let tinted = f64::from(o[i]) + f64::from(t[i] - o[i]) * 15.0 / 255.0;
                assert_eq!(h[i], tinted.round() as i32, "{hover} over {overlay}");
                assert!((h[i] - o[i]).abs() < (h[i] - t[i]).abs(), "{hover}");
            }
            let changed = |key: &str| {
                PARTS.contains(&key)
                    || BORDERS.contains(&key)
                    || key == "element.hover"
                    || key == "panel.overlay_hover"
            };
            for (key, value) in &plain {
                if !changed(key) {
                    assert_eq!(&modern[key], value, "{key}");
                }
            }
            assert_eq!(
                plain.keys().collect::<Vec<_>>(),
                modern.keys().collect::<Vec<_>>()
            );
            for key in [
                "border.focused",
                "border.selected",
                "pane.focused_border",
                "panel.focused_border",
                "text",
                "text.muted",
                "elevated_surface.background",
                "panel.overlay_background",
            ] {
                assert!(plain.contains_key(key), "{key}");
            }
        }
    }

    /// Zed holds both sides of the family once it has read it, and a
    /// switch of side takes the other from there.
    #[test]
    fn a_change_between_light_and_dark_leaves_zed_s_file_as_it_is() {
        let home = Folder::new("zed-flip");
        fs::create_dir_all(home.path().join("zed")).unwrap();
        let put_in = |shows_light| {
            let colours = Colours {
                shows_light,
                ..colours("Nord")
            };
            let mut p = Put::new("zed", home.path(), &colours, "sans-serif");
            put(&mut p);
            p.wrote
        };
        assert!(put_in(false));
        assert!(!put_in(true));
        assert!(!put_in(false));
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

    /// The template's syntax and status texts name the text twins of the
    /// terminal's colours, never the colours themselves, and its terminal
    /// the scheme's own: in skwd-wall's light side, whose yellow and cyan
    /// read at 1.2:1 on its surface, each twin reads on the editor, and the
    /// terminal's yellow is the scheme's.
    #[test]
    fn zed_s_syntax_takes_the_text_twins_and_its_terminal_the_scheme_s() {
        let template: Value = serde_json::from_str(TEMPLATE).unwrap();
        let tokens = style(&template["themes"][0]);
        let status = [
            "error", "warning", "success", "info", "conflict", "created", "deleted", "modified",
            "renamed",
        ];
        let mut twins = Vec::new();
        for (key, token) in &tokens {
            let token = token.as_str().unwrap_or_default();
            if key.starts_with("syntax.") || status.contains(&key.as_str()) {
                assert!(!token.contains("colors.terminal_"), "{key}: {token}");
            }
            if key.starts_with("terminal.ansi.") {
                assert!(token.contains("colors.terminal_"), "{key}: {token}");
            }
            if token.starts_with("{{colors.text_") && token.ends_with("}}") {
                twins.push(key.clone());
            }
        }
        assert!(twins.len() >= 25, "{twins:?}");
        let folder = Folder::new("zed-twins");
        let colours = faint();
        let p = Put::new("zed", folder.path(), &colours, "sans-serif");
        let family: Value = serde_json::from_str(&family(&p).unwrap()).unwrap();
        let light = style(theme(&family, "tonish Light"));
        let colour = |key: &str| parse_color(light[key].as_str().unwrap()).unwrap();
        let editor = colour("editor.background");
        for key in &twins {
            let ratio = contrast(colour(key), editor);
            assert!(ratio >= 4.5, "{key} at {ratio:.2}");
        }
        assert_eq!(light["terminal.ansi.yellow"], "#e1e0ff");
        assert_eq!(light["terminal.ansi.cyan"], "#f2e2ae");
    }
}
