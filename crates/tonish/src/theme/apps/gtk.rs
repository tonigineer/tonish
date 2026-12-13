//! GTK 3 and 4: their colours in `tonish.css` beside each `gtk.css`, which
//! imports it. Their apps read it as they start.

use super::{App, Put, edit};

pub(super) const APP: App = App {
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
        let mut p = Put::new("gtk", home.path(), &colours);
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
