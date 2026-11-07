use super::*;
use crate::settings::pages::rows;
use crate::testing::with_pen;

const SCREEN: (f32, f32) = (1920.0, 1080.0);
const BOX: [Point; 2] = [
    Point {
        x: 1500.0,
        y: 100.0,
    },
    Point {
        x: 1500.0 + 400.0,
        // As high as `height` makes it, for the monitor's shape.
        y: 100.0 + LEGEND + CAPTION + 2.0 * BEZEL + (400.0 - 2.0 * BEZEL) * 9.0 / 16.0,
    },
];

/// Whether `row` goes without a demo: the widgets' places on the bar, whose
/// chips show them, dragged rather than set; the About page's figures,
/// which set nothing; how this run of tonish draws, which every surface
/// shows at once; the terminal, whose window no picture shows; and a
/// widget's own capsule, which the capsules' demo shows round every widget.
fn undemoed(row: &Row) -> bool {
    matches!(row.control, Control::Widgets(_) | Control::Board(_))
        || row.path.starts_with("session.")
        || row.path == "launcher.run.terminal"
        || row.path.ends_with(".capsule")
}

fn demoed() -> impl Iterator<Item = &'static Row> {
    rows().filter(|r| !undemoed(r))
}

/// Every tenth of a second for nine seconds, through every example.
fn times() -> impl Iterator<Item = f32> {
    (0..90).map(|k| k as f32 / 10.0 + 0.05)
}

fn drawn(row: &Row, c: &Config, time: f32) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| draw(&mut scene, pen, BOX, row, c, SCREEN, time, 1.0, false));
    scene
}

/// What a scene's shapes under the legend draw: their colours and
/// bounds, and their distances on a grid over each, to a twentieth of a
/// pixel.
fn picture(scene: &Scene) -> Vec<(Rgba, Vec<i32>)> {
    (scene.shapes.iter())
        .filter(|s| s.bounds()[0].y >= BOX[0].y + LEGEND - 2.0)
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
        Control::Toggle => [Value::Bool(false), Value::Bool(true)],
        Control::Text { .. } | Control::Font => {
            let c = row.control.examples();
            [
                Value::Text(c[0].1.into()),
                Value::Text(c[c.len() - 1].1.into()),
            ]
        }
        Control::Picker(_) => [
            Value::Text(Look::ALL[0].value().into()),
            Value::Text(Look::ALL[9].value().into()),
        ],
        Control::Scheme => {
            let all = crate::theme::schemes::all();
            let name = |i: usize| Value::Text(all[i].name.clone());
            [name(0), name(all.len() - 1)]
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
fn every_setting_has_a_demo_and_says_what_it_does() {
    for row in rows() {
        let demoed = !undemoed(row);
        assert_eq!(plan(row.path).is_some(), demoed, "{}: no demo", row.path);
        // The About page's figures are no setting, and say nothing.
        if !matches!(row.control, Control::Board(_)) {
            assert!(row.about.ends_with('.'), "{}: {:?}", row.path, row.about);
        }
    }
}

/// A demo steps from example to example, or a slider's glides between
/// them, and its picture changes with them. That it shows each as it is,
/// `a_demo_differs_at_its_setting_s_least_and_most` checks.
#[test]
fn every_demo_goes_through_its_examples() {
    let c = Config::default();
    let mut wrong = Vec::new();
    for row in demoed() {
        let (style, _) = plan(row.path).unwrap();
        let examples = Examples::new(row, &c, SCREEN, style);
        let mut values: Vec<Value> = times().map(|t| examples.at(t).value).collect();
        values.dedup();
        if values.len() < 3 {
            wrong.push(format!("{}: shows one value only", row.path));
        }
        if !times().any(|t| examples.at(t).yours) {
            wrong.push(format!("{}: never shows the user's", row.path));
        }
        let mut pictures: Vec<_> = times().map(|t| picture(&drawn(row, &c, t))).collect();
        pictures.dedup();
        if pictures.len() < 2 {
            wrong.push(format!("{}: never changes", row.path));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn every_demo_draws_inside_its_box_all_along() {
    let [a, b] = BOX;
    for row in demoed() {
        for c in [Config::default()].into_iter().chain(extremes(row)) {
            for time in times().step_by(3) {
                let scene = drawn(row, &c, time);
                assert!(scene.shapes.len() > 1, "{} at {time}: empty", row.path);
                for s in &scene.shapes {
                    let [p0, p1] = s.bounds();
                    let inside = p0.x >= a.x - 2.0
                        && p0.y >= a.y - 2.0
                        && p1.x <= b.x + 2.0
                        && p1.y <= b.y + 2.0;
                    assert!(
                        inside,
                        "{} at {time}: {p0:?} {p1:?} out of its box",
                        row.path
                    );
                }
            }
        }
    }
}

#[test]
fn a_demo_differs_at_its_setting_s_least_and_most() {
    for row in demoed() {
        let [lo, hi] = extremes(row);
        let differs = times()
            .step_by(7)
            .any(|t| picture(&drawn(row, &lo, t)) != picture(&drawn(row, &hi, t)));
        assert!(differs, "{}: the same at its least and its most", row.path);
    }
}

#[test]
fn a_number_glides_to_both_ends_resting_on_the_user_s() {
    let row = rows().find(|r| r.path == "frame.width").unwrap();
    let c = Config::default();
    let e = Examples::new(row, &c, SCREEN, Style::Glide);
    assert!(e.at(0.4).yours);
    assert_eq!(e.at(0.4).value.number(), c.frame.width);
    let (lo, hi) = (0..800)
        .map(|k| e.at(k as f32 / 100.0).value.number())
        .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    assert_eq!((lo, hi), (0.0, 48.0));
}

#[test]
fn a_motion_loops_through_a_low_value_the_user_s_and_a_high_one() {
    let row = rows()
        .find(|r| r.path == "animation.detaching.distance")
        .unwrap();
    let c = Config::default();
    let e = Examples::new(row, &c, SCREEN, Style::Loops(1.0));
    let shown: Vec<Moment> = (0..3).map(|k| e.at(k as f32 + 0.5)).collect();
    assert_eq!(shown.iter().filter(|m| m.yours).count(), 1, "{shown:?}");
    assert!(shown[0].value.number() < shown[2].value.number());
    assert_eq!(e.at(3.5), e.at(0.5), "round again");
}

#[test]
fn toggles_and_choices_take_turns_from_the_user_s() {
    let c = Config::default();
    let hud = rows().find(|r| r.path == "hud.show").unwrap();
    let e = Examples::new(hud, &c, SCREEN, Style::Glide);
    assert_eq!(e.values, vec![Value::Bool(true), Value::Bool(false)]);
    let looks = rows().find(|r| r.path == "controls.slider").unwrap();
    let e = Examples::new(looks, &c, SCREEN, Style::Loops(1.0));
    assert_eq!(e.values.len(), Look::ALL.len());
    assert!(e.at(0.5).yours && !e.at(1.5).yours);
}
