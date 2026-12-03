use super::super::schemes::cards;
use super::*;
use crate::theme::schemes::{self, Scheme, Source};

fn scheme(name: &str, source: Source) -> Scheme {
    let mut s = schemes::named(schemes::TONISH);
    s.name = name.into();
    s.source = source;
    s
}

fn columns(placed: &[(usize, [Point; 2])]) -> usize {
    let mut xs: Vec<i32> = placed.iter().map(|(_, r)| r[0].x as i32).collect();
    xs.sort_unstable();
    xs.dedup();
    xs.len()
}

/// Every card inside `sheet`, none over another.
fn apart_inside(placed: &[(usize, [Point; 2])], [s0, s1]: [Point; 2]) {
    for (k, (_, [a0, a1])) in placed.iter().enumerate() {
        assert!(a0.x >= s0.x && a0.y >= s0.y && a1.x <= s1.x && a1.y <= s1.y);
        for (_, [b0, b1]) in &placed[k + 1..] {
            let apart = a1.x <= b0.x || b1.x <= a0.x || a1.y <= b0.y || b1.y <= a0.y;
            assert!(apart, "{a0:?} {a1:?} over {b0:?} {b1:?}");
        }
    }
}

#[test]
fn the_user_s_palettes_come_first_and_every_card_fits_the_sheet() {
    let mut all = vec![scheme("Tonish", Source::Tonish)];
    all.extend((0..10).map(|i| scheme(&format!("N{i}"), Source::Noctalia)));
    all.push(scheme("Mine", Source::Yours));
    let sheet = rect(0.0, 0.0, 400.0, 500.0);
    let (placed, headings) = cards(sheet, &all);
    let titles: Vec<&str> = headings.iter().map(|(t, _)| *t).collect();
    assert_eq!(titles, ["Yours", "Schemes"]);
    assert_eq!(placed.len(), all.len());
    assert_eq!(placed[0].0, all.len() - 1);
    assert_eq!(columns(&placed), 2);
    apart_inside(&placed, sheet);
}

#[test]
fn many_schemes_take_three_columns_rather_than_scroll() {
    let all: Vec<Scheme> = (0..30)
        .map(|i| scheme(&format!("N{i}"), Source::Community))
        .collect();
    let sheet = rect(0.0, 0.0, 400.0, 500.0);
    let (placed, headings) = cards(sheet, &all);
    assert_eq!(headings.len(), 1, "no section of the user's without any");
    assert_eq!(columns(&placed), 3);
    apart_inside(&placed, sheet);
}

#[test]
fn a_press_on_a_card_sets_its_scheme_and_closes_the_picker() {
    let mut s = Settings::default();
    let config = Config::default();
    let button = control(&mut s, "theme.scheme");
    assert_eq!(press(&mut s, button, &config), Response::Redraw);
    assert!(s.schemes);
    let all = schemes::all();
    let (placed, _) = cards(s.sheet(size()), &all);
    let (i, r) = placed[0];
    let set = vec![("theme.scheme", Value::Text(all[i].name.clone()))];
    assert_eq!(press(&mut s, middle(r), &config), Response::Change(set));
    assert!(!s.schemes);
}
