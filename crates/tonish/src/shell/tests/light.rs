//! The lights round the border's line as the shell runs them: where they
//! are, which surfaces draw them and ask for frames, where they stand
//! still, and the popup that draws them while a card is out.

use std::time::Duration;

use super::*;

/// A line 2 wide round a frame 8 wide, the clock alone on the bar, and
/// lights in magenta, which nothing else is drawn in, with the settings
/// `light`.
fn lit(light: &str) -> String {
    format!(
        r##"return {{ border = 2, frame = {{ width = 8 }},
            widgets = {{ left = {{}}, center = {{ "clock" }}, right = {{}} }},
            border_light = {{ color = "#ff00ff", {light} }} }}"##
    )
}

/// Settings `source` on DP-1, its lights stepped once.
fn running(source: &str) -> Shell {
    let mut shell = shell_on_dp1(source);
    shell.to_redraw();
    shell
}

/// DP-1's surfaces with a line: the frame's tiles and the bar, each with
/// where its corner lies on the monitor.
fn lined(shell: &Shell) -> Vec<(On, Point)> {
    let m = &shell.monitors[&DP1];
    let size = m.size();
    (m.screen.pieces(size).iter().enumerate())
        .filter_map(|(i, piece)| {
            let origin = match piece {
                Piece::Tile(tile) => tile.landed(m.config.scale)[0],
                Piece::Panel(p) => m.shows(p)[0],
                Piece::Room(..) | Piece::Corner(..) => return None,
            };
            Some((On::Surface(DP1, SurfaceId(i)), origin))
        })
        .collect()
}

/// The boxes of the lights `scene` draws, moved by `origin`.
fn lights_in(scene: &Scene, origin: Point) -> Vec<[Point; 2]> {
    let magenta = |c: renderer::Rgba| (c.r, c.g, c.b) == (255, 0, 255);
    (scene.shapes.iter())
        .filter(|s| magenta(s.color()))
        .map(|s| {
            s.bounds()
                .map(|p| Point::new(p.x + origin.x, p.y + origin.y))
        })
        .collect()
}

/// The lights DP-1's surfaces draw at `time`, each with its surface and
/// its box on the monitor.
fn lights_at(shell: &mut Shell, time: Instant) -> Vec<(On, [Point; 2])> {
    let mut lights = Vec::new();
    for (on, origin) in lined(shell) {
        let scene = paint_at(shell, on, time);
        lights.extend(lights_in(&scene, origin).into_iter().map(|b| (on, b)));
    }
    lights
}

/// The middle of the box round `lights`: one light as the surfaces it is
/// over draw it between them, a tile of the frame and the tile beside it
/// that has the room for its glow.
fn middle(lights: &[(On, [Point; 2])]) -> Point {
    let all = || lights.iter().flat_map(|(_, b)| b);
    let least = |f: fn(&Point) -> f32| all().map(f).fold(f32::MAX, f32::min);
    let most = |f: fn(&Point) -> f32| all().map(f).fold(f32::MIN, f32::max);
    Point::new(
        (least(|p| p.x) + most(|p| p.x)) / 2.0,
        (least(|p| p.y) + most(|p| p.y)) / 2.0,
    )
}

/// The surfaces that draw any of `lights`.
fn surfaces(lights: &[(On, [Point; 2])]) -> Vec<On> {
    lights.iter().map(|(on, _)| *on).collect()
}

/// One light starts in the middle of the frame's side away from the bar,
/// and runs along it: a tenth of a second later it is 60 further.
#[test]
fn a_light_moves_its_speed_along_the_track_each_second() {
    let mut shell = running(&lit("count = 1, speed = 600"));
    let now = Instant::now();
    let first = lights_at(&mut shell, now);
    let later = lights_at(&mut shell, now + Duration::from_millis(100));
    assert!(!first.is_empty() && !later.is_empty());
    let (a, b) = (middle(&first), middle(&later));
    assert!(((a.x - b.x).abs() - 60.0).abs() < 1.5, "{a:?} to {b:?}");
    assert!((a.y - b.y).abs() < 0.5, "along the side");
    assert!((a.x - 960.0).abs() < 120.0, "{a:?}");
    // The other way round with `clockwise` off.
    let mut other = running(&lit("count = 1, speed = 600, clockwise = false"));
    let now = Instant::now();
    let first = lights_at(&mut other, now);
    let later = lights_at(&mut other, now + Duration::from_millis(100));
    let (c, d) = (middle(&first), middle(&later));
    assert!(((c.x - d.x) + (a.x - b.x)).abs() < 1.5, "{c:?} to {d:?}");
}

/// Round a frame and a bar that are the same on the left and the right,
/// the second light is across the monitor from the first, and runs the
/// other way there.
#[test]
fn two_lights_run_half_the_track_apart() {
    let mut shell = running(&lit("count = 2"));
    let lights = lights_at(&mut shell, Instant::now());
    let (low, high): (Vec<_>, Vec<_>) = lights.iter().partition(|(_, b)| b[0].y > 540.0);
    assert!(!low.is_empty() && !high.is_empty(), "{lights:?}");
    let (a, b) = (middle(&low), middle(&high));
    assert!((a.x + b.x - 1920.0).abs() < 8.0, "{a:?} and {b:?}");
    assert!((a.y - b.y).abs() > 900.0, "{a:?} and {b:?}");
    let (low, high) = (surfaces(&low), surfaces(&high));
    assert!(
        low.iter().all(|on| !high.contains(on)),
        "on surfaces of their own"
    );
}

#[test]
fn only_the_surfaces_a_light_is_over_animate() {
    let mut shell = running(&lit("count = 1"));
    let lights = lights_at(&mut shell, Instant::now());
    let over = surfaces(&lights);
    let lined = lined(&shell);
    assert!(!over.is_empty() && lined.len() > over.len());
    for (on, _) in lined {
        let is = over.contains(&on);
        assert_eq!(shell.animating(on), is, "{on:?}");
        assert_eq!(shell.light_moves(on), is, "{on:?}");
        assert_eq!(shell.max_fps(on), is.then_some(30.0), "{on:?}");
    }
    assert!(
        shell.light_due().is_some(),
        "for the surface it comes onto next"
    );
}

/// At 3000 pixels a second, a light 20 long is off the side it started
/// on, 1920 long, well within half a second.
#[test]
fn a_surface_the_light_has_left_is_drawn_once_more_without_it() {
    let mut shell = running(&lit("count = 1, speed = 3000, length = 20"));
    let start = lights_at(&mut shell, Instant::now());
    let left = surfaces(&start);
    assert!(!left.is_empty() && left.iter().all(|on| shell.animating(*on)));
    std::thread::sleep(Duration::from_millis(450));
    let Redraw::Surfaces(again) = shell.to_redraw() else {
        panic!("only the surfaces it left and came onto");
    };
    assert!(left.iter().all(|on| again.contains(on)), "once more");
    assert!(left.iter().all(|on| !shell.animating(*on)));
    let now = lights_at(&mut shell, Instant::now());
    assert!(now.iter().all(|(on, _)| !left.contains(on)), "without it");
    assert!(!now.is_empty(), "on the next surface");
    assert!(
        left.iter().all(|on| !redraws(&mut shell, *on)),
        "and not again"
    );
}

/// Whether nothing of DP-1's lights is drawn, and nothing asks for
/// frames or a wake for them.
fn still(shell: &mut Shell) -> bool {
    shell.to_redraw();
    let none = lights_at(shell, Instant::now()).is_empty();
    let asked = lined(shell).iter().any(|(on, _)| shell.light_moves(*on));
    none && !asked && shell.light_due().is_none()
}

#[test]
fn the_light_stands_still_on_battery_under_a_fullscreen_window_and_in_the_game_mode() {
    let mut shell = running(&lit("count = 1"));
    assert!(!still(&mut shell));
    let before = middle(&lights_at(&mut shell, Instant::now()));
    shell.message("gamemode on");
    assert!(still(&mut shell), "in the game mode");
    std::thread::sleep(Duration::from_millis(300));
    shell.message("gamemode off");
    assert!(!still(&mut shell));
    // From where it stood: the 300 ms would have taken it 180 further.
    let after = middle(&lights_at(&mut shell, Instant::now()));
    assert!((after.x - before.x).abs() < 90.0, "{before:?} to {after:?}");
    hyprland("DP-1", &["DP-1"]);
    assert!(still(&mut shell), "under a fullscreen window");
    hyprland("DP-1", &[]);
    assert!(!still(&mut shell));
    assert!(shell.light_reads_battery());
    crate::widgets::battery::stand_in();
    assert!(still(&mut shell), "on battery");
}

#[test]
fn with_on_battery_it_runs_on_battery() {
    let mut shell = running(&lit("count = 1, on_battery = true"));
    crate::widgets::battery::stand_in();
    assert!(!still(&mut shell));
    assert!(!shell.light_reads_battery(), "UPower isn't followed for it");
}

#[test]
fn without_a_border_or_a_count_nothing_animates() {
    for source in [
        lit("count = 0"),
        lit("count = 1").replace("border = 2", "border = 0"),
    ] {
        let mut shell = running(&source);
        assert!(still(&mut shell), "{source}");
        assert!(shell.lights.is_empty(), "{source}");
        assert!(lined(&shell).iter().all(|(on, _)| !shell.animating(*on)));
    }
}

/// Once the popup has shown a frame with the lights, it draws them, round
/// the card too, and the surfaces under it draw none.
#[test]
fn while_a_card_is_out_the_popup_draws_the_lights_and_the_surfaces_under_it_none() {
    let mut shell = panel_opening_on(&lit("count = 1"));
    shell.to_redraw();
    let scene = play(&mut shell, 1.5);
    assert_eq!(lights_in(&scene, Point::default()).len(), 1);
    shell.to_redraw();
    assert!(
        !lights_at(&mut shell, Instant::now()).is_empty(),
        "until it has shown one"
    );
    shell.drew(POPUP, FRAME);
    shell.to_redraw();
    assert!(lights_at(&mut shell, Instant::now()).is_empty());
    assert!(shell.animating(POPUP) && shell.light_moves(POPUP));
    assert!(lined(&shell).iter().all(|(on, _)| !shell.light_moves(*on)));
    let scene = paint(&mut shell, POPUP);
    assert_eq!(lights_in(&scene, Point::default()).len(), 1);
}

/// The outline round a card is walked from the frame and the bar as well:
/// under a card at rest, a frame 16 wider has the light on its new line.
#[test]
fn the_lights_round_a_card_follow_a_change_of_the_settings() {
    let saved = Saved::new("light-follows-settings", &lit("count = 1"));
    let mut shell = saved.shell();
    let bar = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    shell.to_redraw();
    shell.drew(POPUP, FRAME);
    shell.to_redraw();
    let light = |shell: &mut Shell| {
        let scene = paint(shell, POPUP);
        let lights = lights_in(&scene, Point::default());
        assert_eq!(lights.len(), 1);
        middle(&[(POPUP, lights[0])])
    };
    let before = light(&mut shell);
    saved.save(
        &mut shell,
        &lit("count = 1").replace("width = 8", "width = 24"),
    );
    shell.to_redraw();
    let after = light(&mut shell);
    assert!(
        (before.y - after.y - 16.0).abs() < 1.0,
        "{before:?} to {after:?}"
    );
}
