//! A widget's own look: the colour, the scale, the font and the icons it
//! draws with, each the shell's until its settings give it one of its own.
//! Every widget's pen comes from here, on the bar, on its hover and on its
//! panel, so that a look reaches all three alike.
//!
//! The scale is the bar's alone: a panel twice as large as the others,
//! hanging from a widget twice as large, would look broken. The colour
//! stands in for the text's on the bar, and for the accent's on the hover
//! and the panel, where one colour for all would lose what tells the
//! figures from their labels.

use renderer::Rgba;

use super::{Fit, Pen};
use crate::config::{self, Config, Paint};
use crate::fonts::Fonts;
use crate::icons::symbols::Symbols;
use crate::theme::Theme;

/// What a widget draws with, worked out from the settings when a screen is
/// built and when a card is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    /// The shell's, in the widget's set and style.
    pub symbols: Symbols,
    /// What its icons, its text and its room on the bar are multiplied by.
    pub scale: f32,
    color: Paint,
    /// Its font and the shell's, where they differ. [`Fonts`] sets every
    /// text from then on in the family chosen last, so the widget's is
    /// chosen before it measures or draws, and the shell's again after, for
    /// the widgets after it.
    font: Option<(config::Font, config::Font)>,
    /// Whether its set or its style is its own.
    icons: bool,
}

impl Own {
    /// Widget `name`'s, as `config` has it: the shell's for a name with no
    /// look, as a spacer's.
    pub fn of(name: &str, config: &Config) -> Self {
        let mut own = Self {
            symbols: Symbols::from_config(config),
            scale: 1.0,
            color: Paint::Scheme,
            font: None,
            icons: false,
        };
        let Some(look) = config.look(name) else {
            return own;
        };
        own.scale = look.scale;
        own.color = look.color;
        let family = look.font.family.trim();
        let font = config::Font {
            family: if family.is_empty() {
                config.font.family.clone()
            } else {
                family.to_owned()
            },
            weight: match look.font.weight {
                0 => config.font.weight,
                w => w,
            },
            ..config.font.clone()
        };
        own.font = (font != config.font).then(|| (font, config.font.clone()));
        let s = &mut own.symbols;
        (s.set, s.style) = (
            look.icons.set.unwrap_or(s.set),
            look.icons.style.unwrap_or(s.style),
        );
        own.icons = (s.set, s.style) != (config.icons.set, config.icons.style);
        own
    }

    /// How the widget fits a bar that `fit` is the shell's for: drawn at
    /// its scale, within the bar's room, which [`Fit::scale`] keeps it to.
    pub fn fit(&self, fit: Fit) -> Fit {
        Fit {
            zoom: fit.zoom * self.scale,
            ..fit
        }
    }

    /// Runs `make` with the widget's font chosen, and the shell's again
    /// after, for a widget that measures its text as it is made.
    pub fn measure<R>(&self, fonts: &mut Fonts, make: impl FnOnce(&mut Fonts) -> R) -> R {
        if let Some((own, _)) = &self.font {
            fonts.choose(own);
        }
        let made = make(fonts);
        if let Some((_, shell)) = &self.font {
            fonts.choose(shell);
        }
        made
    }

    /// Its colour in the shell's theme `t`, where it has one of its own.
    fn color(&self, t: &Theme) -> Option<Rgba> {
        match self.color {
            Paint::Scheme => None,
            paint => Some(paint.resolve(t, t.on_surface)),
        }
    }

    /// Runs `draw` with the pen the widget draws with on the bar, from
    /// `pen`, the shell's: its colour in the text's place, and in the
    /// place of the icons' colour at rest.
    pub fn on_bar<R>(&self, pen: &mut Pen, draw: impl FnOnce(&mut Pen) -> R) -> R {
        let color = self.color(pen.theme);
        let theme = color.map(|c| Theme {
            on_surface: c,
            ..pen.theme.clone()
        });
        let icons = color.map(|c| Symbols {
            color: config::color_text(c),
            ..self.symbols.clone()
        });
        self.drawn(pen, theme, icons, draw)
    }

    /// As [`Own::on_bar`], on its hover and on its panel: its colour in the
    /// accent's place.
    pub fn on_card<R>(&self, pen: &mut Pen, draw: impl FnOnce(&mut Pen) -> R) -> R {
        let theme = self.color(pen.theme).map(|c| Theme {
            primary: c,
            ..pen.theme.clone()
        });
        self.drawn(pen, theme, None, draw)
    }

    /// Runs `draw` in `theme`, the shell's where `None`, with `icons`, the
    /// widget's set and style where `None`, and in the widget's font. With
    /// the shell's look throughout, it runs it with `pen` itself, which
    /// costs nothing.
    fn drawn<R>(
        &self,
        pen: &mut Pen,
        theme: Option<Theme>,
        icons: Option<Symbols>,
        draw: impl FnOnce(&mut Pen) -> R,
    ) -> R {
        if theme.is_none() && icons.is_none() && self.font.is_none() && !self.icons {
            return draw(pen);
        }
        if let Some((own, _)) = &self.font {
            pen.fonts.choose(own);
        }
        let drawn = draw(&mut Pen {
            fonts: &mut *pen.fonts,
            theme: theme.as_ref().unwrap_or(pen.theme),
            scale: pen.scale,
            now: pen.now,
            controls: pen.controls,
            icons: icons.unwrap_or_else(|| self.symbols.clone()),
            shadow: pen.shadow,
            place: pen.place,
            pulse: pen.pulse,
        });
        if let Some((_, shell)) = &self.font {
            pen.fonts.choose(shell);
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;
    use renderer::{Point, Scene};

    use super::*;
    use crate::fonts::{Family, families_apart, pattern};
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::{Drawn, IconStyle, Symbol, drawn};
    use crate::panel::{self, Component, Orientation};
    use crate::testing::{stand_in_readings, with_pen};
    use crate::widgets::{KINDS, is_spacer};

    /// Where a widget is drawn round on the bar.
    fn middle() -> Point {
        Point::new(400.0, 22.0)
    }

    /// Every widget but the spacers, which have no look, with readings to
    /// show: those the tests stand in, and two apps in the tray.
    fn widgets() -> impl Iterator<Item = &'static str> {
        stand_in_readings();
        crate::widgets::tray::stand_in(&["Steam", "Nextcloud"]);
        KINDS.iter().map(|k| k.name).filter(|&n| !is_spacer(n))
    }

    /// The shipped settings but for `more`, a Luau table's fields, and
    /// every widget's look, as `look`, a Luau table, has it. Bluetooth
    /// shows its device's name, which it draws in the text's colour, as it
    /// draws its rune in the accent while a device is connected.
    fn looking(look: &str, more: &str) -> Config {
        let sections: Vec<String> = (KINDS.iter().map(|k| k.name))
            .filter(|&n| !is_spacer(n))
            .map(|name| {
                let own = match name {
                    "bluetooth" => "label = true,",
                    _ => "",
                };
                format!("{name} = {{ {own} look = {look} }}")
            })
            .collect();
        let text = format!("return {{ {more} {} }}", sections.join(", "));
        let monitor = config::stand_in();
        config::evaluate(
            &text,
            "=config.luau",
            &monitor,
            crate::profiles::DEFAULT,
            None,
        )
        .unwrap()
    }

    fn shipped() -> Config {
        looking("{}", "")
    }

    /// Widget `name` on a bar `thickness` thick, as `config` has it.
    fn made_on(name: &str, config: &Config, thickness: f32) -> Component {
        let fit = Fit::new(Orientation::Horizontal, thickness);
        let made = with_pen(|pen| {
            pen.fonts.choose(&config.font);
            panel::component(name, config, fit, pen.fonts)
        });
        let mut c = made.unwrap_or_else(|| panic!("no widget {name}"));
        match &mut c {
            Component::Brightness(b) => b.set_monitor("DP-1"),
            Component::Layout(l) => l.set_monitor("DP-1"),
            _ => {}
        }
        c
    }

    fn made(name: &str, config: &Config) -> Component {
        made_on(name, config, config.bar.thickness)
    }

    /// What widget `name` draws on the bar in its look, as `config` has
    /// them, and the icons among it.
    fn on_bar(name: &str, config: &Config) -> (Scene, Vec<Drawn>) {
        let (c, own) = (made(name, config), Own::of(name, config));
        with_pen(|pen| {
            pen.fonts.choose(&config.font);
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| own.on_bar(pen, |pen| c.draw(&mut scene, middle(), pen)));
            (scene, icons)
        })
    }

    /// As [`on_bar`], its panel, where it has one.
    fn on_card(name: &str, config: &Config) -> Option<(Scene, Vec<Drawn>)> {
        on_card_in(name, config, &Theme::builtin())
    }

    /// As [`on_card`], in `theme`.
    fn on_card_in(name: &str, config: &Config, theme: &Theme) -> Option<(Scene, Vec<Drawn>)> {
        let (c, own) = (made(name, config), Own::of(name, config));
        let w = c.widget()?;
        let (width, height) = w.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
        Some(with_pen(|pen| {
            pen.fonts.choose(&config.font);
            let pen = &mut Pen {
                fonts: &mut *pen.fonts,
                theme,
                scale: pen.scale,
                now: pen.now,
                controls: pen.controls,
                icons: pen.icons.clone(),
                shadow: pen.shadow,
                place: pen.place,
                pulse: pen.pulse,
            };
            let mut scene = Scene::new();
            let draw = |pen: &mut Pen| w.draw_panel(&mut scene, rect, 1.0, None, pen);
            let ((), icons) = drawn(|| own.on_card(pen, draw));
            (scene, icons)
        }))
    }

    /// Its pixels, which tell one font's glyphs from another's.
    fn pixels(scene: &Scene) -> Vec<u8> {
        Picture::paint((800.0, 600.0), 1.0, &scene.shapes).px
    }

    fn rgb(c: Rgba) -> [u8; 3] {
        [c.r, c.g, c.b]
    }

    /// The colours of what `scene` draws and of the icons among it, in the
    /// order it draws them.
    fn colors((scene, icons): &(Scene, Vec<Drawn>)) -> Vec<Rgba> {
        let shapes = scene.shapes.iter().map(|s| s.color());
        shapes.chain(icons.iter().map(|d| d.color)).collect()
    }

    // ── Scale ────────────────────────────────────────────────────────────────

    /// Its icons, its text and its room alike, on a bar with the room.
    #[test]
    fn every_widget_is_longer_at_a_larger_scale() {
        let larger = looking("{ scale = 1.5 }", "");
        for name in widgets() {
            let (short, long) = (made(name, &shipped()), made(name, &larger));
            assert!(short.length() > 0.0, "{name}");
            let grown = long.length() / short.length();
            assert!((grown - 1.5).abs() < 0.01, "{name}: {grown}");
            let across = long.across() / short.across();
            assert!((across - 1.5).abs() < 0.01, "{name}: {across}");
        }
    }

    /// Larger, but no larger than the room inside the bar's margins, which
    /// a bar 28 thick leaves 24 of, and which a line of the clock's fills.
    #[test]
    fn a_scale_past_the_bar_s_room_shows_as_far_as_it_fits() {
        let twice = looking("{ scale = 2 }", "");
        let room = Fit::new(Orientation::Horizontal, 28.0).inner();
        for name in widgets() {
            let small = made_on(name, &shipped(), 28.0).across();
            let large = made_on(name, &twice, 28.0).across();
            assert!(large <= room + 0.01, "{name}: {large} past {room}");
            let filled = small >= room - 0.01;
            assert!(large > small + 0.01 || filled, "{name}: {small} to {large}");
        }
        let clock = made_on("clock", &twice, 28.0).across();
        assert!((clock - room).abs() < 0.01, "{clock}");
    }

    // ── Colour ───────────────────────────────────────────────────────────────

    /// What it draws in the text's colour, its text and its icons at rest,
    /// in its own, no fainter, as `icons.color` would draw them in it; but
    /// what it draws in the accent, such as a workspace in view, as before.
    /// The OS draws its logo in it in place of the distribution's colour.
    #[test]
    fn every_widget_s_icon_and_text_take_its_colour_on_the_bar() {
        let red = Rgba::from_hex(0xff0000, 1.0);
        let t = Theme::builtin();
        let own = looking(r##"{ color = "#ff0000" }"##, "");
        for name in widgets() {
            let (before, after) = (
                colors(&on_bar(name, &shipped())),
                colors(&on_bar(name, &own)),
            );
            assert_eq!(before.len(), after.len(), "{name}");
            let mut taken = 0;
            for (b, a) in before.iter().zip(&after) {
                if rgb(*b) == rgb(t.on_surface) || name == "os" {
                    assert!(rgb(*a) == rgb(red) && a.a >= b.a, "{name}: {b:?} to {a:?}");
                    taken += 1;
                } else if rgb(*b) == rgb(t.primary) {
                    assert_eq!(a, b, "{name}");
                }
            }
            assert!(taken > 0, "{name} shows none of its colour");
        }
    }

    /// Each accent on its panel in its colour, as faint as before; but the
    /// text in the text's colour, which tells the figures from their marks.
    /// The OS's marks take the distribution's colour in the accent's place.
    /// Drawn in Nord, whose accent is none of its other colours: Tonish's
    /// is its good colour too, which the power saver's mark takes.
    #[test]
    fn its_colour_stands_in_for_the_accent_on_its_panel() {
        let red = Rgba::from_hex(0xff0000, 1.0);
        let t = crate::theme::schemes::named("Nord").dark.theme;
        let others = [t.secondary, t.alert, t.good, t.bad, t.on_surface];
        assert!(!others.contains(&t.primary), "{t:?}");
        let own = looking(r##"{ color = "#ff0000" }"##, "");
        let mut shown = 0;
        for name in widgets() {
            let Some(before) = on_card_in(name, &shipped(), &t) else {
                continue;
            };
            let after = on_card_in(name, &own, &t).unwrap();
            let (before, after) = (colors(&before), colors(&after));
            assert_eq!(before.len(), after.len(), "{name}");
            for (b, a) in before.iter().zip(&after) {
                if rgb(*b) == rgb(t.primary) || (name == "os" && rgb(*a) == rgb(red)) {
                    assert_eq!(*a, red.alpha(f32::from(b.a) / 255.0), "{name}");
                    shown += 1;
                } else if rgb(*b) == rgb(t.on_surface) {
                    assert_eq!(a, b, "{name}");
                }
            }
        }
        assert!(shown > 20, "{shown} accents");
    }

    /// With the shell's look throughout, or one that names the shell's own
    /// font and icons, it draws with the pen it is given, on the bar and on
    /// its panel. The traffic ships with a font of its own.
    #[test]
    fn without_one_it_draws_as_before() {
        let shells = r#"{ font = { family = "", weight = 0 } }"#;
        let theirs = r#"{ font = { family = "sans-serif", weight = 400 },
            icons = { set = IconSet.Tonish, style = IconStyle.Line } }"#;
        for config in [looking(shells, ""), looking(theirs, "")] {
            for name in widgets() {
                let own = Own::of(name, &config);
                let c = made(name, &config);
                let (plain, looked) = with_pen(|pen| {
                    pen.fonts.choose(&config.font);
                    let mut plain = Scene::new();
                    c.draw(&mut plain, middle(), pen);
                    let mut looked = Scene::new();
                    own.on_bar(pen, |pen| c.draw(&mut looked, middle(), pen));
                    (pixels(&plain), pixels(&looked))
                });
                assert!(plain == looked, "{name} on the bar");
                // Made again, as the bar and a panel are laid out apart,
                // so that what glides from one to the other, as the
                // workspaces' mark, starts at its place on the panel.
                let c = made(name, &config);
                let Some(w) = c.widget() else {
                    continue;
                };
                let (width, height) = w.panel_size();
                let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
                let (plain, looked) = with_pen(|pen| {
                    pen.fonts.choose(&config.font);
                    let mut plain = Scene::new();
                    w.draw_panel(&mut plain, rect, 1.0, None, pen);
                    let mut looked = Scene::new();
                    own.on_card(pen, |pen| w.draw_panel(&mut looked, rect, 1.0, None, pen));
                    (pixels(&plain), pixels(&looked))
                });
                assert!(plain == looked, "{name} on its panel");
            }
        }
    }

    // ── Font ─────────────────────────────────────────────────────────────────

    /// Two families whose faces are files apart, the shell's and the
    /// clock's own, as settings that set them; or none where fontconfig
    /// names fewer.
    fn fonts_apart() -> Option<(Config, Config, String)> {
        // The first and the third, sans-serif and monospace among the
        // tests' fonts: the second, serif, has figures as wide as the
        // first's, which leave the clock as long in either.
        let [shell, _, own] = families_apart::<3>()?;
        let more = format!(r#"font = {{ family = "{shell}" }},"#);
        let apart = looking("{}", &more);
        let clock = format!(r#"{{ font = {{ family = "{own}" }} }}"#);
        Some((apart, looking(&clock, &more), own))
    }

    /// The same as the clock draws with the shell's font in that family,
    /// on the bar and on its panel, and not as it draws in the shell's.
    #[test]
    fn a_widget_s_text_is_set_in_its_own_family() {
        let Some((shell, own, family)) = fonts_apart() else {
            return;
        };
        let as_shell = looking("{}", &format!(r#"font = {{ family = "{family}" }},"#));
        let bar = |config: &Config| pixels(&on_bar("clock", config).0);
        assert!(bar(&own) == bar(&as_shell), "in its own on the bar");
        assert!(bar(&own) != bar(&shell));
        let panel = |config: &Config| pixels(&on_card("clock", config).unwrap().0);
        assert!(panel(&own) == panel(&as_shell), "in its own on its panel");
        assert!(panel(&own) != panel(&shell));
    }

    /// After it is made, after it draws on the bar and after its panel: the
    /// widgets after it measure and draw in the shell's.
    #[test]
    fn the_next_widget_is_set_in_the_shell_s_again() {
        let Some((shell, config, _)) = fonts_apart() else {
            return;
        };
        let own = Own::of("clock", &config);
        let sample = "The quick brown fox 0123";
        with_pen(|pen| {
            pen.fonts.choose(&shell.font);
            let width = |fonts: &mut Fonts| fonts.measure(Family::Sans, sample, 13.0);
            let shells = width(pen.fonts);
            assert_ne!(own.measure(pen.fonts, width), shells, "its own while made");
            assert_eq!(width(pen.fonts), shells);
            assert_ne!(
                own.on_bar(pen, |pen| width(pen.fonts)),
                shells,
                "on the bar"
            );
            assert_eq!(width(pen.fonts), shells);
            assert_ne!(
                own.on_card(pen, |pen| width(pen.fonts)),
                shells,
                "on its panel"
            );
            assert_eq!(width(pen.fonts), shells);
            panel::component(
                "clock",
                &config,
                Fit::new(Orientation::Horizontal, 44.0),
                pen.fonts,
            );
            assert_eq!(width(pen.fonts), shells, "once made");
        });
    }

    /// As long as the same text is in its family, which the bar is laid out
    /// by.
    #[test]
    fn a_widget_measures_its_length_in_its_own_font() {
        let Some((shell, own, family)) = fonts_apart() else {
            return;
        };
        let as_shell = looking("{}", &format!(r#"font = {{ family = "{family}" }},"#));
        let length = |config: &Config| made("clock", config).length();
        assert_eq!(length(&own), length(&as_shell));
        assert_ne!(length(&own), length(&shell));
    }

    /// Asked for at every draw, so that a change of the settings, which
    /// lets go of the faces nothing asked for since the change before,
    /// keeps the face of a widget that still shows.
    #[test]
    fn a_widget_s_face_stays_while_it_shows() {
        let Some((_, config, family)) = fonts_apart() else {
            return;
        };
        let own = Own::of("clock", &config);
        let c = made("clock", &config);
        with_pen(|pen| {
            for _ in 0..3 {
                pen.fonts.choose(&config.font);
                own.on_bar(pen, |pen| c.draw(&mut Scene::new(), middle(), pen));
                pen.fonts.sweep();
            }
            assert!(pen.fonts.holds(&pattern(&family, config.font.weight)));
        });
    }

    // ── Icons ────────────────────────────────────────────────────────────────

    /// Solar's for a widget, while the shell's are tonish's own; and a
    /// style of tonish's own, in tonish's own set. The battery on the bar
    /// is tonish's own in every set, since its fill goes where tonish drew
    /// its inside, and only the style is the widget's.
    #[test]
    fn every_widget_draws_its_icons_in_its_own_set() {
        let own_whatever_the_set = |name: &str, d: &Drawn| {
            name == crate::widgets::battery::NAME
                && d.set == IconSet::Tonish
                && matches!(d.symbol, Symbol::Battery | Symbol::BatteryOff)
        };
        for (look, set, style) in [
            (
                "{ icons = { set = IconSet.Lucide } }",
                IconSet::Lucide,
                None,
            ),
            (
                "{ icons = { style = IconStyle.Filled } }",
                IconSet::Tonish,
                Some(IconStyle::Filled),
            ),
        ] {
            let own = looking(look, "");
            for name in widgets() {
                let (_, icons) = on_bar(name, &own);
                for d in &icons {
                    if !own_whatever_the_set(name, d) {
                        assert_eq!(d.set, set, "{name}: {:?}", d.symbol);
                    }
                    assert!(style.is_none_or(|s| d.style == s), "{name}: {:?}", d.symbol);
                }
            }
        }
        let shipped: usize = widgets().map(|name| on_bar(name, &shipped()).1.len()).sum();
        assert!(shipped > 15, "{shipped} icons on the bar");
    }

    #[test]
    fn its_panel_s_icons_take_the_set_too() {
        let own = looking("{ icons = { set = IconSet.Lucide } }", "");
        let mut drawn = 0;
        for name in widgets() {
            let Some((_, icons)) = on_card(name, &own) else {
                continue;
            };
            for d in &icons {
                assert_eq!(d.set, IconSet::Lucide, "{name}: {:?}", d.symbol);
            }
            drawn += icons.len();
        }
        assert!(drawn > 20, "{drawn} icons on the panels");
    }
}
