//! The updates' panel, which the shell closes once an update has ended
//! well on it with When It Ends set to Close, and the updates' message.

use super::*;
use crate::config::UpdateEnd;
use crate::widgets::updates;

const UPDATES: &str = r#"return { widgets = { right = { "updates", "clock" } } }"#;

fn open(shell: &Shell, name: &'static str) -> bool {
    shell.shows(Content::Widget(name))
}

/// Once, so that the panel opened again stays open, and only the updates'
/// own; and never after a failure, so that what went wrong can be read.
#[test]
fn close_closes_the_panel_once_and_a_failure_stays() {
    let mut shell = shell_on_dp1(UPDATES);
    click_on_bar(&mut shell, updates::NAME);
    assert!(open(&shell, updates::NAME));
    for (code, ended) in [(1, UpdateEnd::Close), (0, UpdateEnd::Back)] {
        updates::stand_in_end(code, ended);
        shell.to_redraw();
        assert!(open(&shell, updates::NAME), "{code} with {ended:?}");
    }
    updates::stand_in_end(0, UpdateEnd::Close);
    shell.to_redraw();
    assert!(!open(&shell, updates::NAME), "closed");
    click_on_bar(&mut shell, updates::NAME);
    shell.to_redraw();
    assert!(open(&shell, updates::NAME), "once");
    click_on_bar(&mut shell, "clock");
    assert!(open(&shell, "clock"));
    updates::stand_in_end(0, UpdateEnd::Close);
    shell.to_redraw();
    assert!(open(&shell, "clock"), "another widget's panel");
    click_on_bar(&mut shell, updates::NAME);
    shell.to_redraw();
    assert!(open(&shell, updates::NAME), "taken by then");
}

/// From its widget where a bar holds it, and from the middle of the bar
/// where none does.
#[test]
fn the_updates_message_opens_and_closes_its_panel() {
    for source in [UPDATES.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        assert_eq!(shell.message("updates open").text, "ok", "{source}");
        assert!(open(&shell, updates::NAME), "{source}");
        play(&mut shell, 1.5);
        assert_eq!(shell.message("updates toggle").text, "closed");
        assert_eq!(shell.message("updates toggle").text, "opened");
        assert_eq!(shell.message("updates close").text, "ok");
        assert!(!open(&shell, updates::NAME), "{source}");
    }
}

/// What the widget shows, whether a bar holds it or not, which before the
/// first check is that there was none; the widget's tests go through the
/// counts.
#[test]
fn the_updates_message_prints_what_waits() {
    for source in [UPDATES.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        let none = "not checked yet";
        assert_eq!(shell.message("updates").text, none, "{source}");
        assert_eq!(shell.message("updates show").text, none, "{source}");
    }
}
