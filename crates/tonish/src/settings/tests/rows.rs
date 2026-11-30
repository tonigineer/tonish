//! The rows: those that hang on another setting show only where they
//! apply, and what a row says of itself.

use super::*;
use crate::fonts::Family;

/// Every value a row can be set to from the window that might turn
/// another row on or off: both sides of a toggle, each option of a choice
/// or a picker, the ends of a slider, and a family or the shell's.
fn settings_of(row: &Row) -> Vec<Value> {
    match row.control {
        Control::Toggle => vec![Value::Bool(false), Value::Bool(true)],
        Control::Choice(_) | Control::Colors(_) => (row.control.options().into_iter())
            .map(|(_, value)| Value::Text(value.into()))
            .collect(),
        Control::Slider(s) => vec![Value::Number(s.min), Value::Number(s.max)],
        Control::Font => ["", "serif"].map(|f| Value::Text(f.into())).to_vec(),
        Control::Picker(kind) => (0..kind.count())
            .map(|i| Value::Text(kind.option_value(i).into()))
            .collect(),
        _ => Vec::new(),
    }
}

/// The settings with which row `path` applies, and those with which it
/// does not, each the shipped ones but for one row of the window set
/// otherwise: the row it hangs on.
fn both_ways(path: &str) -> (Config, Config) {
    let applies = row(path).when.unwrap();
    let shipped = Config::default();
    let other = (rows().filter(|r| r.path != path))
        .flat_map(|r| settings_of(r).into_iter().map(move |v| (r, v)))
        .find_map(|(r, v)| {
            let mut config = shipped.clone();
            (r.set)(&mut config, &v);
            (applies(&config) != applies(&shipped)).then_some(config)
        })
        .unwrap_or_else(|| panic!("no row of the window turns {path} on or off"));
    if applies(&shipped) {
        (shipped, other)
    } else {
        (other, shipped)
    }
}

#[test]
fn a_row_shows_only_where_it_applies() {
    let waiting: Vec<_> = rows().filter(|r| r.when.is_some()).collect();
    assert!(waiting.len() >= 40, "{}", waiting.len());
    for row in waiting {
        let (on, off) = both_ways(row.path);
        let (area, part) = place(row.path);
        let mut s = showing(area, part, &on);
        assert!(s.placed(FLOATING, row.path).is_some(), "{}", row.path);
        s.take(&off);
        assert!(s.placed(FLOATING, row.path).is_none(), "{}", row.path);
        // Drawn with other settings, it is back.
        drawn_in(&mut s, FLOATING, &on, &none(), IconSet::Solar);
        assert!(s.placed(FLOATING, row.path).is_some(), "{}", row.path);
    }
}

/// The launcher's label for what it runs, which hangs on whether it runs
/// anything.
#[test]
fn a_row_left_out_takes_no_room_and_no_press() {
    let label = "launcher.run.label";
    let (on, off) = both_ways(label);
    assert!(on.launcher.run.enabled && !off.launcher.run.enabled);
    let mut s = Settings::default();
    let shown = show_with(&mut s, FLOATING, label, &on);
    let field = amid(field_rect(&shown));
    assert_eq!(s.hit(field, FLOATING, &none()), Some(Hit::Field(label)));
    let high = shown.group[1].y - shown.group[0].y;
    s.take(&off);
    // Its group is the one row it hangs on, under the group's title.
    let enabled = s.placed(FLOATING, "launcher.run.enabled").unwrap();
    let [g0, g1] = enabled.group;
    assert_eq!(g1.y - g0.y, m().title() + m().row() + 6.0);
    assert!(g1.y - g0.y < high);
    assert_ne!(s.hit(field, FLOATING, &none()), Some(Hit::Field(label)));
    let win = window(FLOATING);
    s.press(field, win, &off, SCREEN, &none());
    assert!(!s.editing(), "nothing of it is left to type into");
    // A group none of whose rows applies goes with them.
    let rows = s.part().groups.iter().map(|g| g.rows.len());
    assert!(s.shown().len() <= rows.len());
    let none_apply = Settings {
        left_out: rows_of(s.part()).map(|r| r.path).collect(),
        area: s.area,
        part: s.part,
        ..Settings::default()
    };
    assert!(none_apply.shown().is_empty() && none_apply.rows(FLOATING).is_empty());
}

fn rows_of(part: &'static Part) -> impl Iterator<Item = &'static Row> {
    part.groups.iter().flat_map(|g| g.rows)
}

/// Set in under the row above it, which it hangs on: no group starts with
/// one.
#[test]
fn a_row_that_hangs_on_another_is_set_in_under_it() {
    for group in AREAS.iter().flat_map(|a| a.parts).flat_map(|p| p.groups) {
        assert!(group.rows[0].when.is_none(), "{}", group.rows[0].path);
    }
    let (on, _) = both_ways("launcher.run.label");
    let (area, part) = place("launcher.run.label");
    let s = showing(area, part, &on);
    for p in s.rows(FLOATING) {
        let indent = if p.row.when.is_some() {
            m().indent()
        } else {
            0.0
        };
        assert_eq!(p.indent, indent, "{}", p.row.path);
    }
}

/// A description is a sentence, and one line where the window gives its
/// words the room they take at the most. A block's words lead it, and
/// may run on.
#[test]
fn no_description_is_longer_than_a_line() {
    let described: Vec<_> = (rows())
        .filter(|r| !r.about.is_empty() && !r.label.is_empty())
        .collect();
    assert!(
        described.len() * 3 < rows().count(),
        "most rows say nothing: {} do",
        described.len()
    );
    with_pen(|pen| {
        for row in described {
            assert!(row.about.ends_with('.'), "{}: {:?}", row.path, row.about);
            let wide = pen.width_in(Family::Light, row.about, m().about_size());
            assert!(wide <= m().about(), "{}: {wide}", row.path);
        }
    });
}

#[test]
fn no_two_rows_of_a_group_share_a_label() {
    for area in &AREAS {
        for part in area.parts {
            for group in part.groups {
                let mut labels: Vec<_> = (group.rows.iter())
                    .map(|r| r.label)
                    .filter(|l| !l.is_empty())
                    .collect();
                let rows = labels.len();
                labels.sort_unstable();
                labels.dedup();
                let of = (area.name, part.name, group.title);
                assert_eq!(labels.len(), rows, "{of:?}");
            }
            // No two groups of a part by one title, either.
            let mut titles: Vec<_> = part.groups.iter().map(|g| g.title).collect();
            titles.sort_unstable();
            titles.dedup();
            assert_eq!(titles.len(), part.groups.len(), "{}", part.name);
        }
    }
}

/// So that a slider can set its setting back: the shipped thickness, 44,
/// was once past its slider's end, 40, which neither the window nor the
/// command line could then reach.
#[test]
fn every_slider_reaches_its_shipped_value() {
    let config = Config::default();
    for row in rows() {
        let Control::Slider(s) = &row.control else {
            continue;
        };
        let Value::Number(v) = (row.get)(&config) else {
            panic!("{}: not a number", row.path);
        };
        // 0 stands for something of its own there, as a full length.
        let own = v == 0.0 && (s.zero.is_some() || s.fills);
        assert!(
            own || (s.min..=s.max).contains(&v),
            "{}: {v} outside {}..={}",
            row.path,
            s.min,
            s.max
        );
    }
}
