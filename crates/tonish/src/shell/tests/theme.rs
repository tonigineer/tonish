use renderer::Rgba;

use super::*;
use crate::theme::FADE as THEME_FADE;
use crate::theme::{apps, roles, schemes};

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
    assert!(shell.animating(bar()), "and draws each step at a frame");
    // Once the crossing's time has passed, it is there, and stops.
    let (from, _) = shell.theme_from.take().unwrap();
    shell.theme_from = Some((from, Instant::now() - THEME_FADE));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
    assert_eq!(shell.theme, to);
    assert!(shell.theme_from.is_none());
}

/// Settings with `theme`, and nothing on the bar or in the corner, whose
/// changes would ask for draws, frames and timers of their own.
fn bare(theme: &str) -> String {
    format!(
        "return {{ widgets = {{ left = {{}}, center = {{}}, right = {{}} }}, \
         hud = {{ show = false }}, theme = {{ {theme} }} }}"
    )
}

/// A shell whose colours have just begun to cross over from Tonish's light
/// to Nord's dark, and every surface it shows on DP-1.
fn crossing_over(name: &str) -> (Saved, Shell, Vec<On>) {
    let saved = Saved::new(name, &bare("mode = Mode.Light"));
    let mut shell = saved.shell();
    let mut ons: Vec<On> = (0..names(&mut shell).len())
        .map(|i| On::Surface(OutputId(1), SurfaceId(i)))
        .collect();
    ons.push(POPUP);
    shell.to_redraw();
    assert!(ons.iter().all(|&on| !shell.animating(on)));
    assert_eq!(shell.wake(), None);
    saved.save(&mut shell, &bare("scheme = \"Nord\", mode = Mode.Dark"));
    assert!(shell.theme_from.is_some());
    (saved, shell, ons)
}

/// Moves the crossing over on to `t` of its time, from 0 to 1.
fn crossed_over_to(shell: &mut Shell, t: f32) {
    let (from, _) = shell.theme_from.take().unwrap();
    shell.theme_from = Some((from, Instant::now() - THEME_FADE.mul_f32(t)));
}

fn crossed_over(shell: &mut Shell) {
    crossed_over_to(shell, 1.0);
}

#[test]
fn a_crossover_asks_for_everything_once_at_its_start_and_once_at_its_end() {
    let (_saved, mut shell, _) = crossing_over("theme-redraw");
    assert_eq!(shell.to_redraw(), Redraw::Everything, "its start");
    let start = shell.theme.clone();
    crossed_over_to(&mut shell, 0.5);
    assert_eq!(
        shell.to_redraw(),
        Redraw::Nothing,
        "the frames draw the rest"
    );
    assert_ne!(shell.theme, start, "though the colours moved on");
    crossed_over(&mut shell);
    assert_eq!(shell.to_redraw(), Redraw::Everything, "its end");
    assert_eq!(shell.to_redraw(), Redraw::Nothing);
}

#[test]
fn every_surface_animates_during_a_crossover() {
    let (_saved, mut shell, ons) = crossing_over("theme-animates");
    shell.to_redraw();
    for &on in &ons {
        assert!(shell.animating(on), "{on:?}");
    }
    crossed_over(&mut shell);
    shell.to_redraw();
    for &on in &ons {
        assert!(!shell.animating(on), "{on:?}");
    }
}

#[test]
fn a_crossover_sets_no_timer() {
    let (_saved, mut shell, _) = crossing_over("theme-timer");
    shell.to_redraw();
    assert_eq!(shell.wake(), None);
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

/// Halfway through a crossover from Tonish's light to Nord's dark, a line
/// in the scheme's accent is in the accent halfway between the two, as the
/// rest of the bar is.
#[test]
fn a_border_colour_that_follows_the_scheme_crosses_over_with_it() {
    let lined = |theme: &str| {
        format!(
            "return {{ border = 4, border_color = \"accent\", bar = {{ thickness = 44 }}, \
             widgets = {{ left = {{}}, center = {{}}, right = {{}} }}, theme = {{ {theme} }} }}"
        )
    };
    let saved = Saved::new("border-color", &lined("mode = Mode.Light"));
    let mut shell = saved.shell();
    let from = shell.theme.primary;
    saved.save(&mut shell, &lined("scheme = \"Nord\", mode = Mode.Dark"));
    let to = shell.theme_to.primary;
    crossed_over_to(&mut shell, 0.5);
    shell.to_redraw();
    let between = shell.theme.primary;
    assert!(between != from && between != to, "{between:?}");
    let scene = paint(&mut shell, bar());
    let p = renderer::snapshot::Picture::paint((1920.0, 48.0), 1.0, &scene.shapes);
    let line = crate::testing::at(&p.px, p.w as usize, (960, 46));
    assert_eq!(line, [between.r, between.g, between.b, 255]);
}

/// Once as the shell starts, so that a file missing or edited since is
/// put right, then once for each change of the colours, the side shown
/// too, and none for a change of anything else.
#[test]
fn a_scheme_change_asks_for_the_apps_colours_once() {
    let on = "apps = { kitty = true }";
    let saved = Saved::new("theme-apps", &bare(&format!("mode = Mode.Dark, {on}")));
    let mut shell = saved.shell();
    let first = apps::taken().expect("asked as it starts");
    assert!(first.apps.kitty && !first.apps.gtk && !first.reload);
    let tonish = schemes::named(schemes::TONISH);
    assert_eq!(first.colours.dark, roles::expand(&tonish.dark, true));
    assert!(!first.colours.shows_light);
    let nord = format!("scheme = \"Nord\", mode = Mode.Dark, {on}");
    saved.save(&mut shell, &bare(&nord));
    let job = apps::taken().expect("asked at the change");
    let to = schemes::named("Nord");
    assert_eq!(job.colours.dark, roles::expand(&to.dark, true));
    assert_eq!(job.colours.light, roles::expand(&to.light, false));
    assert_eq!(apps::taken(), None, "once");
    saved.save(
        &mut shell,
        &bare(&format!("{nord}, wallpaper = \"/a/picture.png\"")),
    );
    assert_eq!(apps::taken(), None, "the colours are the same");
    let light = format!("scheme = \"Nord\", mode = Mode.Light, {on}");
    saved.save(&mut shell, &bare(&light));
    assert!(
        apps::taken()
            .expect("asked for the light side")
            .colours
            .shows_light
    );
}

/// Switching one off asks too, so that its colours are taken back.
#[test]
fn switching_an_app_on_or_off_asks_without_a_scheme_change() {
    let saved = Saved::new("theme-app-on", &bare("mode = Mode.Dark"));
    let mut shell = saved.shell();
    let first = apps::taken().expect("asked as it starts, with no app on");
    assert!(!first.apps.gtk && !first.apps.kitty);
    saved.save(&mut shell, &bare("mode = Mode.Dark, apps = { gtk = true }"));
    let job = apps::taken().expect("asked for GTK");
    assert!(job.apps.gtk && !job.apps.kitty);
    let both = "mode = Mode.Dark, apps = { gtk = true, kitty = true }";
    saved.save(&mut shell, &bare(both));
    let job = apps::taken().expect("asked for kitty");
    assert!(job.apps.gtk && job.apps.kitty);
    saved.save(
        &mut shell,
        &bare("mode = Mode.Dark, apps = { kitty = true }"),
    );
    let job = apps::taken().expect("asked for GTK switched off");
    assert!(!job.apps.gtk && job.apps.kitty);
    assert_eq!(apps::taken(), None, "once");
}

/// The side shown crosses over to its override and the apps take it, as
/// at a scheme picked; an override of the other side alone changes only
/// the apps', which hold both sides.
#[test]
fn a_changed_override_crosses_over_as_a_changed_scheme_does() {
    let on = "mode = Mode.Dark, apps = { kitty = true }";
    let saved = Saved::new("theme-override", &bare(on));
    let mut shell = saved.shell();
    apps::taken().expect("asked as it starts");
    let (black, white) = (Rgba::from_hex(0x000000, 1.0), Rgba::from_hex(0xffffff, 1.0));
    let dark = format!("{on}, overrides = {{ dark = {{ surface = \"#000000\" }} }}");
    saved.save(&mut shell, &bare(&dark));
    assert_eq!(shell.theme_to.surface, black);
    assert!(shell.theme_from.is_some());
    assert_ne!(shell.theme.surface, black, "it crosses over, not at once");
    let job = apps::taken().expect("asked at the change");
    assert_eq!(job.colours.dark.get("background"), Some(black));
    crossed_over(&mut shell);
    shell.to_redraw();
    let light = format!(
        "{on}, overrides = {{ dark = {{ surface = \"#000000\" }}, \
         light = {{ surface = \"#ffffff\" }} }}"
    );
    saved.save(&mut shell, &bare(&light));
    assert!(shell.theme_from.is_none(), "the dark side is as it was");
    assert_eq!(shell.theme.surface, black);
    let job = apps::taken().expect("asked for the light side's");
    assert_eq!(job.colours.light.get("background"), Some(white));
}
