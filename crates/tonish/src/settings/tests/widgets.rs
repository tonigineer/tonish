//! The Bar area's editor of the bar's widgets: its three parts as lists,
//! a widget dragged within a part, to another or onto the palette of every
//! widget, a part's + and its picker, a spacer's sheet; Part of the Bar on
//! each widget's part; and the widgets' own settings.

use std::time::Duration;

use super::search::search;
use super::*;
use crate::config::{
    self, CountStyle, Drains, IndicatorPlace, LineEdge, Paint, Role, SoundFullscreen, SoundLine,
    TerminalSize, TimeLeft, UpdateEnd, UpdateRun,
};
use crate::icons::symbols::Symbol;
use crate::theme::Theme;
use crate::widgets::{KINDS, SPACER};

/// The settings on the Bar's widgets, with the widgets as `config` has
/// them, in a window `size` large, and the editor's row: drawn once, as
/// every press follows a draw, which measures the palette's chips in the
/// font.
fn editor_in(config: &Config, size: (f32, f32)) -> (Settings, Placed) {
    let mut s = Settings::default();
    show_with(&mut s, size, "widgets", config);
    drawn_in(&mut s, size, config, &none(), IconSet::Tonish);
    let p = show_with(&mut s, size, "widgets", config);
    (s, p)
}

/// As [`editor_in`], in a window as large as the monitor.
fn lists(config: &Config) -> (Settings, Placed) {
    editor_in(config, SCREEN)
}

/// The entry of `name` in part `k`, the first where it is there more than
/// once, as a spacer may be.
fn entry_of(s: &Settings, p: &Placed, k: usize, name: &str) -> [Point; 2] {
    let i = s.lists[k].iter().position(|n| n == name).unwrap();
    s.editor(p).parts[k].entries[i]
}

/// On entry `r`, by its title rather than at its end, where a spacer's
/// cross is.
fn on(r: [Point; 2]) -> (f32, f32) {
    let [a, b] = r;
    (a.x + 40.0, (a.y + b.y) / 2.0)
}

/// Widget `name`'s chip in the palette.
fn chip_of(s: &Settings, p: &Placed, name: &str) -> [Point; 2] {
    (s.editor(p).palette.lines.iter())
        .flat_map(|line| line.chips.clone())
        .find(|&(n, _)| n == name)
        .unwrap_or_else(|| panic!("no chip of {name}"))
        .1
}

/// Below every entry of part `k`, which is where one dropped comes last.
fn end_of(s: &Settings, p: &Placed, k: usize) -> (f32, f32) {
    let [a, b] = s.editor(p).parts[k].r;
    ((a.x + b.x) / 2.0, b.y - 2.0)
}

/// On the palette's heading, which no chip takes.
fn on_palette(s: &Settings, p: &Placed) -> (f32, f32) {
    let palette = s.editor(p).palette;
    (palette.r[0].x + 30.0, palette.head)
}

/// A press at `from`, dragged to `to` and let go, in a window as large as
/// the monitor.
fn dragged(s: &mut Settings, config: &Config, from: (f32, f32), to: (f32, f32)) -> Response {
    let full = window(SCREEN);
    assert_eq!(
        s.press(from, full, config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.drag(to, full));
    s.release(config)
}

/// A press at `at` let go where it was, in a window as large as the
/// monitor: what the press and the release answer.
fn clicked(s: &mut Settings, config: &Config, at: (f32, f32)) -> (Response, Response) {
    let pressed = s.press(at, window(SCREEN), config, SCREEN, &none());
    (pressed, s.release(config))
}

/// `config` with the bar's parts as `change` sets them, as the shell
/// applies a change, which sets nothing else.
fn applied(config: &Config, change: &Response) -> Config {
    let Response::Change(change) = change else {
        panic!("no change: {change:?}");
    };
    let mut config = config.clone();
    for (path, value) in change {
        match (*path, value) {
            ("widgets.left", Value::List(l)) => config.widgets.left = l.clone(),
            ("widgets.center", Value::List(l)) => config.widgets.center = l.clone(),
            ("widgets.right", Value::List(l)) => config.widgets.right = l.clone(),
            other => panic!("not of the lists: {other:?}"),
        }
    }
    config
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// The shipped bar with its parts as `left`, `center` and `right`.
fn bar(left: &[&str], center: &[&str], right: &[&str]) -> Config {
    let mut config = Config::default();
    config.widgets.left = names(left);
    config.widgets.center = names(center);
    config.widgets.right = names(right);
    config
}

/// Every widget but the spacer on the bar, the first six on the left, the
/// next five in the middle and the rest on the right.
fn every_widget() -> Config {
    let all: Vec<&str> = (KINDS.iter().map(|k| k.name))
        .filter(|&n| n != SPACER)
        .collect();
    bar(&all[..6], &all[6..11], &all[11..])
}

/// Whether one of `boxes` lies inside `r`.
fn in_box(boxes: &[[Point; 2]], [a, b]: [Point; 2]) -> bool {
    (boxes.iter()).any(|[c, d]| c.x >= a.x && d.x <= b.x && c.y >= a.y && d.y <= b.y)
}

/// The icons drawn with their middle in `r`.
fn icons_in(icons: &[Drawn], [a, b]: [Point; 2]) -> Vec<Symbol> {
    (icons.iter())
        .filter(|d| (a.x..b.x).contains(&d.center.x) && (a.y..b.y).contains(&d.center.y))
        .map(|d| d.symbol)
        .collect()
}

/// The settings drawn with the pointer at `at`, or nowhere, in a window as
/// large as the monitor.
fn drawn_at(s: &mut Settings, config: &Config, at: Option<(f32, f32)>) -> (Scene, Vec<Drawn>) {
    s.hover(at, window(SCREEN), &none());
    drawn_on(s, config, &none(), IconSet::Tonish)
}

// ── Dragging ─────────────────────────────────────────────────────────────────

#[test]
fn a_widget_dragged_to_another_part_moves_there() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let clock = amid(entry_of(&s, &p, 2, "clock"));
    assert_eq!(s.hit(clock, SCREEN, &none()), Some(Hit::Entry(2, 0)));
    assert_eq!(
        s.press(clock, window(SCREEN), &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.holding());
    assert!(s.drag(end_of(&s, &p, 0), window(SCREEN)));
    assert_eq!(
        s.release(&config),
        Response::Change(vec![
            ("widgets.left", Value::List(names(&["os", "clock"]))),
            ("widgets.center", Value::List(Vec::new())),
            ("widgets.right", Value::List(Vec::new())),
        ])
    );
    assert!(!s.holding());
}

#[test]
fn a_widget_dragged_within_its_part_changes_the_order() {
    let config = bar(&["os", "launcher", "workspaces"], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let first = amid(entry_of(&s, &p, 0, "os"));
    let second = amid(entry_of(&s, &p, 0, "launcher"));
    // Past the middle of the second, which it then comes after.
    let change = dragged(&mut s, &config, first, (first.0, second.1 + 3.0));
    let after = applied(&config, &change);
    assert_eq!(after.widgets.left, names(&["launcher", "os", "workspaces"]));
    assert_eq!(
        (&after.widgets.center, &after.widgets.right),
        (&config.widgets.center, &config.widgets.right)
    );
    // Moved, but let go in its own place, it changes nothing.
    let (mut s, _) = lists(&config);
    let moved = dragged(&mut s, &config, first, (first.0 + 9.0, first.1 + 2.0));
    assert_eq!(moved, Response::Redraw);
    assert_eq!((s.area().name, s.part().name), ("Bar", "Bar"));
}

#[test]
fn an_empty_part_takes_a_widget_dropped_on_its_slot() {
    let config = Config::default();
    assert!(config.widgets.center.is_empty(), "as shipped");
    let (mut s, p) = lists(&config);
    let editor = s.editor(&p);
    let center = &editor.parts[1];
    assert!(center.entries.is_empty());
    let slot = center.empty.expect("a slot in the empty part");
    assert!(editor.parts[0].empty.is_none() && editor.parts[2].empty.is_none());
    let (scene, icons) = drawn_at(&mut s, &config, None);
    if let Some(at) = written(&scene, "Drop a widget here", m().small()) {
        assert!(in_box(&at, slot), "{at:?} in {slot:?}");
    }
    assert_eq!(icons_in(&icons, slot), [Symbol::Plus]);
    let clock = amid(entry_of(&s, &p, 2, "clock"));
    let after = applied(&config, &dragged(&mut s, &config, clock, amid(slot)));
    assert_eq!(
        (after.widgets.center, after.widgets.right),
        (names(&["clock"]), Vec::new())
    );
}

/// Beside a taller part, a short one takes what is let go under its last
/// entry, though it is drawn only as tall as it holds; one under another
/// takes nothing below its box, where the next part is.
#[test]
fn a_short_part_takes_a_drop_below_its_end() {
    let config = bar(
        &["os", "launcher", "workspaces", "layout"],
        &["clock"],
        &["power"],
    );
    let (mut s, p) = lists(&config);
    let editor = s.editor(&p);
    let [left, center] = [&editor.parts[0], &editor.parts[1]];
    assert_eq!(center.zone[1].y, left.r[1].y, "down to the tallest's foot");
    assert!(center.r[1].y < center.zone[1].y);
    let below = (amid(center.r).0, (center.r[1].y + center.zone[1].y) / 2.0);
    assert_eq!(
        s.hit(below, SCREEN, &none()),
        None,
        "nothing is drawn there"
    );
    let power = amid(entry_of(&s, &p, 2, "power"));
    let after = applied(&config, &dragged(&mut s, &config, power, below));
    assert_eq!(after.widgets.center, names(&["clock", "power"]));
    assert!(after.widgets.right.is_empty());
    let (s, p) = editor_in(&config, NARROW);
    for part in s.editor(&p).parts {
        assert_eq!(part.zone, part.r, "one under another");
    }
}

#[test]
fn a_widget_dropped_on_the_palette_leaves_the_bar() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let clock = amid(entry_of(&s, &p, 2, "clock"));
    let palette = on_palette(&s, &p);
    let change = dragged(&mut s, &config, clock, palette);
    assert_eq!(
        change,
        Response::Change(vec![
            ("widgets.left", Value::List(config.widgets.left.clone())),
            ("widgets.center", Value::List(Vec::new())),
            ("widgets.right", Value::List(Vec::new())),
        ])
    );
    // Its chip there, dragged onto the palette, takes it off too; one off
    // the bar already changes nothing.
    let (mut s, p) = lists(&config);
    let chip = amid(chip_of(&s, &p, "os"));
    let palette = on_palette(&s, &p);
    let off = applied(&config, &dragged(&mut s, &config, chip, palette));
    assert!(off.widgets.left.is_empty());
    let (mut s, p) = lists(&config);
    let gpu = amid(chip_of(&s, &p, "gpu"));
    let near = (gpu.0 + 30.0, gpu.1 + 20.0);
    assert_eq!(dragged(&mut s, &config, gpu, near), Response::Redraw);
}

/// A spacer is room on the bar and nothing off it, so no list keeps it.
#[test]
fn a_spacer_dropped_off_the_bar_is_gone() {
    let config = bar(&["os", SPACER], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let spacer = on(entry_of(&s, &p, 0, SPACER));
    assert_eq!(s.hit(spacer, SCREEN, &none()), Some(Hit::Entry(0, 1)));
    let palette = on_palette(&s, &p);
    let after = applied(&config, &dragged(&mut s, &config, spacer, palette));
    assert_eq!(after.widgets.left, names(&["os"]));
    let parts = after.widgets.parts();
    assert!(!parts.iter().flat_map(|p| p.iter()).any(|n| n == SPACER));
}

/// It snaps to where it first shows, and eases from gap to gap after, as a
/// wheel's notch scrolls, which takes frames only until it rests.
#[test]
fn the_marker_glides_to_the_gap_under_the_pointer_and_rests_there() {
    let config = bar(&["os", "launcher", "workspaces", "layout"], &[], &[]);
    let (mut s, p) = lists(&config);
    let full = window(SCREEN);
    let os = amid(entry_of(&s, &p, 0, "os"));
    s.press(os, full, &config, SCREEN, &none());
    assert!(s.marker.is_none(), "nothing has moved yet");
    s.drag((os.0 + 6.0, os.1), full);
    let first = s.marker.expect("a marker once it moves");
    assert_eq!(first.at, first.to, "where it first shows");
    assert!(!s.moving());
    // Under the third's middle, into the gap after it.
    let editor = s.editor(&p);
    let third = editor.parts[0].entries[2];
    s.drag((os.0, amid(third).1 + 4.0), full);
    let m0 = s.marker.unwrap();
    let gap = third[1].y + m().entry_gap() / 2.0 - editor.origin.y;
    assert_eq!((m0.at, m0.to[2]), (first.at, gap));
    assert!(s.moving(), "it glides");
    let t0 = Instant::now();
    let mut frames = 0;
    let mut last = m0.at[2];
    while s.moving() {
        frames += 1;
        assert!(frames < 30, "it rests");
        s.advance(t0 + Duration::from_millis(50 * frames), SCREEN);
        let now = s.marker.unwrap().at[2];
        assert!(now > last && now <= gap, "{last} to {now}");
        last = now;
    }
    assert!(frames > 2, "it glides rather than leaps: {frames}");
    assert_eq!(s.marker.unwrap().at, s.marker.unwrap().to);
    s.release(&config);
    assert!(s.marker.is_none() && !s.moving());
}

#[test]
fn the_cursor_grabs_over_an_entry_and_holds_while_dragging() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let full = window(SCREEN);
    let cursor = |s: &Settings, at| s.cursor(at, full, &none());
    let clock = amid(entry_of(&s, &p, 2, "clock"));
    let editor = s.editor(&p);
    assert_eq!(cursor(&s, clock), engine::Cursor::Grab);
    assert_eq!(
        cursor(&s, amid(chip_of(&s, &p, "gpu"))),
        engine::Cursor::Grab
    );
    assert_eq!(
        cursor(&s, amid(editor.palette.spacer)),
        engine::Cursor::Grab
    );
    assert_eq!(
        cursor(&s, amid(editor.parts[0].add)),
        engine::Cursor::Pointer
    );
    assert_eq!(cursor(&s, on_palette(&s, &p)), engine::Cursor::Default);
    s.press(clock, full, &config, SCREEN, &none());
    assert_eq!(cursor(&s, clock), engine::Cursor::Grab, "not yet moved");
    s.drag(on_palette(&s, &p), full);
    assert_eq!(cursor(&s, on_palette(&s, &p)), engine::Cursor::Grabbing);
    assert_eq!(cursor(&s, (5.0, 5.0)), engine::Cursor::Grabbing);
    // Back where it was taken, it is still dragged, and let go there it
    // changes nothing and opens nothing.
    s.drag(clock, full);
    assert_eq!(cursor(&s, clock), engine::Cursor::Grabbing);
    assert_eq!(s.release(&config), Response::Redraw);
    assert_eq!((s.area().name, s.part().name), ("Bar", "Bar"));
    assert_eq!(cursor(&s, clock), engine::Cursor::Grab);
}

// ── The parts ────────────────────────────────────────────────────────────────

/// "6 widgets · 2 spacers", "1 widget" or "empty", and the small bar
/// before each lights its own part. Side by side in the column, the parts'
/// headings are too narrow for the spacers, which show plainly as lines;
/// one under another, in a narrow window, they have the room.
#[test]
fn a_part_s_heading_counts_its_widgets_and_spacers() {
    let six = [
        "os",
        "launcher",
        SPACER,
        "workspaces",
        "layout",
        "net",
        SPACER,
        "system",
    ];
    let config = bar(&six, &["clock"], &[]);
    let accent = Theme::builtin().primary;
    for (size, counts) in [
        (SCREEN, ["6 widgets", "1 widget", "empty"]),
        (NARROW, ["6 widgets · 2 spacers", "1 widget", "empty"]),
    ] {
        let (mut s, p) = editor_in(&config, size);
        s.hover(None, window(size), &none());
        let (scene, _) = drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
        let editor = s.editor(&p);
        let [_, v1] = s.view(size);
        for (k, said) in counts.iter().enumerate() {
            let part = &editor.parts[k];
            let [a, b] = part.r;
            if a.y + m().part_head() > v1.y {
                continue;
            }
            let heading = rect(a.x, a.y, part.add[0].x, a.y + m().part_head());
            if let Some(at) = written(&scene, said, m().small()) {
                assert!(
                    in_box(&at, heading),
                    "{said} in part {k} in {size:?}: {at:?}"
                );
            }
            let [g0, g1] = part.glyph;
            let lit: Vec<_> = (scene.shapes.iter())
                .filter(|sh| sh.color() == accent)
                .map(|sh| sh.bounds())
                .filter(|&[c, d]| c.x >= g0.x && d.x <= g1.x && c.y >= g0.y && d.y <= g1.y)
                .collect();
            assert_eq!(lit.len(), 1, "one segment lit in part {k}");
            let third = (g1.x - g0.x) / 3.0;
            let middle = (lit[0][0].x + lit[0][1].x) / 2.0;
            assert_eq!(((middle - g0.x) / third).floor() as usize, k, "part {k}");
            assert!(b.y > a.y);
        }
    }
}

/// Every widget, in whichever part: its symbol on a tile at the row's
/// start, and its title after it.
#[test]
fn a_row_is_its_widget_s_icon_on_a_tile_and_its_title() {
    let config = every_widget();
    let (mut s, p) = lists(&config);
    let (scene, icons) = drawn_at(&mut s, &config, None);
    let editor = s.editor(&p);
    let mut rows = 0;
    for (k, part) in editor.parts.iter().enumerate() {
        for (i, &[a, b]) in part.entries.iter().enumerate() {
            let kind = KINDS.iter().find(|w| w.name == s.lists[k][i]).unwrap();
            let start = rect(a.x, a.y, a.x + m().handle() + 9.0 + m().tile() + 6.0, b.y);
            let symbol = kind.symbol.expect("every widget but the spacer has one");
            assert_eq!(icons_in(&icons, start), [symbol], "{}", kind.name);
            assert_eq!(icons_in(&icons, [a, b]), [symbol], "{}", kind.name);
            if let Some(at) = written(&scene, kind.title, m().label()) {
                let after = rect(start[1].x, a.y, b.x, b.y);
                assert!(in_box(&at, after), "{}: {at:?}", kind.name);
            }
            rows += 1;
        }
    }
    assert_eq!(rows, KINDS.len() - 1);
}

/// A row lights under the pointer, with the handle it is dragged by, six
/// dots at its start, and the arrow to its settings at its end; no other
/// row shows them.
#[test]
fn the_handle_and_the_arrow_show_only_on_the_row_under_the_pointer() {
    let config = bar(&["os", "launcher"], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let editor = s.editor(&p);
    let entries: Vec<_> = (editor.parts.iter())
        .flat_map(|part| part.entries.clone())
        .collect();
    let dots = |scene: &Scene, [a, b]: [Point; 2]| {
        let handle = rect(a.x, a.y, a.x + 3.0 + m().handle() + 1.0, b.y);
        (scene.shapes.iter())
            .map(|sh| sh.bounds())
            .filter(|[c, d]| d.x - c.x < 4.0 && d.y - c.y < 4.0)
            .filter(|&r| in_box(&[r], handle))
            .count()
    };
    for (lit, r) in entries.iter().enumerate() {
        let (scene, icons) = drawn_at(&mut s, &config, Some(amid(*r)));
        for (i, &other) in entries.iter().enumerate() {
            let arrows = icons_in(&icons, other)
                .into_iter()
                .filter(|&d| d == Symbol::ChevronRight)
                .count();
            let shows = usize::from(i == lit);
            assert_eq!(
                (dots(&scene, other), arrows),
                (6 * shows, shows),
                "{lit}: {i}"
            );
        }
    }
    let (scene, icons) = drawn_at(&mut s, &config, None);
    for r in entries {
        assert_eq!(dots(&scene, r), 0);
        assert!(!icons_in(&icons, r).contains(&Symbol::ChevronRight));
    }
}

/// Two lines with the spacers' width between them, as Spacer Width's
/// slider writes it; and the cross that removes it only while the pointer
/// is on it, though a press there removes it whatever the pointer did.
#[test]
fn a_spacer_is_its_width_between_two_lines() {
    let mut config = bar(&["os", SPACER], &[], &["clock"]);
    config.spacer.width = 40.0;
    let (mut s, p) = lists(&config);
    let r @ [a, b] = entry_of(&s, &p, 0, SPACER);
    let (scene, icons) = drawn_at(&mut s, &config, None);
    let width = with_pen(|pen| pen.width("40 px", m().small() - 0.5));
    if let Some(at) = written(&scene, "40 px", m().small() - 0.5) {
        assert!(in_box(&at, r), "{at:?}");
        let [t0, t1] = at[0];
        let lines: Vec<_> = (scene.shapes.iter())
            .map(|sh| sh.bounds())
            .filter(|&[c, d]| d.y - c.y <= 1.5 && d.x - c.x > 10.0 && in_box(&[[c, d]], r))
            .collect();
        assert!(
            lines.iter().any(|[_, d]| d.x < t0.x),
            "a line before {width}"
        );
        assert!(lines.iter().any(|[c, _]| c.x > t1.x), "a line after");
    }
    assert!(!icons_in(&icons, r).contains(&Symbol::Close));
    let (_, icons) = drawn_at(&mut s, &config, Some(on(r)));
    assert_eq!(icons_in(&icons, r), [Symbol::Close]);
    let cross = amid(Settings::cross(r));
    assert!(cross.0 > a.x && cross.0 < b.x);
    s.hover(None, window(SCREEN), &none());
    assert_eq!(s.hit(cross, SCREEN, &none()), Some(Hit::RemoveSpacer(0, 1)));
}

/// Side by side with the palette under them in the column, and each under
/// the one before in a narrow window: every entry in its part, every part
/// in the row, the palette's chips in the palette, and nothing over
/// another.
#[test]
fn every_entry_lies_in_its_list_and_the_lists_apart_whatever_the_window_s_width() {
    let config = bar(&["os", "launcher", SPACER], &[], &["clock", "power"]);
    for (size, across) in [
        ((3840.0, 2160.0), 3),
        (SCREEN, 3),
        (FLOATING, 3),
        (NARROW, 1),
        ((420.0, 700.0), 1),
    ] {
        let (s, p) = editor_in(&config, size);
        let editor = s.editor(&p);
        let [g0, g1] = p.group;
        let palette = editor.palette.r;
        let boxes: Vec<_> = (editor.parts.iter().map(|part| part.r))
            .chain([palette])
            .collect();
        let lefts: std::collections::BTreeSet<_> = boxes.iter().map(|b| b[0].x as i32).collect();
        assert_eq!(lefts.len(), across, "{size:?}");
        for (k, &[a, b]) in boxes.iter().enumerate() {
            let (x0, x1) = (g0.x + m().inset(), g1.x - m().inset());
            assert!(a.x >= x0 && b.x <= x1 + 0.01, "{size:?}: {k} across");
            assert!(
                a.y >= p.top() && b.y <= p.top() + p.height,
                "{size:?}: {k} in its row"
            );
            for [c, d] in &boxes[k + 1..] {
                let apart = b.x <= c.x || d.x <= a.x || b.y <= c.y || d.y <= a.y;
                assert!(apart, "{size:?}: {k} over another");
            }
        }
        for (k, part) in editor.parts.iter().enumerate() {
            assert_eq!(part.entries.len(), s.lists[k].len());
            let inner = (part.entries.iter())
                .chain(&part.empty)
                .chain([&part.add, &part.glyph]);
            for &r in inner {
                assert!(in_box(&[r], part.r), "{size:?}: {r:?} in part {k}");
            }
        }
        let chips = (editor.palette.lines.iter()).flat_map(|line| line.chips.iter().map(|c| c.1));
        for r in chips.chain([editor.palette.spacer]) {
            assert!(in_box(&[r], palette), "{size:?}: {r:?} in the palette");
        }
    }
}

// ── The palette ──────────────────────────────────────────────────────────────

/// Every widget but the spacer once, on the line of the area its settings
/// are in, the areas in the sidebar's order and the widgets in that of
/// their area's tabs: the brightness under Screens, where its part is.
#[test]
fn the_palette_holds_every_widget_under_the_area_of_its_settings() {
    let (s, p) = lists(&Config::default());
    let lines = s.editor(&p).palette.lines;
    let areas: Vec<_> = lines.iter().map(|line| line.area).collect();
    assert!(areas.windows(2).all(|w| w[0] < w[1]), "{areas:?}");
    let mut seen = Vec::new();
    for line in &lines {
        let parts: Vec<_> = (line.chips.iter())
            .map(|&(name, _)| {
                let (area, part) = part_of(name).unwrap();
                assert_eq!(area, line.area, "{name}");
                part
            })
            .collect();
        assert!(parts.windows(2).all(|w| w[0] <= w[1]), "{parts:?}");
        seen.extend(line.chips.iter().map(|&(name, _)| name));
    }
    let mut every: Vec<_> = (KINDS.iter().map(|k| k.name))
        .filter(|&n| n != SPACER)
        .collect();
    seen.sort_unstable();
    every.sort_unstable();
    assert_eq!(seen, every);
    let screens = lines
        .iter()
        .find(|line| line.area == area("Screens"))
        .unwrap();
    assert!(screens.chips.iter().any(|&(name, _)| name == "brightness"));
}

/// Its icon fainter than a widget's off the bar, and the letter of its
/// part at its end, whichever way the bar runs.
#[test]
fn a_widget_on_the_bar_shows_in_the_palette_dimmed_with_its_part() {
    let mut config = bar(&["os"], &["sound"], &["clock"]);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        config.bar.orientation = orientation;
        let (mut s, p) = lists(&config);
        let (scene, icons) = drawn_at(&mut s, &config, None);
        let alpha = |name: &str| {
            let r = chip_of(&s, &p, name);
            let [a, b] = r;
            (icons.iter())
                .find(|d| (a.x..b.x).contains(&d.center.x) && (a.y..b.y).contains(&d.center.y))
                .map(|d| d.color.a)
                .unwrap_or_else(|| panic!("no icon on {name}'s chip"))
        };
        let off = alpha("gpu");
        for (name, letter) in [("os", "L"), ("sound", "C"), ("clock", "R")] {
            assert!(alpha(name) < off, "{name}");
            let chip = chip_of(&s, &p, name);
            if let Some(at) = written(&scene, letter, m().small() - 1.0) {
                assert!(in_box(&at, chip), "{name}'s {letter}");
                for other in ["gpu", "launcher"] {
                    assert!(!in_box(&at, chip_of(&s, &p, other)), "{other}");
                }
            }
        }
    }
}

/// Pointing at a widget's row lights its chip in the palette too, and at
/// its chip lights its row; a frame is asked for only as the pointer comes
/// onto another widget.
#[test]
fn pointing_at_a_widget_lights_it_in_both_places() {
    let config = bar(&["os", "launcher"], &[], &[]);
    let (mut s, p) = lists(&config);
    let full = window(SCREEN);
    let os = entry_of(&s, &p, 0, "os");
    let chip = |name| chip_of(&s, &p, name);
    let (os_chip, launcher_chip) = (chip("os"), chip("launcher"));
    let alpha = |icons: &[Drawn], [a, b]: [Point; 2]| {
        (icons.iter())
            .find(|d| (a.x..b.x).contains(&d.center.x) && (a.y..b.y).contains(&d.center.y))
            .map(|d| d.color.a)
            .unwrap()
    };
    let (_, icons) = drawn_at(&mut s, &config, None);
    let dim = alpha(&icons, os_chip);
    assert_eq!(alpha(&icons, launcher_chip), dim);
    assert!(s.hover(Some(amid(os)), full, &none()), "onto a widget");
    assert!(!s.hover(Some((amid(os).0 + 20.0, amid(os).1)), full, &none()));
    let (_, icons) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    assert!(alpha(&icons, os_chip) > dim, "its chip lit");
    assert_eq!(alpha(&icons, launcher_chip), dim);
    assert!(s.hover(Some(amid(launcher_chip)), full, &none()));
    let (_, icons) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let launcher = entry_of(&s, &p, 0, "launcher");
    assert!(
        icons_in(&icons, launcher).contains(&Symbol::ChevronRight),
        "its row lit"
    );
    assert!(!icons_in(&icons, os).contains(&Symbol::ChevronRight));
}

/// One off the bar goes onto it, and one on it moves, from wherever its
/// row is.
#[test]
fn a_widget_dragged_from_the_palette_goes_where_it_is_dropped() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let gpu = amid(chip_of(&s, &p, "gpu"));
    assert_eq!(s.hit(gpu, SCREEN, &none()), Some(Hit::Palette("gpu")));
    let center = end_of(&s, &p, 1);
    let on = applied(&config, &dragged(&mut s, &config, gpu, center));
    assert_eq!(on.widgets.center, names(&["gpu"]));
    assert_eq!(
        (&on.widgets.left, &on.widgets.right),
        (&config.widgets.left, &config.widgets.right)
    );
    let (mut s, p) = lists(&on);
    let clock = amid(chip_of(&s, &p, "clock"));
    let first = s.editor(&p).parts[0].entries[0];
    let before_os = (amid(first).0, first[0].y + 2.0);
    let moved = applied(&on, &dragged(&mut s, &on, clock, before_os));
    assert_eq!(moved.widgets.left, names(&["clock", "os"]));
    assert!(moved.widgets.right.is_empty());
    assert_eq!(moved.widgets.center, on.widgets.center);
}

/// A new spacer from the palette's heading goes where it is let go on a
/// part, and nowhere at all on the palette, outside the editor or at a
/// click.
#[test]
fn the_palette_s_spacer_adds_one_where_it_is_dropped_and_nowhere_else() {
    let config = bar(&["os", "launcher"], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let spacer = amid(s.editor(&p).palette.spacer);
    assert_eq!(s.hit(spacer, SCREEN, &none()), Some(Hit::PaletteSpacer));
    let os = entry_of(&s, &p, 0, "os");
    let between = (amid(os).0, os[1].y + m().entry_gap() / 2.0);
    let after = applied(&config, &dragged(&mut s, &config, spacer, between));
    assert_eq!(after.widgets.left, names(&["os", SPACER, "launcher"]));
    let capsules = s.placed(SCREEN, "widgets.capsule.show").unwrap();
    for nowhere in [on_palette(&s, &p), (capsules.track.0, capsules.middle)] {
        let (mut s, _) = lists(&config);
        assert_eq!(dragged(&mut s, &config, spacer, nowhere), Response::Redraw);
    }
    let (mut s, _) = lists(&config);
    assert_eq!(
        clicked(&mut s, &config, spacer),
        (Response::Redraw, Response::Nothing)
    );
}

/// Every widget's row, in whichever part, and its chip in the palette: a
/// press let go where it was opens the part that starts with the widget's
/// Part of the Bar, its tab marked and its heading under the strip, or as
/// near as the page's end lets it, where it stays once the area is drawn,
/// in a larger font, which moves every heading.
#[test]
fn a_click_on_a_widget_opens_its_settings_from_its_row_or_its_chip() {
    let config = every_widget();
    let (shown, p) = lists(&config);
    let mut clicked_on = 0;
    let rows = (0..3).flat_map(|k| {
        let shown = &shown;
        let p = &p;
        (0..shown.lists[k].len()).map(move |i| {
            (
                shown.lists[k][i].clone(),
                shown.editor(p).parts[k].entries[i],
            )
        })
    });
    let chips: Vec<_> = (shown.editor(&p).palette.lines.iter())
        .flat_map(|line| line.chips.iter().map(|&(n, r)| (n.to_owned(), r)))
        .collect();
    let mut larger = config.clone();
    larger.font.size = 19.5;
    for (name, r) in rows.collect::<Vec<_>>().into_iter().chain(chips) {
        let (mut s, _) = lists(&config);
        let at = amid(r);
        assert_eq!(
            clicked(&mut s, &config, at),
            (Response::Redraw, Response::Redraw)
        );
        assert_eq!(s.part().widget, Some(name.as_str()), "{name}");
        let place = (s.part().groups.iter().flat_map(|g| g.rows))
            .find(|r| matches!(r.control, Control::Place(w) if w == name));
        assert!(place.is_some(), "{name}");
        for drawn in [false, true] {
            if drawn {
                drawn_on(&mut s, &larger, &none(), IconSet::Tonish);
            }
            let laid = s.lay(SCREEN);
            assert_eq!(s.scrolled().at, laid.start(s.part_index()), "{name}");
            let &(_, [h0, _]) = (laid.headings.iter())
                .find(|&&(p, _)| p == s.part_index())
                .unwrap_or_else(|| panic!("{name}'s part has no heading"));
            let [v0, _] = s.view(SCREEN);
            let end = s.scrolled().at == laid.run.most();
            assert!(h0.y == v0.y || (end && h0.y > v0.y), "{name}");
        }
        clicked_on += 1;
    }
    assert_eq!(
        clicked_on,
        2 * (KINDS.len() - 1),
        "every widget but the spacer, twice"
    );
}

// ── A part's + ───────────────────────────────────────────────────────────────

/// Part `k`'s picker opened by a press on its +.
fn picking(s: &mut Settings, p: &Placed, config: &Config, k: usize) -> [Point; 2] {
    let add = amid(s.editor(p).parts[k].add);
    assert_eq!(s.hit(add, SCREEN, &none()), Some(Hit::Add(k)));
    assert_eq!(
        clicked(s, config, add),
        (Response::Redraw, Response::Nothing)
    );
    assert_eq!(s.adding, Some(k));
    s.sheet(SCREEN)
}

/// Widget `name`'s chip in the open picker `sheet`.
fn pick_of(s: &Settings, sheet: [Point; 2], name: &str) -> (f32, f32) {
    let laid = s.laid_adding(sheet);
    let chip = (laid.lines.iter())
        .flat_map(|line| line.chips.clone())
        .find(|&(n, _)| n == name)
        .unwrap()
        .1;
    amid(chip)
}

/// Under its part's +, at the part's start, its middle or its end as the
/// part stands on the bar, titled for its part, with Spacer and every
/// widget's chip; it alone takes the pointer.
#[test]
fn a_part_s_plus_opens_the_picker_under_it() {
    let config = Config::default();
    for k in 0..3 {
        let (mut s, p) = lists(&config);
        let editor = s.editor(&p);
        let part = &editor.parts[k];
        let sheet @ [s0, s1] = picking(&mut s, &p, &config, k);
        assert!(s.sheet_open());
        assert!(s0.y > part.add[1].y, "under the +");
        let (column, w) = (s.column(SCREEN), s1.x - s0.x);
        assert!(s0.x >= column.0 && s1.x <= column.1 && w <= m().adding_w());
        let along = match k {
            0 => s0.x - part.r[0].x,
            1 => (s0.x + s1.x) / 2.0 - (part.r[0].x + part.r[1].x) / 2.0,
            _ => s1.x - part.r[1].x,
        };
        assert!(along.abs() < 0.01, "part {k}: {along}");
        let laid = s.laid_adding(sheet);
        assert_eq!(
            s.hit(amid(laid.spacer), SCREEN, &none()),
            Some(Hit::PickSpacer)
        );
        assert_eq!(
            s.hit(pick_of(&s, sheet, "gpu"), SCREEN, &none()),
            Some(Hit::Pick("gpu"))
        );
        let title = (s0.x + 20.0, laid.head);
        assert_eq!(s.hit(title, SCREEN, &none()), Some(Hit::Sheet));
        assert_eq!(
            s.hit(amid(part.add), SCREEN, &none()),
            None,
            "the rest takes none"
        );
        let chips: usize = laid.lines.iter().map(|line| line.chips.len()).sum();
        assert_eq!(chips, KINDS.len() - 1);
        let (scene, _) = drawn_at(&mut s, &config, None);
        let said = format!("Add to {}", ["Left", "Center", "Right"][k]);
        if let Some(at) = written(&scene, &said, m().label()) {
            assert!(in_box(&at, sheet), "{said}");
        }
    }
}

#[test]
fn a_widget_picked_goes_to_the_end_of_the_part_from_wherever_it_was() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let sheet = picking(&mut s, &p, &config, 1);
    let gpu = pick_of(&s, sheet, "gpu");
    let on = applied(
        &config,
        &s.press(gpu, window(SCREEN), &config, SCREEN, &none()),
    );
    assert!(s.adding.is_none() && !s.sheet_open());
    assert_eq!(on.widgets.center, names(&["gpu"]));
    let (mut s, p) = lists(&on);
    let sheet = picking(&mut s, &p, &on, 0);
    let at = pick_of(&s, sheet, "clock");
    let moved = applied(&on, &s.press(at, window(SCREEN), &on, SCREEN, &none()));
    assert_eq!(moved.widgets.left, names(&["os", "clock"]));
    assert!(moved.widgets.right.is_empty());
}

#[test]
fn a_widget_picked_for_the_part_it_is_in_stays_where_it_is() {
    let config = bar(&["os", "launcher"], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let sheet = picking(&mut s, &p, &config, 0);
    let at = pick_of(&s, sheet, "os");
    assert_eq!(
        s.press(at, window(SCREEN), &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.adding.is_none());
    assert_eq!(s.lists[0], names(&["os", "launcher"]));
}

#[test]
fn spacer_in_the_picker_adds_one_at_the_part_s_end() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let sheet = picking(&mut s, &p, &config, 2);
    let at = amid(s.laid_adding(sheet).spacer);
    let after = applied(
        &config,
        &s.press(at, window(SCREEN), &config, SCREEN, &none()),
    );
    assert_eq!(after.widgets.right, names(&["clock", SPACER]));
    assert!(s.adding.is_none() && !s.holding(), "a press drags nothing");
}

/// Closed by Escape or a press beside it, which does nothing else; a press
/// between its chips leaves it open.
#[test]
fn escape_or_a_press_beside_the_picker_closes_it() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let [s0, _] = picking(&mut s, &p, &config, 0);
    assert_eq!(s.key(engine::Key::Escape), Some(Response::Redraw));
    assert!(s.adding.is_none());
    let sheet = picking(&mut s, &p, &config, 0);
    let between = (s0.x + 20.0, s.laid_adding(sheet).head);
    assert_eq!(
        s.press(between, window(SCREEN), &config, SCREEN, &none()),
        Response::Nothing
    );
    assert_eq!(s.adding, Some(0));
    let capsules = s.placed(SCREEN, "widgets.capsule.show").unwrap();
    let toggle = amid(toggle_rect(&capsules));
    assert!(!in_box(&[[Point::new(toggle.0, toggle.1); 2]], sheet));
    assert_eq!(
        s.press(toggle, window(SCREEN), &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.adding.is_none() && !s.sheet_open());
}

/// Added through Spacer in a part's picker, and taken away by the cross on
/// its row, which no widget's row has.
#[test]
fn a_spacer_is_added_and_removed_in_its_part() {
    let config = Config::default();
    let (mut s, p) = lists(&config);
    let sheet = picking(&mut s, &p, &config, 1);
    let at = amid(s.laid_adding(sheet).spacer);
    let added = applied(
        &config,
        &s.press(at, window(SCREEN), &config, SCREEN, &none()),
    );
    assert_eq!(added.widgets.center, names(&[SPACER]));
    let (mut s, p) = lists(&added);
    let cross = amid(Settings::cross(entry_of(&s, &p, 1, SPACER)));
    assert_eq!(s.hit(cross, SCREEN, &none()), Some(Hit::RemoveSpacer(1, 0)));
    let change = s.press(cross, window(SCREEN), &added, SCREEN, &none());
    assert_eq!(applied(&added, &change).widgets, config.widgets);
    let (s, p) = lists(&config);
    let clock = Settings::cross(entry_of(&s, &p, 2, "clock"));
    assert_eq!(s.hit(amid(clock), SCREEN, &none()), Some(Hit::Entry(2, 0)));
}

// ── A spacer's sheet ─────────────────────────────────────────────────────────

/// Spacer `i` of part `k`'s sheet opened by a click on it.
fn spacer_sheet(s: &mut Settings, p: &Placed, config: &Config, k: usize, i: usize) -> [Point; 2] {
    let r = s.editor(p).parts[k].entries[i];
    assert_eq!(
        clicked(s, config, on(r)),
        (Response::Redraw, Response::Redraw)
    );
    assert_eq!(s.spacer_sheet, Some((k, i)));
    s.sheet(SCREEN)
}

/// Under the spacer, or over it where there is more room: Spacer Width as
/// the row it is anywhere, what the sheet says, and Remove.
#[test]
fn a_click_on_a_spacer_opens_its_width_and_remove() {
    let config = bar(&["os", SPACER], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    assert!(
        s.placed(SCREEN, "spacer.width").is_none(),
        "not in the part"
    );
    let r = entry_of(&s, &p, 0, SPACER);
    let sheet @ [s0, s1] = spacer_sheet(&mut s, &p, &config, 0, 1);
    assert!(s.sheet_open());
    assert!(s0.y >= r[1].y || s1.y <= r[0].y, "beside the spacer");
    let width = s.placed(SCREEN, "spacer.width").expect("in the sheet");
    assert_eq!(width.group, sheet);
    let slider = targets(&width);
    assert!(!slider.is_empty());
    for (hit, t) in slider {
        assert_eq!(hit, Hit::Slider("spacer.width"));
        assert!(in_box(&[t], sheet));
        assert_eq!(s.hit(amid(t), SCREEN, &none()), Some(hit));
    }
    let laid = s.laid_spacer_sheet(sheet).unwrap();
    assert!(in_box(&[laid.remove], sheet));
    assert_eq!(
        s.hit(amid(laid.remove), SCREEN, &none()),
        Some(Hit::RemoveSpacer(0, 1))
    );
    let (scene, _) = drawn_at(&mut s, &config, None);
    let said = "Every spacer is this wide.";
    if let Some(at) = written_in(&scene, crate::fonts::Family::Light, said, m().small()) {
        assert!(in_box(&at, sheet), "{said}");
    }
    if let Some(at) = written(&scene, "Remove", m().small()) {
        assert!(in_box(&at, laid.remove));
    }
    // A press beside it closes it, and does nothing else.
    let os = on(entry_of(&s, &p, 0, "os"));
    assert_eq!(
        s.press(os, window(SCREEN), &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.spacer_sheet.is_none() && !s.holding());
    assert!(s.placed(SCREEN, "spacer.width").is_none());
}

/// Held, it shows the width under the pointer; let go, it sets
/// `spacer.width`, and the sheet stays open; its arrow drops what the
/// window set.
#[test]
fn the_spacer_s_width_is_held_and_let_go_as_any_slider() {
    let config = bar(&["os", SPACER], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let sheet = spacer_sheet(&mut s, &p, &config, 0, 1);
    let width = s.placed(SCREEN, "spacer.width").unwrap();
    let full = window(SCREEN);
    let end = (width.track.1, width.middle);
    assert_eq!(
        s.press(end, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.holding());
    assert_eq!(s.held.map(|(_, _, v)| v), Some(400.0));
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    if let Some(at) = written(&scene, "400 px", m().small()) {
        assert!(in_box(&at, sheet), "the width held, in the sheet");
    }
    assert!(s.drag((width.track.0 - 50.0, width.middle), full));
    assert_eq!(
        s.release(&config),
        Response::Change(vec![("spacer.width", Value::Number(1.0))])
    );
    assert_eq!(s.spacer_sheet, Some((0, 1)), "it stays open");
    let mut set = Changes::default();
    set.set("spacer.width", Value::Number(1.0));
    let arrow = amid(arrow_rect(&width));
    assert!(in_box(&[[Point::new(arrow.0, arrow.1); 2]], sheet));
    assert_eq!(s.hit(arrow, SCREEN, &set), Some(Hit::Unset("spacer.width")));
    assert_eq!(
        s.press(arrow, full, &config, SCREEN, &set),
        Response::Unset(vec!["spacer.width"])
    );
}

/// Remove takes that spacer away, not another, and closes the sheet; a
/// spacer taken away elsewhere closes its sheet too.
#[test]
fn remove_in_the_spacer_s_sheet_removes_that_spacer_and_closes_it() {
    let config = bar(&["os", SPACER, "launcher", SPACER], &[], &["clock"]);
    let (mut s, p) = lists(&config);
    let sheet = spacer_sheet(&mut s, &p, &config, 0, 3);
    let remove = amid(s.laid_spacer_sheet(sheet).unwrap().remove);
    let after = applied(
        &config,
        &s.press(remove, window(SCREEN), &config, SCREEN, &none()),
    );
    assert_eq!(after.widgets.left, names(&["os", SPACER, "launcher"]));
    assert!(s.spacer_sheet.is_none());
    let (mut s, p) = lists(&config);
    spacer_sheet(&mut s, &p, &config, 0, 3);
    s.take(&after);
    assert!(s.spacer_sheet.is_none(), "its spacer is gone");
}

// ── Part of the Bar ──────────────────────────────────────────────────────────

/// Part of the Bar on the clock's part, which the bar holds on the right
/// as shipped: each segment by its place, Off first.
#[test]
fn part_of_the_bar_puts_a_widget_on_takes_it_off_and_moves_it() {
    let mut config = Config::default();
    let full = window(SCREEN);
    let mut s = Settings::default();
    let row = "clock.~place";
    let segment = |s: &mut Settings, config: &Config, i: usize| {
        let p = show_with(s, SCREEN, row, config);
        let segments = targets(&p);
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[i].0, Hit::Segment(row, i));
        amid(segments[i].1)
    };
    let (off, left, center, right) = (0, 1, 2, 3);
    let at = segment(&mut s, &config, right);
    assert_eq!(s.place_of("clock"), right);
    assert_eq!(
        s.press(at, full, &config, SCREEN, &none()),
        Response::Nothing,
        "where it is already"
    );
    // To the end of the left part, in one change of the three lists.
    let at = segment(&mut s, &config, left);
    let change = s.press(at, full, &config, SCREEN, &none());
    let was = config.clone();
    config = applied(&config, &change);
    let mut moved = was.widgets.left.clone();
    moved.push("clock".into());
    assert_eq!(config.widgets.left, moved);
    assert!(!config.widgets.right.iter().any(|n| n == "clock"));
    assert_eq!(config.widgets.center, was.widgets.center);
    // Off the bar.
    let at = segment(&mut s, &config, off);
    assert_eq!(s.place_of("clock"), left);
    let change = s.press(at, full, &config, SCREEN, &none());
    config = applied(&config, &change);
    assert!(
        !config
            .widgets
            .parts()
            .iter()
            .any(|p| p.iter().any(|n| n == "clock"))
    );
    assert_eq!(config.widgets.left, was.widgets.left);
    // And on again, in the middle.
    let at = segment(&mut s, &config, center);
    assert_eq!(s.place_of("clock"), off);
    let change = s.press(at, full, &config, SCREEN, &none());
    config = applied(&config, &change);
    assert_eq!(
        config.widgets.center.last().map(String::as_str),
        Some("clock")
    );
    segment(&mut s, &config, center);
    assert_eq!(s.place_of("clock"), center);
}

// ── The widgets' settings ────────────────────────────────────────────────────

#[test]
fn the_ping_s_style_reads_and_sets_its_constant_s_value() {
    let r = row("net.ping_style");
    let mut c = Config::default();
    for (word, style) in [
        ("below", PingStyle::Below),
        ("behind", PingStyle::Behind),
        ("bars", PingStyle::Bars),
    ] {
        (r.set)(&mut c, &Value::Text(word.into()));
        assert_eq!(c.net.ping_style, style);
        assert_eq!((r.get)(&c), Value::Text(word.into()));
    }
}

/// On the Indicator tab: Indicator and Right Edge turn off at a press, on
/// as shipped, and Padding sets the room from 0 to 24.
#[test]
fn the_indicator_s_rows_turn_it_and_the_edge_off_and_set_its_padding() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for path in ["sound.indicator", "sound.edge"] {
        let at = control(&mut s, path);
        let off = Response::Change(vec![(path, Value::Bool(false))]);
        assert_eq!(press(&mut s, at, &config), off, "{path}");
        (row(path).set)(&mut config, &Value::Bool(false));
        assert_eq!((row(path).get)(&config), Value::Bool(false), "{path}");
    }
    assert!(!config.sound.indicator && !config.sound.edge);
    let at = control(&mut s, "sound.indicator_padding");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(s.held.map(|(_, _, v)| v), Some(12.0), "half way along");
    assert!(s.drag((at.0 + 500.0, at.1), card()));
    let most = Response::Change(vec![("sound.indicator_padding", Value::Number(24.0))]);
    assert_eq!(s.release(&config), most);
    (row("sound.indicator_padding").set)(&mut config, &Value::Number(24.0));
    assert_eq!(config.sound.indicator_padding, 24.0);
}

/// On the indicator's tabs: the line's Look takes each of its looks at a
/// press, Level Speed sets the stiffness from 100 to 800, and Past 100 %
/// the colour over 100 %, the scheme's alert or another.
#[test]
fn the_indicator_rows_read_and_set_their_settings() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let looks = targets(&show(&mut s, "sound.line"));
    // From the shipped Glow, which a press on it leaves as it is.
    assert_eq!(
        press(&mut s, middle(looks[0].1), &config),
        Response::Nothing
    );
    for (i, word, line) in [
        (1, "segments", SoundLine::Segments),
        (2, "sink", SoundLine::Sink),
        (0, "glow", SoundLine::Glow),
    ] {
        let chosen = Response::Change(vec![("sound.line", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(looks[i].1), &config), chosen);
        (row("sound.line").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.sound.line, line);
        assert_eq!((row("sound.line").get)(&config), Value::Text(word.into()));
    }
    let Control::Slider(speed) = row("sound.level_stiffness").control else {
        panic!("not the level's speed");
    };
    assert_eq!((speed.min, speed.max, speed.step), (100.0, 800.0, 10.0));
    (row("sound.level_stiffness").set)(&mut config, &Value::Number(800.0));
    assert_eq!(config.sound.level_stiffness, 800.0);
    let past = row("sound.amplified_color");
    assert!(matches!(past.control, Control::Paint("alert")));
    for (text, paint) in [
        ("bad", Paint::Role(Role::Bad)),
        (
            "#fd4663",
            Paint::Own(renderer::Rgba::from_hex(0xfd4663, 1.0)),
        ),
        ("loud", Paint::Own(renderer::Rgba::from_hex(0xfd4663, 1.0))),
        ("scheme", Paint::Scheme),
    ] {
        (past.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.sound.amplified_color, paint, "{text}");
        assert_eq!((past.get)(&config), Value::Text(config::paint_text(paint)));
    }
}

/// The indicator's rows under the Indicator tab, with its preview, and
/// the line's under Fullscreen Line, with its own, none of them the sound
/// widget's; found by the tab's name, as the area's are by the area's.
#[test]
fn the_indicator_s_rows_are_in_its_tab_and_the_line_s_in_its_own() {
    let sound = area("Sound");
    let tabs: Vec<_> = AREAS[sound].parts.iter().map(|p| p.name).collect();
    assert_eq!(tabs, ["Sound", "Indicator", "Fullscreen Line", "Video"]);
    for path in [
        "sound.~indicator_preview",
        "sound.indicator",
        "sound.edge",
        "sound.indicator_duration",
        "sound.indicator_place",
        "sound.indicator_scale",
        "sound.indicator_padding",
        "sound.level_stiffness",
        "sound.output_color",
        "sound.input_color",
        "sound.amplified_color",
    ] {
        assert_eq!(place(path), (sound, 1), "{path}");
    }
    for path in [
        "sound.fullscreen",
        "sound.line",
        "sound.line_thickness",
        "sound.line_edge",
        "sound.line_length",
        "sound.line_output_color",
        "sound.line_input_color",
        "sound.line_amplified_color",
        "sound.line_track_color",
        "sound.line_track_opacity",
        "sound.line_mark_color",
        "sound.~line_preview",
    ] {
        assert_eq!(place(path), (sound, 2), "{path}");
    }
    assert_eq!(row("sound.line").label, "Look");
    let mut s = showing(0, 0, &Config::default());
    search(&mut s, "indicator");
    let found: Vec<_> = (s.shown().into_iter())
        .flat_map(|s| s.groups)
        .map(|g| (g.title, g.rows.len()))
        .collect();
    let group = ("Sound › Indicator › Indicator".to_owned(), 10);
    assert!(found.contains(&group), "{found:?}");
}

/// Stays Out in seconds and Size in times the text size, each to its
/// range; Place at a press on each; and Output and Input by the scheme's
/// accent and its second colour, another of its colours or one of their
/// own.
#[test]
fn the_indicator_s_rows_set_its_duration_place_size_and_colours() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, range, set) in [
        ("sound.indicator_duration", (0.5, 5.0, 0.1), 3.0),
        ("sound.indicator_scale", (0.6, 2.0, 0.05), 1.5),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!((slider.min, slider.max, slider.step), range, "{path}");
        (row(path).set)(&mut config, &Value::Number(set));
        assert_eq!((row(path).get)(&config), Value::Number(set), "{path}");
    }
    assert_eq!(config.sound.indicator_duration, 3.0);
    assert_eq!(config.sound.indicator_scale, 1.5);
    let places = targets(&show(&mut s, "sound.indicator_place"));
    for (i, word, place) in [
        (0, "top", IndicatorPlace::Top),
        (2, "bottom", IndicatorPlace::Bottom),
        (1, "middle", IndicatorPlace::Middle),
    ] {
        let chosen = Response::Change(vec![("sound.indicator_place", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(places[i].1), &config), chosen);
        (row("sound.indicator_place").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.sound.indicator_place, place);
        let read = (row("sound.indicator_place").get)(&config);
        assert_eq!(read, Value::Text(word.into()));
    }
    let own = Paint::Own(renderer::Rgba::from_hex(0x3cb4a0, 1.0));
    for (path, role) in [
        ("sound.output_color", "accent"),
        ("sound.input_color", "second"),
    ] {
        let r = row(path);
        assert!(
            matches!(r.control, Control::Paint(p) if p == role),
            "{path}"
        );
        for (text, paint) in [
            ("good", Paint::Role(Role::Good)),
            ("#3cb4a0", own),
            ("teal", own),
            ("scheme", Paint::Scheme),
        ] {
            (r.set)(&mut config, &Value::Text(text.into()));
            let set = match path {
                "sound.output_color" => config.sound.output_color,
                _ => config.sound.input_color,
            };
            assert_eq!(set, paint, "{path} {text}");
            assert_eq!((r.get)(&config), Value::Text(config::paint_text(paint)));
        }
    }
}

const LINE_ROWS: [&str; 10] = [
    "sound.line",
    "sound.line_thickness",
    "sound.line_edge",
    "sound.line_length",
    "sound.line_output_color",
    "sound.line_input_color",
    "sound.line_amplified_color",
    "sound.line_track_color",
    "sound.line_track_opacity",
    "sound.line_mark_color",
];

/// As Shows sets it: set in under Shows, which shows whatever it says, so
/// that the tab always has a row; and none of them with the indicator off.
#[test]
fn the_line_s_rows_show_only_while_fullscreen_shows_the_line() {
    let (area, part) = place("sound.fullscreen");
    let shows_row = row("sound.fullscreen");
    for (word, shows, indicator, shown) in [
        ("line", SoundFullscreen::Line, true, true),
        ("indicator", SoundFullscreen::Indicator, true, false),
        ("nothing", SoundFullscreen::Nothing, true, false),
        ("line", SoundFullscreen::Line, false, false),
    ] {
        let mut config = Config::default();
        config.sound.indicator = indicator;
        (shows_row.set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.sound.fullscreen, shows);
        assert_eq!((shows_row.get)(&config), Value::Text(word.into()));
        let s = showing(area, part, &config);
        assert!(s.placed(FLOATING, "sound.fullscreen").is_some());
        for path in LINE_ROWS {
            let p = s.placed(FLOATING, path);
            assert_eq!(p.is_some(), shown, "{path} with {shows:?}, {indicator}");
            assert!(p.is_none_or(|p| p.indent == m().indent()), "{path}");
        }
    }
}

/// Thickness in times its look's own and Length in per cent of the
/// monitor's width, each to its range, and Edge at a press on each.
#[test]
fn the_line_s_rows_set_its_thickness_edge_and_length() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, range, set) in [
        ("sound.line_thickness", (0.5, 3.0, 0.05), 2.0),
        ("sound.line_length", (20.0, 100.0, 5.0), 60.0),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!((slider.min, slider.max, slider.step), range, "{path}");
        (row(path).set)(&mut config, &Value::Number(set));
        assert_eq!((row(path).get)(&config), Value::Number(set), "{path}");
    }
    assert_eq!(config.sound.line_thickness, 2.0);
    assert_eq!(config.sound.line_length, 60.0);
    let edges = targets(&show(&mut s, "sound.line_edge"));
    for (i, word, edge) in [(1, "top", LineEdge::Top), (0, "bottom", LineEdge::Bottom)] {
        let chosen = Response::Change(vec![("sound.line_edge", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(edges[i].1), &config), chosen);
        (row("sound.line_edge").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.sound.line_edge, edge);
        assert_eq!(
            (row("sound.line_edge").get)(&config),
            Value::Text(word.into())
        );
    }
}

/// Output, Input, Past 100 %, Track and the mark's each by the scheme's
/// colour its swatch shows, another of its colours or one of its own, a
/// wrong one leaving it as it was; and Track Strength in per cent.
#[test]
fn the_line_s_colour_rows_set_its_colours_and_its_track_s_strength() {
    let mut config = Config::default();
    let own = Paint::Own(renderer::Rgba::from_hex(0x3cb4a0, 1.0));
    for (path, role) in [
        ("sound.line_output_color", "accent"),
        ("sound.line_input_color", "second"),
        ("sound.line_amplified_color", "alert"),
        ("sound.line_track_color", "surface"),
        ("sound.line_mark_color", "#ffffff"),
    ] {
        let r = row(path);
        assert!(
            matches!(r.control, Control::Paint(p) if p == role),
            "{path}"
        );
        for (text, paint) in [
            ("good", Paint::Role(Role::Good)),
            ("#3cb4a0", own),
            ("teal", own),
            ("scheme", Paint::Scheme),
        ] {
            (r.set)(&mut config, &Value::Text(text.into()));
            let s = &config.sound;
            let set = match path {
                "sound.line_output_color" => s.line_output_color,
                "sound.line_input_color" => s.line_input_color,
                "sound.line_amplified_color" => s.line_amplified_color,
                "sound.line_track_color" => s.line_track_color,
                _ => s.line_mark_color,
            };
            assert_eq!(set, paint, "{path} {text}");
            assert_eq!((r.get)(&config), Value::Text(config::paint_text(paint)));
        }
    }
    let strength = row("sound.line_track_opacity");
    let Control::Slider(slider) = strength.control else {
        panic!("Track Strength is no slider");
    };
    assert_eq!((slider.min, slider.max, slider.step), (0.0, 100.0, 5.0));
    (strength.set)(&mut config, &Value::Number(35.0));
    assert_eq!(config.sound.line_track_opacity, 35.0);
    assert_eq!((strength.get)(&config), Value::Number(35.0));
}

#[test]
fn a_colour_swatch_sets_its_colour_and_a_wrong_one_leaves_the_colour_as_it_was() {
    let r = row("net.colors.up");
    let mut c = Config::default();
    assert!(!c.net.colors.custom, "the scheme's colours, as shipped");
    assert_eq!((r.get)(&c), Value::Text("scheme".into()));
    (r.set)(&mut c, &Value::Text("#b39ddb".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
    assert!(c.net.colors.custom, "a colour picked is the traffic's own");
    (r.set)(&mut c, &Value::Text("lilac".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
    (r.set)(&mut c, &Value::Text("scheme".into()));
    assert_eq!(c.net.colors.up, Paint::Scheme, "the scheme's again");
    (r.set)(&mut c, &Value::Text("bad".into()));
    assert_eq!(c.net.colors.up, Paint::Role(Role::Bad), "the scheme's bad");
}

/// The traffic's colours show only while it has colours of its own: the
/// scheme's apply otherwise, whatever they say.
#[test]
fn the_traffic_s_colours_show_only_while_it_has_colours_of_its_own() {
    let mut config = Config::default();
    let (area, part) = place("net.colors.custom");
    let mut s = showing(area, part, &config);
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        let colours = ["up", "down", "good", "warn", "bad"].map(|c| format!("net.colors.{c}"));
        colours.map(|c| rows.iter().any(|p| p.row.path == c))
    };
    assert_eq!(shown(&s), [false; 5]);
    assert!(s.placed(SCREEN, "net.colors.custom").is_some());
    config.net.colors.custom = true;
    s.take(&config);
    assert_eq!(shown(&s), [true; 5]);
}

/// On the updates' settings: the count's style takes each of its choices
/// at a press, its colour the scheme's or another, and the checks' toggles
/// and slider their settings.
#[test]
fn the_updates_rows_read_and_set_their_settings() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, "updates.count"));
    // From the shipped Corner, which a press on it leaves as it is.
    assert_eq!(
        press(&mut s, middle(segments[0].1), &config),
        Response::Nothing
    );
    for (i, word, style) in [
        (1, "beside", CountStyle::Beside),
        (2, "hidden", CountStyle::Hidden),
        (0, "corner", CountStyle::Corner),
    ] {
        let chosen = Response::Change(vec![("updates.count", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), chosen);
        (row("updates.count").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.updates.count, style);
        let shown = (row("updates.count").get)(&config);
        assert_eq!(shown, Value::Text(word.into()));
    }
    let color = row("updates.color");
    for (text, paint) in [
        ("second", Paint::Role(Role::Second)),
        (
            "#336699",
            Paint::Own(renderer::Rgba::from_hex(0x336699, 1.0)),
        ),
        ("lilac", Paint::Own(renderer::Rgba::from_hex(0x336699, 1.0))),
        ("scheme", Paint::Scheme),
    ] {
        (color.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.updates.color, paint, "{text}");
    }
    for path in ["updates.news", "updates.aur"] {
        let at = control(&mut s, path);
        let off = Response::Change(vec![(path, Value::Bool(false))]);
        assert_eq!(press(&mut s, at, &config), off, "{path}");
        (row(path).set)(&mut config, &Value::Bool(false));
        assert_eq!((row(path).get)(&config), Value::Bool(false), "{path}");
    }
    assert!(!config.updates.news && !config.updates.aur);
    let Control::Slider(every) = row("updates.every").control else {
        panic!("not the interval");
    };
    assert_eq!((every.min, every.max, every.step), (5.0, 720.0, 5.0));
    (row("updates.every").set)(&mut config, &Value::Number(90.0));
    assert_eq!(config.updates.every, 90.0);
}

/// On the update's settings: the command typed into its field, which says
/// what the blank one runs, the toggles at a press, and each choice of Run
/// In and When It Ends.
#[test]
fn the_update_s_rows_set_its_settings() {
    let mut s = Settings::default();
    let shipped = Config::default();
    let mut config = Config::default();
    let path = "updates.update.command";
    let Control::Text(check) = row(path).control else {
        panic!("{path} is no field");
    };
    assert_eq!(check(""), Ok("paru, yay or pacman -Syu".into()));
    assert_eq!(check(" topgrade "), Ok("topgrade".into()));
    let at = field(&mut s, path);
    assert_eq!(press(&mut s, at, &shipped), Response::Redraw);
    typed(&mut s, "topgrade");
    let typed_in = Response::Change(vec![(path, Value::Text("topgrade".into()))]);
    assert_eq!(s.key(Key::Enter), Some(typed_in));
    (row(path).set)(&mut config, &Value::Text("topgrade".into()));
    assert_eq!(config.updates.update.command, "topgrade");
    assert_eq!((row(path).get)(&config), Value::Text("topgrade".into()));
    for path in ["updates.update.confirm", "updates.update.notify"] {
        let at = control(&mut s, path);
        let on = Response::Change(vec![(path, Value::Bool(true))]);
        assert_eq!(press(&mut s, at, &shipped), on, "{path}");
        (row(path).set)(&mut config, &Value::Bool(true));
        assert_eq!((row(path).get)(&config), Value::Bool(true), "{path}");
    }
    assert!(config.updates.update.confirm && config.updates.update.notify);
    for (path, words) in [
        ("updates.update.ended", ["stay", "back", "close"].as_slice()),
        ("updates.update.run", &["panel", "terminal"]),
    ] {
        let segments = targets(&show(&mut s, path));
        for (i, word) in words.iter().enumerate().skip(1) {
            let chosen = Response::Change(vec![(path, Value::Text((*word).into()))]);
            assert_eq!(press(&mut s, middle(segments[i].1), &shipped), chosen);
            (row(path).set)(&mut config, &Value::Text((*word).into()));
            assert_eq!((row(path).get)(&config), Value::Text((*word).into()));
        }
    }
    let update = &config.updates.update;
    assert_eq!(
        (update.ended, update.run),
        (UpdateEnd::Close, UpdateRun::Terminal)
    );
}

/// On the video's settings: the browser typed into its field, which says
/// that the blank one shows no recommendations, and keeps a profile's
/// path whole.
#[test]
fn the_video_s_login_row_sets_the_browser_its_recommendations_load_with() {
    let mut s = Settings::default();
    let shipped = Config::default();
    let mut config = Config::default();
    let path = "video.login";
    let Control::Text(check) = row(path).control else {
        panic!("{path} is no field");
    };
    assert_eq!(check(""), Ok("no recommendations".into()));
    assert_eq!(check(" brave "), Ok("brave".into()));
    let login = "firefox:~/.zen/x5k2kz6i.Default (release)";
    let at = field(&mut s, path);
    assert_eq!(press(&mut s, at, &shipped), Response::Redraw);
    typed(&mut s, login);
    let typed_in = Response::Change(vec![(path, Value::Text(login.into()))]);
    assert_eq!(s.key(Key::Enter), Some(typed_in));
    (row(path).set)(&mut config, &Value::Text(login.into()));
    assert_eq!(config.video.login, login);
    assert_eq!((row(path).get)(&config), Value::Text(login.into()));
}

/// On the video's settings: each quality its own choice, in the order of
/// the constants, and the decoding, the volume a video starts at and the
/// card's width.
#[test]
fn the_video_s_rows_set_how_it_plays_and_the_card_s_width() {
    let mut config = Config::default();
    let quality = row("video.quality");
    let options = quality.control.options();
    assert_eq!(options.len(), config::Quality::ALL.len());
    for ((_, value), want) in options.into_iter().zip(config::Quality::ALL) {
        (quality.set)(&mut config, &Value::Text(value.into()));
        assert_eq!(config.video.quality, want, "{value}");
        assert_eq!((quality.get)(&config), Value::Text(value.into()));
    }
    let decoding = row("video.hardware_decoding");
    (decoding.set)(&mut config, &Value::Bool(false));
    assert!(!config.video.hardware_decoding);
    assert_eq!((decoding.get)(&config), Value::Bool(false));
    for (path, value) in [("video.volume", 35.0), ("video.width", 640.0)] {
        (row(path).set)(&mut config, &Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(value), "{path}");
    }
    assert_eq!((config.video.volume, config.video.width), (35.0, 640.0));
}

/// On the terminal's settings: a family but never a blank one, which is a
/// widget's look's alone, the colours by a word or a hex, the size's
/// choice, and the sliders in whole pixels and lines.
#[test]
fn the_terminal_s_rows_set_its_look() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let set = |config: &mut Config, path: &str, value: Value| (row(path).set)(config, &value);
    let text = |t: &str| Value::Text(t.into());
    set(&mut config, "updates.terminal.font.family", text("serif"));
    set(&mut config, "updates.terminal.font.family", text(" "));
    assert_eq!(config.updates.terminal.font.family, "serif");
    for (path, word, paint) in [
        (
            "updates.terminal.background",
            "shadow",
            Paint::Role(Role::Shadow),
        ),
        (
            "updates.terminal.color",
            "#336699",
            Paint::Own(renderer::Rgba::from_hex(0x336699, 1.0)),
        ),
    ] {
        set(&mut config, path, text(word));
        set(&mut config, path, text("lilac"));
        assert_eq!((row(path).get)(&config), text(word), "{path}");
        let t = &config.updates.terminal;
        let now = if path.ends_with("background") {
            t.background
        } else {
            t.color
        };
        assert_eq!(now, paint, "{path}");
    }
    let size = "updates.terminal.size";
    let segments = targets(&show(&mut s, size));
    let own = Response::Change(vec![(size, text("own"))]);
    assert_eq!(press(&mut s, middle(segments[1].1), &config), own);
    set(&mut config, size, text("own"));
    assert_eq!(config.updates.terminal.size, TerminalSize::Own);
    assert_eq!((row(size).get)(&config), text("own"));
    for (path, range, value, kept) in [
        ("updates.terminal.font.size", (7.0, 18.0, 0.5), 12.5, 12.5),
        ("updates.terminal.opacity", (0.0, 100.0, 5.0), 55.0, 55.0),
        (
            "updates.terminal.width",
            (300.0, 1000.0, 10.0),
            640.4,
            640.0,
        ),
        (
            "updates.terminal.height",
            (200.0, 800.0, 10.0),
            479.6,
            480.0,
        ),
        ("updates.terminal.lines", (50.0, 5000.0, 50.0), 99.5, 100.0),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!((slider.min, slider.max, slider.step), range, "{path}");
        set(&mut config, path, Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(kept), "{path}");
    }
}

/// The updates' level colours show only while the panel has colours of
/// its own, as the traffic's do, and picking one turns them on.
#[test]
fn the_updates_level_colours_show_only_while_it_has_colours_of_its_own() {
    let mut config = Config::default();
    let (area, part) = place("updates.colors.custom");
    let mut s = showing(area, part, &config);
    let levels = ["major", "minor", "patch", "rebuild"].map(|l| format!("updates.colors.{l}"));
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        levels.clone().map(|l| rows.iter().any(|p| p.row.path == l))
    };
    assert_eq!(shown(&s), [false; 4]);
    assert!(s.placed(SCREEN, "updates.colors.custom").is_some());
    (row("updates.colors.patch").set)(&mut config, &Value::Text("accent".into()));
    assert!(
        config.updates.colors.custom,
        "a colour picked is the panel's own"
    );
    assert_eq!(config.updates.colors.patch, Paint::Role(Role::Accent));
    s.take(&config);
    assert_eq!(shown(&s), [true; 4]);
}

/// On the layout's settings: each toggle turns its setting at a press.
#[test]
fn the_layout_s_rows_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, set) in [
        ("layout.capsule", true),
        ("layout.label", true),
        ("layout.announce", false),
        ("layout.columns", false),
    ] {
        let at = control(&mut s, path);
        let changed = Response::Change(vec![(path, Value::Bool(set))]);
        assert_eq!(press(&mut s, at, &config), changed, "{path}");
        (row(path).set)(&mut config, &Value::Bool(set));
        assert_eq!((row(path).get)(&config), Value::Bool(set), "{path}");
    }
    let l = &config.layout;
    assert!(l.capsule && l.label && !l.announce && !l.columns);
}

/// On the network's settings: each toggle turns its setting on at a press.
#[test]
fn the_network_s_rows_read_and_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for path in ["network.capsule", "network.label", "network.signal"] {
        let at = control(&mut s, path);
        let on = Response::Change(vec![(path, Value::Bool(true))]);
        assert_eq!(press(&mut s, at, &config), on, "{path}");
        (row(path).set)(&mut config, &Value::Bool(true));
        assert_eq!((row(path).get)(&config), Value::Bool(true), "{path}");
    }
    let n = &config.network;
    assert!(n.capsule && n.label && n.signal);
}

/// On the notifications' settings: each toggle turns its setting at a
/// press, and each slider sets its number, which it shows in its unit.
#[test]
fn the_notifications_rows_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, set) in [
        ("notifications.capsule", true),
        ("notifications.serve", false),
    ] {
        let at = control(&mut s, path);
        let changed = Response::Change(vec![(path, Value::Bool(set))]);
        assert_eq!(press(&mut s, at, &config), changed, "{path}");
        (row(path).set)(&mut config, &Value::Bool(set));
        assert_eq!((row(path).get)(&config), Value::Bool(set), "{path}");
    }
    assert!(config.notifications.capsule && !config.notifications.serve);
    for (path, value, shown) in [
        ("notifications.timeout", 8.5, "8.5 s"),
        ("notifications.shown", 4.0, "4"),
        ("notifications.history", 100.0, "100"),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!(slider.show(value), shown, "{path}");
        (row(path).set)(&mut config, &Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(value), "{path}");
    }
    let n = &config.notifications;
    assert_eq!((n.timeout, n.shown, n.history), (8.5, 4.0, 100.0));
}

/// Under Time Left: each choice's chips set its value, which the row reads
/// back, so that the chip chosen shows lit; the colour takes the scheme's
/// words and one of its own; the sliders show their units; the toggles
/// turn.
#[test]
fn the_time_left_rows_set_what_they_show() {
    let mut config = Config::default();
    let words = |path: &str| -> Vec<&'static str> {
        (row(path).control.options().into_iter())
            .map(|(_, word)| word)
            .collect()
    };
    let look = row("notifications.time_left.look");
    let looks = [
        TimeLeft::Line,
        TimeLeft::Pill,
        TimeLeft::Edge,
        TimeLeft::Soft,
        TimeLeft::Glow,
        TimeLeft::Rim,
    ];
    assert_eq!(
        words(look.path),
        ["line", "pill", "edge", "soft", "glow", "rim"]
    );
    for (word, want) in words(look.path).into_iter().zip(looks).rev() {
        (look.set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.notifications.time_left.look, want);
        assert_eq!((look.get)(&config), Value::Text(word.into()));
    }
    let drains = row("notifications.time_left.drains");
    let ways = [Drains::Start, Drains::Middle, Drains::End];
    assert_eq!(words(drains.path), ["start", "middle", "end"]);
    for (word, want) in words(drains.path).into_iter().zip(ways).rev() {
        (drains.set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.notifications.time_left.drains, want);
        assert_eq!((drains.get)(&config), Value::Text(word.into()));
    }
    let color = row("notifications.time_left.color");
    for (text, paint) in [
        ("good", Paint::Role(Role::Good)),
        (
            "#ff3366",
            Paint::Own(renderer::Rgba::from_hex(0xff3366, 1.0)),
        ),
        ("scheme", Paint::Scheme),
    ] {
        (color.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.notifications.time_left.color, paint);
        assert_eq!((color.get)(&config), Value::Text(text.into()));
    }
    (color.set)(&mut config, &Value::Text("nonsense".into()));
    assert_eq!(config.notifications.time_left.color, Paint::Scheme, "kept");
    for (path, value, shown) in [
        ("notifications.time_left.strength", 60.0, "60 %"),
        ("notifications.time_left.thickness", 2.5, "2.50 ×"),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!(slider.show(value), shown, "{path}");
        (row(path).set)(&mut config, &Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(value), "{path}");
    }
    for (path, set) in [
        ("notifications.time_left.track", true),
        ("notifications.time_left.warn", true),
        ("notifications.time_left.show", false),
    ] {
        (row(path).set)(&mut config, &Value::Bool(set));
        assert_eq!((row(path).get)(&config), Value::Bool(set), "{path}");
    }
    let t = &config.notifications.time_left;
    assert_eq!((t.strength, t.thickness), (60.0, 2.5));
    assert!(t.track && t.warn && !t.show);
}

/// While the line is off, those that shape it as it drains; Look and
/// Thickness stay, as a critical one's line takes them. While another
/// program shows the notifications, all of them. Time Left itself stays.
#[test]
fn the_time_left_rows_hide_while_it_is_off() {
    let shipped = Config::default();
    let mut off = shipped.clone();
    off.notifications.time_left.show = false;
    let mut elsewhere = shipped.clone();
    elsewhere.notifications.serve = false;
    let under: Vec<&Row> = rows()
        .filter(|r| r.path.starts_with("notifications.time_left."))
        .collect();
    assert_eq!(under.len(), 8);
    let critical = [
        "notifications.time_left.look",
        "notifications.time_left.thickness",
    ];
    for r in under {
        if r.path == "notifications.time_left.show" {
            assert!(r.when.is_none());
            continue;
        }
        let applies = r.when.unwrap();
        assert!(applies(&shipped), "{}", r.path);
        assert_eq!(applies(&off), critical.contains(&r.path), "{}", r.path);
        assert!(!applies(&elsewhere), "{}", r.path);
    }
}
