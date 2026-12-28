//! The overrides' rows under Colours › Scheme: those of the side the mode
//! shows, only the colours set, with Add override under them and its
//! sheet of the colours left, and the paint row each override is.

use renderer::Rgba;

use super::super::overrides::add_rect;
use super::super::paints::paint_rects;
use super::*;
use crate::config::{Mode, Paint, Role};
use crate::theme::{Theme, schemes};

const DARK_SURFACE: &str = "theme.overrides.dark.surface";
const LIGHT_SURFACE: &str = "theme.overrides.light.surface";
const ADD_DARK: &str = "theme.overrides.dark.~add";
const ADD_LIGHT: &str = "theme.overrides.light.~add";

/// The shipped settings in `mode`, with each of `set`'s rows set to its
/// text, as the window sets them.
fn with(mode: Mode, set: &[(&str, &str)]) -> Config {
    let mut config = Config::default();
    config.theme.mode = mode;
    for &(path, text) in set {
        (row(path).set)(&mut config, &Value::Text(text.into()));
    }
    config
}

/// The overrides' groups on the page, each by its title with its rows.
fn overrides_shown(s: &Settings) -> Vec<(String, Vec<&'static str>)> {
    (s.shown().into_iter())
        .flat_map(|s| s.groups)
        .filter(|g| g.title.ends_with("Overrides"))
        .map(|g| (g.title, g.rows.iter().map(|r| r.path).collect()))
        .collect()
}

/// The page of Colours with `config`.
fn colours(config: &Config) -> Settings {
    let (area, part) = place(DARK_SURFACE);
    showing(area, part, config)
}

/// Add override of side `light` pressed, which opens its sheet.
fn add(s: &mut Settings, light: bool, config: &Config) {
    let path = if light { ADD_LIGHT } else { ADD_DARK };
    let p = show_with(s, size(), path, config);
    let pressed = press(s, middle(add_rect(&p)), config);
    assert_eq!(pressed, Response::Redraw);
    assert_eq!(s.overriding, Some(light));
}

/// Whether `scene` has a shape in `color` inside `r`.
fn in_colour(scene: &Scene, color: Rgba, r: [Point; 2]) -> bool {
    (scene.shapes.iter()).any(|s| s.color() == color && inside(s.bounds(), r))
}

#[test]
fn only_the_overrides_set_show_for_the_side_the_mode_shows() {
    let set = [
        (DARK_SURFACE, "#000000"),
        ("theme.overrides.light.accent", "second"),
    ];
    let dark = ("Dark Overrides".to_owned(), vec![DARK_SURFACE, ADD_DARK]);
    let light = (
        "Light Overrides".to_owned(),
        vec!["theme.overrides.light.accent", ADD_LIGHT],
    );
    for (mode, want) in [
        (Mode::Dark, vec![dark.clone()]),
        (Mode::Light, vec![light.clone()]),
        (Mode::Auto, vec![dark, light]),
    ] {
        let s = colours(&with(mode, &set));
        assert_eq!(overrides_shown(&s), want, "{mode:?}");
    }
    // Nothing set: Add override alone.
    let s = colours(&with(Mode::Dark, &[]));
    let alone = ("Dark Overrides".to_owned(), vec![ADD_DARK]);
    assert_eq!(overrides_shown(&s), [alone]);
}

#[test]
fn add_override_goes_once_its_side_overrides_every_colour() {
    let paths: Vec<&str> = (rows())
        .filter(|r| matches!(r.control, Control::Override { light: false, .. }))
        .map(|r| r.path)
        .collect();
    assert_eq!(paths.len(), Role::ALL.len());
    let set: Vec<(&str, &str)> = paths.iter().map(|&p| (p, "#000000")).collect();
    let s = colours(&with(Mode::Dark, &set));
    assert_eq!(
        overrides_shown(&s),
        [("Dark Overrides".to_owned(), paths.clone())]
    );
    let s = colours(&with(Mode::Dark, &set[1..]));
    let shown = &overrides_shown(&s)[0].1;
    assert_eq!(shown.last(), Some(&ADD_DARK), "{shown:?}");
}

/// In the order the rows have them, each a dot in the colour the scheme
/// has for it on that side, rather than the window's own, under a title
/// that names the scheme and the side.
#[test]
fn add_override_offers_the_colours_not_overridden_in_the_scheme_s_own() {
    let mut config = with(Mode::Dark, &[(DARK_SURFACE, "#000000")]);
    config.theme.scheme = "Nord".into();
    let mut s = Settings::default();
    add(&mut s, false, &config);
    let offered = s.laid_overriding(false, s.sheet(size()));
    let roles: Vec<Role> = offered.cells.iter().map(|c| c.0).collect();
    let left: Vec<Role> = (Role::ALL.into_iter())
        .filter(|&r| r != Role::Surface)
        .collect();
    assert_eq!(roles, left);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let nord = schemes::named("Nord").dark.theme;
    let window = Theme::builtin();
    for (role, r) in offered.cells {
        let own = role.of(&nord);
        assert_ne!(own, role.of(&window), "{role:?}");
        assert!(in_colour(&scene, own, r), "{role:?}");
    }
    assert!(written(&scene, "Nord's dark colours", m().small()).is_some());
}

/// The row shows while its sheet of colours is open, hanging from it, and
/// goes once that closes with nothing picked.
#[test]
fn a_colour_picked_opens_the_sheet_of_colours_on_its_row() {
    let config = with(Mode::Dark, &[]);
    let mut s = Settings::default();
    add(&mut s, false, &config);
    let offered = s.laid_overriding(false, s.sheet(size()));
    let (_, surface) = *(offered.cells.iter())
        .find(|c| c.0 == Role::Surface)
        .unwrap();
    assert_eq!(press(&mut s, middle(surface), &config), Response::Redraw);
    assert_eq!((s.overriding, s.painting), (None, Some(DARK_SURFACE)));
    // As the next draw takes the settings.
    s.take(&config);
    let p = s.placed(size(), DARK_SURFACE).expect("shown while painted");
    let ([b0, b1], [s0, s1]) = (picker_rect(&p), s.sheet(size()));
    assert!(s0.y == b1.y + SHEET_GAP || s1.y == b0.y - SHEET_GAP);
    assert_eq!(s1.x, b1.x);
    // Left of the sheet and above it, on the page.
    let beside = middle(rect(s0.x - 60.0, s0.y - 60.0, s0.x - 20.0, s0.y - 20.0));
    assert_eq!(press(&mut s, beside, &config), Response::Redraw);
    assert_eq!(s.painting, None);
    s.take(&config);
    assert!(s.placed(size(), DARK_SURFACE).is_none());
}

/// The scheme's own of the side, not the override, which the button
/// shows, nor the window's colour, which holds the overrides of the side
/// the desktop shows.
#[test]
fn an_override_s_swatch_is_the_scheme_s_own_colour_of_its_side() {
    let (black, white) = (Rgba::from_hex(0x000000, 1.0), Rgba::from_hex(0xffffff, 1.0));
    let mut config = with(
        Mode::Auto,
        &[(DARK_SURFACE, "#000000"), (LIGHT_SURFACE, "#ffffff")],
    );
    config.theme.scheme = "Nord".into();
    let nord = schemes::named("Nord");
    for (path, light, over) in [(DARK_SURFACE, false, black), (LIGHT_SURFACE, true, white)] {
        let mut s = Settings::default();
        let p = show_with(&mut s, size(), path, &config);
        let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        let (swatch, button) = paint_rects(&p);
        let own = nord.side(light).theme.surface;
        assert_ne!(own, Theme::builtin().surface);
        assert!(in_colour(&scene, own, swatch), "{path}");
        assert!(in_colour(&scene, over, button), "{path}");
    }
}

#[test]
fn a_press_on_an_override_s_swatch_sets_it_back_to_the_scheme_and_its_row_goes() {
    let mut config = with(Mode::Dark, &[(DARK_SURFACE, "#000000")]);
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), DARK_SURFACE, &config);
    let (swatch, _) = paint_rects(&p);
    let set = Response::Change(vec![(DARK_SURFACE, Value::Text("scheme".into()))]);
    assert_eq!(press(&mut s, middle(swatch), &config), set);
    (row(DARK_SURFACE).set)(&mut config, &Value::Text("scheme".into()));
    assert_eq!(config.theme.overrides.dark.surface, Paint::Scheme);
    s.take(&config);
    assert!(s.placed(size(), DARK_SURFACE).is_none());
}

/// The sheet offers the colours of the override's side as the scheme has
/// them, the window's being the other side's, and a press sets that side
/// alone.
#[test]
fn a_colour_from_the_sheet_sets_the_override_of_its_side() {
    let mut config = with(
        Mode::Auto,
        &[(DARK_SURFACE, "#000000"), (LIGHT_SURFACE, "#ffffff")],
    );
    config.theme.scheme = "Nord".into();
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), LIGHT_SURFACE, &config);
    let (_, button) = paint_rects(&p);
    assert_eq!(press(&mut s, middle(button), &config), Response::Redraw);
    assert_eq!(s.painting, Some(LIGHT_SURFACE));
    let box_ = s.sheet(size());
    let sheet = s.laid_sheet(box_);
    let light = schemes::named("Nord").light.theme;
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    for role in [Role::Accent, Role::Surface, Role::Raised] {
        let (_, cell) = (sheet.cells.iter())
            .find(|c| c.0 == Paint::Role(role))
            .unwrap_or_else(|| panic!("no {role:?} in the sheet"));
        let dot = (scene.shapes.iter())
            .any(|shape| shape.color() == role.of(&light) && inside(shape.bounds(), *cell));
        assert!(dot, "{role:?} as Nord's light side has it");
    }
    let raised = (sheet.cells.iter())
        .find(|c| c.0 == Paint::Role(Role::Raised))
        .expect("a background's sheet offers the backgrounds");
    let set = Response::Change(vec![(LIGHT_SURFACE, Value::Text("raised".into()))]);
    assert_eq!(press(&mut s, middle(raised.1), &config), set);
    (row(LIGHT_SURFACE).set)(&mut config, &Value::Text("raised".into()));
    let overrides = config.theme.overrides;
    assert_eq!(overrides.light.surface, Paint::Role(Role::Raised));
    let black = Paint::Own(Rgba::from_hex(0x000000, 1.0));
    assert_eq!(overrides.dark.surface, black);
}
