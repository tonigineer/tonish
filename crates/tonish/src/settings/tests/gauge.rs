//! A page of several parts: it scrolls until its last part's heading is
//! under the strip, and after the column a gauge has a stretch for each
//! part, with what is in sight coloured on it, the parts' names beside it
//! where the window has the room, and a tag by it where it has not.

use renderer::Rgba;

use super::super::scroll::{STRETCH_GAP, TAG_STAYS, in_sight};
use super::search::search;
use super::*;
use crate::theme::Theme;

/// A window wide enough for the sidebar and too narrow for the parts'
/// names beside the gauge, and one as large as a monitor twice as wide,
/// where the column has all its room in the middle.
const WIDE: (f32, f32) = (3840.0, 2160.0);

/// System, whose page runs well past any of the windows, at its top, as
/// drawn once in a window `size` large, which measures its parts' names.
fn system(size: (f32, f32)) -> Settings {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    *s.scrolled_mut() = Scroll::default();
    drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
    s
}

fn draw(s: &mut Settings, size: (f32, f32)) -> Scene {
    drawn_in(s, size, &Config::default(), &none(), IconSet::Tonish).0
}

/// What of the page is in sight, as where it starts and ends down the
/// page.
fn view_of(s: &Settings, size: (f32, f32)) -> (f32, f32) {
    let [v0, v1] = s.view(size);
    let at = s.scrolled().at;
    (at, at + v1.y - v0.y)
}

/// Where the gauge is filled in `colour` down the window, from the top.
fn bars(scene: &Scene, s: &Settings, size: (f32, f32), colour: Rgba) -> Vec<(f32, f32)> {
    let x = s.gauge_x(size);
    let mut bars: Vec<(f32, f32)> = (scene.shapes.iter())
        .filter(|sh| sh.coverage().is_none() && sh.color() == colour)
        .map(|sh| sh.bounds())
        .filter(|[a, b]| a.x == x - GAUGE / 2.0 && b.x == x + GAUGE / 2.0)
        .map(|[a, b]| (a.y, b.y))
        .collect();
    bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    bars
}

fn near_spans(have: &[(f32, f32)], want: &[(f32, f32)]) {
    assert_eq!(have.len(), want.len(), "{have:?} for {want:?}");
    for (h, w) in have.iter().zip(want) {
        assert!(
            (h.0 - w.0).abs() < 0.01 && (h.1 - w.1).abs() < 0.01,
            "{have:?} for {want:?}"
        );
    }
}

/// The tag by the gauge, where `scene` has it: its ground, as high as a
/// line and its padding, right after the gauge or right before it.
fn tag(scene: &Scene, s: &Settings, size: (f32, f32)) -> Option<[Point; 2]> {
    let x = s.gauge_x(size);
    let pad = m().tab_pad();
    let h = m().about_line() + pad;
    let ground = Theme::builtin().on_surface.alpha(0.1);
    (scene.shapes.iter())
        .filter(|sh| sh.coverage().is_none() && sh.color() == ground)
        .map(|sh| sh.bounds())
        .find(|[a, b]| {
            let by = (a.x - (x + GAUGE / 2.0 + pad)).abs() < 0.01
                || (b.x - (x - GAUGE / 2.0 - pad)).abs() < 0.01;
            by && (b.y - a.y - h).abs() < 0.01
        })
}

/// The widest tag the page of `s` can have, as drawn.
fn widest_tag(s: &Settings) -> f32 {
    let name = (s.tabs().iter())
        .map(|p| s.widths[p.name])
        .fold(0.0, f32::max);
    name + PATH_GAP + s.widths[THROUGH] + 2.0 * m().tab_pad()
}

/// Where the column starts in the middle of its room, in a window `size`
/// large.
fn centred(s: &Settings, size: (f32, f32)) -> f32 {
    let start = if s.folded(size) {
        m().margin()
    } else {
        m().content()
    };
    let room = size.0 - m().margin() - start;
    start + (room - room.min(m().content_max())) / 2.0
}

/// The first window, from 1000 wide on, that System's page is `as_wanted`
/// in, drawn there.
fn window_where(as_wanted: impl Fn(&Settings, (f32, f32)) -> bool) -> (Settings, (f32, f32)) {
    (1000..1900)
        .step_by(10)
        .map(|w| (w as f32, 700.0))
        .find_map(|size| {
            let s = system(size);
            as_wanted(&s, size).then_some((s, size))
        })
        .expect("a window as wanted")
}

// ── The page's end ───────────────────────────────────────────────────────────

/// On Desktop, whose last part, the logo's, is shorter than the room: the
/// page runs on past it by empty room, as far as brings its heading up to
/// the strip, where its tab is marked, as a part's is whose heading is
/// there.
#[test]
fn a_short_last_part_scrolls_up_to_the_strip_and_its_tab_is_marked() {
    let config = Config::default();
    let mut s = showing(area("Desktop"), 0, &config);
    let win = window(SCREEN);
    let over = amid(s.view(SCREEN));
    let laid = s.lay(SCREEN);
    let last = laid.starts.len() - 1;
    let start = laid.starts[last].1;
    assert!(laid.content - start < laid.run.view, "a short part");
    assert_eq!(laid.run.height, start + laid.run.view);
    assert_eq!((laid.run.most(), laid.start(last)), (start, start));
    // Short of the end by more than the pixel a heading is at the strip
    // within, the part before is marked.
    s.scroll(over, win, Wheel::Pixels(start - 2.0), &none());
    assert_eq!(s.part_index(), last - 1);
    s.scroll(over, win, Wheel::Pixels(2.0), &none());
    assert_eq!(s.scrolled().at, start);
    assert_eq!(s.part().name, "OS Logo");
    let [v0, _] = s.view(SCREEN);
    assert_eq!(s.lay(SCREEN).headings[last].1[0].y, v0.y);
    assert!(!s.scroll(over, win, Wheel::Pixels(2.0), &none()), "the end");
    // And by its tab, from the top.
    let mut s = showing(area("Desktop"), 0, &config);
    let tab = amid(s.tab_rects(SCREEN)[last].1);
    s.press(tab, win, &config, SCREEN, &none());
    glided(&mut s, SCREEN);
    assert_eq!((s.scrolled().at, s.part_index()), (start, last));
}

/// About, in a window its boards fit in: no room is added after a page
/// that has but one part.
#[test]
fn a_one_part_area_that_fits_does_not_scroll() {
    let config = Config::default();
    let mut s = showing(ABOUT, 0, &config);
    draw(&mut s, WIDE);
    let laid = s.lay(WIDE);
    assert_eq!(laid.starts.len(), 1);
    assert!(laid.content <= laid.run.view, "it fits");
    assert_eq!((laid.run.height, laid.run.most()), (laid.content, 0.0));
    assert_eq!(s.rows_thumb(WIDE), None);
    let over = amid(s.view(WIDE));
    assert!(!s.scroll(over, window(WIDE), Wheel::Steps(3.0), &none()));
    assert_eq!((s.scrolled().at, s.scrolled().to), (0.0, 0.0));
}

// ── The gauge ────────────────────────────────────────────────────────────────

/// On every area, in every window: a stretch for each part, in the parts'
/// order, one under another down the rows' room with a gap between two,
/// after the column; and none for About, of one part.
#[test]
fn the_gauge_has_a_stretch_for_every_part_and_none_for_one_part() {
    // Under Hyprland, outside which the part of its windows has no row.
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    let config = Config::default();
    for size in [SCREEN, FLOATING, NARROW] {
        for (a, area) in AREAS.iter().enumerate() {
            let s = showing(a, 0, &config);
            let gauge = s.gauge(size);
            let of = format!("{} in {size:?}", area.name);
            if area.parts.len() == 1 {
                assert!(gauge.is_empty(), "{of}");
                continue;
            }
            let parts: Vec<_> = gauge.iter().map(|g| g.part).collect();
            assert_eq!(parts, (0..area.parts.len()).collect::<Vec<_>>(), "{of}");
            let [v0, v1] = s.view(size);
            assert_eq!(gauge[0].span.0, v0.y, "{of}");
            assert!((gauge[parts.len() - 1].span.1 - v1.y).abs() < 0.01, "{of}");
            for pair in gauge.windows(2) {
                let gap = pair[1].span.0 - pair[0].span.1;
                assert!((gap - STRETCH_GAP).abs() < 0.01, "{of}: {gap}");
            }
            assert!(
                s.gauge_x(size) - GAUGE / 2.0 > v1.x,
                "{of}: after the column"
            );
            assert!(
                s.gauge_x(size) + GAUGE / 2.0 <= size.0,
                "{of}: in the window"
            );
        }
    }
    // A part none of whose rows applies has no heading, and no stretch.
    let network = showing(area("Network"), 0, &config);
    let bluetooth = &network.area().parts[1];
    let s = Settings {
        left_out: (bluetooth.groups.iter().flat_map(|g| g.rows))
            .map(|r| r.path)
            .collect(),
        area: network.area,
        ..Settings::default()
    };
    let parts: Vec<_> = s.gauge(FLOATING).iter().map(|g| g.part).collect();
    assert_eq!(parts, [0, 2]);
}

/// Each stands for its part from its heading to the next part's, and the
/// last to where its groups end, short of the empty room the page runs on
/// by: past the least every stretch has, they share the gauge as their
/// parts the page.
#[test]
fn a_stretch_is_as_long_as_its_part_without_the_room_after_the_last() {
    let config = Config::default();
    let s = showing(area("Desktop"), 0, &config);
    let laid = s.lay(SCREEN);
    let gauge = s.gauge(SCREEN);
    assert!(laid.run.height > laid.content, "room after the last part");
    for (i, g) in gauge.iter().enumerate() {
        let end = laid
            .starts
            .get(i + 1)
            .map_or(laid.content, |&(_, start)| start);
        assert_eq!(g.page, (laid.starts[i].1, end), "{}", g.part);
    }
    let long = |g: &Stretch| g.span.1 - g.span.0 - 8.0;
    let extent = |g: &Stretch| g.page.1 - g.page.0;
    let first = &gauge[0];
    for g in &gauge {
        assert!(long(g) > 0.0, "{}: over the least", g.part);
        let (have, want) = (long(g) / long(first), extent(g) / extent(first));
        assert!((have - want).abs() < 0.001, "{}: {have} for {want}", g.part);
    }
}

/// What the search found, of every area, and the widgets' index, of none,
/// have no parts to tell apart: where the gauge would be, their scrollbar
/// takes the pointer, as a page of parts' gauge does there.
#[test]
fn the_search_and_the_index_have_no_gauge_and_keep_their_scrollbar() {
    let config = Config::default();
    let short = (980.0, 360.0);
    let mut s = showing(area("System"), 0, &config);
    let bar = |s: &Settings| {
        let (a, b) = s.rows_thumb(short).expect("it scrolls");
        let [r0, r1] = s.rows_bar(short);
        amid(rect(r0.x, a, r1.x, b))
    };
    assert_eq!(s.gauge(short).len(), 5);
    let on = bar(&s);
    assert!(matches!(s.hit(on, short, &none()), Some(Hit::Gauge(_))));
    search(&mut s, "s");
    assert!(s.gauge(short).is_empty());
    assert_eq!(s.hit(bar(&s), short, &none()), Some(Hit::Bar(Bar::Rows)));
    s.clear_search();
    assert_eq!(s.open_index(), Response::Redraw);
    assert!(s.gauge(short).is_empty());
    assert_eq!(s.hit(bar(&s), short, &none()), Some(Hit::Bar(Bar::Rows)));
    // Drawn, neither has a stretch after the column.
    let faint = Theme::builtin().on_surface.alpha(0.1);
    let scene = draw(&mut s, short);
    assert!(bars(&scene, &s, short, faint).is_empty());
}

/// From the page's top: every stretch faint, and the first coloured from
/// its start as far down as the room shows of its part.
#[test]
fn the_gauge_is_eight_wide_and_what_is_in_sight_is_in_the_full_accent() {
    assert_eq!(GAUGE, 8.0);
    let theme = Theme::builtin();
    let mut s = system(FLOATING);
    let scene = draw(&mut s, FLOATING);
    let gauge = s.gauge(FLOATING);
    let spans: Vec<_> = gauge.iter().map(|g| g.span).collect();
    near_spans(
        &bars(&scene, &s, FLOATING, theme.on_surface.alpha(0.1)),
        &spans,
    );
    let view = view_of(&s, FLOATING);
    let first = &gauge[0];
    assert!(first.page.1 > view.1, "the first part runs past the room");
    let lit = in_sight(view, first.page, first.span).unwrap();
    assert_eq!(lit.0, first.span.0);
    assert!(lit.1 > lit.0 + 8.0 && lit.1 < first.span.1 - 8.0, "{lit:?}");
    near_spans(&bars(&scene, &s, FLOATING, theme.primary), &[lit]);
}

/// A little way down the first part: its stretch is coloured from as far
/// down it as the view is down the part, not from its start.
#[test]
fn the_coloured_part_starts_where_the_view_does_though_its_part_s_heading_is_out_of_sight() {
    let mut s = system(FLOATING);
    *s.scrolled_mut() = still(120.0);
    let scene = draw(&mut s, FLOATING);
    let first = &s.gauge(FLOATING)[0];
    let (a, b) = first.span;
    let (from, to) = first.page;
    let lit = bars(&scene, &s, FLOATING, Theme::builtin().primary);
    let start = a + (b - a) * (120.0 - from) / (to - from);
    assert!(start > a + 1.0, "{start} past {a}");
    assert!((lit[0].0 - start).abs() < 0.01, "{lit:?} from {start}");
}

/// With the second part's heading half-way down the room: the first
/// stretch coloured to its end, and the second from its start.
#[test]
fn two_parts_in_sight_are_coloured_across_both_stretches() {
    let mut s = system(FLOATING);
    let gauge = s.gauge(FLOATING);
    let (first, second) = (&gauge[0], &gauge[1]);
    let view = view_of(&s, FLOATING);
    let room = view.1 - view.0;
    assert!(
        second.page.1 - second.page.0 > room / 2.0,
        "no third part in sight"
    );
    *s.scrolled_mut() = still(second.page.0 - room / 2.0);
    let scene = draw(&mut s, FLOATING);
    let lit = bars(&scene, &s, FLOATING, Theme::builtin().primary);
    let [(a, b), (c, d)] = lit[..] else {
        panic!("{lit:?}");
    };
    assert!(
        a > first.span.0 && (b - first.span.1).abs() < 0.01,
        "{lit:?}"
    );
    assert!(
        (c - second.span.0).abs() < 0.01 && d < second.span.1,
        "{lit:?}"
    );
}

// ── A press and a drag ───────────────────────────────────────────────────────

/// As its tab does: marked at once, and the page glides until the part's
/// heading is under the strip. A press between two stretches falls on one
/// of them.
#[test]
fn a_press_on_a_stretch_glides_to_its_part() {
    let config = Config::default();
    for size in [SCREEN, FLOATING] {
        let mut s = system(size);
        let gauge = s.gauge(size);
        let x = s.gauge_x(size);
        let disks = &gauge[2];
        let at = (x, (disks.span.0 + disks.span.1) / 2.0);
        assert_eq!(s.hit(at, size, &none()), Some(Hit::Gauge(2)));
        for pair in gauge.windows(2) {
            let between = (x, (pair[0].span.1 + pair[1].span.0) / 2.0);
            let hit = s.hit(between, size, &none());
            assert!(matches!(hit, Some(Hit::Gauge(_))), "{hit:?}");
        }
        assert_eq!(
            s.press(at, window(size), &config, SCREEN, &none()),
            Response::Redraw
        );
        assert!(s.holding());
        assert_eq!(s.part_index(), 2);
        assert_eq!(s.release(&config), Response::Redraw);
        assert!(!s.holding());
        let mut frames = 0;
        glide_on(&mut s, size, |s| {
            frames += usize::from(s.scrolled().moving())
        });
        assert!(frames > 3, "it leapt");
        assert_eq!(s.scrolled().at, s.lay(size).start(2));
        assert_eq!(s.part_index(), 2);
    }
}

/// From a press on the first stretch down to the middle of the fourth:
/// the page is where the coloured part starts under the pointer, half-way
/// through the fourth part, at once, and that part's tab is marked.
#[test]
fn a_drag_down_the_gauge_takes_the_page_along_and_marks_the_part() {
    let config = Config::default();
    let mut s = system(FLOATING);
    let win = window(FLOATING);
    let gauge = s.gauge(FLOATING);
    let x = s.gauge_x(FLOATING);
    s.press((x, gauge[0].span.0 + 1.0), win, &config, SCREEN, &none());
    let fourth = &gauge[3];
    let middle = (fourth.span.0 + fourth.span.1) / 2.0;
    assert!(s.drag((x, middle), win));
    let half = (fourth.page.0 + fourth.page.1) / 2.0;
    let at = half.min(s.lay(FLOATING).run.most());
    assert!((s.scrolled().at - at).abs() < 0.01, "{:?}", s.scrolled());
    assert!(!s.scrolled().moving(), "it follows the hand");
    assert_eq!(s.part_index(), 3);
    // Back up to the second stretch's start, its part's heading is at the
    // top.
    assert!(s.drag((x, gauge[1].span.0), win));
    assert_eq!((s.scrolled().at, s.part_index()), (gauge[1].page.0, 1));
    // Past the gauge's end, the page's end.
    assert!(s.drag((x, FLOATING.1 + 40.0), win));
    assert_eq!(s.scrolled().at, s.lay(FLOATING).run.most());
    assert_eq!(s.release(&config), Response::Redraw);
    assert!(!s.drag((x, middle), win), "let go");
}

/// A hand is not still as it presses: within three pixels of where it
/// went down, the press glides to its part's heading as if it had not
/// moved, rather than taking the page from there.
#[test]
fn a_press_that_barely_moves_still_glides() {
    let config = Config::default();
    let mut s = system(FLOATING);
    let win = window(FLOATING);
    let disks = &s.gauge(FLOATING)[2];
    let x = s.gauge_x(FLOATING);
    let at = (disks.span.0 + disks.span.1) / 2.0;
    s.press((x, at), win, &config, SCREEN, &none());
    let start = s.lay(FLOATING).start(2);
    for y in [at + 1.0, at - 2.0, at + 2.5] {
        assert!(!s.drag((x, y), win), "{y}");
        assert_eq!((s.scrolled().at, s.scrolled().to), (0.0, start));
    }
    s.release(&config);
    glided(&mut s, FLOATING);
    assert_eq!(s.scrolled().at, start);
    // Further, it is a drag, from where the pointer then is.
    let mut s = system(FLOATING);
    s.press((x, at), win, &config, SCREEN, &none());
    assert!(s.drag((x, at + 4.0), win));
    assert!(s.scrolled().at > start && !s.scrolled().moving());
}

// ── The names beside it ──────────────────────────────────────────────────────

/// Each level with its stretch, after the gauge and within the room the
/// names have, clear of the next; the name of the part whose tab is marked
/// in the text's colour, and the others faint.
#[test]
fn a_wide_window_names_every_part_beside_its_stretch_the_marked_one_in_the_text_s_colour() {
    let theme = Theme::builtin();
    let mut s = system(SCREEN);
    assert!(s.gauge_named(SCREEN));
    for part in [0, 2] {
        from_heading(&mut s, part, SCREEN);
        let scene = draw(&mut s, SCREEN);
        let gauge = s.gauge(SCREEN);
        let marks = s.marks(SCREEN, &gauge);
        assert_eq!(marks.len(), gauge.len());
        let [_, v1] = s.view(SCREEN);
        for (mark, g) in marks.iter().zip(&gauge) {
            assert_eq!(mark.part, g.part);
            let [a, b] = mark.name;
            assert!(a.x > s.gauge_x(SCREEN) + GAUGE / 2.0, "{}", g.part);
            assert!(b.x <= v1.x + m().part_names(), "{}", g.part);
            // System's parts are long enough for no name to be pushed.
            let middle = (g.span.0 + g.span.1) / 2.0;
            assert!(((a.y + b.y) / 2.0 - middle).abs() < 0.01, "{}", g.part);
            let name = s.area().parts[mark.part].name;
            let Some(at) = written(&scene, name, m().label()) else {
                continue;
            };
            let at = (at.into_iter()).find(|&r| inside(r, mark.name));
            let at = at.unwrap_or_else(|| panic!("{name} is not beside its stretch"));
            let shape = (scene.shapes.iter()).find(|sh| sh.bounds() == at).unwrap();
            let ink = if mark.part == part { 0.95 } else { 0.4 };
            assert_eq!(shape.color(), theme.on_surface.alpha(ink), "{name}");
        }
        for pair in marks.windows(2) {
            assert!(pair[1].name[0].y >= pair[0].name[1].y, "names apart");
        }
    }
    // Where parts are short, as Desktop's last two are, their names are
    // pushed apart, and stay in the room.
    let config = Config::default();
    let s = showing(area("Desktop"), 0, &config);
    let marks = s.marks(SCREEN, &s.gauge(SCREEN));
    let [v0, v1] = s.view(SCREEN);
    for pair in marks.windows(2) {
        assert!(pair[1].name[0].y >= pair[0].name[1].y, "names apart");
    }
    let (first, last) = (marks[0].name, marks[marks.len() - 1].name);
    assert!(first[0].y >= v0.y - m().about_line() && last[1].y <= v1.y + m().about_line());
}

/// In the accent, after the name: none at the part's heading, half with
/// the view half-way to where the part's end comes in sight, and all of
/// it from there on.
#[test]
fn the_marked_part_s_name_has_how_far_through_it_as_a_whole_percent() {
    // As wide as the monitor, and low enough for the GPU's part to run
    // past the room.
    const SCREEN: (f32, f32) = (1920.0, 560.0);
    let theme = Theme::builtin();
    let mut s = system(SCREEN);
    assert!(s.gauge_named(SCREEN));
    let gauge = s.gauge(SCREEN);
    let marks = s.marks(SCREEN, &gauge);
    let view = view_of(&s, SCREEN);
    let (from, to) = gauge[1].page;
    let end = to - (view.1 - view.0);
    assert!(end > from, "the part is longer than the room");
    for (at, figure) in [
        (from, "0 %"),
        ((from + end) / 2.0, "50 %"),
        (from + (end - from) * 0.254, "25 %"),
        (end, "100 %"),
        (end + 20.0, "100 %"),
    ] {
        s.part[s.area] = 1;
        *s.scrolled_mut() = still(at);
        let scene = draw(&mut s, SCREEN);
        assert_eq!(s.part_index(), 1, "at {at}");
        let Some(written) = written(&scene, figure, m().small()) else {
            return;
        };
        let written = (written.into_iter()).find(|&r| inside(r, marks[1].name));
        let written = written.unwrap_or_else(|| panic!("no {figure} at {at}"));
        let shape = (scene.shapes.iter()).find(|sh| sh.bounds() == written);
        assert_eq!(shape.unwrap().color(), theme.primary, "{figure}");
    }
}

/// As the part's tab does: marked at once, and the page glides until the
/// part's heading is under the strip.
#[test]
fn a_press_on_a_part_s_name_glides_to_it() {
    let config = Config::default();
    let mut s = system(SCREEN);
    let disks = &s.marks(SCREEN, &s.gauge(SCREEN))[2];
    let at = amid(disks.name);
    assert_eq!(s.hit(at, SCREEN, &none()), Some(Hit::Tab(2)));
    assert_eq!(
        s.press(at, window(SCREEN), &config, SCREEN, &none()),
        Response::Redraw
    );
    assert_eq!(s.part_index(), 2);
    assert!(glided(&mut s, SCREEN) > 3, "it leapt");
    assert_eq!(s.scrolled().at, s.lay(SCREEN).start(2));
}

/// Where the scrollbar's track ran with its ticks and the parts' names:
/// nothing is drawn between the sidebar and the column down the rows'
/// room, and nothing there takes a press.
#[test]
fn a_wide_window_has_no_track_before_the_column() {
    let mut s = system(SCREEN);
    let scene = draw(&mut s, SCREEN);
    let (x0, _) = s.column(SCREEN);
    let [v0, v1] = s.view(SCREEN);
    assert!(x0 - m().content() > 40.0, "room before the column");
    let before: Vec<_> = (scene.shapes.iter())
        .map(|sh| sh.bounds())
        .filter(|[a, b]| a.x >= m().content() && b.x <= x0 && a.y >= v0.y && b.y <= v1.y)
        .collect();
    assert!(before.is_empty(), "{before:?}");
    for y in (v0.y as usize..v1.y as usize).step_by(40) {
        let at = ((m().content() + x0) / 2.0, y as f32);
        assert_eq!(s.hit(at, SCREEN, &none()), None, "at {y}");
    }
}

/// Past the parts' names, clear of them; and right after the column over
/// what the search found, which has no gauge and so no names.
#[test]
fn the_card_stands_after_the_names_on_a_page_with_a_gauge() {
    const CAPSULES: &str = "widgets.capsule.show";
    let mut s = Settings::default();
    let p = show_on(&mut s, SCREEN, CAPSULES);
    draw(&mut s, SCREEN);
    let on = |p: &Placed| (label_x(p) + 4.0, p.middle);
    s.hover(Some(on(&p)), window(SCREEN), &none());
    let card = s.card(SCREEN, &none()).expect("the card");
    let (_, x1) = s.column(SCREEN);
    assert_eq!(card.rect[0].x, x1 + m().part_names() + m().card_gap());
    for mark in s.marks(SCREEN, &s.gauge(SCREEN)) {
        assert!(mark.name[1].x <= card.rect[0].x, "a name under the card");
    }
    assert!(card.rect[1].x <= SCREEN.0 - m().margin() + 0.01);
    search(&mut s, "capsules");
    let p = s.placed(SCREEN, CAPSULES).expect("found");
    s.hover(Some(on(&p)), window(SCREEN), &none());
    let card = s.card(SCREEN, &none()).expect("the card");
    assert_eq!(s.column(SCREEN).1, x1, "the column stays");
    assert_eq!(card.rect[0].x, x1 + m().card_gap());
}

// ── The tag ──────────────────────────────────────────────────────────────────

/// In a window as it opens: no name beside the gauge, and none before the
/// page; the tag only from a scroll until the page has rested a moment.
#[test]
fn a_narrow_window_s_gauge_has_no_names_and_a_tag_while_the_page_scrolls_which_goes_once_it_rests()
{
    let mut s = system(FLOATING);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    assert!(!s.gauge_named(FLOATING));
    assert!(s.marks(FLOATING, &s.gauge(FLOATING)).is_empty());
    let scene = draw(&mut s, FLOATING);
    assert_eq!(tag(&scene, &s, FLOATING), None, "at rest");
    assert!(!s.moving());
    if let Some(at) = written(&scene, "Disks", m().label()) {
        let [v0, _] = s.view(FLOATING);
        assert!(
            at.iter().all(|[a, _]| a.y < v0.y),
            "a name but in its tab: {at:?}"
        );
    }
    assert!(s.scroll(over, win, Wheel::Pixels(30.0), &none()));
    assert!(s.moving(), "frames for the tag, though the page rests");
    let scene = draw(&mut s, FLOATING);
    let shown = tag(&scene, &s, FLOATING).expect("the tag");
    if let Some(at) = written(&scene, s.part().name, m().label()) {
        assert!(at.iter().any(|&r| inside(r, shown)), "{at:?} in {shown:?}");
    }
    // By a notch, while the page eases there and a moment after.
    assert!(s.scroll(over, win, Wheel::Steps(1.0), &none()));
    let mut eased = 0;
    let frames = glide_on(&mut s, FLOATING, |s| {
        eased += usize::from(s.scrolled().moving());
    });
    let stays = (frames - eased) as f32 / 60.0;
    assert!(
        (stays - TAG_STAYS).abs() < 0.05,
        "{stays} s after {eased} frames"
    );
    let scene = draw(&mut s, FLOATING);
    assert_eq!(tag(&scene, &s, FLOATING), None, "gone");
    // A wide window, with the names, has none, and asks for no frames.
    let mut s = system(SCREEN);
    assert!(s.scroll(over, window(SCREEN), Wheel::Pixels(30.0), &none()));
    assert!(!s.moving());
    let scene = draw(&mut s, SCREEN);
    assert_eq!(tag(&scene, &s, SCREEN), None);
}

/// Level with that stretch, with that part's name and no figure, while
/// the page rests; and with the pointer on the marked part's own stretch,
/// that part's, with how far through it.
#[test]
fn the_pointer_on_another_part_s_stretch_names_it_in_the_tag() {
    let mut s = system(FLOATING);
    let win = window(FLOATING);
    let gauge = s.gauge(FLOATING);
    let x = s.gauge_x(FLOATING);
    let on = |i: usize| (x, (gauge[i].span.0 + gauge[i].span.1) / 2.0);
    assert!(s.hover(Some(on(3)), win, &none()));
    assert!(s.lit(Hit::Gauge(3)));
    let scene = draw(&mut s, FLOATING);
    let [a, b] = tag(&scene, &s, FLOATING).expect("the tag");
    assert!(((a.y + b.y) / 2.0 - on(3).1).abs() < 0.01, "level with it");
    if let Some(at) = written(&scene, s.area().parts[3].name, m().label()) {
        assert!(at.iter().any(|&r| inside(r, [a, b])), "{at:?}");
        let figures = written(&scene, "0 %", m().small()).unwrap();
        assert!(figures.iter().all(|&r| !inside(r, [a, b])), "a figure");
    }
    let named = b.x - a.x;
    assert!(s.hover(Some(on(0)), win, &none()));
    let scene = draw(&mut s, FLOATING);
    let [a, b] = tag(&scene, &s, FLOATING).expect("the tag");
    if let Some(at) = written(&scene, "0 %", m().small()) {
        assert!(at.iter().any(|&r| inside(r, [a, b])), "{at:?}");
    }
    assert_ne!(b.x - a.x, named);
    assert!(s.hover(None, win, &none()));
    let scene = draw(&mut s, FLOATING);
    assert_eq!(tag(&scene, &s, FLOATING), None, "the pointer gone");
}

/// In the narrowest window whose column, in the middle, leaves the widest
/// tag its room after the gauge: the tag starts right after the gauge and
/// ends in the window, and the column is where it would be without.
#[test]
fn the_tag_stands_after_the_gauge_where_the_window_has_the_room() {
    let (mut s, size) = window_where(|s, size| {
        !s.gauge_named(size) && s.tag_after(size) && s.column(size).0 == centred(s, size)
    });
    assert!(!s.gauge_named(size), "{size:?}");
    let over = amid(s.view(size));
    assert!(s.scroll(over, window(size), Wheel::Pixels(30.0), &none()));
    let scene = draw(&mut s, size);
    let [a, b] = tag(&scene, &s, size).expect("the tag");
    let after = s.gauge_x(size) + GAUGE / 2.0 + m().tab_pad();
    assert!((a.x - after).abs() < 0.01, "{a:?}");
    assert!(b.x <= size.0, "{b:?} in {size:?}");
    assert!(a.x > s.view(size)[1].x, "clear of the rows");
}

/// In a window a little narrower: the column stands before its middle by
/// just what the widest tag of the page lacks, so that it ends at the
/// window's edge, from the first draw on, through a scroll, and after the
/// tag has gone, and no row moves as the tag comes and goes.
#[test]
fn the_column_moves_before_its_middle_by_what_the_tag_lacks_and_stays_there_while_the_page_rests() {
    let (mut s, size) = window_where(|s, size| {
        !s.gauge_named(size) && s.tag_after(size) && s.column(size).0 < centred(s, size) - 1.0
    });
    let column = s.column(size);
    assert!(column.0 >= m().content(), "clear of the sidebar");
    let end = s.gauge_x(size) + GAUGE / 2.0 + 2.0 * m().tab_pad() + widest_tag(&s);
    assert!((end - size.0).abs() < 0.01, "{end} in {size:?}");
    let scene = draw(&mut s, size);
    assert_eq!(tag(&scene, &s, size), None);
    let over = amid(s.view(size));
    assert!(s.scroll(over, window(size), Wheel::Pixels(30.0), &none()));
    let scene = draw(&mut s, size);
    let [a, b] = tag(&scene, &s, size).expect("the tag");
    assert!(
        a.x > s.view(size)[1].x && b.x <= size.0 + 0.01,
        "{a:?} {b:?}"
    );
    assert_eq!(s.column(size), column, "while it shows");
    glided(&mut s, size);
    let scene = draw(&mut s, size);
    assert_eq!(tag(&scene, &s, size), None);
    assert_eq!(s.column(size), column, "once it has gone");
}

/// In a window as it opens, where the room before the column is less than
/// the tag lacks: the column starts right past the sidebar, and the tag
/// ends before the gauge, over the rows.
#[test]
fn a_window_without_that_room_keeps_the_tag_before_the_gauge_and_the_column_as_far_before_as_it_goes()
 {
    let mut s = system(FLOATING);
    assert!(!s.tag_after(FLOATING));
    let column = s.column(FLOATING);
    assert_eq!(column.0, m().content());
    assert!(column.0 < centred(&s, FLOATING));
    let over = amid(s.view(FLOATING));
    assert!(s.scroll(over, window(FLOATING), Wheel::Pixels(30.0), &none()));
    let scene = draw(&mut s, FLOATING);
    let [a, b] = tag(&scene, &s, FLOATING).expect("the tag");
    let before = s.gauge_x(FLOATING) - GAUGE / 2.0 - m().tab_pad();
    assert!((b.x - before).abs() < 0.01, "{b:?}");
    assert!(a.x > column.0 && a.x < column.1, "over the rows");
    assert_eq!(s.column(FLOATING), column);
}

/// None of them has a tag to keep room for: in the windows a page of
/// several parts moves its column in.
#[test]
fn a_page_of_one_part_the_search_and_the_index_keep_the_column_in_the_middle() {
    let (moved, size) = window_where(|s, size| s.column(size).0 < centred(s, size) - 1.0);
    for size in [size, FLOATING] {
        let middle = centred(&moved, size);
        assert!(moved.column(size).0 < middle, "{size:?}");
        let config = Config::default();
        let about = showing(ABOUT, 0, &config);
        assert_eq!(about.column(size).0, middle, "About in {size:?}");
        let mut s = system(size);
        search(&mut s, "s");
        assert_eq!(s.column(size).0, middle, "the search in {size:?}");
        s.clear_search();
        s.open_index();
        assert_eq!(s.column(size).0, middle, "the index in {size:?}");
        let (x0, x1) = s.column(size);
        assert_eq!(
            x1 - x0,
            (size.0 - m().margin() - m().content()).min(m().content_max())
        );
    }
}
