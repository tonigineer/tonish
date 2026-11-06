use super::super::THEME_FADE;
use super::*;
use crate::theme::schemes;

#[test]
fn the_first_monitor_takes_its_colours_at_once_and_a_change_crosses_over() {
    let saved = Saved::new("theme", "return { theme = { mode = Mode.Light } }");
    let mut shell = saved.shell();
    assert_eq!(shell.theme, schemes::named(schemes::TONISH).light.theme);
    assert!(shell.theme_from.is_none(), "nothing to cross over from yet");
    let nord = "return { theme = { scheme = \"Nord\", mode = Mode.Dark } }";
    assert!(saved.save(&mut shell, nord));
    let to = schemes::named("Nord").dark.theme;
    assert_eq!(shell.theme_to, to);
    assert_ne!(shell.theme, to, "it crosses over, not at once");
    assert!(shell.wake().is_some(), "and wakes for each step");
    // Once the crossing's time has passed, it is there, and stops.
    let (from, _) = shell.theme_from.take().unwrap();
    shell.theme_from = Some((from, Instant::now() - THEME_FADE));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
    assert_eq!(shell.theme, to);
    assert!(shell.theme_from.is_none());
}

#[test]
fn a_mode_of_its_own_forgets_the_desktop_s_until_it_follows_it_again() {
    let saved = Saved::new("theme-mode", "return { theme = { mode = Mode.Dark } }");
    let mut shell = saved.shell();
    assert_eq!(shell.desktop_light, None, "never asked");
    shell.desktop_light = Some(true);
    assert!(saved.save(&mut shell, "return { theme = { mode = Mode.Light } }"));
    assert_eq!(shell.desktop_light, None);
}
