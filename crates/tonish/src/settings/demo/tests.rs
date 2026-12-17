use super::*;
use crate::settings::areas::rows;
use crate::testing::with_pen;

const SCREEN: (f32, f32) = (1920.0, 1080.0);
const WIDTH: f32 = 640.0;

/// A demo's box, `WIDTH` wide and as high as `height` makes it.
fn frame() -> [Point; 2] {
    let a = Point::new(1200.0, 100.0);
    [a, Point::new(a.x + WIDTH, a.y + height(WIDTH, rows()))]
}

fn demoed() -> impl Iterator<Item = &'static Row> {
    rows().filter(|r| shows(r.path))
}

fn row(path: &str) -> &'static Row {
    rows().find(|r| r.path == path).unwrap()
}

/// Every tenth of a second through the longest of the animations.
fn times() -> impl Iterator<Item = f32> {
    (0..(motion::SLOWED * 10.0) as usize).map(|k| k as f32 / 10.0 + 0.05)
}

fn drawn(row: &Row, c: &Config, time: f32, held: Option<Value>, before: Option<&Value>) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| {
        draw(
            &mut scene,
            pen,
            frame(),
            row,
            c,
            SCREEN,
            time,
            1.0,
            held,
            before,
        )
    });
    scene
}

/// What a scene's shapes under the first line of names draw: their
/// colours and bounds, and their distances on a grid over each, to a
/// twentieth of a pixel.
fn picture(scene: &Scene) -> Vec<(Rgba, Vec<i32>)> {
    let top = frame()[0].y + LEGEND - 2.0;
    (scene.shapes.iter())
        .filter(|s| s.bounds()[0].y >= top)
        .map(|s| {
            let [a, b] = s.bounds();
            let mut d = vec![a.x, a.y, b.x, b.y]
                .into_iter()
                .map(|v| (v * 20.0) as i32)
                .collect::<Vec<_>>();
            for k in 0..16 * 8 {
                let (i, j) = ((k % 16) as f32 + 0.5, (k / 16) as f32 + 0.5);
                let p = Point::new(a.x + (b.x - a.x) * i / 16.0, a.y + (b.y - a.y) * j / 8.0);
                d.push((s.distance(p).clamp(-50.0, 50.0) * 20.0) as i32);
            }
            (s.color(), d)
        })
        .collect()
}

/// The settings with `row` at its least and at its most.
fn extremes(row: &Row) -> [Config; 2] {
    let ends = match row.control {
        Control::Slider(s) => {
            let s = s.on(SCREEN, Orientation::Horizontal);
            [Value::Number(s.min), Value::Number(s.max)]
        }
        control => {
            let c = control.options();
            [
                Value::Text(c[0].1.into()),
                Value::Text(c[c.len() - 1].1.into()),
            ]
        }
    };
    ends.map(|v| {
        let mut c = Config::default();
        (row.set)(&mut c, &v);
        c
    })
}

#[test]
fn only_the_motions_but_the_frames_have_an_animation() {
    for row in rows() {
        let motion = row.path.starts_with("animation") && row.path != "animation.max_fps";
        assert_eq!(shows(row.path), motion, "{}", row.path);
    }
    let paths: std::collections::HashSet<_> = demoed().map(|r| r.path).collect();
    assert_eq!(paths.len(), 18);
}

#[test]
fn every_demo_moves_and_draws_inside_its_box_all_along() {
    let [a, b] = frame();
    for row in demoed() {
        for c in [Config::default()].into_iter().chain(extremes(row)) {
            let mut pictures: Vec<_> = (times().step_by(3))
                .map(|t| drawn(row, &c, t, None, None))
                .inspect(|scene| {
                    for s in &scene.shapes {
                        let [p0, p1] = s.bounds();
                        let inside = p0.x >= a.x - 2.0
                            && p0.y >= a.y - 2.0
                            && p1.x <= b.x + 2.0
                            && p1.y <= b.y + 2.0;
                        assert!(inside, "{}: {p0:?} {p1:?} out of its box", row.path);
                    }
                })
                .map(|scene| picture(&scene))
                .collect();
            pictures.dedup();
            assert!(pictures.len() > 1, "{}: never moves", row.path);
        }
    }
}

#[test]
fn a_demo_differs_at_its_setting_s_least_and_most() {
    for row in demoed() {
        let [lo, hi] = extremes(row);
        let differs = times().step_by(3).any(|t| {
            picture(&drawn(row, &lo, t, None, None)) != picture(&drawn(row, &hi, t, None, None))
        });
        assert!(differs, "{}: the same at its least and its most", row.path);
    }
}

/// With the settings as they are, every motion's demo shows the panel in
/// the same place at the same moment: only what each marks differs. So do
/// the liquid's, close up, those of them slowed as it parts, and the
/// panel's.
#[test]
fn every_motion_s_demo_is_the_same_journey() {
    let c = Config::default();
    // The bar and the panel, which are the large shapes: not the marks,
    // the pointer, its thread or the panel's contents.
    let journey = |scene: &Scene| -> Vec<[i32; 4]> {
        (scene.shapes.iter())
            .map(|s| s.bounds())
            .filter(|[a, b]| b.x - a.x > 60.0 && b.y - a.y > 20.0)
            .map(|[a, b]| [a.x, a.y, b.x, b.y].map(|v| (v * 4.0) as i32))
            .collect()
    };
    for lasts in [
        motion::JOURNEY,
        motion::PULLED,
        motion::SLOWED,
        motion::MOVED,
    ] {
        let same: Vec<_> = (demoed().filter(|r| r.path != "animation"))
            .filter(|r| plan(r.path).unwrap().1 == lasts)
            .collect();
        assert!(same.len() > 1);
        for time in [0.1, 0.6, 1.2, 1.8, 2.6] {
            let journeys: Vec<_> = (same.iter())
                .map(|row| journey(&drawn(row, &c, time, None, None)))
                .collect();
            assert!(!journeys[0].is_empty());
            assert!(journeys.windows(2).all(|w| w[0] == w[1]), "at {time}");
        }
    }
}

#[test]
fn the_presets_show_side_by_side_in_their_buttons_order_the_user_s_named() {
    let c = Config::default();
    let presets = row("animation");
    let names: Vec<String> = (pictures(presets, &c, SCREEN, None, None).into_iter())
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, ["Snappy", "Calm", "Default · yours", "Jelly"]);
    // Settings that are none of them come first, as the user's own.
    let mut own = c.clone();
    own.animation.wobble.amount = 0.7;
    let shown = pictures(presets, &own, SCREEN, None, None);
    assert_eq!(shown.len(), 5);
    assert!(shown[0].1.ends_with("· yours"));
}

/// With a fifth, the user's own, they keep in the room four of them have.
#[test]
fn the_user_s_own_motions_and_the_presets_fit_in_the_presets_room() {
    let mut own = Config::default();
    own.animation.wobble.amount = 0.7;
    let presets = row("animation");
    let [a, b] = frame();
    let high = height(b.x - a.x, [presets]);
    for s in &drawn(presets, &own, 1.0, None, None).shapes {
        let [p0, p1] = s.bounds();
        assert!(p0.x >= a.x - 2.0 && p1.x <= b.x + 2.0, "{p0:?} {p1:?}");
        assert!(p1.y <= a.y + high + 2.0, "{p1:?} past {high}");
    }
}

/// A liquid to try shows beside the liquid as it is, and not beside
/// itself once it is picked.
#[test]
fn a_liquid_under_the_pointer_shows_beside_the_user_s() {
    let c = Config::default();
    let text = |s: &str| Value::Text(s.into());
    let names = |tried: Option<Value>| pictures(row("animation.liquid"), &c, SCREEN, tried, None);
    assert_eq!(names(None), [(text("Default"), "Now".into())]);
    let honey = names(Some(text("Honey")));
    assert_eq!(honey[0], (text("Default"), "Now".into()));
    assert_eq!(honey[1], (text("Honey"), "Try".into()));
    assert_eq!(names(Some(text("Default"))).len(), 1);
}

#[test]
fn a_motion_shows_itself_now_and_before_and_after_a_change() {
    let c = Config::default();
    let wobble = row("animation.wobble.amount");
    let names =
        |held, before| -> Vec<(Value, String)> { pictures(wobble, &c, SCREEN, held, before) };
    assert_eq!(names(None, None), [(Value::Number(1.0), "Now".into())]);
    // While its slider is held, as it is and as the pointer has it.
    let held = names(Some(Value::Number(1.6)), None);
    assert_eq!(held[0], (Value::Number(1.0), "Before".into()));
    assert_eq!(held[1], (Value::Number(1.6), "After".into()));
    // Let go, as it was and as it is now.
    let was = Value::Number(0.4);
    let after = names(None, Some(&was));
    assert_eq!(after[0], (was.clone(), "Before".into()));
    assert_eq!(after[1], (Value::Number(1.0), "After".into()));
    // Reset to what it was, there is nothing to compare.
    assert_eq!(names(None, Some(&Value::Number(1.0))).len(), 1);
}

#[test]
fn the_pictures_compared_show_at_one_size_the_farthest_s() {
    let c = Config::default();
    let distance = row("animation.detaching.distance");
    let held = pictures(distance, &c, SCREEN, Some(Value::Number(290.0)), None);
    assert_eq!(farthest(distance, &c, &held), 290.0);
    let short = pictures(distance, &c, SCREEN, Some(Value::Number(40.0)), None);
    assert_eq!(
        farthest(distance, &c, &short),
        c.animation.detaching.distance
    );
    // A setting that pulls no further has the user's distance.
    let wobble = row("animation.wobble.amount");
    let shown = pictures(wobble, &c, SCREEN, Some(Value::Number(1.6)), None);
    assert_eq!(farthest(wobble, &c, &shown), c.animation.detaching.distance);
}

// ── The wallpaper ────────────────────────────────────────────────────────────

/// Has the pictures show a wallpaper whose colour says where on the
/// monitor each of its pixels is: red across, from 0 at the left side to
/// 255 at the right, and green down.
fn pretend_wallpaper() {
    wallpaper::pretend_picture((480, 270), SCREEN, |x, y| {
        [(x * 255 / 479) as u8, (y * 255 / 269) as u8, 0, 255]
    });
}

/// A picture as drawn: its corner, its size in pixels, and where on the
/// monitor of [`pretend_wallpaper`] its first and last pixels are, in
/// tonish's pixels.
type Shown = (Point, (usize, usize), [(f32, f32); 2]);

/// Each picture larger than an icon in `scene`.
fn wallpapers(scene: &Scene) -> Vec<Shown> {
    (scene.shapes.iter())
        .filter_map(|s| {
            let px = s.pixels().filter(|px| px.size.0.min(px.size.1) > 32)?;
            let on = |i: usize| {
                let (r, g) = (px.rgba[i * 4], px.rgba[i * 4 + 1]);
                (r as f32 / 255.0 * SCREEN.0, g as f32 / 255.0 * SCREEN.1)
            };
            let last = px.size.0 * px.size.1 - 1;
            Some((s.bounds()[0], px.size, [on(0), on(last)]))
        })
        .collect()
}

/// Inside its bezel, under its bar and panel, each picture shows the part
/// of the monitor its view holds, from its top left corner, at one scale
/// across and down, and short of the monitor's middle, the more of it the
/// further its panel is pulled; the presets' each the same.
#[test]
fn a_motion_s_picture_shows_the_part_of_the_wallpaper_its_view_holds() {
    pretend_wallpaper();
    let [a, b] = frame();
    for (path, count) in [("animation.detaching.pull", 1), ("animation", 4)] {
        let scene = drawn(row(path), &Config::default(), 1.0, None, None);
        let shown = wallpapers(&scene);
        assert_eq!(shown.len(), count, "{path}");
        let (at, size, [first, last]) = shown[0];
        let stage = Point::new(a.x + BEZEL, a.y + LEGEND + BEZEL);
        assert!((at.x - stage.x).abs() <= 0.5 && (at.y - stage.y).abs() <= 0.5);
        assert!(at.x + (size.0 as f32) < b.x, "{path}: {at:?} {size:?}");
        assert!(first.0 < 8.0 && first.1 < 8.0, "{path}: {first:?}");
        let (across, down) = (last.0 / size.0 as f32, last.1 / size.1 as f32);
        assert!((across / down - 1.0).abs() < 0.1, "{path}: {across} {down}");
        assert!(last.0 < SCREEN.0 / 2.0, "{path}: {last:?}");
        let same = shown
            .iter()
            .all(|&(_, s, ends)| (s, ends) == (size, [first, last]));
        assert!(same, "{path}: {shown:?}");
    }
    // A panel pulled further needs a view of more of the monitor.
    let near = drawn(
        row("animation.detaching.pull"),
        &Config::default(),
        1.0,
        None,
        None,
    );
    let [_, far] = extremes(row("animation.detaching.distance"));
    let far = drawn(row("animation.detaching.pull"), &far, 1.0, None, None);
    let [(_, _, [_, near]), (_, _, [_, far])] = [wallpapers(&near)[0], wallpapers(&far)[0]];
    assert!(
        far.0 > near.0 + 50.0 && far.1 > near.1 + 50.0,
        "{near:?} {far:?}"
    );
}

/// Without a wallpaper, each picture lies on the desk over its whole
/// stage, with no picture over it.
#[test]
fn without_a_wallpaper_a_motion_s_picture_keeps_the_desk() {
    let [a, _] = frame();
    let desk = with_pen(|pen| desk(pen.theme));
    let scene = drawn(
        row("animation.wobble.amount"),
        &Config::default(),
        1.0,
        None,
        None,
    );
    assert!(wallpapers(&scene).is_empty());
    let stage = Point::new(a.x + BEZEL, a.y + LEGEND + BEZEL);
    let on_desk = (scene.shapes.iter()).any(|s| {
        let [p0, p1] = s.bounds();
        s.color() == desk
            && (p0.x - stage.x).abs() < 0.5
            && (p0.y - stage.y).abs() < 0.5
            && p1.x > p0.x + 100.0
    });
    assert!(on_desk);
}
