//! The colour rows and the sheet of colours their button opens: the
//! scheme's colours, the same made stronger, the hues, the user's own, and
//! the picker of any colour.

use renderer::Rgba;

use super::super::mixer::{Hsv, Mix};
use super::super::paints::{Sheet, paint_rects};
use super::*;
use crate::config::{
    BadgeCorner, BadgeStyle, PALETTE, Paint, Role, color_text, paint_text, parse_paint,
};
use crate::icons::badge;
use crate::icons::symbols::{Symbol, Symbols};
use crate::theme::Theme;
use crate::widgets::icon_badge::{self, Kind};

const ROW: &str = "net.colors.up";

/// A colour of the row's own, none of the scheme's.
fn lilac() -> Rgba {
    Rgba::from_hex(0xb39ddb, 1.0)
}

/// The traffic with its own colours, upload in `up`, and the user's own
/// colours, `palette`.
fn config_with(up: Paint, palette: &[Rgba]) -> Config {
    let mut config = Config::default();
    config.net.colors.custom = true;
    config.net.colors.up = up;
    config.theme.palette = palette.to_vec();
    config
}

/// Upload's row shown, and its button's sheet opened.
fn opened(s: &mut Settings, config: &Config) -> Sheet {
    let p = show_with(s, size(), ROW, config);
    let (_, button) = paint_rects(&p);
    assert_eq!(press(s, middle(button), config), Response::Redraw);
    assert_eq!(s.painting, Some(ROW));
    laid(s)
}

/// The open sheet as laid out on the card now.
fn laid(s: &Settings) -> Sheet {
    s.laid_sheet(s.sheet(size()))
}

/// As [`opened`], with the picker of any colour open under Yours.
fn mixing(s: &mut Settings, config: &Config) -> Sheet {
    let sheet = opened(s, config);
    assert_eq!(press(s, middle(sheet.plus), config), Response::Redraw);
    laid(s)
}

fn up(text: &str) -> Response {
    Response::Change(vec![(ROW, Value::Text(text.into()))])
}

/// `c`'s lightness and how far it is from a grey, from 0 to 1.
fn lightness_and_chroma(c: Rgba) -> (f32, f32) {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    ((max + min) / 2.0, max - min)
}

/// A colour's row: its first swatch, the scheme's, goes back to that one;
/// its button opens the colours over the page, one of which a press sets
/// and closes them, and a press beside them only closes them.
#[test]
fn a_colour_goes_back_to_the_scheme_s_or_takes_one_picked_from_the_colours() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), ROW, &config);
    let (scheme, button) = paint_rects(&p);
    assert_eq!(press(&mut s, middle(scheme), &config), up("scheme"));
    let sheet = opened(&mut s, &config);
    // The first, the scheme's accent, which the setting then follows.
    assert_eq!(
        press(&mut s, middle(sheet.cells[0].1), &config),
        up("accent")
    );
    assert_eq!(s.painting, None);
    press(&mut s, middle(button), &config);
    // Left of the sheet and above it, on the page.
    let [a, _] = s.sheet(size());
    let beside = middle(rect(a.x - 60.0, a.y - 60.0, a.x - 20.0, a.y - 20.0));
    assert_eq!(press(&mut s, beside, &config), Response::Redraw);
    assert_eq!(s.painting, None);
}

/// The sheet's first five are the scheme's colours, which write their
/// words so that the setting follows the scheme; every other colour writes
/// its hex.
#[test]
fn a_scheme_colour_in_the_sheet_sets_its_word_and_any_other_its_hex() {
    let config = config_with(Paint::Scheme, &[]);
    let mut s = Settings::default();
    let sheet = opened(&mut s, &config);
    let titles: Vec<&str> = sheet.titles.iter().map(|t| t.0).collect();
    let want = ["Scheme", "Stronger", "At the accent's lightness", "Yours"];
    assert_eq!(titles, want);
    let roles: Vec<Paint> = sheet.cells[..5].iter().map(|c| c.0).collect();
    let words = [
        Role::Accent,
        Role::Second,
        Role::Alert,
        Role::Good,
        Role::Bad,
    ];
    assert_eq!(roles, words.map(Paint::Role));
    assert_eq!(sheet.cells.len(), 5 + 5 + 24, "nothing of yours");
    assert_eq!(
        press(&mut s, middle(sheet.cells[1].1), &config),
        up("second")
    );
    for i in [5, 12, 33] {
        let sheet = opened(&mut s, &config);
        let Paint::Own(c) = sheet.cells[i].0 else {
            panic!("cell {i} follows the scheme");
        };
        let hex = color_text(c);
        assert_eq!(press(&mut s, middle(sheet.cells[i].1), &config), up(&hex));
    }
}

/// Yours holds the user's own colours, in their order, at the sheet's end,
/// and the sheet draws a dot of each; without any, its title and its +
/// stay.
#[test]
fn yours_shows_the_palette_s_colours_in_order() {
    let palette = [0x112233, 0x445566, 0x778899].map(|c| Rgba::from_hex(c, 1.0));
    let config = config_with(Paint::Scheme, &palette);
    let mut s = Settings::default();
    let sheet = opened(&mut s, &config);
    assert_eq!(sheet.yours, 34..37);
    let yours: Vec<Paint> = sheet.cells[sheet.yours.clone()]
        .iter()
        .map(|c| c.0)
        .collect();
    assert_eq!(yours, palette.map(Paint::Own));
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let dots: Vec<Rgba> = (scene.shapes.iter())
        .map(|shape| shape.color())
        .filter(|c| palette.contains(c))
        .collect();
    assert_eq!(dots, palette);
    let empty = config_with(Paint::Scheme, &[]);
    let mut s = Settings::default();
    let sheet = opened(&mut s, &empty);
    assert!(sheet.yours.is_empty());
    let (title, _, line) = *sheet.titles.last().unwrap();
    assert_eq!(title, "Yours");
    let [a, b] = sheet.plus;
    assert_eq!((a.y + b.y) / 2.0, line.y, "the + on its title's line");
}

/// What the sheet offers besides the scheme's colours comes from the
/// scheme it is drawn in: each colour made stronger keeps its lightness,
/// further from grey, and the hues take the accent's lightness.
#[test]
fn the_stronger_and_the_hues_follow_the_scheme() {
    let config = config_with(Paint::Scheme, &[]);
    let builtin = Theme::builtin();
    let pale = Theme {
        primary: Rgba::from_hex(0x9998b3, 1.0),
        secondary: Rgba::from_hex(0x8f8e9e, 1.0),
        ..builtin.clone()
    };
    let mut sheets = Vec::new();
    for theme in [builtin, pale] {
        let mut s = Settings {
            theme: Some(theme.clone()),
            ..Settings::default()
        };
        let sheet = opened(&mut s, &config);
        let colour = |i: usize| sheet.cells[i].0.resolve(&theme, theme.on_surface);
        for (i, role) in [theme.primary, theme.secondary].into_iter().enumerate() {
            let (light, chroma) = lightness_and_chroma(role);
            let (strong_light, strong_chroma) = lightness_and_chroma(colour(5 + i));
            assert!((strong_light - light).abs() < 0.01, "{role:?}");
            assert!(strong_chroma > chroma, "{role:?}");
        }
        let (accent, _) = lightness_and_chroma(theme.primary);
        let (hue, _) = lightness_and_chroma(colour(10));
        assert!((hue - accent.clamp(0.35, 0.75)).abs() < 0.01, "{accent}");
        let (deeper, _) = lightness_and_chroma(colour(22));
        assert!((deeper - (accent.clamp(0.35, 0.75) - 0.14)).abs() < 0.01);
        sheets.push((5..34).map(colour).collect::<Vec<_>>());
    }
    assert_ne!(sheets[0], sheets[1]);
}

/// The + opens the picker under Yours, at the colour the row has now,
/// whether its own or the scheme's, and closes it again.
#[test]
fn the_plus_opens_the_picker_at_the_row_s_colour() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let closed = opened(&mut s, &config);
    assert!(closed.picker.is_none());
    assert_eq!(
        press(&mut s, middle(closed.plus), &config),
        Response::Redraw
    );
    assert_eq!(s.mixing, Some(Hsv::of(lilac())));
    let open = laid(&s);
    assert!(open.picker.is_some());
    assert!(open.height > closed.height, "the sheet grows to hold it");
    assert_eq!(press(&mut s, middle(open.plus), &config), Response::Redraw);
    assert_eq!(s.mixing, None);
    let bad = config_with(Paint::Role(Role::Bad), &[]);
    let mut s = Settings::default();
    mixing(&mut s, &bad);
    assert_eq!(s.mixing, Some(Hsv::of(Theme::builtin().bad)));
}

/// The square held follows the pointer, past its edges as far as its ends,
/// and sets the row's colour where it is let go; no slider under it moves.
#[test]
fn the_square_held_and_moved_sets_the_colour_let_go() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let sheet = mixing(&mut s, &config);
    let picker = sheet.picker.unwrap();
    assert_eq!(
        press(&mut s, middle(picker.square), &config),
        Response::Redraw
    );
    assert!(s.holding());
    assert!(s.held.is_none(), "no slider");
    let hsv = s.mixing.unwrap();
    assert!((hsv.s - 0.5).abs() < 0.01 && (hsv.v - 0.5).abs() < 0.01);
    assert_eq!(hsv.h, Hsv::of(lilac()).h, "the hue kept");
    // Past the square's top right corner.
    let [p0, _] = card();
    let past = (
        p0.x + picker.square[1].x + 40.0,
        p0.y + picker.square[0].y - 40.0,
    );
    assert!(s.drag(past, card()));
    assert!(!s.drag(past, card()), "no change, no frame");
    let full = Hsv {
        s: 1.0,
        v: 1.0,
        ..hsv
    };
    assert_eq!(s.mixing, Some(full));
    assert_eq!(s.release(&config), up(&color_text(full.rgba())));
    assert!(!s.holding());
    assert_eq!(s.painting, Some(ROW), "the sheet stays open");
}

/// The strip turns the colour's hue, from red at its top round to red at
/// its bottom, keeping its saturation and brightness.
#[test]
fn the_strip_turns_the_hue() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let picker = mixing(&mut s, &config).picker.unwrap();
    let before = s.mixing.unwrap();
    assert_eq!(
        press(&mut s, middle(picker.strip), &config),
        Response::Redraw
    );
    assert_eq!(s.held_mix, Some(Mix::Strip));
    let turned = s.mixing.unwrap();
    assert!((turned.h - 180.0).abs() < 0.5, "{turned:?}");
    assert_eq!((turned.s, turned.v), (before.s, before.v));
    let [p0, _] = card();
    let below = (p0.x + picker.strip[0].x, p0.y + picker.strip[1].y + 40.0);
    s.drag(below, card());
    assert_eq!(s.mixing.map(|m| m.h), Some(360.0), "red again");
    let red = Hsv { h: 0.0, ..before }.rgba();
    assert_eq!(s.release(&config), up(&color_text(red)));
}

/// Keep among yours adds the picker's colour to the user's own, and once
/// it is one of them, the same button takes it out.
#[test]
fn keep_adds_the_colour_to_yours_and_again_takes_it_out() {
    let mut config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let keep = mixing(&mut s, &config).picker.unwrap().keep;
    let [top, _] = s.sheet(size());
    let palette = |colours: &[&str]| {
        let list = colours.iter().map(|c| (*c).to_owned()).collect();
        Response::Change(vec![("theme.palette", Value::List(list))])
    };
    assert_eq!(press(&mut s, middle(keep), &config), palette(&["#b39ddb"]));
    config.theme.palette = vec![lilac()];
    s.take(&config);
    // Lower in the sheet, under a line of yours now. The sheet hangs above
    // the row near the page's end, and grows up rather than down there.
    let lower = laid(&s).picker.unwrap().keep;
    let [grown, _] = s.sheet(size());
    assert!(lower[0].y - grown.y > keep[0].y - top.y);
    assert_eq!(press(&mut s, middle(lower), &config), palette(&[]));
}

/// One of the user's own colours pressed while the picker is open sets the
/// row's colour and goes into the picker, and the sheet stays open, so that
/// it can be taken out.
#[test]
fn one_of_yours_pressed_while_mixing_loads_it() {
    let palette = [0x112233, 0x445566].map(|c| Rgba::from_hex(c, 1.0));
    let config = config_with(Paint::Own(lilac()), &palette);
    let mut s = Settings::default();
    let sheet = mixing(&mut s, &config);
    let second = sheet.cells[sheet.yours.start + 1].1;
    assert_eq!(press(&mut s, middle(second), &config), up("#445566"));
    assert_eq!(s.mixing, Some(Hsv::of(palette[1])));
    assert_eq!(s.painting, Some(ROW));
}

/// Yours keeps at most twelve: once as many are kept, another isn't, while
/// one of them can still be taken out.
#[test]
fn yours_keeps_at_most_12() {
    let palette: Vec<Rgba> = (0..PALETTE as u32)
        .map(|i| Rgba::from_hex(0x101010 * (i + 1), 1.0))
        .collect();
    let config = config_with(Paint::Own(lilac()), &palette);
    let mut s = Settings::default();
    let sheet = mixing(&mut s, &config);
    let keep = sheet.picker.unwrap().keep;
    assert_eq!(press(&mut s, middle(keep), &config), Response::Nothing);
    press(&mut s, middle(sheet.cells[sheet.yours.start].1), &config);
    let Response::Change(changes) = press(&mut s, middle(keep), &config) else {
        panic!("not taken out");
    };
    let [(path, Value::List(yours))] = &changes[..] else {
        panic!("{changes:?}");
    };
    assert_eq!((*path, yours.len()), ("theme.palette", PALETTE - 1));
    assert!(!yours.contains(&color_text(palette[0])));
}

// ── The hex ──────────────────────────────────────────────────────────────────

/// The hex starts from the picker's colour. Typed into, it takes another
/// press in it as a move of the caret, and Enter sets the row's colour and
/// moves the picker to it, with the sheet still open.
#[test]
fn a_hex_typed_in_the_sheet_sets_the_colour_at_enter() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let field = mixing(&mut s, &config).picker.unwrap().field;
    assert_eq!(press(&mut s, middle(field), &config), Response::Redraw);
    let text = |s: &Settings| s.editing.as_ref().unwrap().typing.text();
    assert_eq!(text(&s), "#b39ddb");
    for _ in 0..6 {
        s.key(Key::Backspace);
    }
    typed(&mut s, "336699");
    assert_eq!(press(&mut s, middle(field), &config), Response::Redraw);
    assert_eq!(text(&s), "#336699", "still typed into");
    assert_eq!(s.key(Key::Enter), Some(up("#336699")));
    assert!(!s.editing());
    assert_eq!(s.mixing, Some(Hsv::of(Rgba::from_hex(0x336699, 1.0))));
    assert_eq!(s.painting, Some(ROW));
}

/// Text that is no colour stays at Enter, and what is wrong with it shows
/// under the field in the accent.
#[test]
fn a_hex_that_is_no_colour_says_so_under_the_field() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let field = mixing(&mut s, &config).picker.unwrap().field;
    press(&mut s, middle(field), &config);
    typed(&mut s, "zz");
    // On the card, which `drawn_on` draws from the monitor's corner.
    let said = |s: &mut Settings| {
        let [a, b] = laid(s).picker.unwrap().field;
        let (scene, _) = drawn_on(s, &config, &none(), IconSet::Tonish);
        let accent = Theme::builtin().primary;
        (scene.shapes.iter())
            .filter(|t| t.coverage().is_some() && t.color() == accent)
            .any(|t| {
                let [c, _] = t.bounds();
                c.y > b.y && c.y < b.y + 30.0 && c.x >= a.x - 1.0
            })
    };
    assert!(!said(&mut s), "not before Enter");
    assert_eq!(s.key(Key::Enter), Some(Response::Redraw));
    let wrong = s.editing.as_ref().unwrap().wrong.clone();
    assert_eq!(wrong.as_deref(), Some("a colour is #rrggbb, or #rrggbbaa"));
    assert!(said(&mut s));
}

/// Escape drops what was typed and leaves the colour and the picker as
/// they were, open.
#[test]
fn escape_drops_the_hex_typed() {
    let config = config_with(Paint::Own(lilac()), &[]);
    let mut s = Settings::default();
    let field = mixing(&mut s, &config).picker.unwrap().field;
    press(&mut s, middle(field), &config);
    typed(&mut s, "00");
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.editing());
    assert_eq!(s.mixing, Some(Hsv::of(lilac())));
    assert_eq!(s.painting, Some(ROW));
}

// ── The badges ───────────────────────────────────────────────────────────────

/// Each badge's row, by its path's last word, and its badge.
const BADGES: [(&str, Kind); 12] = [
    ("vpn", Kind::Vpn),
    ("tailnet", Kind::Tailnet),
    ("device", Kind::Device),
    ("news", Kind::News),
    ("unseen", Kind::Unseen),
    ("power_under", Kind::PowerUnder),
    ("power_over", Kind::PowerOver),
    ("awake", Kind::Awake),
    ("battery_charging", Kind::BatteryCharging),
    ("battery_low", Kind::BatteryLow),
    ("battery_full", Kind::BatteryFull),
    ("battery_held", Kind::BatteryHeld),
];

fn badge_row(name: &str) -> &'static Row {
    row(&format!("icons.badge_colors.{name}"))
}

/// On the Badges tab, each badge's colour, each row its own badge's, which
/// the button opens the sheet of colours for.
#[test]
fn the_badge_colour_rows_set_their_colours() {
    let shipped = Config::default();
    let mut config = shipped.clone();
    let own = |i: u8| Rgba::from_rgb(i * 20, 40, 50, 1.0);
    let mut s = Settings::default();
    for (i, (name, kind)) in (1..).zip(BADGES) {
        let r = badge_row(name);
        assert_eq!(place(r.path), place("icons.badge_corner"), "{name}");
        assert!(
            matches!(r.control, Control::Badge(k) if k == kind),
            "{name}"
        );
        let p = show(&mut s, r.path);
        assert_eq!(
            press(&mut s, middle(picker_rect(&p)), &shipped),
            Response::Redraw
        );
        assert_eq!(s.painting, Some(r.path), "{name}");
        s.close_paints();
        let hex = color_text(own(i));
        (r.set)(&mut config, &Value::Text(hex.clone()));
        assert_eq!((r.get)(&config), Value::Text(hex.clone()), "{name}");
        (r.set)(&mut config, &Value::Text("lilac".into()));
        assert_eq!((r.get)(&config), Value::Text(hex), "{name}: left as it was");
    }
    let c = config.icons.badge_colors;
    let set = [
        c.vpn,
        c.tailnet,
        c.device,
        c.news,
        c.unseen,
        c.power_under,
        c.power_over,
        c.awake,
        c.battery_charging,
        c.battery_low,
        c.battery_full,
        c.battery_held,
    ];
    let want: Vec<Paint> = (1..=12).map(|i| Paint::Own(own(i))).collect();
    assert_eq!(set.to_vec(), want);
}

/// The settings drawn as large as the monitor over `config`, with the
/// pen's icons as `set` leaves the shipped ones, as the bar has them, and
/// every icon they drew.
fn drawn_with_icons(
    s: &mut Settings,
    config: &Config,
    set: impl FnOnce(&mut Symbols),
) -> (Scene, Vec<Drawn>) {
    let mut scene = Scene::new();
    let ((), icons) = with_pen(|pen| {
        set(&mut pen.icons);
        drawn(|| {
            let now = std::time::Instant::now();
            s.draw(
                &mut scene,
                window(SCREEN),
                1.0,
                config,
                SCREEN,
                &none(),
                pen,
                now,
            );
        })
    });
    (scene, icons)
}

/// In the tile before its label, each badge's icon, and on it the badge
/// in the row's colour, where and as the bar draws it: on the icons'
/// corner, in their style, which the window's pen has as the bar's has.
#[test]
fn a_badge_s_row_draws_its_badge_on_its_icon_in_its_colour_and_look() {
    let icons_of = [
        Symbol::Wifi(3),
        Symbol::Wifi(3),
        Symbol::Bluetooth,
        Symbol::Package,
        Symbol::Bell,
        Symbol::Gpu,
        Symbol::Gpu,
        Symbol::Power,
        Symbol::Battery,
        Symbol::Battery,
        Symbol::Battery,
        Symbol::Battery,
    ];
    let surface = Theme::builtin().surface;
    for (style, corner) in [
        (BadgeStyle::Filled, BadgeCorner::BottomRight),
        (BadgeStyle::Symbol, BadgeCorner::TopLeft),
    ] {
        for ((name, _), icon) in BADGES.into_iter().zip(icons_of) {
            let r = badge_row(name);
            let mut config = Config::default();
            (r.set)(&mut config, &Value::Text(color_text(lilac())));
            let mut s = Settings::default();
            let p = show_with(&mut s, size(), r.path, &config);
            let ((scene, drawn), glyphs) = badge::drawn(|| {
                drawn_with_icons(&mut s, &config, |icons| {
                    (icons.badge_style, icons.badge_corner) = (style, corner);
                })
            });
            let of = format!("{name} {style:?}");
            let [t0, t1] = tile_rect(&p);
            let middle = Point::new((t0.x + t1.x) / 2.0, (t0.y + t1.y) / 2.0);
            let on = (drawn.iter()).find(|d| d.symbol == icon && d.center == middle);
            let on = on.unwrap_or_else(|| panic!("{of}: no {icon:?} in {drawn:?}"));
            let at = icon_badge::corner(on.center, on.side, corner);
            // A device's kind is the set's symbol, on the corner itself, and
            // every other mark tonish's glyph, seated on it with its disc.
            let symbol = (drawn.iter()).find(|d| d.symbol != icon && d.center == at);
            let glyph = (glyphs.iter()).find(|g| g.center == badge::seat(at, g.side, 1.0));
            assert_eq!(symbol.is_some(), name == "device", "{of}");
            let held = match name {
                "battery_held" | "vpn" => badge::glyph(Symbol::Shield),
                "battery_low" => Some(badge::BANG),
                _ => glyph.map(|g| g.glyph),
            };
            assert_eq!(glyph.map(|g| g.glyph), held, "{of}: as its widget wears it");
            let at = glyph.map_or(at, |g| g.center);
            let centred = |[a, b]: [Point; 2]| {
                ((a.x + b.x) / 2.0 - at.x).abs() < 1e-3 && ((a.y + b.y) / 2.0 - at.y).abs() < 1e-3
            };
            let mark = symbol.map(|d| d.color).or(glyph.map(|g| g.color));
            match (style, mark) {
                (BadgeStyle::Filled, Some(mark)) => assert_eq!(mark, surface, "{of}"),
                (BadgeStyle::Symbol, Some(mark)) => assert_eq!(mark, lilac(), "{of}"),
                // A dot or the count: a disc, or the count's digits, in the
                // colour.
                (_, None) => {
                    let holds =
                        |[a, b]: [Point; 2]| a.x < at.x && at.x < b.x && a.y < at.y && at.y < b.y;
                    let lit =
                        (scene.shapes.iter()).any(|s| s.color() == lilac() && holds(s.bounds()));
                    assert!(lit, "{of}");
                }
                (_, Some(_)) => unreachable!(),
            }
            if style == BadgeStyle::Filled {
                let disc = (scene.shapes.iter()).find(|s| s.color() == lilac());
                assert!(centred(disc.expect("a disc").bounds()), "{of}: its disc");
            }
        }
    }
}

/// tonish's, where it is the badge's shipped colour, set or never changed;
/// one of the scheme's by its role, the badge's own at "scheme"; yours,
/// where it is one of the palette's; and any other by its hex. Beside a
/// swatch of the colour.
#[test]
fn the_badge_s_button_names_its_colour() {
    let shipped = config_with(Paint::Scheme, &[lilac()]);
    let tonish = paint_text(shipped.icons.badge_colors.vpn);
    let good = Theme::builtin().good;
    let words = [
        (tonish.as_str(), "tonish's"),
        ("scheme", "Good, the scheme's"),
        ("bad", "Bad, the scheme's"),
        ("#b39ddb", "Yours"),
        ("#336699", "#336699"),
    ];
    let r = badge_row("vpn");
    for (value, named) in words {
        let mut config = shipped.clone();
        (r.set)(&mut config, &Value::Text(value.into()));
        let mut s = Settings::default();
        let p = show_with(&mut s, size(), r.path, &config);
        let (scene, _) = drawn_with_icons(&mut s, &config, |_| {});
        let button = picker_rect(&p);
        let said = written(&scene, named, m().small()).unwrap_or_default();
        assert!(said.iter().any(|&b| inside(b, button)), "{value}: {named}");
        let color = match parse_paint(value).unwrap() {
            Paint::Scheme => good,
            paint => paint.resolve(&Theme::builtin(), good),
        };
        let swatch =
            (scene.shapes.iter()).any(|s| s.color() == color && inside(s.bounds(), button));
        assert!(swatch, "{value}: its swatch");
    }
}

/// The line's Track follows the scheme by its surface, the terminal's tile
/// by its raised background, and the line's mark at 100 % by white, which
/// no paint setting names, as their first swatch shows.
#[test]
fn the_scheme_swatch_is_the_track_s_surface_the_tile_s_raised_and_the_mark_s_white() {
    let theme = Theme::builtin();
    let white = Rgba::from_rgb(255, 255, 255, 1.0);
    for (path, color) in [
        ("sound.line_track_color", theme.surface),
        ("updates.terminal.background", theme.raised),
        ("sound.line_mark_color", white),
    ] {
        let config = Config::default();
        let mut s = Settings::default();
        let p = show_with(&mut s, size(), path, &config);
        let (scene, _) = drawn_with_icons(&mut s, &config, |_| {});
        let (swatch, _) = paint_rects(&p);
        let shown = (scene.shapes.iter()).any(|s| s.color() == color && inside(s.bounds(), swatch));
        assert!(shown, "{path}: {color:?}");
    }
}

/// Short of its chevron, cut with an ellipsis where the button can't hold
/// them, as it can't hold "Second, the scheme's" in a monospace font.
#[test]
fn the_badge_s_button_cuts_its_words_short_of_its_chevron() {
    let mut config = Config::default();
    config.font.family = "monospace".into();
    let r = badge_row("vpn");
    (r.set)(&mut config, &Value::Text("second".into()));
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), r.path, &config);
    let mut scene = Scene::new();
    with_pen(|pen| {
        pen.fonts.choose(&config.font);
        let now = std::time::Instant::now();
        s.draw(
            &mut scene,
            window(SCREEN),
            1.0,
            &config,
            SCREEN,
            &none(),
            pen,
            now,
        );
    });
    let button @ [_, b1] = picker_rect(&p);
    let words: Vec<[Point; 2]> = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some() && inside(s.bounds(), button))
        .map(|s| s.bounds())
        .collect();
    assert_eq!(words.len(), 1, "{words:?}");
    let end = words[0][1].x;
    assert!(end <= b1.x - 24.0, "{end} past {}", b1.x - 24.0);
}

/// Its first section is tonish's colour for the badge, which a press sets
/// as its hex, so that a badge set otherwise can go back to it.
#[test]
fn the_sheet_of_a_badge_s_row_offers_tonish_s_colour_first_and_a_press_sets_it() {
    for (name, kind) in BADGES {
        let r = badge_row(name);
        let shipped = Config::default();
        let tonish = icon_badge::paint(&shipped.icons.badge_colors, kind);
        let mut config = shipped.clone();
        (r.set)(&mut config, &Value::Text("text".into()));
        let mut s = Settings::default();
        let p = show_with(&mut s, size(), r.path, &config);
        assert_eq!(
            press(&mut s, middle(picker_rect(&p)), &config),
            Response::Redraw
        );
        let sheet = laid(&s);
        let titles: Vec<&str> = sheet.titles.iter().map(|t| t.0).collect();
        let want = [
            "tonish's",
            "Scheme",
            "Stronger",
            "At the accent's lightness",
            "Yours",
        ];
        assert_eq!(titles, want, "{name}");
        assert_eq!(sheet.cells[0].0, tonish, "{name}");
        assert_eq!(
            sheet.cells[1].0,
            Paint::Role(Role::Accent),
            "{name}: the scheme's next"
        );
        let set = Response::Change(vec![(r.path, Value::Text(paint_text(tonish)))]);
        assert_eq!(
            press(&mut s, middle(sheet.cells[0].1), &config),
            set,
            "{name}"
        );
        assert_eq!(s.painting, None);
    }
}

/// The terminal's Background and the line's Track colour what lies
/// behind, and their sheets offer the scheme's backgrounds after its
/// colours, as the command line offers their words; a text's and a
/// badge's offer neither, since a colour set to the bar's own would not
/// show on it, though the command line still reads the words there.
#[test]
fn only_a_background_s_sheet_offers_the_scheme_s_backgrounds() {
    let config = Config::default();
    let backgrounds = [Role::Surface, Role::Raised, Role::Shadow, Role::Outline].map(Paint::Role);
    let words = backgrounds.map(paint_text);
    let offers = offer(&config, &none());
    for (path, offered) in [
        ("updates.terminal.background", true),
        ("sound.line_track_color", true),
        ("updates.terminal.color", false),
        ("icons.badge_colors.vpn", false),
    ] {
        let mut s = Settings::default();
        let p = show_with(&mut s, size(), path, &config);
        let button = match p.row.control {
            Control::Badge(_) => picker_rect(&p),
            _ => paint_rects(&p).1,
        };
        assert_eq!(press(&mut s, middle(button), &config), Response::Redraw);
        let sheet = laid(&s);
        let titles: Vec<&str> = sheet.titles.iter().map(|t| t.0).collect();
        let scheme = titles.iter().position(|t| *t == "Scheme").unwrap();
        let after = titles.get(scheme + 1).copied();
        assert_eq!(after == Some("Backgrounds"), offered, "{path}: {titles:?}");
        let cells: Vec<Paint> = (sheet.cells.iter())
            .map(|c| c.0)
            .filter(|p| backgrounds.contains(p))
            .collect();
        assert_eq!(
            cells,
            if offered {
                backgrounds.to_vec()
            } else {
                vec![]
            },
            "{path}"
        );
        if offered {
            let raised = sheet.cells.iter().find(|c| c.0 == backgrounds[1]).unwrap();
            let set = Response::Change(vec![(path, Value::Text("raised".into()))]);
            assert_eq!(press(&mut s, middle(raised.1), &config), set, "{path}");
        }
        let o = offers.iter().find(|o| o.path == path).unwrap();
        let typed: Vec<String> = o.values("").into_iter().map(|e| e.text).collect();
        let named = words.iter().filter(|w| typed.contains(w)).count();
        assert_eq!(named, if offered { 4 } else { 0 }, "{path}: {typed:?}");
        assert_eq!(o.read("raised"), Ok(Value::Text("raised".into())), "{path}");
    }
}

/// Under Lines, below Border: the scheme's colour it offers first is the
/// outline, the line's colour while it has none of its own, and it reads
/// and writes `border_color` as the settings file has it.
#[test]
fn the_border_s_colour_row_sets_its_colour_and_offers_the_outline_first() {
    let r = row("border_color");
    assert!(matches!(r.control, Control::Paint("outline")));
    let t = Theme::builtin();
    assert_eq!(
        super::super::paints::scheme_colour(&t, "outline"),
        t.outline
    );
    let mut config = Config::default();
    for (text, paint) in [
        ("accent", Paint::Role(Role::Accent)),
        ("#ffc40b", Paint::Own(Rgba::from_hex(0xffc40b, 1.0))),
        ("gold", Paint::Own(Rgba::from_hex(0xffc40b, 1.0))),
        ("scheme", Paint::Scheme),
    ] {
        (r.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.border_color, paint, "{text}");
        assert_eq!((r.get)(&config), Value::Text(paint_text(paint)));
    }
}
