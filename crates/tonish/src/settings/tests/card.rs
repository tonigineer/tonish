//! Beside the column, where the window is wide enough for it: the rows with
//! their label and control alone, and the card that describes the row under
//! the pointer.

use super::super::draw::{path_size, wrap};
use super::*;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::theme::Theme;

/// A setting that says what it does, which the window changes in
/// [`some`]: the capsules' toggle.
const CAPSULES: &str = "widgets.capsule.show";

/// The window filling the user's monitors at a scale of 1.25, in tonish's
/// pixels.
const SCALED: (f32, f32) = (1536.0, 864.0);

/// The shipped settings with the font `size` large.
fn font(size: f32) -> Config {
    let mut config = Config::default();
    config.font.size = size;
    config
}

/// On row `p`'s label, clear of its path.
fn on_label(p: &Placed) -> (f32, f32) {
    (label_x(p) + 4.0, p.middle)
}

/// The settings on row `path` in a window as large as the monitor, with
/// the window's `changes`, drawn once, which measures the rows in the font,
/// and the row as it then is.
fn on_row(path: &str, changes: &Changes) -> (Settings, Placed) {
    let config = Config::default();
    let mut s = Settings::default();
    show_on(&mut s, SCREEN, path);
    drawn_on(&mut s, &config, changes, IconSet::Tonish);
    let p = show_on(&mut s, SCREEN, path);
    (s, p)
}

/// Whether one of `boxes` lies in the card `d`.
fn in_card(boxes: &[[Point; 2]], d: &Described) -> bool {
    boxes.iter().any(|&r| inside(r, d.rect))
}

// ── The rows and the card ────────────────────────────────────────────────────

#[test]
fn beside_the_rows_leave_their_lines_and_path_to_the_card() {
    let config = Config::default();
    for (a, area) in AREAS.iter().enumerate() {
        let mut s = showing(a, 0, &config);
        drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        for p in (s.rows(SCREEN).into_iter()).filter(|p| !p.row.label.is_empty()) {
            assert_eq!(p.lines, 0, "{} in {}", p.row.path, area.name);
        }
    }
    let (mut s, p) = on_row(CAPSULES, &some());
    let full = window(SCREEN);
    let name = amid(s.label_rect(&p).expect("a row with a path"));
    s.hover(Some(name), full, &some());
    assert_ne!(s.hit(name, SCREEN, &some()), Some(Hit::Label(CAPSULES)));
    // Nothing where a narrow window has the arrow: it stands in the margin.
    assert_eq!(s.hit(amid(arrow_rect(&p)), SCREEN, &some()), None);
    let (scene, icons) = drawn_on(&mut s, &config, &some(), IconSet::Tonish);
    // The card has the path and the arrow's Reset; the row has the arrow
    // in its group's margin, and no path.
    let d = s.card(SCREEN, &some()).expect("the card");
    let (carded, row): (Vec<&Drawn>, Vec<_>) = (icons.iter())
        .filter(|i| i.symbol == Symbol::Undo)
        .partition(|i| i.center.x > d.rect[0].x);
    assert_eq!((carded.len(), row.len()), (1, 1));
    assert!(inside([row[0].center; 2], margin_arrow_rect(&p)));
    if let Some(at) = written(&scene, CAPSULES, path_size(m())) {
        assert!(
            !at.is_empty() && at.iter().all(|&r| inside(r, d.rect)),
            "{at:?}"
        );
    }
}

/// At the user's settings, the font at 12 on monitors 1536 wide at a scale
/// of 1.25, and at a scale of 1, 1920 wide, centred leaves the parts' names
/// and the card too little room after the column, which moves left just
/// far enough for them, keeping clear of the sidebar; on a monitor twice as
/// wide, the column stays centred.
#[test]
fn beside_the_column_moves_left_only_as_far_as_the_names_and_the_card_need() {
    let config = font(12.0);
    let mut s = Settings::default();
    for size in [SCALED, SCREEN, (3840.0, 2160.0)] {
        drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
        let m = s.m;
        assert!(s.beside(size), "{size:?}");
        let (x0, x1) = s.column(size);
        let end = size.0 - m.margin();
        let centred = m.content() + (end - m.content() - m.content_max()) / 2.0;
        assert!((x1 - x0 - m.content_max()).abs() < 0.01, "{size:?}");
        assert!(x0 >= m.content(), "{size:?}");
        let card = x1 + m.part_names() + m.card_gap() + m.card();
        assert!(card <= end + 0.01, "{size:?}: {card}");
        if size.0 < 3840.0 {
            assert!((card - end).abs() < 0.01, "only as far as they need");
            assert!(x0 < centred - 10.0, "{x0} {centred}");
        } else {
            assert!((x0 - centred).abs() < 0.01, "{x0} {centred}");
        }
    }
}

/// Its label, its path, what it does, level with the row's top; another
/// row's under the pointer on another.
#[test]
fn the_card_describes_the_row_under_the_pointer() {
    let config = Config::default();
    let (mut s, p) = on_row(CAPSULES, &none());
    let full = window(SCREEN);
    assert!(
        s.card(SCREEN, &none()).is_none(),
        "the pointer is elsewhere"
    );
    assert!(
        s.hover(Some(on_label(&p)), full, &none()),
        "a frame for the card"
    );
    assert_eq!(s.described, Some(CAPSULES));
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let d = s.card(SCREEN, &none()).expect("the card");
    // Past the parts' names beside the gauge, which its page has.
    let (_, x1) = s.column(SCREEN);
    assert_eq!(d.rect[0].x, x1 + m().part_names() + m().card_gap());
    assert_eq!(d.rect[1].x - d.rect[0].x, m().card());
    assert_eq!(d.rect[0].y, p.top());
    if let Some(at) = written(&scene, p.row.label, m().label() + 1.0) {
        assert!(in_card(&at, &d), "the label: {at:?}");
        let path = written(&scene, CAPSULES, path_size(m())).unwrap();
        assert!(in_card(&path, &d), "the path: {path:?}");
        let first = with_pen(|pen| wrap(pen, p.row.about, s.card_widths().0, m().about_size()));
        let about = written_in(&scene, Family::Light, &first[0], m().about_size()).unwrap();
        assert!(in_card(&about, &d), "what it does: {about:?}");
    }
    // Another row under the pointer has the card.
    let other = s.placed(SCREEN, "widgets.capsule.padding").unwrap();
    assert!(s.hover(Some(on_label(&other)), full, &none()));
    assert_eq!(s.described, Some(other.row.path));
    assert_eq!(s.card(SCREEN, &none()).unwrap().rect[0].y, other.top());
}

/// Past the column, between the rows, over the card or the sidebar, the
/// card stays on the row it describes; it goes as the pointer leaves the
/// window, or the row leaves the view.
#[test]
fn the_card_stays_while_the_pointer_crosses_to_it() {
    let (mut s, p) = on_row(CAPSULES, &none());
    let full = window(SCREEN);
    s.hover(Some(on_label(&p)), full, &none());
    let d = s.card(SCREEN, &none()).unwrap();
    let (_, x1) = s.column(SCREEN);
    let gap = (x1 + m().card_gap() / 2.0, p.middle);
    let between = (on_label(&p).0, p.group[0].y + m().title() / 2.0);
    let sidebar = (m().sidebar().0 + 20.0, 400.0);
    for at in [gap, amid(d.rect), between, sidebar] {
        s.hover(Some(at), full, &none());
        assert_eq!(s.described, Some(CAPSULES), "at {at:?}");
    }
    assert!(s.hover(None, full, &none()));
    assert_eq!(s.described, None);
    assert!(s.card(SCREEN, &none()).is_none());
    // Scrolled out of sight, on Desktop's long page, it goes at the next move.
    let (mut s, p) = on_row("launcher.width", &none());
    s.hover(Some(on_label(&p)), full, &none());
    assert_eq!(s.described, Some("launcher.width"));
    let most = s.lay(SCREEN).run.most();
    *s.scrolled_mut() = still(most);
    assert!(s.card(SCREEN, &none()).is_none(), "its row is out of sight");
    s.hover(Some(gap), full, &none());
    assert_eq!(s.described, None);
}

/// What the setting is shipped with, rather than what it is set to, and
/// what it takes, in the words the command line has for them; an empty
/// text as "nothing".
#[test]
fn the_card_says_the_shipped_value_and_what_the_setting_takes() {
    let mut config = Config::default();
    config.widgets.capsule.show = true;
    let shipped = Config::default();
    for path in [CAPSULES, "bar.thickness", "theme.wallpaper"] {
        let mut s = Settings::default();
        show_with(&mut s, SCREEN, path, &config);
        drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        let p = show_with(&mut s, SCREEN, path, &config);
        s.hover(Some(on_label(&p)), window(SCREEN), &none());
        let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        let d = s.card(SCREEN, &none()).expect("the card");
        let facts = d.facts.as_ref().expect("a setting with a value");
        let offer = Offer::of(p.row, &shipped).unwrap();
        let shown = offer.shown();
        let shown = if shown.is_empty() {
            "nothing".into()
        } else {
            shown
        };
        assert_eq!((&facts.shipped.0, &facts.takes.0), (&shown, &offer.takes()));
        if let Some(at) = written_in(&scene, Family::Light, SHIPPED, m().about_size()) {
            assert!(in_card(&at, &d), "{path}: {at:?}");
            let at = written_in(&scene, Family::Light, TAKES, m().about_size()).unwrap();
            assert!(in_card(&at, &d), "{path}: {at:?}");
        }
    }
    let wallpaper = Offer::of(row("theme.wallpaper"), &shipped).unwrap();
    assert!(wallpaper.shown().is_empty(), "shipped empty");
    assert_eq!(Offer::of(row(CAPSULES), &shipped).unwrap().shown(), "off");
}

/// Where the window changed the setting, Reset on the card drops the change
/// with the press the arrow made; where it didn't, the card has none.
#[test]
fn reset_in_the_card_unsets_what_the_window_changed() {
    let config = Config::default();
    let (mut s, p) = on_row(CAPSULES, &some());
    let full = window(SCREEN);
    s.hover(Some(on_label(&p)), full, &some());
    assert!(s.card(SCREEN, &none()).unwrap().reset.is_none());
    let (scene, icons) = drawn_on(&mut s, &config, &some(), IconSet::Tonish);
    let d = s.card(SCREEN, &some()).unwrap();
    let reset = d.reset.expect("Reset on the card");
    assert!(inside(reset, d.rect));
    // Its arrow, and the one in the row's margin.
    let undo: Vec<_> = (icons.iter())
        .filter(|i| i.symbol == Symbol::Undo)
        .map(|i| [i.center; 2])
        .collect();
    assert_eq!(undo.len(), 2);
    assert!(undo.iter().any(|&c| inside(c, reset)));
    assert!(undo.iter().any(|&c| inside(c, margin_arrow_rect(&p))));
    if let Some(at) = written(&scene, "Reset", m().small()) {
        assert!(at.iter().any(|&r| inside(r, reset)), "{at:?}");
    }
    let at = amid(reset);
    assert_eq!(s.hit(at, SCREEN, &some()), Some(Hit::Unset(CAPSULES)));
    assert!(s.hover(Some(at), full, &some()), "Reset lights");
    assert_eq!(s.described, Some(CAPSULES), "the card stays on its row");
    assert_eq!(
        s.press(at, full, &config, SCREEN, &some()),
        Response::Unset(vec![CAPSULES])
    );
}

/// Beside the card, the arrow in a changed row's margin drops the change
/// as the card's Reset does, and lights under the pointer as a narrow
/// window's arrow does; where the window changed nothing, it isn't there.
#[test]
fn the_arrow_in_the_margin_drops_its_change() {
    let config = Config::default();
    let (mut s, p) = on_row(CAPSULES, &some());
    let full = window(SCREEN);
    let margin = margin_arrow_rect(&p);
    let at = amid(margin);
    assert_eq!(s.hit(at, SCREEN, &none()), None);
    assert!(!s.pressable(at, full, &none()));
    assert_eq!(s.hit(at, SCREEN, &some()), Some(Hit::Unset(CAPSULES)));
    assert!(s.pressable(at, full, &some()));
    let accent = Theme::builtin().primary;
    let drawn = |s: &mut Settings| {
        let (scene, icons) = drawn_on(s, &config, &some(), IconSet::Tonish);
        let undo: Vec<_> = (icons.into_iter())
            .filter(|i| i.symbol == Symbol::Undo && inside([i.center; 2], margin))
            .collect();
        assert_eq!(undo.len(), 1);
        let disc = (scene.shapes.iter()).any(|sh| {
            let [a, b] = sh.bounds();
            let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            (b.x - a.x - 2.0 * (m().inset() / 2.0 - 1.0)).abs() < 0.01
                && (middle.x - undo[0].center.x).abs() < 0.01
                && (middle.y - undo[0].center.y).abs() < 0.01
        });
        (undo[0].center, undo[0].side, undo[0].color, disc)
    };
    let (center, side, color, disc) = drawn(&mut s);
    assert_eq!(
        (center.x, side),
        ((margin[0].x + margin[1].x) / 2.0, m().margin_arrow())
    );
    assert_eq!(color, accent.alpha(0.8));
    assert!(!disc);
    assert!(s.hover(Some(at), full, &some()), "it lights");
    let (_, _, color, disc) = drawn(&mut s);
    assert_eq!(color, accent);
    assert!(disc, "on a disc");
    assert_eq!(
        s.press(at, full, &config, SCREEN, &some()),
        Response::Unset(vec![CAPSULES])
    );
}

#[test]
fn narrow_the_rows_keep_their_lines_path_and_arrow() {
    let config = Config::default();
    let floating = window(FLOATING);
    let mut s = Settings::default();
    assert!(!s.beside(FLOATING));
    show_on(&mut s, FLOATING, CAPSULES);
    drawn_in(&mut s, FLOATING, &config, &some(), IconSet::Tonish);
    let p = show_on(&mut s, FLOATING, CAPSULES);
    assert!(p.lines > 0);
    let name = amid(s.label_rect(&p).unwrap());
    assert_eq!(s.hit(name, FLOATING, &some()), Some(Hit::Label(CAPSULES)));
    let arrow = amid(arrow_rect(&p));
    assert_eq!(s.hit(arrow, FLOATING, &some()), Some(Hit::Unset(CAPSULES)));
    // No card follows the pointer.
    s.hover(Some(on_label(&p)), floating, &some());
    assert_eq!(s.described, None);
    assert!(s.card(FLOATING, &some()).is_none());
    let (_, icons) = drawn_in(&mut s, FLOATING, &config, &some(), IconSet::Tonish);
    let undo: Vec<_> = (icons.iter())
        .filter(|i| i.symbol == Symbol::Undo)
        .collect();
    assert!(undo.len() == 1 && inside([undo[0].center; 2], arrow_rect(&p)));
}

/// The editor of the bar's widgets, whose words lead it: its arrow, in the
/// margin beside the card or at the end of the words' first line in a
/// narrow window, is level with the capitals of those words, which are
/// smaller than a label's.
#[test]
fn a_block_s_arrow_stands_on_its_first_line() {
    let config = Config::default();
    let mut changes = Changes::default();
    changes.set("widgets.left", Value::List(Vec::new()));
    for (size, beside) in [(SCREEN, true), (FLOATING, false)] {
        let mut s = Settings::default();
        show_on(&mut s, size, "widgets");
        drawn_in(&mut s, size, &config, &changes, IconSet::Tonish);
        let p = show_on(&mut s, size, "widgets");
        assert!(p.row.label.is_empty() && p.row.set_here(&changes));
        assert_eq!(s.beside(size), beside);
        let (_, icons) = drawn_in(&mut s, size, &config, &changes, IconSet::Tonish);
        let at = if beside {
            margin_arrow_rect(&p)
        } else {
            arrow_rect(&p)
        };
        let undo: Vec<_> = (icons.iter())
            .filter(|i| i.symbol == Symbol::Undo)
            .collect();
        assert_eq!(undo.len(), 1, "{size:?}");
        let line = p.top() + m().about_line() / 2.0;
        assert_eq!(((at[0].y + at[1].y) / 2.0), line, "{size:?}");
        let (words, label) = with_pen(|pen| {
            (
                pen.capitals(line, m().about_size()),
                pen.capitals(line, m().label()),
            )
        });
        assert_eq!(undo[0].center.y, words, "{size:?}");
        assert_eq!(undo[0].center.x, (at[0].x + at[1].x) / 2.0, "{size:?}");
        if words != label {
            assert_ne!(undo[0].center.y, label, "{size:?}");
        }
    }
}
