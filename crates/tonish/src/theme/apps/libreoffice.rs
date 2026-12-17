//! LibreOffice: its window's colours as the colour scheme "tonish" in the
//! user's `registrymodifications.xcu`, which `CurrentColorScheme` selects,
//! with `LibreOfficeTheme` on, without which LibreOffice draws its windows
//! in the toolkit's colours (`colorcfg.cxx`). Only the 27 application
//! colours are set: LibreOffice reads every group the scheme leaves out,
//! as the page and its text, as automatic. It reads them as it starts.
//!
//! The file is edited only while LibreOffice is closed, as it rewrites the
//! whole file from memory as it exits, which would undo an edit made while
//! it runs. An extension's colour scheme was rejected: this file is the
//! user's layer, which wins over an extension's, so that its
//! `CurrentColorScheme` would have to be edited anyway.
//!
//! The file is one `<item>` to a line, as LibreOffice writes it
//! (`writemodfile.cxx`), so it is edited by its lines rather than through
//! an XML parser, which would lose its layout.

use tracing::info;

use super::{Put, Target, edit};

pub(super) const APP: Target = Target {
    name: "libreoffice",
    on: |a| a.libreoffice,
    folders: &["libreoffice"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/libreoffice/scheme.xcu");

/// The user's layer of LibreOffice's settings, in the config home, which
/// LibreOffice makes as it first starts.
const XCU: &str = "libreoffice/4/user/registrymodifications.xcu";

/// As `CurrentColorScheme` names it, and the scheme's member.
const SCHEME: &str = "tonish";

const SCHEMES: &str = "/org.openoffice.Office.UI/ColorScheme/ColorSchemes";
const COLOR_SCHEME: &str = "/org.openoffice.Office.UI/ColorScheme";
const APPEARANCE: &str = "/org.openoffice.Office.Common/Appearance";

fn put(p: &mut Put) {
    put_with(p, || super::runs("soffice.bin"));
}

/// As [`put`], with `running` for whether LibreOffice runs, which is asked
/// only where the file needs an edit.
pub(super) fn put_with(p: &mut Put, running: impl Fn() -> bool) {
    let Some(line) = p.render(TEMPLATE) else {
        return;
    };
    let xcu = p.path(XCU);
    let mut waits = false;
    let wrote = p.colours_in(&xcu, |text| {
        // A missing one is left so: LibreOffice hasn't started yet.
        let Some(text) = text else {
            return Ok(None);
        };
        let wanted = set_item(text, line.trim_end())?;
        if wanted == text {
            return Ok(None);
        }
        if waits_for(&running) {
            waits = true;
            return Ok(None);
        }
        Ok(Some(wanted))
    });
    if !wrote || waits {
        return;
    }
    p.edit(&xcu, |text| {
        let Some(text) = text else {
            return Ok(None);
        };
        let Some(text) = select(text)? else {
            return Ok(None);
        };
        if waits_for(&running) {
            return Ok(None);
        }
        Ok(Some(text))
    });
}

fn take_back(p: &mut Put) {
    take_back_with(p, || super::runs("soffice.bin"));
}

/// As [`take_back`], with `running` for whether LibreOffice runs, which is
/// asked only where the file holds something of tonish's. The selection and
/// the scheme go in one write, as they are in the one file, so that
/// LibreOffice never reads a selection of a scheme that is gone, which it
/// would take quietly for its automatic colours anyway.
fn take_back_with(p: &mut Put, running: impl Fn() -> bool) {
    p.take_out(&p.path(XCU), |text| {
        let Some(text) = text else {
            return Ok(None);
        };
        let Some(text) = taken_back(text) else {
            return Ok(None);
        };
        if waits_for(&running) {
            return Ok(None);
        }
        Ok(Some(text))
    });
}

/// Whether LibreOffice runs, as `running` tells, which an edit then waits
/// for.
fn waits_for(running: &impl Fn() -> bool) -> bool {
    let runs = running();
    if runs {
        info!("LibreOffice runs, so its colours are left until it has closed");
    }
    runs
}

/// The path and the name of what an `<item>` line sets, as
/// `/org.openoffice.Office.UI/ColorScheme` and `CurrentColorScheme`.
fn item(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix("<item oor:path=\"")?;
    let (path, rest) = rest.split_once("\">")?;
    let rest = (rest.strip_prefix("<prop oor:name=\""))
        .or_else(|| rest.strip_prefix("<node oor:name=\""))?;
    let (name, _) = rest.split_once('"')?;
    Some((path, name))
}

/// The value an `<item>` line sets, as `tonish` in
/// `…<value>tonish</value>…`.
fn value(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("<value>")?;
    rest.split_once("</value>").map(|(value, _)| value)
}

/// `text` with `line`, an `<item>` line, in place of the line that sets
/// what it sets, else before `</oor:items>`, which closes the file. Every
/// other byte stays.
fn set_item(text: &str, line: &str) -> Result<String, String> {
    let sets = item(line);
    let mut out = String::with_capacity(text.len() + line.len() + 1);
    let mut done = false;
    for each in text.split_inclusive('\n') {
        let bare = each.trim_end_matches(['\n', '\r']);
        if !done && item(bare).is_some_and(|i| Some(i) == sets) {
            out.push_str(line);
            out.push_str(&each[bare.len()..]);
            done = true;
            continue;
        }
        if !done && bare.trim() == "</oor:items>" {
            out.push_str(line);
            out.push('\n');
            done = true;
        }
        out.push_str(each);
    }
    if done {
        Ok(out)
    } else {
        Err("it has no </oor:items>".into())
    }
}

/// `text` selecting tonish's scheme, with `LibreOfficeTheme` on, in place
/// of the lines that set either, in the form LibreOffice writes them; none
/// where it does so already.
fn select(text: &str) -> Result<Option<String>, String> {
    let selected = set_item(
        text,
        &format!(
            "<item oor:path=\"{COLOR_SCHEME}\"><prop oor:name=\"CurrentColorScheme\" oor:op=\"fuse\"><value>{SCHEME}</value></prop></item>"
        ),
    )?;
    let themed = set_item(
        &selected,
        &format!(
            "<item oor:path=\"{APPEARANCE}\"><prop oor:name=\"LibreOfficeTheme\" oor:op=\"fuse\"><value>1</value></prop></item>"
        ),
    )?;
    Ok((themed != text).then_some(themed))
}

/// `text` without tonish's selection, and without its scheme. Where the
/// selection was tonish's and the scheme is there, `LibreOfficeTheme` goes
/// too, so that it takes its default, as for every app: once on, tonish
/// can't tell its own from the user's but by the scheme beside it. A scheme
/// the user selected in place of tonish's keeps it, as their scheme needs
/// it. None where the file holds nothing of tonish's.
fn taken_back(text: &str) -> Option<String> {
    let scheme = |l: &str| item(l) == Some((SCHEMES, SCHEME));
    let has_scheme = text.lines().any(scheme);
    let selection =
        |l: &str| item(l) == Some((COLOR_SCHEME, "CurrentColorScheme")) && value(l) == Some(SCHEME);
    let unselected = edit::without(text, selection);
    let theme =
        |l: &str| item(l) == Some((APPEARANCE, "LibreOfficeTheme")) && value(l) == Some("1");
    let unthemed = (unselected.as_deref())
        .filter(|_| has_scheme)
        .and_then(|t| edit::without(t, theme));
    let before = unthemed.or(unselected);
    let without = edit::without(before.as_deref().unwrap_or(text), scheme);
    without.or(before)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::path::Path;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n";
    const MISC: &str = "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"FirstRun\" oor:op=\"fuse\"><value>false</value></prop></item>\n";
    const NOCTALIA: &str = "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme/ColorSchemes\"><node oor:name=\"Noctalia\" oor:op=\"replace\"><node oor:name=\"WindowColor\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>1250067</value></prop></node></node></item>\n";
    const END: &str = "</oor:items>\n";

    /// `CurrentColorScheme` naming `scheme`, as LibreOffice writes it.
    fn selection(scheme: &str) -> String {
        format!(
            "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme\"><prop oor:name=\"CurrentColorScheme\" oor:op=\"fuse\"><value>{scheme}</value></prop></item>\n"
        )
    }

    fn theme(on: &str) -> String {
        format!(
            "<item oor:path=\"/org.openoffice.Office.Common/Appearance\"><prop oor:name=\"LibreOfficeTheme\" oor:op=\"fuse\"><value>{on}</value></prop></item>\n"
        )
    }

    /// The user's layer before tonish: their own scheme, selected.
    fn profile() -> String {
        format!("{HEAD}{MISC}{}{NOCTALIA}{END}", selection("Noctalia"))
    }

    /// tonish's scheme line, rendered with `scheme`.
    fn scheme_line(scheme: &str) -> String {
        let colours = colours(scheme);
        let p = Put::new("libreoffice", Path::new("/"), &colours, "sans-serif");
        format!("{}\n", p.render(TEMPLATE).unwrap().trim_end())
    }

    /// A config home whose user's layer holds `text`.
    fn libreoffice_home(name: &str, text: &str) -> Folder {
        let home = Folder::new(name);
        let xcu = home.path().join(XCU);
        fs::create_dir_all(xcu.parent().unwrap()).unwrap();
        fs::write(xcu, text).unwrap();
        home
    }

    fn xcu(home: &Folder) -> String {
        fs::read_to_string(home.path().join(XCU)).unwrap()
    }

    /// `put_with` with `scheme`, LibreOffice running where `runs`: whether
    /// it wrote and edited, and how often it asked whether LibreOffice
    /// runs.
    fn put_in(home: &Folder, scheme: &str, runs: bool) -> (bool, bool, u32) {
        let colours = colours(scheme);
        let mut p = Put::new("libreoffice", home.path(), &colours, "sans-serif");
        let asked = Cell::new(0);
        put_with(&mut p, || {
            asked.set(asked.get() + 1);
            runs
        });
        (p.wrote, p.edited, asked.get())
    }

    fn take_back_in(home: &Folder, runs: bool) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("libreoffice", home.path(), &colours, "sans-serif");
        take_back_with(&mut p, || runs);
        (p.wrote, p.edited)
    }

    /// The scheme before the file's end, its selection in place of the
    /// user's, and LibreOffice's own theme on, which the application
    /// colours need; asked only while the file needs a change.
    #[test]
    fn the_scheme_is_written_and_selected_while_libreoffice_is_closed() {
        let home = libreoffice_home("libreoffice-put", &profile());
        assert_eq!(put_in(&home, "Nord", false), (true, true, 2));
        let text = xcu(&home);
        assert!(text.contains(&scheme_line("Nord")), "{text}");
        assert!(text.contains(&selection("tonish")), "{text}");
        assert!(!text.contains(&selection("Noctalia")), "{text}");
        assert!(text.contains(&theme("1")), "{text}");
        assert!(text.ends_with(END), "{text}");
        assert_eq!(put_in(&home, "Nord", false), (false, false, 0), "as it was");
    }

    /// LibreOffice writes the whole file from memory as it exits, which
    /// would undo any edit made while it runs.
    #[test]
    fn while_libreoffice_runs_nothing_changes() {
        let home = libreoffice_home("libreoffice-runs", &profile());
        assert_eq!(put_in(&home, "Nord", true), (false, false, 1));
        assert_eq!(xcu(&home), profile());
        // With the scheme in place, the selection waits too.
        let placed = format!(
            "{HEAD}{MISC}{}{NOCTALIA}{}{END}",
            selection("Noctalia"),
            scheme_line("Nord")
        );
        let home = libreoffice_home("libreoffice-runs-placed", &placed);
        assert_eq!(put_in(&home, "Nord", true), (false, false, 1));
        assert_eq!(xcu(&home), placed);
    }

    /// The member as LibreOffice writes it back at its exit: its 27 groups
    /// and the 64 tonish leaves out, each nil, in one line.
    #[test]
    fn a_second_write_replaces_the_scheme_libreoffice_wrote_back_whole() {
        let nil: String = (0..64)
            .map(|n| format!("<node oor:name=\"DocColor{n}\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value xsi:nil=\"true\"/></prop></node>"))
            .collect();
        let tokyo = scheme_line("Tokyo Night");
        let written_back = tokyo.replace("</node></item>\n", &format!("{nil}</node></item>\n"));
        assert_eq!(written_back.matches("<node oor:name=").count(), 1 + 27 + 64);
        let text = format!(
            "{HEAD}{MISC}{}{written_back}{}{END}",
            selection("tonish"),
            theme("1")
        );
        let home = libreoffice_home("libreoffice-again", &text);
        assert_eq!(put_in(&home, "Nord", false), (true, false, 1));
        let want = format!(
            "{HEAD}{MISC}{}{}{}{END}",
            selection("tonish"),
            scheme_line("Nord"),
            theme("1")
        );
        assert_eq!(xcu(&home), want);
    }

    /// Every line tonish doesn't set, in its place, and the user's scheme
    /// beside tonish's.
    #[test]
    fn the_rest_of_the_file_stays_byte_for_byte() {
        let home = libreoffice_home("libreoffice-rest", &profile());
        put_in(&home, "Nord", false);
        let want = format!(
            "{HEAD}{MISC}{}{NOCTALIA}{}{}{END}",
            selection("tonish"),
            scheme_line("Nord"),
            theme("1")
        );
        assert_eq!(xcu(&home), want);
    }

    /// LibreOffice makes its user's layer as it first starts, and fills it
    /// in itself; a file without its end is left as it is too.
    #[test]
    fn a_profile_libreoffice_never_started_is_left_alone() {
        let home = Folder::new("libreoffice-never");
        fs::create_dir_all(home.path().join("libreoffice")).unwrap();
        assert_eq!(put_in(&home, "Nord", false), (false, false, 0));
        assert!(!home.path().join(XCU).exists());
        let cut = format!("{HEAD}{MISC}");
        let home = libreoffice_home("libreoffice-cut", &cut);
        assert_eq!(put_in(&home, "Nord", false), (false, false, 0));
        assert_eq!(xcu(&home), cut);
    }

    /// Its selection, its scheme and LibreOffice's own theme, which goes
    /// back to its default; the user's scheme it replaced isn't selected
    /// again, and LibreOffice falls back on its automatic colours. Not
    /// while LibreOffice runs.
    #[test]
    fn libreoffice_switched_off_loses_its_scheme_and_both_lines() {
        let home = libreoffice_home("libreoffice-take-back", &profile());
        put_in(&home, "Nord", false);
        let put = xcu(&home);
        assert_eq!(take_back_in(&home, true), (false, false));
        assert_eq!(xcu(&home), put);
        assert_eq!(take_back_in(&home, false), (false, true));
        assert_eq!(xcu(&home), format!("{HEAD}{MISC}{NOCTALIA}{END}"));
        assert_eq!(take_back_in(&home, false), (false, false), "once");
    }

    /// A scheme the user selected while tonish's was on keeps its
    /// selection, and LibreOffice's own theme, which it needs.
    #[test]
    fn a_scheme_the_user_selected_stays_at_the_take_back() {
        let home = libreoffice_home("libreoffice-user-selected", &profile());
        put_in(&home, "Nord", false);
        let selected = xcu(&home).replace(&selection("tonish"), &selection("Noctalia"));
        fs::write(home.path().join(XCU), &selected).unwrap();
        assert_eq!(take_back_in(&home, false), (false, true));
        let want = format!(
            "{HEAD}{MISC}{}{NOCTALIA}{}{END}",
            selection("Noctalia"),
            theme("1")
        );
        assert_eq!(xcu(&home), want);
    }
}
