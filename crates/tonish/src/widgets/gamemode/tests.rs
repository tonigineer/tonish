//! The gamepad on the bar and its hover, as the game mode is off, on, or
//! on for a game. Its clicks are the shell's, and tested there.

use jiff::Zoned;
use renderer::{Point, Scene};

use super::*;
use crate::config::Config;
use crate::gamemode::{self, By};
use crate::icons::symbols::{Drawn, drawn};
use crate::panel::Orientation;
use crate::testing::with_pen;

/// On a bar along the top at the shipped size.
fn widget() -> Gamemode {
    let config = Config::default();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    Gamemode::new(&Symbols::from_config(&config), config.font.size, fit)
}

/// What it draws on the bar, and the icons among it.
fn on_bar() -> (Scene, Vec<Drawn>) {
    let mut scene = Scene::new();
    let ((), icons) = drawn(|| {
        with_pen(|pen| widget().draw(&mut scene, Point::new(200.0, 20.0), pen));
    });
    (scene, icons)
}

/// GameMode runs `count` games, as the thread that follows it tells, and
/// the shell turns the game mode as they want.
fn games(count: i32) {
    gamemode::games(Some(count), vec!["Cyberpunk2077".into(); count as usize]);
    if let Some(on) = gamemode::wanted() {
        gamemode::set(on, By::Games);
    }
}

/// With a dot in the second colour on its corner while a game is what keeps
/// it on.
#[test]
fn the_symbol_is_faint_while_off_and_in_the_accent_while_on() {
    gamemode::configure(&Config::default().gamemode);
    let (rest, accent, second) = with_pen(|pen| {
        let t = pen.theme;
        (pen.icons.rest(t), t.primary, t.secondary)
    });
    let dots = |scene: &Scene| {
        (scene.shapes.iter())
            .filter(|s| s.color() == second)
            .count()
    };
    let (scene, icons) = on_bar();
    assert_eq!(icons.len(), 1);
    assert_eq!(
        (icons[0].symbol, icons[0].color),
        (Symbol::Gamepad, rest.faded(0.5))
    );
    assert_eq!(dots(&scene), 0);
    gamemode::set(true, By::User);
    let (scene, icons) = on_bar();
    assert_eq!(icons[0].color, accent);
    assert_eq!(dots(&scene), 0, "the user's");
    gamemode::set(false, By::User);
    games(1);
    let (scene, icons) = on_bar();
    assert_eq!(icons[0].color, accent);
    assert_eq!(dots(&scene), 1, "a game's");
}

#[test]
fn the_hover_names_the_game_that_keeps_it_on() {
    gamemode::configure(&Config::default().gamemode);
    let figures = || {
        let hover = widget().hover(&Zoned::now()).unwrap();
        let owned = hover.figures().into_iter();
        owned
            .map(|(l, v)| (l.to_owned(), v.to_owned()))
            .collect::<Vec<_>>()
    };
    let lead = |on: &str| ("Game mode".to_owned(), on.to_owned());
    assert_eq!(figures(), [lead("off")]);
    assert_eq!(widget().show(&Zoned::now()), "off");
    gamemode::set(true, By::User);
    games(1);
    assert_eq!(figures(), [lead("on")], "the user's, the game among it");
    gamemode::set(false, By::User);
    games(0);
    games(1);
    let game = ("For GameMode".to_owned(), "Cyberpunk2077".to_owned());
    assert_eq!(figures(), [lead("on"), game]);
    assert_eq!(widget().show(&Zoned::now()), "on");
}
