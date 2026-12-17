//! GTK 3 and 4: their colours in `tonish.css` beside each `gtk.css`, which
//! imports it. Their apps read it as they start.
//!
//! GTK's own settings also hold the desktop's light or dark preference,
//! `color-scheme` in `org.gnome.desktop.interface`, which tonish sets to
//! the side it shows, and back to no preference once GTK is switched off.
//! GTK 4 reads it, and xdg-desktop-portal-gtk serves it as `color-scheme`
//! in `org.freedesktop.appearance` to the apps that ask the portal, such as
//! Zen, Chromium and Electron's, which follow it at once.

use tracing::{debug, info, warn};

use super::{Put, Target, edit};
use crate::desktop;

pub(super) const APP: Target = Target {
    name: "gtk",
    on: |a| a.gtk,
    folders: &["gtk-3.0", "gtk-4.0"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const GTK3: &str = include_str!("../../../../../assets/app-colours/gtk/gtk3.css");
const GTK4: &str = include_str!("../../../../../assets/app-colours/gtk/gtk4.css");

const IMPORT: &str = r#"@import url("tonish.css");"#;

fn put(p: &mut Put) {
    for (folder, template) in [("gtk-3.0", GTK3), ("gtk-4.0", GTK4)] {
        if !p.path(folder).is_dir() {
            continue;
        }
        if p.file(&p.path(&format!("{folder}/tonish.css")), template) {
            p.edit(&p.path(&format!("{folder}/gtk.css")), |text| {
                Ok(import(text))
            });
        }
    }
    if p.desktop {
        prefer(desktop::color_scheme(p.colours.shows_light));
    }
}

fn take_back(p: &mut Put) {
    take_back_with(p, prefer);
}

/// As [`take_back`], with `prefer` for setting the desktop's light or dark
/// preference, as [`prefer`] does.
fn take_back_with(p: &mut Put, prefer: impl FnOnce(&str)) {
    for folder in ["gtk-3.0", "gtk-4.0"] {
        if !p.path(folder).is_dir() {
            continue;
        }
        let gtk_css = p.path(&format!("{folder}/gtk.css"));
        if p.take_out(&gtk_css, |text| {
            Ok(text.and_then(|t| edit::without(t, imports)))
        }) {
            p.remove(&p.path(&format!("{folder}/tonish.css")));
        }
    }
    // Only where GTK held tonish's colours, so that a desktop whose GTK
    // never did keeps a preference of its own.
    if p.desktop && (p.wrote || p.edited) {
        prefer(desktop::NO_PREFERENCE);
    }
}

/// The desktop's light or dark preference set to `wanted`, one of
/// [`desktop::COLOR_SCHEME`]'s values.
fn prefer(wanted: &str) {
    match set_color_scheme(wanted, desktop::interface, desktop::set_interface) {
        Ok(true) => info!(
            preference = wanted,
            "the desktop's light or dark preference set"
        ),
        Ok(false) => {}
        Err(None) => {
            debug!("gsettings missing, the desktop's light or dark preference left as it is");
        }
        Err(Some(e)) => {
            warn!(
                preference = wanted,
                "cannot set the desktop's light or dark preference: {e}"
            );
        }
    }
}

/// GTK's `color-scheme` set to `wanted`, as `get` reads it and `set` sets
/// it, [`desktop::interface`] and [`desktop::set_interface`] but in the
/// tests, only where it holds another, so that a change of the colours
/// alone writes nothing to dconf. Returns whether it changed. An error says
/// why it couldn't, none where there is no gsettings.
fn set_color_scheme(
    wanted: &str,
    get: impl FnOnce(&str) -> Option<String>,
    set: impl FnOnce(&str, &str) -> Result<(), Option<String>>,
) -> Result<bool, Option<String>> {
    if get(desktop::COLOR_SCHEME).as_deref() == Some(wanted) {
        return Ok(false);
    }
    set(desktop::COLOR_SCHEME, wanted).map(|()| true)
}

/// `gtk.css` importing tonish's colours, at its end, after any other
/// colours it imports, which it wins over; made where it is missing. GTK 3
/// takes an import after rules, as Noctalia's own import at the end has it.
fn import(text: Option<&str>) -> Option<String> {
    let text = text.unwrap_or_default();
    if text.lines().any(imports) {
        return None;
    }
    Some(edit::append(text, IMPORT))
}

/// Whether a line of `gtk.css` imports tonish's colours, in whatever form.
fn imports(line: &str) -> bool {
    line.contains("@import") && line.contains("tonish.css")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    fn put_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("gtk", home.path(), &colours, "sans-serif");
        put(&mut p);
        (p.wrote, p.edited)
    }

    /// After the colours it imports already, which tonish's win over.
    #[test]
    fn gtk_css_gets_the_import_once_in_both_versions() {
        let home = Folder::new("gtk-import");
        let text = "@import url(\"noctalia.css\");\n\nwindow { border-radius: 0; }";
        for version in ["gtk-3.0", "gtk-4.0"] {
            fs::create_dir_all(home.path().join(version)).unwrap();
            fs::write(home.path().join(version).join("gtk.css"), text).unwrap();
        }
        assert_eq!(put_in(&home), (true, true));
        assert_eq!(put_in(&home), (false, false), "once");
        for version in ["gtk-3.0", "gtk-4.0"] {
            let css = fs::read_to_string(home.path().join(version).join("gtk.css")).unwrap();
            assert_eq!(css, format!("{text}\n@import url(\"tonish.css\");\n"));
            assert!(home.path().join(version).join("tonish.css").is_file());
        }
        let gtk3 = fs::read_to_string(home.path().join("gtk-3.0/tonish.css")).unwrap();
        assert_ne!(
            gtk3,
            fs::read_to_string(home.path().join("gtk-4.0/tonish.css")).unwrap()
        );
    }

    /// `set_color_scheme` to `wanted` where the desktop's preference is
    /// `now`, and what it set, as the key and its value.
    fn set_over(now: Option<&str>, wanted: &str) -> (Result<bool, Option<String>>, Vec<String>) {
        let mut set = Vec::new();
        let changed = set_color_scheme(
            wanted,
            |key| {
                assert_eq!(key, "color-scheme");
                now.map(str::to_owned)
            },
            |key, value| {
                set.push(format!("{key} {value}"));
                Ok(())
            },
        );
        (changed, set)
    }

    /// So that a change of the colours alone writes nothing to dconf, whose
    /// every write the portal passes on to the apps.
    #[test]
    fn the_desktop_s_preference_is_left_where_it_holds_the_side_shown() {
        assert_eq!(
            set_over(Some("prefer-dark"), "prefer-dark"),
            (Ok(false), vec![])
        );
        let set = vec!["color-scheme prefer-dark".to_owned()];
        for other in [Some("prefer-light"), Some("default"), None] {
            assert_eq!(
                set_over(other, "prefer-dark"),
                (Ok(true), set.clone()),
                "{other:?}"
            );
        }
        let failed = set_color_scheme(
            "prefer-light",
            |_| None,
            |_, _| Err(Some("No such schema".into())),
        );
        assert_eq!(failed, Err(Some("No such schema".into())));
    }

    /// `take_back_with` from `home`, with the desktop's preference set where
    /// `desktop`, and what it wrote, edited and set the preference to.
    fn take_back_in(home: &Folder, desktop: bool) -> (bool, bool, Vec<String>) {
        let colours = colours("Nord");
        let mut p = Put::new("gtk", home.path(), &colours, "sans-serif");
        p.desktop = desktop;
        let mut set = Vec::new();
        take_back_with(&mut p, |wanted| set.push(wanted.to_owned()));
        (p.wrote, p.edited, set)
    }

    /// The rest of each `gtk.css` stays byte for byte, and an import of
    /// tonish's colours in another form than tonish's goes too.
    #[test]
    fn gtk_switched_off_loses_both_imports_and_both_files() {
        let home = Folder::new("gtk-take-back");
        let text = "@import url(\"noctalia.css\");\n\nwindow { border-radius: 0; }\n";
        let own = format!("@import 'tonish.css';\n{text}");
        for (version, css) in [("gtk-3.0", text), ("gtk-4.0", own.as_str())] {
            fs::create_dir_all(home.path().join(version)).unwrap();
            fs::write(home.path().join(version).join("gtk.css"), css).unwrap();
        }
        put_in(&home);
        assert_eq!(take_back_in(&home, false), (true, true, vec![]));
        for version in ["gtk-3.0", "gtk-4.0"] {
            let css = fs::read_to_string(home.path().join(version).join("gtk.css")).unwrap();
            assert_eq!(css, text, "{version}");
            assert!(!home.path().join(version).join("tonish.css").exists());
        }
        assert_eq!(take_back_in(&home, false), (false, false, vec![]), "once");
    }

    /// A desktop whose GTK never held tonish's colours keeps a preference
    /// of its own, as one does once they are gone.
    #[test]
    fn the_preference_goes_back_to_default_only_where_gtk_was_tonish_s() {
        let home = Folder::new("gtk-preference");
        fs::create_dir_all(home.path().join("gtk-4.0")).unwrap();
        fs::write(home.path().join("gtk-4.0/gtk.css"), "window {}\n").unwrap();
        assert_eq!(take_back_in(&home, true), (false, false, vec![]));
        put_in(&home);
        let default = vec!["default".to_owned()];
        assert_eq!(take_back_in(&home, true), (true, true, default));
        assert_eq!(take_back_in(&home, true), (false, false, vec![]), "once");
        let set = vec!["color-scheme default".to_owned()];
        assert_eq!(
            set_over(Some("prefer-dark"), desktop::NO_PREFERENCE),
            (Ok(true), set)
        );
        assert_eq!(
            set_over(Some("default"), desktop::NO_PREFERENCE),
            (Ok(false), vec![])
        );
    }

    /// In the version there is a folder of, and none made for the other.
    #[test]
    fn a_missing_gtk_css_is_created_with_the_import() {
        let home = Folder::new("gtk-missing");
        fs::create_dir_all(home.path().join("gtk-3.0")).unwrap();
        assert_eq!(put_in(&home), (true, true));
        let css = fs::read_to_string(home.path().join("gtk-3.0/gtk.css")).unwrap();
        assert_eq!(css, "@import url(\"tonish.css\");\n");
        assert!(!home.path().join("gtk-4.0").exists());
    }

    /// In skwd-wall's light side, whose terminal's yellow reads at 1.2:1 on
    /// its surface: as text on the window, the yellow and the green made to
    /// read there, and as fills, the colours themselves, with text that
    /// reads on them, in both GTK 3's file and GTK 4's.
    #[test]
    fn gtk_s_warnings_and_successes_take_the_terminal_s_yellow_and_green() {
        let folder = Folder::new("gtk-warnings");
        let colours = super::super::faint();
        let p = Put::new("gtk", folder.path(), &colours, "sans-serif");
        let role = |name: &str| super::super::hex(&colours, name);
        let named = [
            ("warning_color", "text_normal_yellow"),
            ("warning_bg_color", "terminal_normal_yellow"),
            ("warning_fg_color", "on_warning"),
            ("success_color", "text_normal_green"),
            ("success_bg_color", "terminal_normal_green"),
            ("success_fg_color", "on_success"),
        ];
        for template in [GTK3, GTK4] {
            let text = p.render(template).unwrap();
            for (name, want) in named {
                let line = format!("@define-color {name} {};", role(want));
                assert!(text.lines().any(|l| l == line), "{line}");
            }
        }
        let text = p.render(GTK4).unwrap();
        for (name, want) in [
            ("--warning-bg-color", "terminal_normal_yellow"),
            ("--warning-fg-color", "on_warning"),
            ("--success-bg-color", "terminal_normal_green"),
            ("--success-fg-color", "on_success"),
        ] {
            let line = format!("{name}: {};", role(want));
            assert!(text.lines().any(|l| l.trim() == line), "{line}");
        }
        assert_ne!(role("text_normal_yellow"), role("terminal_normal_yellow"));
    }
}
