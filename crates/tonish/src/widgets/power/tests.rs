//! The menu's countdown, its keys and clicks, its switch, its motion, the
//! line at its top, and the cup on the bar. Only Lock ever runs here,
//! through a command that does nothing, so that no test sleeps or powers
//! off the machine it runs on.

use std::time::{Duration, Instant};

use engine::{Button, Key};
use renderer::{Point, Scene};

use super::*;
use crate::config::Config;
use crate::icons::{badge, symbols};
use crate::panel::Orientation;
use crate::testing::with_pen;

/// The shipped settings, counting `countdown` seconds down, with Lock and
/// Log out through `true`.
fn settings(countdown: f32) -> PowerSettings {
    PowerSettings {
        countdown,
        lock: "true".into(),
        logout: "true".into(),
        ..Config::default().power
    }
}

fn menu(settings: &PowerSettings) -> Power {
    let c = Config::default();
    let fit = Fit::new(Orientation::Horizontal, c.bar.thickness);
    Power::new(settings, &Symbols::from_config(&c), 13.0, fit, 0.0)
}

/// The menu at the top left of its surface, at the shipped size.
fn rect(w: &Power) -> [Point; 2] {
    let (width, height) = w.panel_size();
    [Point::new(0.0, 0.0), Point::new(width, height)]
}

/// The middle of `e`'s row.
fn row(e: Entry) -> Point {
    let entries = shown(&Entry::ALL);
    let (_, top) = (layout(&entries).rows.into_iter())
        .find(|&(x, _)| x == e)
        .unwrap();
    Point::new(WIDTH / 2.0, top + ROW / 2.0)
}

/// The middle of the switch's row.
fn switch_row() -> Point {
    let top = layout(&shown(&Entry::ALL)).awake;
    Point::new(WIDTH / 2.0, top + ROW / 2.0)
}

/// The middle of the Stop button, in the line at the top.
fn stop_button() -> Point {
    Point::new(WIDTH - STOP_RIGHT - STOP.0 / 2.0, PAD + HEAD / 2.0)
}

fn click(w: &Power, at: Point) -> Pressed {
    w.press_panel(at, rect(w), Button::Left)
}

fn draw(w: &Power, pointer: Option<Point>) {
    with_pen(|pen| w.draw_panel(&mut Scene::new(), rect(w), 1.0, pointer, pen));
}

fn letter(e: Entry) -> Key {
    Key::Char(e.key())
}

fn counting_entry() -> Option<Entry> {
    lock(&STATE).counting.map(|(e, _)| e)
}

fn mark() -> Option<Row> {
    lock(&STATE).mark
}

fn marked(e: Entry) -> Option<Row> {
    Some(Row::Entry(e))
}

fn ran() -> Option<Entry> {
    lock(&STATE).ran
}

/// Its motion as the last draw left it.
fn motion() -> Motion {
    lock(&STATE).motion.clone().unwrap()
}

// ── The countdown ────────────────────────────────────────────────────────────

/// Lock and the sleeps too, not only those that end the session, so that
/// a slip of a key never runs one unasked.
#[test]
fn every_entry_counts_down_before_it_runs() {
    let s = settings(5.0);
    for e in Entry::ALL {
        reset();
        assert_eq!(key(letter(e), &s), Some(Typed::Redraw), "{e:?}");
        assert_eq!((counting_entry(), ran()), (Some(e), None), "{e:?}");
        assert!(counting() && moving());
        assert!(stop());
    }
}

#[test]
fn a_countdown_of_none_runs_the_entry_at_once() {
    reset();
    assert_eq!(key(letter(Entry::Lock), &settings(0.0)), Some(Typed::Ran));
    assert_eq!((counting_entry(), ran()), (None, Some(Entry::Lock)));
}

/// Its key again, or Enter, as one who meant it would press.
#[test]
fn its_key_or_enter_again_runs_the_counting_entry_at_once() {
    let s = settings(5.0);
    for again in [letter(Entry::Lock), Key::Enter] {
        reset();
        key(letter(Entry::Lock), &s);
        assert_eq!(key(again, &s), Some(Typed::Ran), "{again:?}");
        assert_eq!((counting_entry(), ran()), (None, Some(Entry::Lock)));
    }
}

/// A second click is more likely a slip of the pointer than a wish to run
/// it sooner.
#[test]
fn a_click_on_the_counting_row_stops_it() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    draw(&w, None);
    assert_eq!(click(&w, row(Entry::Lock)), Pressed::Redraw);
    assert_eq!(counting_entry(), Some(Entry::Lock));
    assert_eq!(click(&w, row(Entry::Lock)), Pressed::Redraw);
    assert_eq!((counting_entry(), ran()), (None, None));
    // A click on another row counts that one down instead.
    click(&w, row(Entry::Lock));
    click(&w, row(Entry::Sleep));
    assert_eq!(counting_entry(), Some(Entry::Sleep));
    stop();
}

/// Only while one counts down, which the button shows for.
#[test]
fn the_stop_button_stops_the_countdown() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    assert!(!w.pressable(stop_button(), rect(&w)), "no countdown");
    assert_eq!(click(&w, stop_button()), Pressed::Nothing);
    key(letter(Entry::Restart), &s);
    assert!(w.pressable(stop_button(), rect(&w)));
    assert_eq!(click(&w, stop_button()), Pressed::Redraw);
    assert_eq!((counting_entry(), ran()), (None, None));
}

/// Escape without a countdown closes the menu, which the shell does.
#[test]
fn escape_stops_a_countdown_and_without_one_is_the_shell_s() {
    let s = settings(5.0);
    reset();
    key(letter(Entry::Lock), &s);
    assert_eq!(key(Key::Escape, &s), Some(Typed::Redraw));
    assert_eq!(counting_entry(), None);
    assert_eq!(key(Key::Escape, &s), None);
}

/// The countdown's end runs its entry, as its key again would.
#[test]
fn the_countdown_s_end_runs_its_entry() {
    let s = settings(5.0);
    reset();
    key(letter(Entry::Lock), &s);
    assert!(!step(&s), "not yet");
    let due = due(&s).unwrap();
    assert!(due > Instant::now() + Duration::from_secs(4));
    // As though its seconds had passed.
    let started = Instant::now().checked_sub(Duration::from_secs(6)).unwrap();
    lock(&STATE).counting = Some((Entry::Lock, started));
    assert!(step(&s));
    assert_eq!((counting_entry(), ran()), (None, Some(Entry::Lock)));
}

// ── The keys and the mark ────────────────────────────────────────────────────

/// The switch's row first, as the menu shows it.
#[test]
fn the_arrows_and_j_and_k_move_the_mark_round_the_switch_and_the_entries() {
    let s = settings(5.0);
    reset();
    assert_eq!(key(Key::Down, &s), Some(Typed::Redraw));
    assert_eq!(mark(), Some(Row::Awake));
    key(Key::Char('j'), &s);
    assert_eq!(mark(), marked(Entry::ALL[0]));
    key(Key::Char('K'), &s);
    assert_eq!(mark(), Some(Row::Awake));
    key(Key::Up, &s);
    let last = Entry::ALL.last().copied().unwrap();
    assert_eq!(mark(), marked(last), "round from the first");
}

/// The mark stays on the entry counting down, which Enter cuts short.
#[test]
fn while_counting_the_arrows_and_j_and_k_leave_the_mark_alone() {
    let s = settings(5.0);
    reset();
    key(letter(Entry::Hibernate), &s);
    for k in [Key::Down, Key::Up, Key::Char('j'), Key::Char('k')] {
        assert_eq!(key(k, &s), None, "{k:?}");
        assert_eq!(mark(), marked(Entry::Hibernate), "{k:?}");
    }
    stop();
}

/// The pointer marks the row it moves onto, but not while a countdown runs
/// or once an entry ran, when the mark stays on that entry.
#[test]
fn the_pointer_marks_its_row_but_never_while_counting() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    draw(&w, Some(row(Entry::Sleep)));
    assert_eq!(mark(), marked(Entry::Sleep));
    draw(&w, Some(switch_row()));
    assert_eq!(mark(), Some(Row::Awake));
    key(letter(Entry::Lock), &s);
    draw(&w, Some(row(Entry::PowerOff)));
    assert_eq!(mark(), marked(Entry::Lock));
    stop();
}

// ── The switch ───────────────────────────────────────────────────────────────

/// Under the line at the top, with a divider under it, which moves the
/// entries a row down.
#[test]
fn the_switch_line_sits_over_the_entries_and_a_press_sets_it() {
    let s = settings(5.0);
    let w = menu(&s);
    let l = layout(&shown(&Entry::ALL));
    let ((divider, under), (first, top)) = (l.dividers[0], l.rows[0]);
    assert_eq!(l.awake, PAD + HEAD);
    assert_eq!(under, first);
    assert!(l.awake + ROW < divider && divider < top, "{divider}");
    assert_eq!(top, l.awake + ROW + DIVIDER);
    reset();
    assert!(w.pressable(switch_row(), rect(&w)));
    assert_eq!(click(&w, switch_row()), Pressed::Redraw);
    assert!(awake::on());
    assert_eq!((mark(), counting_entry()), (Some(Row::Awake), None));
    assert_eq!(click(&w, switch_row()), Pressed::Redraw);
    assert!(!awake::on());
}

/// It ends nothing, so a countdown goes on, and keeps the mark.
#[test]
fn the_switch_leaves_a_countdown_counting() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    key(letter(Entry::Lock), &s);
    assert_eq!(click(&w, switch_row()), Pressed::Redraw);
    assert!(awake::on());
    assert_eq!(counting_entry(), Some(Entry::Lock));
    assert_eq!(mark(), marked(Entry::Lock));
    stop();
}

/// A key no entry has, in either case, and Enter on its row, without a
/// countdown.
#[test]
fn a_on_the_menu_toggles_staying_awake() {
    let s = settings(5.0);
    assert!(
        !Entry::ALL
            .iter()
            .any(|e| e.key().eq_ignore_ascii_case(&AWAKE_KEY))
    );
    reset();
    assert_eq!(key(Key::Char('A'), &s), Some(Typed::Redraw));
    assert!(awake::on());
    assert_eq!(mark(), Some(Row::Awake));
    assert_eq!(key(Key::Char('a'), &s), Some(Typed::Redraw));
    assert!(!awake::on());
    assert_eq!(key(Key::Enter, &s), Some(Typed::Redraw));
    assert!(awake::on());
    assert!(!counting());
}

// ── Closing and opening ──────────────────────────────────────────────────────

/// A countdown never runs with nothing on the screen to stop it; the mark
/// stays while the menu folds, and goes as it opens again, which rises
/// again from below.
#[test]
fn closing_the_menu_stops_the_countdown_and_opening_it_clears_the_rest() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    for _ in 0..3 {
        draw(&w, None);
    }
    key(letter(Entry::Lock), &s);
    w.panel_closed();
    assert_eq!((counting_entry(), mark()), (None, marked(Entry::Lock)));
    reset();
    assert_eq!((mark(), ran()), (None, None));
    let m = motion();
    assert_eq!((m.head.value, m.awake.rise.value), (0.0, 0.0));
    assert!(m.rows.iter().all(|r| r.rise.value == 0.0));
    // From its first draw, which the card's opening asks for anyway.
    draw(&w, None);
    assert!(moving());
}

/// The entry that ran keeps its row armed and its line full as the menu
/// folds, rather than going back to rest under the pointer.
#[test]
fn after_a_run_its_row_stays_armed_with_its_line_full() {
    let s = settings(5.0);
    let w = menu(&s);
    reset();
    key(letter(Entry::Lock), &s);
    key(letter(Entry::Lock), &s);
    assert_eq!(ran(), Some(Entry::Lock));
    draw(&w, Some(row(Entry::Sleep)));
    let lock_row = motion().rows[Entry::Lock as usize];
    assert_eq!((lock_row.armed.target, lock_row.line.target), (1.0, 1.0));
    assert_eq!(mark(), marked(Entry::Lock), "the pointer marks nothing");
    assert!(!counting());
}

// ── The motion ───────────────────────────────────────────────────────────────

/// `m` stepped every 16 ms from `from` to `to` seconds after its opening,
/// as frames step it, with `counting` the entry counting down, if any,
/// since the opening.
fn stepped(m: &mut Motion, (from, to): (f32, f32), counting: Option<Entry>) {
    let entries = shown(&Entry::ALL);
    let frames = ((to - from) / 0.016).round() as u32;
    for k in 1..=frames {
        let t = from + k as f32 * 0.016;
        let now = m.opened + Duration::from_secs_f32(t);
        let counting = counting.map(|e| (e, (t / 5.0).min(1.0)));
        let mark = counting.map(|(e, _)| Row::Entry(e));
        m.step(now, &entries, mark, counting, None, 5.0);
    }
}

/// The line at the top first, then the switch's row, then each entry's
/// 16 ms after the one above it, each from 6 px below its place.
#[test]
fn the_rows_rise_into_place_one_after_another() {
    let mut m = Motion::new(Instant::now(), 0.0);
    stepped(&mut m, (0.0, ROWS_IN + 1.5 * ROW_AFTER), None);
    let entries = shown(&Entry::ALL);
    let aimed: Vec<f32> = (std::iter::once(m.awake.rise.target))
        .chain(entries.iter().map(|&e| m.rows[e as usize].rise.target))
        .collect();
    assert_eq!(m.head.target, 1.0);
    assert_eq!(aimed[..3], [1.0, 1.0, 0.0]);
    assert!(m.awake.rise.value > m.rows[entries[0] as usize].rise.value);
    assert!(m.moving());
}

/// Critically damped: the rows never pass their places, and once in them
/// nothing moves, so the menu asks for no more frames.
#[test]
fn the_menu_rises_without_overshooting_and_then_rests() {
    let mut m = Motion::new(Instant::now(), 0.0);
    let entries = shown(&Entry::ALL);
    for k in 0..100 {
        let t = k as f32 * 0.016;
        stepped(&mut m, (t, t + 0.016), None);
        assert!(m.head.value <= 1.0 + 1e-4, "{}", m.head.value);
        for &e in &entries {
            assert!(m.rows[e as usize].rise.value <= 1.0 + 1e-4, "{e:?}");
        }
    }
    let mut settled = Motion::new(Instant::now(), 0.0);
    stepped(&mut settled, (0.0, 3.0), None);
    assert!(!settled.moving());
    assert!(settled.drawn.is_none(), "no more frames");
}

/// While one counts down, its cap shows the seconds left, rolling over
/// from one to the next, and the line at the top says so.
#[test]
fn a_counting_row_s_cap_rolls_over_its_seconds_and_the_top_tells_them() {
    let mut m = Motion::new(Instant::now(), 1.0);
    stepped(&mut m, (0.0, 0.1), Some(Entry::Restart));
    let r = m.rows[Entry::Restart as usize];
    assert_eq!((r.before, r.cap), (Cap::Key, Cap::Seconds(5)));
    assert_eq!(m.told, Some((Entry::Restart, 5)));
    assert_eq!(m.swap.target, 1.0);
    stepped(&mut m, (0.1, 2.1), Some(Entry::Restart));
    let r = m.rows[Entry::Restart as usize];
    assert_eq!((r.before, r.cap), (Cap::Seconds(4), Cap::Seconds(3)));
    assert!(
        r.line.target > 0.4 && r.line.target < 0.5,
        "{}",
        r.line.target
    );
    assert_eq!(m.told, Some((Entry::Restart, 3)));
}

/// Its last second says 1 rather than 0, which would say it had run.
#[test]
fn the_seconds_left_round_up_to_one_at_the_least() {
    assert_eq!(seconds_left(5.0, 0.0), 5);
    assert_eq!(seconds_left(5.0, 0.5), 3);
    assert_eq!(seconds_left(5.0, 0.99), 1);
    assert_eq!(seconds_left(5.0, 1.0), 1);
}

// ── The line at the top ──────────────────────────────────────────────────────

/// Where the line at the top has its middle, at the shipped size.
const MIDDLE: f32 = 20.0;
const DAY: u64 = 86_400;

/// What the line at the top draws for `secs` up, across the menu's lines,
/// and the scheme's primary.
fn uptime_line(secs: u64) -> (Scene, Rgba) {
    with_pen(|pen| {
        let mut scene = Scene::new();
        let primary = pen.theme.primary;
        let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0).wide(WIDTH);
        draw_uptime(&mut s, secs, (INSET, WIDTH - INSET), MIDDLE, 1.0);
        (scene, primary)
    })
}

/// The ticks' tracks and what fills them, each by its left side, its top
/// and its bottom, from the left.
type Ticks = (Vec<[f32; 3]>, Vec<[f32; 3]>);

fn ticks(secs: u64) -> Ticks {
    let (scene, primary) = uptime_line(secs);
    let mut tracks = Vec::new();
    let mut fills = Vec::new();
    for shape in scene.shapes.iter().filter(|s| s.coverage().is_none()) {
        let [a, b] = shape.bounds();
        let tick = [a.x, a.y, b.y];
        if shape.color() == primary {
            fills.push(tick);
        } else {
            tracks.push(tick);
        }
    }
    (tracks, fills)
}

/// The line's text, each line of it by its left and right sides and its
/// colour, from the left.
fn words(secs: u64) -> Vec<(f32, f32, Rgba)> {
    let (scene, _) = uptime_line(secs);
    let mut words: Vec<_> = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| {
            let [a, b] = s.bounds();
            (a.x, b.x, s.color())
        })
        .collect();
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    words
}

#[test]
fn the_line_at_the_top_says_up_faintly_and_how_long_in_the_primary() {
    let (_, primary) = uptime_line(0);
    let words = words(2 * DAY + 4 * 3600);
    let [(_, up_ends, up), ref figure @ ..] = words[..] else {
        panic!("{words:?}");
    };
    // Each word's coverage is in whole pixels, so two that meet inside a
    // pixel both take it.
    assert!(up_ends <= figure[0].0 + 1.0, "{words:?}");
    assert!(up != primary && up.a < 255, "{up:?}");
    // 2d 4h, a number and its unit after it twice.
    let unit = primary.faded(crate::widgets::UNIT_INK);
    let inks: Vec<Rgba> = figure.iter().map(|word| word.2).collect();
    assert_eq!(inks, [primary, unit, primary, unit]);
}

/// A week of ticks at the line's right end, a tick filled for each whole
/// day up, and the day under way as far as it has gone, from the bottom.
#[test]
fn a_tick_fills_for_each_day_up_the_day_under_way_from_the_bottom() {
    let (tracks, fills) = ticks(2 * DAY + DAY / 2);
    assert_eq!(tracks.len(), WEEK);
    let right = tracks.iter().map(|t| t[0]).fold(f32::MIN, f32::max) + TICK.0;
    assert!((right - (WIDTH - INSET)).abs() < 0.01, "{right}");
    let (top, bottom) = (MIDDLE - TICK.1 / 2.0, MIDDLE + TICK.1 / 2.0);
    assert!(tracks.iter().all(|t| t[1] == top && t[2] == bottom));
    let filled: Vec<f32> = fills.iter().map(|f| f[2] - f[1]).collect();
    assert_eq!(filled, [TICK.1, TICK.1, TICK.1 / 2.0]);
    assert!(fills.iter().all(|f| f[2] == bottom), "{fills:?}");
    let firsts = |v: &[[f32; 3]]| v.iter().map(|t| t[0]).take(3).collect::<Vec<_>>();
    assert_eq!(firsts(&fills), firsts(&tracks), "from the first");
    assert!(ticks(0).1.is_empty(), "none just up");
}

/// Past a week every tick is full, and `7+` stands before them, faint, as
/// the ticks stop at seven.
#[test]
fn past_a_week_the_ticks_are_full_and_7_plus_stands_before_them() {
    let first = |secs| ticks(secs).0.iter().map(|t| t[0]).fold(f32::MAX, f32::min);
    let before_ticks = |secs| {
        let x = first(secs);
        (words(secs).into_iter()).filter(move |&(a, b, _)| a > x - 20.0 && b < x)
    };
    assert_eq!(before_ticks(6 * DAY + DAY / 2).count(), 0);
    let secs = 7 * DAY + DAY / 2;
    let (_, fills) = ticks(secs);
    assert_eq!(fills.len(), WEEK);
    assert!(fills.iter().all(|f| f[2] - f[1] == TICK.1), "{fills:?}");
    let (_, primary) = uptime_line(0);
    let said: Vec<_> = before_ticks(secs).collect();
    let [(_, _, ink)] = said[..] else {
        panic!("{said:?}");
    };
    assert!(ink != primary && ink.a < 255, "{ink:?}");
}

// ── On the bar ───────────────────────────────────────────────────────────────

/// What `w` draws on the bar round (100, 20), and the icons among it.
fn on_bar(w: &Power) -> (Scene, Vec<symbols::Drawn>) {
    symbols::drawn(|| {
        with_pen(|pen| {
            let mut scene = Scene::new();
            w.draw(&mut scene, Point::new(100.0, 20.0), pen);
            scene
        })
    })
}

#[test]
fn the_power_symbol_wears_a_cup_while_awake() {
    let w = menu(&settings(5.0));
    let (_, icons) = on_bar(&w);
    assert_eq!(
        icons.iter().map(|d| d.symbol).collect::<Vec<_>>(),
        [Symbol::Power]
    );
    awake::set(true);
    let ((scene, icons), glyphs) = badge::drawn(|| on_bar(&w));
    let ([power], [cup]) = (&icons[..], &glyphs[..]) else {
        panic!("{icons:?} {glyphs:?}");
    };
    assert_eq!(power.symbol, Symbol::Power);
    assert_eq!(Some(cup.glyph), badge::glyph(Symbol::Cup), "tonish's glyph");
    let on = with_pen(|pen| pen.icons.badge_corner);
    let corner = icon_badge::corner(power.center, power.side, on);
    let seat = badge::seat(corner, cup.side, 1.0);
    assert_eq!(cup.center, seat, "seated on the badges' corner");
    let (surface, color) = with_pen(|pen| {
        let kind = icon_badge::Kind::Awake;
        (pen.theme.surface, icon_badge::color(pen, kind))
    });
    assert_eq!(cup.color, surface, "cut out of its disc");
    assert!(scene.shapes.iter().any(|s| s.color() == color), "its disc");
}
