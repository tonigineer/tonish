//! The updates' panel, which the shell closes once an update has ended
//! well on it with When It Ends set to Close.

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
