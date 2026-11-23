use std::time::Instant;

use renderer::{Point, Rgba, Scene};

use super::check::{Block, News, Package};
use super::*;
use crate::config::Config;
use crate::fonts::SHIPPED;
use crate::icons::symbols::drawn;
use crate::panel::Orientation;
use crate::testing::with_pen;
use crate::theme::Theme;

/// The widget as a bar at the shipped size holds it.
fn updater() -> Updater {
    updater_at(SHIPPED)
}

fn updater_at(size: f32) -> Updater {
    let c = Config::default();
    let fit = Fit::new(Orientation::Horizontal, 100.0);
    Updater::new(&c.updates, &Symbols::from_config(&c), size, fit)
}

fn package(name: &str, old: &str, new: &str) -> Package {
    Package {
        name: name.into(),
        old: old.into(),
        new: new.into(),
        aur: false,
    }
}

/// A package of each level, out of their order, a patch of the AUR's
/// last.
fn every_level() -> Vec<Package> {
    vec![
        package("mesa", "1:25.2.6-1", "1:25.2.7-1"),
        package("linux", "6.17.9.arch1-1", "6.18.arch1-1"),
        package("glibc", "2.42-1", "2.42-2"),
        package("python", "3.13.7-1", "4.0.0-1"),
        Package {
            aur: true,
            ..package("zen-browser-bin", "1.17.8b-1", "1.17.9b-1")
        },
    ]
}

/// `n` patches, more than the panel holds at once from 18 on.
fn many(n: usize) -> Vec<Package> {
    (0..n)
        .map(|i| package(&format!("python-{i}"), "1.2.3-1", "1.2.4-1"))
        .collect()
}

/// `n` news items, none read, more than the panel holds at once from 12
/// on.
fn news(n: usize) -> Vec<News> {
    (0..n)
        .map(|i| News {
            title: format!("News {i}"),
            date: "21 Nov".into(),
            link: format!("https://archlinux.org/news/{i}/"),
            body: vec![Block::Text("What the news says.".into())],
        })
        .collect()
}

/// `packages` as a check at 10:32 leaves them, with no news.
fn checked(packages: Vec<Package>) {
    check::stand_in(Updates {
        packages,
        news: Vec::new(),
        checked: Some("10:32".into()),
        checking: false,
    });
}

/// The panel at the top left of its surface, at the shipped size.
fn rect() -> [Point; 2] {
    [Point::new(0.0, 0.0), Point::new(WIDTH, TALLEST)]
}

fn hits(w: &Updater) -> Vec<(Hit, [f32; 4])> {
    w.layout(&check::updates(), None).0
}

/// The box of what `hit` takes a press on, at the shipped size.
fn box_of(w: &Updater, hit: Hit) -> [f32; 4] {
    let found = hits(w).into_iter().find(|(h, _)| *h == hit);
    found.unwrap_or_else(|| panic!("no {hit:?}")).1
}

fn middle([x0, y0, x1, y1]: [f32; 4]) -> Point {
    Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0)
}

fn press(w: &Updater, hit: Hit) -> Pressed {
    w.press_panel(middle(box_of(w, hit)), rect())
}

/// The panel drawn at the shipped size with the pointer at `pointer`,
/// which the swaps follow.
fn draw(w: &Updater, pointer: Option<Point>) -> Scene {
    with_pen(|pen| {
        let mut scene = Scene::new();
        w.draw_panel(&mut scene, rect(), 1.0, pointer, pen);
        scene
    })
}

/// The pointer on the row of the package in place `i`, drawn once, as the
/// shell draws the panel as the pointer moves there.
fn point_at(w: &Updater, i: usize) -> Point {
    let at = middle(box_of(w, Hit::Row(i)));
    draw(w, Some(at));
    at
}

/// Every change on the panel at its end, as though its time had passed.
fn settle(w: &Updater) {
    let ago = |d: Duration| Instant::now().checked_sub(d).unwrap();
    let ended = |since: Option<Instant>| since.map(|_| ago(MOTION));
    w.turned.set(w.turned.get().map(|(p, _)| (p, ago(MOTION))));
    w.viewed.set(ended(w.viewed.get()));
    for s in &w.scrolls {
        let (from, since) = s.from.get();
        s.from.set((from, ended(since)));
    }
    w.hovered.set(w.hovered.get().map(|(i, _)| (i, ago(SWAP))));
    w.unhovered
        .set(w.unhovered.get().map(|(i, _)| (i, ago(SWAP))));
}

/// How many lines of text are in `color`.
fn written_in(scene: &Scene, color: Rgba) -> usize {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some() && s.color() == color)
        .count()
}

/// The facts beside the count, as [`top`] gives them.
fn facts(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_owned()).collect()
}

// ── The top and the tabs ─────────────────────────────────────────────────────

/// Its heading's badge is gone with the heading, and the tabs are words:
/// the check's picture is the panel's one icon.
#[test]
fn the_panel_opens_on_the_count_without_a_heading() {
    checked(every_level());
    let w = updater();
    let (_, icons) = drawn(|| draw(&w, None));
    let symbols: Vec<Symbol> = icons.iter().map(|d| d.symbol).collect();
    assert_eq!(symbols, [Symbol::Refresh]);
    assert_eq!(w.page.get(), Page::Packages);
    let (count, beside) = top(&check::updates());
    assert_eq!(count, "5");
    assert_eq!(
        beside,
        facts(&["updates", "1 from the AUR", "checked 10:32"])
    );
}

#[test]
fn the_count_leaves_out_the_packages_left_out() {
    checked(every_level());
    check::toggle_ignored("mesa");
    let w = updater();
    assert_eq!(
        top(&check::updates()),
        (
            "4".to_owned(),
            facts(&["updates", "1 from the AUR · 1 left out", "checked 10:32"])
        )
    );
    assert_eq!(w.show(&jiff::Zoned::now()), "4 updates");
    for name in ["linux", "glibc", "python"] {
        check::toggle_ignored(name);
    }
    assert_eq!(
        top(&check::updates()),
        (
            "1".to_owned(),
            facts(&["update", "1 from the AUR · 4 left out", "checked 10:32"])
        )
    );
}

/// Where none wait, or tonish has yet to check, words take the count's
/// place, and while it checks, it says so beside them.
#[test]
fn up_to_date_says_so_in_the_count_s_place() {
    checked(Vec::new());
    let top_now = || top(&check::updates());
    assert_eq!(
        top_now(),
        ("Up to date".to_owned(), facts(&["checked 10:32"]))
    );
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    check::toggle_ignored("mesa");
    assert_eq!(
        top_now(),
        (
            "Up to date".to_owned(),
            facts(&["1 left out", "checked 10:32"])
        )
    );
    check::stand_in(Updates::default());
    assert_eq!(top_now(), ("Not checked yet".to_owned(), Vec::new()));
    check::stand_in(Updates {
        checking: true,
        ..Updates::default()
    });
    assert_eq!(
        top_now(),
        ("Not checked yet".to_owned(), facts(&["checking…"]))
    );
}

/// Faded, and a press on it starts no update, with every package left
/// out as with none at all.
#[test]
fn update_does_nothing_while_none_wait() {
    let w = updater();
    let word = |w: &Updater| {
        let [x0, y0, x1, y1] = box_of(w, Hit::Update);
        let scene = draw(w, None);
        let inside = (scene.shapes.iter()).find(|s| {
            let [a, b] = s.bounds();
            s.coverage().is_some() && a.x >= x0 && a.y >= y0 - 2.0 && b.x <= x1 && b.y <= y1 + 2.0
        });
        inside.expect("Update's word").color().a
    };
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    let waiting = word(&w);
    check::toggle_ignored("mesa");
    assert!(word(&w) < waiting, "faded");
    assert_eq!(press(&w, Hit::Update), Pressed::Nothing);
    checked(Vec::new());
    assert_eq!(press(&w, Hit::Update), Pressed::Nothing);
    assert!(term::term().is_none());
    assert_eq!(w.viewed.get(), None);
}

/// The count, Check and Update share the line of the ×, which the shell
/// puts where `panel_button` says, grown as the panel is.
#[test]
fn the_close_button_sits_on_the_count_s_line() {
    checked(every_level());
    let w = updater();
    let (from_right, down) = w.panel_button();
    assert_eq!(down, MIDDLE);
    for hit in [Hit::Check, Hit::Update] {
        let [_, y0, _, y1] = box_of(&w, hit);
        assert!(((y0 + y1) / 2.0 - down).abs() < 1e-3, "{hit:?}");
    }
    // The × is as wide as the room the heading's words keep for it.
    let [.., x1, _] = box_of(&w, Hit::Update);
    assert!(x1 + 9.0 < WIDTH - from_right, "Update reaches the ×");
    let big = updater_at(SHIPPED * 1.5);
    assert_eq!(big.panel_button(), (from_right * 1.5, down * 1.5));
}

#[test]
fn a_press_on_a_tab_slides_to_its_page() {
    checked(every_level());
    let w = updater();
    draw(&w, None);
    assert_eq!(press(&w, Hit::Tab(Page::News)), Pressed::Redraw);
    assert_eq!(w.page.get(), Page::News);
    assert!(matches!(w.turned.get(), Some((Page::Packages, _))));
    assert!(w.moving());
    settle(&w);
    assert!(!w.moving());
    // The tab of the page shown slides nowhere.
    press(&w, Hit::Tab(Page::News));
    assert!(!w.moving());
    press(&w, Hit::Tab(Page::Packages));
    assert_eq!(w.page.get(), Page::Packages);
    assert!(matches!(w.turned.get(), Some((Page::News, _))));
}

// ── Scrolling ────────────────────────────────────────────────────────────────

#[test]
fn the_news_scroll_a_notch_at_a_time_as_far_as_their_end() {
    check::stand_in(Updates {
        news: news(14),
        ..Updates::default()
    });
    let w = updater();
    draw(&w, None);
    assert_eq!(w.page.get(), Page::News, "opened on the news unread");
    let (content, view) = w.list_height(&check::updates(), Page::News);
    let most = content - view;
    assert!(most > 2.0 * NOTCH && most < 3.0 * NOTCH, "{most}");
    let wheel = |steps: f32| w.scroll_panel(Point::new(0.0, 0.0), rect(), steps);
    let to = || w.scroll(Page::News).to.get();
    assert!(wheel(1.0));
    assert_eq!(to(), NOTCH);
    assert!(w.moving(), "it glides");
    assert!(wheel(1.0));
    assert!(wheel(1.0));
    assert_eq!(to(), most);
    assert!(!wheel(1.0), "past the end");
    assert_eq!(to(), most);
    assert!(wheel(-5.0));
    assert_eq!(to(), 0.0);
    assert!(!wheel(-1.0), "before the start");
}

/// The packages and the news each keep how far they are scrolled while
/// the panel is open, and both start at the top when it opens again.
#[test]
fn each_page_keeps_its_own_scroll() {
    check::stand_in(Updates {
        packages: many(40),
        news: news(14),
        checked: Some("10:32".into()),
        checking: false,
    });
    let w = updater();
    draw(&w, None);
    let wheel = |steps: f32| w.scroll_panel(Point::new(0.0, 0.0), rect(), steps);
    let to = |page: Page| w.scroll(page).to.get();
    assert!(wheel(1.0));
    press(&w, Hit::Tab(Page::Packages));
    assert_eq!(to(Page::Packages), 0.0);
    assert!(wheel(3.0));
    assert_eq!((to(Page::Packages), to(Page::News)), (3.0 * NOTCH, NOTCH));
    press(&w, Hit::Tab(Page::News));
    assert!(wheel(1.0));
    assert_eq!(
        (to(Page::Packages), to(Page::News)),
        (3.0 * NOTCH, 2.0 * NOTCH)
    );
    w.panel_closed();
    assert_eq!((to(Page::Packages), to(Page::News)), (0.0, 0.0));
}

// ── The packages ─────────────────────────────────────────────────────────────

/// Each group with its packages in their order in the check, the most
/// change first, and those left out last whatever they change.
#[test]
fn packages_are_grouped_major_first_and_left_out_last() {
    let u = Updates {
        packages: every_level(),
        ..Updates::default()
    };
    let level = |l| Group::Level(l);
    assert_eq!(
        groups(&u, &[]),
        [
            (level(Level::Major), vec![3]),
            (level(Level::Minor), vec![1]),
            (level(Level::Patch), vec![0, 4]),
            (level(Level::Rebuild), vec![2]),
        ]
    );
    let ignored = ["python".to_owned(), "mesa".to_owned()];
    assert_eq!(
        groups(&u, &ignored),
        [
            (level(Level::Minor), vec![1]),
            (level(Level::Patch), vec![4]),
            (level(Level::Rebuild), vec![2]),
            (Group::LeftOut, vec![0, 3]),
        ]
    );
}

#[test]
fn an_empty_group_has_no_heading() {
    checked(many(2));
    let patch = Group::Level(Level::Patch);
    let (entries, height) = entries(&check::updates());
    assert_eq!(
        entries,
        [
            (0.0, Entry::Heading(patch, 2)),
            (HEADING, Entry::Package(0, patch)),
            (HEADING + PACKAGE, Entry::Package(1, patch)),
        ]
    );
    assert_eq!(height, HEADING + 2.0 * PACKAGE);
}

/// No package is cut from the list, however many there are: the wheel
/// brings the last one to the bottom of the window.
#[test]
fn every_package_is_listed_and_the_list_scrolls_to_the_last() {
    checked(many(40));
    let w = updater();
    draw(&w, None);
    let rows = |w: &Updater| -> Vec<usize> {
        (hits(w).into_iter())
            .filter_map(|(h, _)| match h {
                Hit::Row(i) => Some(i),
                _ => None,
            })
            .collect()
    };
    assert_eq!(rows(&w).first(), Some(&0));
    assert!(!rows(&w).contains(&39));
    let listed = (entries(&check::updates()).0.iter())
        .filter(|(_, e)| matches!(e, Entry::Package(..)))
        .count();
    assert_eq!(listed, 40);
    while w.scroll_panel(Point::new(0.0, 0.0), rect(), 1.0) {}
    settle(&w);
    let (content, view) = w.list_height(&check::updates(), Page::Packages);
    let scrolled = w.scrolled(&check::updates(), Page::Packages);
    assert!((scrolled - (content - view)).abs() < 1e-3, "{scrolled}");
    assert_eq!(rows(&w).last(), Some(&39));
    let [.., bottom] = box_of(&w, Hit::Row(39));
    assert!((bottom - (LIST + view)).abs() < 1e-3, "{bottom}");
}

/// Only the tail of each new version takes its level's colour, and once
/// it is left out, its old version, its new one and its tail are alike
/// faint.
#[test]
fn the_changed_tail_is_in_its_level_s_colour() {
    let theme = Theme::builtin();
    let rebuild = theme.on_surface.alpha(0.62);
    let faint = theme.on_surface.alpha(0.26);
    let colors = [theme.bad, theme.alert, theme.good, rebuild];
    for (i, a) in colors.iter().enumerate() {
        assert!(!colors[i + 1..].contains(a), "the levels' colours differ");
    }
    for (p, color) in [
        package("python", "3.13.7-1", "4.0.0-1"),
        package("linux", "6.17.9.arch1-1", "6.18.arch1-1"),
        package("mesa", "1:25.2.6-1", "1:25.2.7-1"),
        package("glibc", "2.42-1", "2.42-2"),
    ]
    .into_iter()
    .zip(colors)
    {
        checked(vec![p.clone()]);
        let w = updater();
        assert_eq!(written_in(&draw(&w, None), color), 1, "{}", p.new);
        check::toggle_ignored(&p.name);
        let scene = draw(&w, None);
        assert_eq!(written_in(&scene, color), 0, "{} left out", p.new);
        assert_eq!(written_in(&scene, faint), 3, "{} left out", p.new);
        check::toggle_ignored(&p.name);
    }
}

/// The thumb is right of the rows, where nothing else is drawn.
#[test]
fn a_list_that_fits_has_no_thumb() {
    let thumbs = || {
        let scene = draw(&updater(), None);
        (scene.shapes.iter())
            .filter(|s| s.bounds()[0].x > WIDTH - INSET + 1.0)
            .count()
    };
    checked(every_level());
    assert_eq!(thumbs(), 0);
    checked(many(40));
    assert_eq!(thumbs(), 1);
}

// ── Leaving out ──────────────────────────────────────────────────────────────

/// The pointer on a row swaps its versions for Leave out, and off it,
/// back again.
#[test]
fn leave_out_shows_in_the_versions_place_under_the_pointer() {
    let theme = Theme::builtin();
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    let w = updater();
    let shown = |w: &Updater, at: Option<Point>| {
        let scene = draw(w, at);
        (
            written_in(&scene, theme.good),
            written_in(&scene, theme.bad),
        )
    };
    assert_eq!(shown(&w, None), (1, 0), "the versions");
    let at = point_at(&w, 0);
    assert_eq!(w.hovered.get().map(|h| h.0), Some(0));
    settle(&w);
    assert_eq!(shown(&w, Some(at)), (0, 1), "Leave out");
    // In the versions' place, which end where the row's text does.
    let [_, y0, x1, y1] = box_of(&w, Hit::Exclude(0));
    let [_, row0, _, row1] = box_of(&w, Hit::Row(0));
    assert_eq!(x1, WIDTH - INSET - ROW_PAD);
    assert!(y0 > row0 && y1 < row1);
    draw(&w, None);
    settle(&w);
    assert_eq!(shown(&w, None), (1, 0), "the versions again");
    assert!(!hits(&w).iter().any(|(h, _)| *h == Hit::Exclude(0)));
}

#[test]
fn a_row_left_out_offers_take_back() {
    let theme = Theme::builtin();
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    check::toggle_ignored("mesa");
    let w = updater();
    let at = point_at(&w, 0);
    settle(&w);
    let scene = draw(&w, Some(at));
    assert_eq!(written_in(&scene, theme.primary), 1, "Take back");
    assert_eq!(written_in(&scene, theme.bad), 0, "no Leave out");
}

/// The package moves to Left out at once, and the row under the pointer
/// then swaps in from the start, since it is another package's.
#[test]
fn a_press_on_leave_out_moves_it_to_left_out_and_the_count_drops() {
    checked(every_level());
    let w = updater();
    point_at(&w, 3);
    assert_eq!(press(&w, Hit::Exclude(3)), Pressed::Redraw);
    assert_eq!(check::ignored(), ["python"]);
    let u = check::updates();
    let groups = groups(&u, &check::ignored());
    assert_eq!(groups.last(), Some(&(Group::LeftOut, vec![3])));
    assert!(!groups.iter().any(|(g, _)| *g == Group::Level(Level::Major)));
    assert_eq!(top(&u).0, "4");
    assert_eq!((w.hovered.get(), w.unhovered.get()), (None, None));
}

#[test]
fn take_back_returns_it_to_its_group() {
    checked(every_level());
    check::toggle_ignored("python");
    let w = updater();
    point_at(&w, 3);
    assert_eq!(press(&w, Hit::Exclude(3)), Pressed::Redraw);
    assert!(check::ignored().is_empty());
    let u = check::updates();
    let groups = groups(&u, &check::ignored());
    assert_eq!(groups.first(), Some(&(Group::Level(Level::Major), vec![3])));
    assert!(!groups.iter().any(|(g, _)| *g == Group::LeftOut));
    assert_eq!(top(&u).0, "5");
}

/// A press where the pill would be, on a row the pointer has yet to be
/// drawn on, leaves nothing out unseen.
#[test]
fn the_pill_does_nothing_until_it_shows() {
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    let shown = updater();
    point_at(&shown, 0);
    let pill = middle(box_of(&shown, Hit::Exclude(0)));
    let w = updater();
    assert!(!w.pressable(pill, rect()));
    assert_eq!(w.press_panel(pill, rect()), Pressed::Nothing);
    assert!(check::ignored().is_empty());
    assert!(shown.pressable(pill, rect()));
    assert_eq!(shown.press_panel(pill, rect()), Pressed::Redraw);
    assert_eq!(check::ignored(), ["mesa"]);
}

#[test]
fn the_swap_asks_for_frames_until_it_has_faded() {
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    let w = updater();
    let now = jiff::Zoned::now();
    draw(&w, None);
    assert_eq!(w.next_change(&now), None);
    point_at(&w, 0);
    assert!(w.next_change(&now).is_some(), "swapping in");
    settle(&w);
    assert_eq!(w.next_change(&now), None);
    draw(&w, None);
    assert!(w.next_change(&now).is_some(), "swapping back");
    settle(&w);
    assert_eq!(w.next_change(&now), None);
}
