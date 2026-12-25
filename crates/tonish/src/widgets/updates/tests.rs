use std::time::Instant;

use renderer::{Point, Rgba, Scene};

use super::check::{Block, News, Package};
use super::*;
use crate::config::{
    BadgeCorner, Config, CountStyle, Paint, Role, TerminalSize, UpdateEnd, UpdatesSettings,
};
use crate::fonts::SHIPPED;
use crate::icons::symbols::drawn;
use crate::panel::Orientation;
use crate::testing::{self, with_pen};
use crate::theme::Theme;

/// The widget as a bar at the shipped size holds it.
fn updater() -> Updater {
    updater_at(SHIPPED)
}

fn updater_at(size: f32) -> Updater {
    updater_as(size, |_| {})
}

/// As [`updater`], with its settings as `set` leaves the shipped ones.
fn updater_with(set: impl FnOnce(&mut UpdatesSettings)) -> Updater {
    updater_as(SHIPPED, set)
}

fn updater_as(size: f32, set: impl FnOnce(&mut UpdatesSettings)) -> Updater {
    let mut c = Config::default();
    set(&mut c.updates);
    let fit = Fit::new(Orientation::Horizontal, 100.0);
    Updater::new(&c.updates, &Symbols::from_config(&c), size, fit, "")
}

/// A colour of the settings' own, none of the scheme's.
fn lilac() -> Rgba {
    Rgba::from_hex(0xb39ddb, 1.0)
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

/// `n` patches, more than the panel holds at once from 7 on.
fn many(n: usize) -> Vec<Package> {
    (0..n)
        .map(|i| package(&format!("python-{i}"), "1.2.3-1", "1.2.4-1"))
        .collect()
}

/// `n` news items, none read, more than the panel holds at once from 5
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
        history: None,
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
    w.press_panel(middle(box_of(w, hit)), rect(), engine::Button::Left)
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
    w.turned.pass(MOTION);
    w.viewed.set(ended(w.viewed.get()));
    for s in &w.scrolls {
        let (from, since) = s.from.get();
        s.from.set((from, ended(since)));
    }
    w.hovered.set(w.hovered.get().map(|(i, _)| (i, ago(SWAP))));
    w.unhovered
        .set(w.unhovered.get().map(|(i, _)| (i, ago(SWAP))));
}

/// How many lines of text in the list are in `color`, under the band,
/// whose figures are in colours too.
fn written_in(scene: &Scene, color: Rgba) -> usize {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some() && s.color() == color)
        .filter(|s| s.bounds()[0].y >= LIST)
        .count()
}

/// The widget on the bar, its middle at the origin.
fn bar(w: &Updater) -> Scene {
    with_pen(|pen| {
        let mut scene = Scene::new();
        w.draw(&mut scene, Point::new(0.0, 0.0), pen);
        scene
    })
}

/// As [`bar`], with `n` packages waiting.
fn on_bar(w: &Updater, n: usize) -> Scene {
    checked(many(n));
    bar(w)
}

/// Where each line of text in `color` is in `scene`, among its shapes,
/// and the box round it.
fn lines_in(scene: &Scene, color: Rgba) -> Vec<(usize, [Point; 2])> {
    (scene.shapes.iter().enumerate())
        .filter(|(_, s)| s.coverage().is_some() && s.color() == color)
        .map(|(i, s)| (i, s.bounds()))
        .collect()
}

/// How many lines of text `scene` holds.
fn texts(scene: &Scene) -> usize {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .count()
}

/// The box's middle on the bar, as [`on_bar`] draws it, and half its side.
fn box_middle(w: &Updater) -> (Point, f32) {
    let side = w.side * w.k;
    let x = -w.length() / 2.0 + ROOM * w.k + side / 2.0;
    (Point::new(x, 0.0), side / 2.0)
}

// ── The bar ──────────────────────────────────────────────────────────────────

/// The count is a mark on the box, as the sound's app is on its speaker:
/// one line in the accent whose middle lies right of and below the box's,
/// within the widget.
#[test]
fn the_count_sits_on_the_box_s_bottom_right_corner_in_the_accent() {
    let w = updater();
    let scene = on_bar(&w, 7);
    let lines = lines_in(&scene, Theme::builtin().primary);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let [a, b] = lines[0].1;
    let (middle, half) = box_middle(&w);
    let at = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    assert!(at.x > middle.x && at.y > middle.y, "{at:?} from {middle:?}");
    assert!(
        at.x < middle.x + half && at.y < middle.y + half,
        "on the box"
    );
    assert!(b.x <= w.length() / 2.0, "within the widget");
}

/// Eight stamps of the count in the bar's colour cut the box's lines away
/// round its digits: after the box, and just before the count itself.
#[test]
fn a_halo_in_the_bar_s_colour_cuts_the_count_out_of_the_box() {
    let theme = Theme::builtin();
    let scene = on_bar(&updater(), 7);
    let halo: Vec<usize> = lines_in(&scene, theme.surface)
        .iter()
        .map(|l| l.0)
        .collect();
    let count = lines_in(&scene, theme.primary)[0].0;
    assert_eq!(halo, (count - 8..count).collect::<Vec<_>>());
    assert!(halo[0] > 0, "after the box");
}

/// A digit fits in the room round the box, so the widget is as long with
/// one as with none; more run out past it, and grow it.
#[test]
fn one_digit_keeps_the_box_s_length_and_more_grow_it() {
    let w = updater();
    let length = |n: usize| {
        checked(many(n));
        w.length()
    };
    let (none, one, two, three) = (length(0), length(7), length(23), length(142));
    assert_eq!(none, one);
    assert!(two > one && three > two, "{one} {two} {three}");
}

#[test]
fn with_nothing_waiting_no_count_is_written() {
    for count in [CountStyle::Corner, CountStyle::Beside] {
        let w = updater_with(|u| u.count = count);
        assert_eq!(texts(&on_bar(&w, 0)), 0, "{count:?}");
    }
}

/// Where the count holds the badges' corner, the bottom right, the news
/// dot takes the corner above it, since a dot over the count, which is
/// text, would hide it; on any other corner, and without a count there,
/// the badges' corner.
#[test]
fn the_news_dot_takes_the_corner_beside_the_count_where_the_count_holds_it() {
    let news_color = with_pen(|pen| icon_badge::color(pen, icon_badge::Kind::News));
    let dot_on = |w: &Updater, packages: usize, corner: BadgeCorner, want: BadgeCorner| {
        check::stand_in(Updates {
            packages: many(packages),
            news: news(3),
            ..Updates::default()
        });
        let scene = with_pen(|pen| {
            pen.icons.badge_corner = corner;
            let mut scene = Scene::new();
            w.draw(&mut scene, Point::new(0.0, 0.0), pen);
            scene
        });
        let dot = scene.shapes.iter().find(|s| s.color() == news_color);
        let [a, b] = dot.expect("a dot").bounds();
        let (c, half) = box_middle(w);
        let at = icon_badge::corner(c, 2.0 * half, want);
        ((a.x + b.x) / 2.0 - at.x).abs() < 1e-3 && ((a.y + b.y) / 2.0 - at.y).abs() < 1e-3
    };
    let cornered = updater_with(|u| u.count = CountStyle::Corner);
    let (right, above) = (BadgeCorner::BottomRight, BadgeCorner::TopRight);
    assert!(dot_on(&cornered, 7, right, above), "above the count");
    assert!(dot_on(&cornered, 0, right, right), "with no count");
    for corner in [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
    ] {
        assert!(dot_on(&cornered, 7, corner, corner), "{corner:?}");
    }
    for count in [CountStyle::Beside, CountStyle::Hidden] {
        let w = updater_with(|u| u.count = count);
        assert!(dot_on(&w, 7, right, right), "{count:?}");
    }
}

/// Beside, the count follows the box as large as the bar's text, without
/// a halo, in the colour its setting gives, and the widget is longer by it.
#[test]
fn beside_draws_the_count_after_the_box_in_its_colour() {
    let w = updater_with(|u| {
        u.count = CountStyle::Beside;
        u.color = Paint::Own(lilac());
    });
    let scene = on_bar(&w, 7);
    let lines = lines_in(&scene, lilac());
    assert_eq!(lines.len(), 1);
    assert_eq!(texts(&scene), 1, "no halo");
    let (middle, half) = box_middle(&w);
    assert!(lines[0].1[0].x > middle.x + half, "after the box");
    let boxed = (w.side + 2.0 * ROOM) * w.k;
    let want = boxed + (GAP + text_w("7", SHIPPED)) * w.k;
    assert!((w.length() - want).abs() < 1e-3, "{}", w.length());
}

/// Hidden, the box alone says that some wait, in the accent, and the
/// widget is the box's length, whatever the count.
#[test]
fn hidden_draws_the_box_alone_at_its_length() {
    let w = updater_with(|u| u.count = CountStyle::Hidden);
    let boxed = (w.side + 2.0 * ROOM) * w.k;
    for n in [7, 142] {
        assert_eq!(texts(&on_bar(&w, n)), 0, "{n}");
        assert!((w.length() - boxed).abs() < 1e-3, "{n}");
    }
}

/// The count takes the scheme's accent, another of the scheme's colours
/// by its word, or one of its own, whichever its setting says.
#[test]
fn the_count_takes_the_colour_its_setting_gives() {
    let theme = Theme::builtin();
    for (paint, color) in [
        (Paint::Scheme, theme.primary),
        (Paint::Role(Role::Second), theme.secondary),
        (Paint::Own(lilac()), lilac()),
    ] {
        for count in [CountStyle::Corner, CountStyle::Beside] {
            let w = updater_with(|u| (u.count, u.color) = (count, paint));
            let lines = lines_in(&on_bar(&w, 7), color);
            assert_eq!(lines.len(), 1, "{paint:?} {count:?}");
        }
    }
}

// ── The top and the tabs ─────────────────────────────────────────────────────

/// The band's picture and the check's are the panel's icons: the tabs
/// are words.
#[test]
fn the_panel_opens_on_the_band_with_the_count() {
    checked(every_level());
    let w = updater();
    w.panel_opened();
    let (_, icons) = drawn(|| draw(&w, None));
    let symbols: Vec<Symbol> = icons.iter().map(|d| d.symbol).collect();
    assert_eq!(symbols, [Symbol::Package, Symbol::Refresh]);
    assert_eq!(w.page.get(), Page::Packages);
    let t = top(&check::updates(), None);
    assert_eq!(t.packages, ("5".to_owned(), "1 from the AUR".to_owned()));
    assert_eq!(t.checked, "checked 10:32");
}

/// As `tonish msg updates` prints it. None found before the first check
/// says nothing of whether any wait.
#[test]
fn it_shows_how_many_wait_or_that_it_has_yet_to_check() {
    let w = updater();
    let shows = || w.show(&jiff::Zoned::now());
    check::stand_in(Updates::default());
    assert_eq!(shows(), "not checked yet");
    checked(Vec::new());
    assert_eq!(shows(), "up to date");
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    assert_eq!(shows(), "1 update");
    checked(every_level());
    assert_eq!(shows(), "5 updates");
}

#[test]
fn the_count_leaves_out_the_packages_left_out() {
    checked(every_level());
    check::toggle_ignored("mesa");
    let w = updater();
    let packages = || top(&check::updates(), None).packages;
    assert_eq!(
        packages(),
        ("4".to_owned(), "1 AUR · 1 left out".to_owned())
    );
    assert_eq!(w.show(&jiff::Zoned::now()), "4 updates");
    for name in ["linux", "glibc", "python"] {
        check::toggle_ignored(name);
    }
    assert_eq!(
        packages(),
        ("1".to_owned(), "1 AUR · 4 left out".to_owned())
    );
}

/// Where none wait, or tonish has yet to check, words take the count's
/// place, and while it checks, it says so beside them.
#[test]
fn up_to_date_says_so_in_the_count_s_place() {
    checked(Vec::new());
    let top_now = || {
        let t = top(&check::updates(), None);
        (t.packages.0, t.packages.1, t.checked)
    };
    let said = |count: &str, under: &str, checked: &str| {
        (count.to_owned(), under.to_owned(), checked.to_owned())
    };
    assert_eq!(
        top_now(),
        said("Up to date", "nothing waits", "checked 10:32")
    );
    checked(vec![package("mesa", "1:25.2.6-1", "1:25.2.7-1")]);
    check::toggle_ignored("mesa");
    assert_eq!(top_now(), said("Up to date", "1 left out", "checked 10:32"));
    check::stand_in(Updates::default());
    let unchecked = said("–", "not checked yet", "not checked yet");
    assert_eq!(top_now(), unchecked);
    check::stand_in(Updates {
        checking: true,
        ..Updates::default()
    });
    assert_eq!(top_now(), said("–", "not checked yet", "checking…"));
}

/// How strong Update's word is on its button, which fades while a press
/// on it does nothing.
fn update_word(w: &Updater) -> u8 {
    let [x0, y0, x1, y1] = box_of(w, Hit::Update);
    let scene = draw(w, None);
    let inside = (scene.shapes.iter()).find(|s| {
        let [a, b] = s.bounds();
        s.coverage().is_some() && a.x >= x0 && a.y >= y0 - 2.0 && b.x <= x1 && b.y <= y1 + 2.0
    });
    inside.expect("Update's word").color().a
}

/// Faded, and a press on it starts no update, with every package left
/// out as with none at all.
#[test]
fn update_does_nothing_while_none_wait() {
    let w = updater();
    let word = update_word;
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

/// The ×, which the shell puts where `panel_button` says, is where the
/// other panels with two figures have it, grown as the panel is; Check and
/// Update keep to the tabs' line, which the band leaves no room for them.
#[test]
fn the_close_button_sits_where_the_other_panels_with_two_figures_have_it() {
    checked(every_level());
    let w = updater();
    let (from_right, down) = w.panel_button();
    assert_eq!((from_right, down), sheet::PAIR_BUTTON);
    for hit in [Hit::Check, Hit::Update] {
        let [_, y0, _, y1] = box_of(&w, hit);
        let middle = (y0 + y1) / 2.0;
        assert!((middle - (TOP + TAB_MIDDLE)).abs() < 1e-3, "{hit:?}");
    }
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
    assert_eq!(w.turned.now().0, Some(Page::Packages));
    assert!(w.moving());
    settle(&w);
    assert!(!w.moving());
    // The tab of the page shown slides nowhere.
    press(&w, Hit::Tab(Page::News));
    assert!(!w.moving());
    press(&w, Hit::Tab(Page::Packages));
    assert_eq!(w.page.get(), Page::Packages);
    assert_eq!(w.turned.now().0, Some(Page::News));
}

/// At every opening, however soon: the news where some is unread, else
/// the packages. Drawn folding shut after it closed, it has not opened.
#[test]
fn the_panel_opens_on_the_news_whenever_some_is_unread() {
    check::stand_in(Updates {
        news: news(3),
        ..Updates::default()
    });
    let w = updater();
    w.panel_opened();
    draw(&w, None);
    assert_eq!(w.page.get(), Page::News);
    w.panel_closed();
    draw(&w, None);
    w.panel_opened();
    assert_eq!(w.page.get(), Page::Packages, "read as it closed");
    w.panel_closed();
    draw(&w, None);
    check::stand_in(Updates {
        news: news(4),
        ..Updates::default()
    });
    w.panel_opened();
    assert_eq!(w.page.get(), Page::News, "one more came");
}

/// With the news off, the panel is the packages alone, without tabs,
/// under the line that holds Check and Update all the same, and the box
/// has no dot, though news a check read for another bar is unread.
#[test]
fn without_news_the_panel_has_no_news_page_and_the_box_no_dot() {
    let unread = || {
        check::stand_in(Updates {
            packages: every_level(),
            news: news(3),
            ..Updates::default()
        });
    };
    unread();
    let w = updater_with(|u| u.news = false);
    w.panel_opened();
    draw(&w, None);
    assert_eq!(w.page.get(), Page::Packages, "not opened on the news");
    let hits = hits(&w);
    assert!(!hits.iter().any(|(h, _)| matches!(h, Hit::Tab(_))));
    let first = hits.iter().find(|(h, _)| matches!(h, Hit::Row(_))).unwrap();
    assert!(first.1[1] >= LIST, "{:?}", first.1);
    let with_news = updater();
    let shapes = |w: &Updater| bar(w).shapes.len();
    let (dotted, plain) = (shapes(&with_news), shapes(&w));
    check::stand_in(Updates {
        packages: every_level(),
        ..Updates::default()
    });
    assert_eq!(plain, shapes(&with_news), "as with no news at all");
    assert!(dotted > plain);
    unread();
    assert_eq!(shapes(&w), plain);
}

// ── Its hover ────────────────────────────────────────────────────────────────

/// The hover tells of unread news only where the widget reads them.
#[test]
fn the_hover_leaves_the_news_out_without_news() {
    check::stand_in(Updates {
        packages: every_level(),
        news: news(3),
        ..Updates::default()
    });
    let now = jiff::Zoned::now();
    let names = |w: &Updater| -> Vec<String> {
        let card = w.hover_card(&now).unwrap();
        card.rows().iter().map(|f| f.0.to_owned()).collect()
    };
    assert!(names(&updater()).contains(&"News".to_owned()));
    let quiet = updater_with(|u| u.news = false);
    assert!(!names(&quiet).contains(&"News".to_owned()));
}

/// Without the epoch before its colon and the release after its last
/// hyphen, but whole where the two would then say the same, as a
/// rebuild's do.
#[test]
fn a_short_version_leaves_out_the_epoch_and_the_release() {
    assert_eq!(version::short("1:25.2.6-1"), "25.2.6");
    assert_eq!(version::short("6.17.9.arch1-1"), "6.17.9.arch1");
    assert_eq!(version::short("1.0"), "1.0");
    assert_eq!(
        versions("1:25.2.6-1", "1:25.2.7-1", true),
        "25.2.6 → 25.2.7"
    );
    assert_eq!(
        versions("1:25.2.6-1", "1:25.2.7-1", false),
        "1:25.2.6-1 → 1:25.2.7-1"
    );
    assert_eq!(versions("2.42-1", "2.42-2", true), "2.42-1 → 2.42-2");
}

/// Headed by how many wait, with when they were checked aside: a row for
/// each of the first four, the AUR's marked after its name, with its
/// versions short, or three and the news unread; with pictures, five, the
/// versions whole, and the news, or that none is unread.
#[test]
fn the_updates_card_lists_four_packages_the_aur_s_marked() {
    let mut packages = every_level();
    packages.rotate_right(1);
    checked(packages.clone());
    let w = updater();
    let now = jiff::Zoned::now();
    let card = w.hover_card(&now).unwrap();
    assert_eq!(card.heading(), ("5 updates", "checked 10:32"));
    let rows = [
        ("zen-browser-bin · AUR", "1.17.8b → 1.17.9b"),
        ("mesa", "25.2.6 → 25.2.7"),
        ("linux", "6.17.9.arch1 → 6.18.arch1"),
        ("glibc", "2.42-1 → 2.42-2"),
    ];
    assert_eq!(card.rows(), rows);
    let pictures = w.hover_pictures(&now).unwrap();
    let labels: Vec<_> = pictures.rows().iter().map(|(label, _)| *label).collect();
    let want = [
        "zen-browser-bin · AUR",
        "mesa",
        "linux",
        "glibc",
        "python",
        "News",
    ];
    assert_eq!(labels, want);
    assert_eq!(pictures.rows()[1].1, "1:25.2.6-1 → 1:25.2.7-1");
    assert_eq!(pictures.rows()[5].1, "nothing unread");
    check::stand_in(Updates {
        packages,
        news: news(2),
        checked: Some("10:32".into()),
        ..Updates::default()
    });
    let card = w.hover_card(&now).unwrap();
    let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["zen-browser-bin · AUR", "mesa", "linux", "News"]);
    assert_eq!(card.rows()[3].1, "2 unread");
}

/// How many wait, then as many of their names as its room takes, the
/// AUR's marked, and how many more there are; the first name however
/// long, and none at all while none waits.
#[test]
fn the_updates_line_counts_the_names_past_its_room() {
    let now = jiff::Zoned::now();
    let line = || updater().hover_line(&now).unwrap();
    checked(many(10));
    let ten = [("", "10 updates"), ("", "python-0, python-1, python-2 +7")];
    assert_eq!(line().figures(), ten);
    checked(every_level()[4..].to_vec());
    assert_eq!(
        line().figures(),
        [("", "1 update"), ("", "zen-browser-bin (AUR)")]
    );
    let long = "a-package-whose-name-is-longer-than-the-line-takes";
    checked(vec![
        package(long, "1-1", "2-1"),
        package("mesa", "1-1", "2-1"),
    ]);
    let named = format!("{long} +1");
    assert_eq!(line().figures(), [("", "2 updates"), ("", named.as_str())]);
    checked(Vec::new());
    assert_eq!(line().figures(), [("", "up to date")]);
}

// ── Scrolling ────────────────────────────────────────────────────────────────

#[test]
fn the_news_scroll_a_notch_at_a_time_as_far_as_their_end() {
    check::stand_in(Updates {
        news: news(7),
        ..Updates::default()
    });
    let w = updater();
    w.panel_opened();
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
        history: None,
        checked: Some("10:32".into()),
        checking: false,
    });
    let w = updater();
    w.panel_opened();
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

/// With colours of its own, each level's new versions take the one its
/// setting gives, by its word or its hex, or the scheme's where it says
/// so; without, the scheme's whatever they say.
#[test]
fn with_colours_of_its_own_each_level_takes_its_own() {
    let theme = Theme::builtin();
    let deep = Rgba::from_hex(0x336699, 1.0);
    let own = |u: &mut UpdatesSettings| {
        u.colors.major = Paint::Own(lilac());
        u.colors.minor = Paint::Role(Role::Second);
        u.colors.patch = Paint::Scheme;
        u.colors.rebuild = Paint::Own(deep);
    };
    let custom = updater_with(|u| {
        own(u);
        u.colors.custom = true;
    });
    let plain = updater_with(own);
    let rebuild = theme.on_surface.alpha(0.62);
    for (p, mine, scheme) in [
        (package("python", "3.13.7-1", "4.0.0-1"), lilac(), theme.bad),
        (
            package("linux", "6.17.9.arch1-1", "6.18.arch1-1"),
            theme.secondary,
            theme.alert,
        ),
        (
            package("mesa", "1:25.2.6-1", "1:25.2.7-1"),
            theme.good,
            theme.good,
        ),
        (package("glibc", "2.42-1", "2.42-2"), deep, rebuild),
    ] {
        checked(vec![p.clone()]);
        assert_eq!(written_in(&draw(&custom, None), mine), 1, "{}", p.new);
        assert_eq!(written_in(&draw(&plain, None), scheme), 1, "{}", p.new);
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
    checked(many(2));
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
    assert_eq!(top(&u, None).packages.0, "4");
    assert_eq!((w.hovered.get(), w.unhovered.get()), (None, None));
}

#[test]
fn take_back_returns_it_to_its_group() {
    checked(every_level());
    check::toggle_ignored("python");
    let w = updater();
    // Left out comes last, past the list's end.
    draw(&w, None);
    w.scroll_panel(Point::new(0.0, 0.0), rect(), 5.0);
    settle(&w);
    point_at(&w, 3);
    assert_eq!(press(&w, Hit::Exclude(3)), Pressed::Redraw);
    assert!(check::ignored().is_empty());
    let u = check::updates();
    let groups = groups(&u, &check::ignored());
    assert_eq!(groups.first(), Some(&(Group::Level(Level::Major), vec![3])));
    assert!(!groups.iter().any(|(g, _)| *g == Group::LeftOut));
    assert_eq!(top(&u, None).packages.0, "5");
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
    assert_eq!(
        w.press_panel(pill, rect(), engine::Button::Left),
        Pressed::Nothing
    );
    assert!(check::ignored().is_empty());
    assert!(shown.pressable(pill, rect()));
    assert_eq!(
        shown.press_panel(pill, rect(), engine::Button::Left),
        Pressed::Redraw
    );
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

// ── The update ───────────────────────────────────────────────────────────────

/// The terminal of an update of `command` that has printed `lines`, ended
/// as `done` says, on a panel `size` large.
fn terminal(command: &str, lines: &[&str], done: Option<i32>, size: (f32, f32)) {
    term::stand_in(Some(Term {
        command: command.into(),
        lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        done,
        size,
    }));
}

/// Faded, as while none wait, and a press on it starts nothing, though
/// packages wait and the panel shows them.
#[test]
fn update_does_nothing_while_the_terminal_app_runs() {
    checked(every_level());
    let w = updater_with(|u| u.update.command = "true".into());
    let ready = update_word(&w);
    term::stand_in_app(true);
    assert!(update_word(&w) < ready, "faded");
    assert_eq!(press(&w, Hit::Update), Pressed::Nothing);
    let shipped = Config::default().updates.update;
    term::run("true", &shipped, (WIDTH, TALLEST), 400);
    assert!(term::term().is_none(), "none on the panel either");
    assert_eq!(w.viewed.get(), None);
    term::stand_in_app(false);
    assert_eq!(update_word(&w), ready);
}

/// The pages fade in once it has ended well, as at a press on Back; one
/// that failed stays on the terminal, as one does with Stay.
#[test]
fn back_shows_the_pages_once_the_update_ends_well() {
    checked(every_level());
    let w = updater();
    for (code, ended, pages) in [
        (0, UpdateEnd::Stay, false),
        (1, UpdateEnd::Back, false),
        (0, UpdateEnd::Back, true),
    ] {
        terminal("true", &["…"], None, (WIDTH, TALLEST));
        draw(&w, None);
        settle(&w);
        term::finish(code, ended);
        draw(&w, None);
        let why = format!("{code} with {ended:?}");
        assert_eq!(term::term().is_none(), pages, "{why}");
        let (hits, ..) = w.layout(&check::updates(), term::term().as_ref());
        let shown = hits.iter().any(|(h, _)| *h == Hit::Update);
        assert_eq!(shown, pages, "{why}");
        assert_eq!(w.moving(), pages, "{why}: fading in");
    }
}

// ── The terminal ─────────────────────────────────────────────────────────────

/// The boxes of the shapes in `color` that are no text, as the terminal's
/// tile.
fn tiles(scene: &Scene, color: Rgba) -> Vec<[Point; 2]> {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_none() && s.color() == color)
        .map(|s| s.bounds())
        .collect()
}

/// What the band shows right of its title, the figures: each shape's box
/// and colour.
fn figures(scene: &Scene) -> Vec<([Point; 2], Rgba)> {
    (scene.shapes.iter())
        .map(|s| (s.bounds(), s.color()))
        .filter(|([a, b], _)| a.x >= INSET + sheet::PAIR_TITLE_W && b.y <= sheet::BAND)
        .collect()
}

/// How many of the band's figures are named on it.
fn named(scene: &Scene) -> usize {
    let size = 10.5;
    (["Packages", "Upgraded"].into_iter())
        .filter(|name| {
            let at = testing::written_in(scene, Family::Sans, name, size);
            !at.expect("a sans-serif font").is_empty()
        })
        .count()
}

/// The band stays as the pages had it, figures and all, with what the
/// update does for its title and the command under it; the tile starts
/// under it, as a panel's tiles start under a band.
#[test]
fn the_terminal_has_the_pages_band_with_its_command_under_the_title() {
    checked(every_level());
    let w = updater();
    let pages = draw(&w, None);
    let size = w.term_size();
    let command = "paru -Syu --noconfirm";
    for (done, title) in [
        (None, "Updating"),
        (Some(0), "Updated"),
        (Some(1), "The update failed"),
    ] {
        terminal(command, &["…"], done, size);
        draw(&w, None);
        settle(&w);
        let scene = draw(&w, None);
        let at = testing::written_in(&scene, Family::Sans, title, 12.5);
        let at = at.expect("a sans-serif font");
        assert_eq!(at.len(), 1, "{title}");
        assert!((at[0][0].x - INSET - 27.0).abs() < 1.0, "{title} at {at:?}");
        assert!(with_pen(|pen| sheet::says(&scene, pen, command)), "{title}");
        assert_eq!(named(&scene), 2, "{title}");
        assert_eq!(figures(&scene), figures(&pages), "{title}");
        let black = Rgba::from_hex(0x000000, 0.35);
        let tile = tiles(&scene, black);
        assert_eq!(tile.len(), 1, "{title}");
        assert_eq!(tile[0][0].y, sheet::BAND, "{title}");
    }
}

/// Each figure is left out whole rather than cut: at 320 wide the second
/// would reach past the side, and at 300 the first would too.
#[test]
fn a_narrow_terminal_leaves_out_the_figures_past_its_side() {
    checked(every_level());
    let w = updater();
    for (width, shown) in [(WIDTH, 2), (320.0, 1), (300.0, 0)] {
        terminal("true", &[], None, (width, 300.0));
        let scene = draw(&w, None);
        assert_eq!(named(&scene), shown, "at {width}");
        let past = figures(&scene)
            .into_iter()
            .find(|([_, b], _)| b.x > width - INSET);
        assert_eq!(past, None, "at {width}");
    }
}

/// At the size its font is set to, and each line a third taller than its
/// text, as the shipped 10.5 has them 14 apart.
#[test]
fn the_terminal_draws_in_its_font_size_with_lines_4_3_apart() {
    checked(every_level());
    let face = crate::fonts::pattern("monospace", 400);
    for (size, apart) in [(10.5, 14.0), (15.0, 20.0)] {
        let w = updater_with(|u| u.terminal.font.size = size);
        terminal("true", &["mmm"; 3], None, (WIDTH, TALLEST));
        let scene = draw(&w, None);
        let at = testing::written_in(&scene, Face::Named(&face), "mmm", size);
        let at = at.expect("a monospace font");
        assert_eq!(at.len(), 3, "at {size}");
        for pair in at.windows(2) {
            let gap = pair[1][0].y - pair[0][0].y;
            assert!((gap - apart).abs() < 1e-3, "{gap} apart at {size}");
        }
    }
}

/// Each in a colour of its own or one of the scheme's, the tile at its
/// opacity and the text at 85 %.
#[test]
fn the_terminal_s_tile_and_text_take_their_colours() {
    checked(every_level());
    let theme = Theme::builtin();
    let teal = Rgba::from_hex(0x2a9d8f, 1.0);
    for (background, color, tile, ink) in [
        (Paint::Own(lilac()), Paint::Own(teal), lilac(), teal),
        (
            Paint::Role(Role::Shadow),
            Paint::Role(Role::Good),
            theme.shadow,
            theme.good,
        ),
    ] {
        let w = updater_with(|u| {
            u.terminal.background = background;
            u.terminal.opacity = 60.0;
            u.terminal.color = color;
        });
        terminal("true", &["one", "two", "three"], None, (WIDTH, TALLEST));
        let scene = draw(&w, None);
        assert_eq!(tiles(&scene, tile.faded(0.6)).len(), 1, "{background:?}");
        assert_eq!(lines_in(&scene, ink.faded(0.85)).len(), 3, "{color:?}");
    }
}

/// As the shipped settings have it: the tile follows the scheme's raised
/// background, a step from the panel's own toward the text.
#[test]
fn the_terminal_s_scheme_tile_is_the_raised_background() {
    checked(every_level());
    let theme = Theme::builtin();
    let w = updater_with(|u| u.terminal.background = Paint::Scheme);
    terminal("true", &["one", "two"], None, (WIDTH, TALLEST));
    let scene = draw(&w, None);
    assert_eq!(tiles(&scene, theme.raised.faded(0.35)).len(), 1);
    assert_eq!(lines_in(&scene, theme.on_surface.faded(0.85)).len(), 2);
}

/// Panel keeps the pages' size at the press, though the pages grow
/// after it, as the check after an update can make them; Own is the size
/// the settings give.
#[test]
fn an_own_size_sizes_the_panel_and_panel_keeps_the_press_s() {
    checked(many(3));
    let w = updater();
    let (_, width, height) = w.layout(&check::updates(), None);
    let pressed = w.term_size();
    assert_eq!(pressed, (width, height));
    terminal("true", &[], None, pressed);
    checked(many(12));
    let (_, _, taller) = w.layout(&check::updates(), None);
    assert!(taller > height, "the pages grew");
    assert_eq!(w.panel_size(), pressed);
    let own = updater_with(|u| {
        u.terminal.size = TerminalSize::Own;
        (u.terminal.width, u.terminal.height) = (500.0, 320.0);
    });
    assert_eq!(own.term_size(), (500.0, 320.0));
    terminal("true", &[], None, own.term_size());
    assert_eq!(own.panel_size(), (500.0, 320.0));
    let big = updater_at(SHIPPED * 1.5);
    assert_eq!(big.panel_size(), (750.0, 480.0), "grown as the panel is");
}
