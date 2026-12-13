//! GTK 3 and 4: their colours in `tonish.css` beside each `gtk.css`, which
//! imports it. Their apps read it as they start.
//!
//! GTK's own settings also hold the desktop's light or dark preference,
//! `color-scheme` in `org.gnome.desktop.interface`, which tonish sets to
//! the side it shows. GTK 4 reads it, and xdg-desktop-portal-gtk serves it
//! as `color-scheme` in `org.freedesktop.appearance` to the apps that ask
//! the portal, such as Zen, Chromium and Electron's, which follow it at
//! once.

use tracing::{debug, info, warn};

use super::{Put, Target, edit};
use crate::desktop;

pub(super) const APP: Target = Target {
    name: "gtk",
    on: |a| a.gtk,
    folders: &["gtk-3.0", "gtk-4.0"],
    put,
    reload: None,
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
        prefer(p.colours.shows_light);
    }
}

/// The desktop's light or dark preference set to the side tonish shows,
/// light where `light`.
fn prefer(light: bool) {
    let wanted = desktop::color_scheme(light);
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
    let imports = |l: &str| l.contains("@import") && l.contains("tonish.css");
    if text.lines().any(imports) {
        return None;
    }
    Some(edit::append(text, IMPORT))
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
}
