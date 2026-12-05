//! The NZXT Kraken liquid cooler and RGB Controller: on the bar, a droplet
//! in the colour of the mode whose preset runs and the liquid's
//! temperature, tinted as it nears the Kraken's critical 59 °C; on its
//! panel, the readings, chips that switch the power mode, and what the
//! running preset does, which the devices follow as the mode switches, or
//! the one `gamemode.nzxt` names while the game mode is on: the pump's and
//! the fan's curves, what the Kraken's screen shows and the controller's
//! lighting. Each mode's preset is set in the settings, which the panel's
//! button opens at the NZXT part: a curve to drag and a grid of pictures
//! want more room than a panel has.
//!
//! tonish speaks the devices' protocol itself, over hidraw and usbfs, as it
//! speaks DDC/CI for the brightness, rather than run liquidctl: a Python
//! start for every change and every reading of a CPU curve would cost more
//! than the change, and liquidctl marks this Kraken broken for what tonish
//! needs of it. It reads the status from the kernel's `nzxt-kraken3`
//! driver where it is bound, which needs no write access.

mod find;
mod hid;
mod kraken;
mod lcd;
#[cfg(test)]
mod made_up;
mod models;
mod reader;
mod rgb;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, Rgba, Scene};

use super::sheet::{self, BAND, BAND_ALONE, PAD, PAIR_WIDTH, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config::{LIQUID, NzxtEffect, NzxtPreset, NzxtSettings, NzxtShows, NzxtSource};
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::widgets::powermode::{self, Mode};
#[cfg(test)]
pub(crate) use kraken::{Speed, Status};
pub(crate) use kraken::{interpolate, normalize, on_line};
pub use reader::hand_back;
pub(crate) use reader::{
    By, GAME_MODE, ROUND as THUMBNAIL_ROUND, Running, State, Thumbnail, Want, changed, follow,
    forget_thumbnails, found, in_settings, kraken, mode_changed, rgb_missing, running, state,
    thumbnails,
};
#[cfg(test)]
pub(crate) use reader::{KrakenState, stand_in, wanted};

pub const NAME: &str = "nzxt";

/// What the settings' Pictures row says under its field: how many
/// pictures the folder typed holds, or that there is no folder there.
pub fn pictures_shows(text: &str) -> Result<String, String> {
    let folder = crate::xdg::setting(text).ok_or("there is no home folder")?;
    if !folder.is_dir() {
        return Err(format!("there is no folder {}", folder.display()));
    }
    let pictures = reader::listed(&folder);
    let gifs = pictures.iter().filter(|p| p.gif).count();
    let stills = pictures.len() - gifs;
    let counted = |n: usize, one: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    };
    Ok(match (stills, gifs) {
        (0, 0) => "no pictures in it yet: PNGs, JPEGs and GIFs".to_owned(),
        (n, 0) => counted(n, "picture"),
        (0, g) => counted(g, "GIF"),
        (n, g) => format!("{} and {}", counted(n, "picture"), counted(g, "GIF")),
    })
}

/// Along the bar at the shipped size: the room after the droplet, and at
/// either end.
const GAP: f32 = 4.0;
const ROOM: f32 = 6.0;
/// The panel at the shipped size: its width, for the band's two figures;
/// the middle of the modes' chips under the band; the tile that sums up the
/// preset, from its top, its lines' middles down it and its height, and
/// the width of its button; and the room under the tile.
const WIDTH: f32 = PAIR_WIDTH;
const MODES: f32 = BAND + 14.0;
const SUMMARY: f32 = BAND + 34.0;
const LINES: [f32; 2] = [19.0, 36.0];
const TILE: f32 = 55.0;
const BUTTON: f32 = 92.0;
const FOOT: f32 = 16.0;
/// The share of the Kraken's critical temperature from which the liquid's
/// is tinted as a warning: 47 °C, which a loop under load stays under.
const WARM: f32 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub struct Nzxt {
    /// The bar's text size, which the panel grows with.
    size: f32,
    /// What fitting the bar scales it by.
    k: f32,
    /// The box the droplet fills.
    side: f32,
    length: f32,
    orientation: Orientation,
    /// Boxed: the three presets would make every component on the bar as
    /// large as this one.
    settings: Box<NzxtSettings>,
    /// The droplet's colour on its way to the running mode's, none before
    /// it is first drawn, so that the bar's first frame has the mode's.
    glide: Cell<Option<Glide>>,
}

/// The droplet's colour as it last changed: the colour it left, the mode
/// whose colour it goes to, none for the bar's own, and since when, none
/// once it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: Rgba,
    to: Option<Mode>,
    since: Option<Instant>,
}

/// What a press on the panel is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// A power mode's chip, whether or not a press on it does anything.
    Chip(Mode),
    /// The button that opens the settings at the presets.
    Settings,
}

impl Nzxt {
    pub fn new(
        settings: &NzxtSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        fonts: &mut Fonts,
    ) -> Self {
        let side = symbols.side;
        let k = fit.scale(side.max(size * super::LINE));
        let figure = fonts.measure(Face::Of(Family::Sans), "59°", size).ceil() * k;
        let length = match fit.orientation {
            Orientation::Horizontal => (side + GAP + 2.0 * ROOM) * k + figure,
            Orientation::Vertical => (side + 2.0 * ROOM) * k,
        };
        Self {
            size,
            k,
            side,
            length,
            orientation: fit.orientation,
            settings: Box::new(settings.clone()),
            glide: Cell::new(None),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The power mode, whose chip is the chosen one: balanced without
    /// power-profiles-daemon, whose preset runs then.
    fn mode() -> Mode {
        powermode::active().unwrap_or(Mode::Balanced)
    }

    /// The droplet's colour now, of the mode `to`, or `rest` for none: a
    /// new mode's glides in as one scheme crosses over into another, the
    /// bar's one change of colour that moves.
    fn droplet(&self, to: Option<Mode>, theme: &crate::theme::Theme, rest: Rgba) -> Rgba {
        let color = |mode: Option<Mode>| mode.map_or(rest, |m| powermode::mode_color(theme, m));
        let now = Instant::now();
        let shown = |g: Glide| match g.since {
            Some(since) => {
                let t = now.duration_since(since).as_secs_f32() / crate::theme::FADE.as_secs_f32();
                g.from
                    .mix(color(g.to), crate::motion::smoothstep(0.0, 1.0, t))
            }
            None => color(g.to),
        };
        let glide = match self.glide.get() {
            Some(g) if g.to == to => Glide {
                since: g
                    .since
                    .filter(|&s| now.duration_since(s) < crate::theme::FADE),
                ..g
            },
            // From one mode to another; the daemon read at last, or gone,
            // changes no mode, and shows at once.
            Some(g) if g.to.is_some() && to.is_some() => Glide {
                from: shown(g),
                to,
                since: Some(now),
            },
            _ => Glide {
                from: color(to),
                to,
                since: None,
            },
        };
        self.glide.set(Some(glide));
        shown(glide)
    }

    /// The devices found, where any is, for which the panel has more than
    /// its band.
    fn found(state: &Option<State>) -> Option<&State> {
        state.as_ref().filter(|s| s.kraken.is_some() || s.rgb)
    }

    /// The settings' button, from its top-left corner, on the panel whose
    /// top left is `p0`.
    fn button_box(&self, p0: Point) -> [Point; 2] {
        let x = p0.x + self.g(WIDTH - sheet::INSET - PAD - BUTTON);
        let y = p0.y + self.g(SUMMARY + TILE / 2.0) - crate::looks::CHOICE / 2.0;
        [
            Point::new(x, y),
            Point::new(x + self.g(BUTTON), y + crate::looks::CHOICE),
        ]
    }

    /// The middle of the settings' button on the panel whose top left is
    /// `p0`, for the shell's tests to press.
    #[cfg(test)]
    pub(crate) fn settings_button(&self, p0: Point) -> Point {
        let [a, b] = self.button_box(p0);
        Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
    }

    fn hit(&self, p0: Point, at: Point) -> Option<Hit> {
        if sheet::inside(self.button_box(p0), at) {
            return Some(Hit::Settings);
        }
        let x0 = p0.x + self.g(sheet::INSET);
        let x1 = p0.x + self.g(WIDTH - sheet::INSET);
        let y = p0.y + self.g(MODES);
        let half = crate::looks::CHOICE / 2.0;
        if at.x < x0 || at.x >= x1 || (at.y - y).abs() > half {
            return None;
        }
        let i = ((at.x - x0) / (x1 - x0) * Mode::ALL.len() as f32) as usize;
        Mode::ALL.get(i).copied().map(Hit::Chip)
    }

    fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let state = state();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let face = Family::Sans.into();
        let big = s.g(sheet::PAIR_BIG);
        let Some(found) = Self::found(&state) else {
            let looked = state.as_ref().is_some_and(|s| s.looked);
            let says = if looked {
                "No NZXT cooler found"
            } else {
                "Looking for NZXT devices…"
            };
            s.band((Symbol::Droplet, "NZXT", Some(says)), &[], face, big);
            return;
        };
        let theme = s.pen.theme;
        let title = found.kraken.as_ref().map_or("RGB Controller", |k| k.name);
        let subtitle = (found.kraken.is_some() && found.rgb).then_some("and the RGB Controller");
        let status = found.kraken.as_ref().and_then(|k| k.status);
        let liquid = status.map_or_else(|| "–".to_owned(), |st| format!("{:.1} °C", st.liquid));
        let cpu = found
            .cpu
            .map_or_else(String::new, |t| format!("CPU {t:.0} °C"));
        let speeds = status.map_or_else(
            || "–".to_owned(),
            |st| format!("{:.0} · {:.0} %", st.pump.duty, st.fan.duty),
        );
        let rpm = status.map_or_else(String::new, |st| {
            format!("{} · {} rpm", st.pump.rpm, st.fan.rpm)
        });
        let heat = status.map_or(theme.primary, |st| tint(st.liquid, theme.primary, theme));
        let figures: Vec<sheet::PairFigure> = if found.kraken.is_some() {
            vec![
                ("Liquid", &liquid, &cpu, heat),
                ("Pump · fan", &speeds, &rpm, theme.secondary),
            ]
        } else {
            Vec::new()
        };
        // What the power mode's header says in the alert's colour, such as
        // why the chips are locked, in place of the subtitle.
        let offered = powermode::offered();
        match &offered.alert {
            Some(alert) => {
                s.band((Symbol::Droplet, title, None), &figures, face, big);
                let ink = s.faded(theme.alert);
                s.band_subtitle(alert, ink);
            }
            None => s.band((Symbol::Droplet, title, subtitle), &figures, face, big),
        }

        let mode = Self::mode();
        let lit = pointer.and_then(|at| self.hit(p0, at));
        let lit_chip = match lit {
            Some(Hit::Chip(m)) if switches(m, &offered, mode) => {
                Mode::ALL.iter().position(|&x| x == m)
            }
            _ => None,
        };
        let at = s.control_at(sheet::INSET, MODES);
        let width = s.g(WIDTH - 2.0 * sheet::INSET);
        let (look, ink) = (s.pen.controls.choice, crate::looks::Ink::new(theme, s.fade));
        let words = Mode::ALL.map(Mode::title);
        let crossed = Mode::ALL.map(|m| offered.barred(m) && m != mode);
        let chosen = Mode::ALL.iter().position(|&m| m == mode);
        crate::looks::crossed_choice(
            s.scene, s.pen, look, at, width, &words, chosen, lit_chip, &crossed, ink,
        );

        let (left, right) = (s.left(), s.right());
        s.tile(left, right, SUMMARY, SUMMARY + TILE);
        let [b0, _] = self.button_box(p0);
        let room = b0.x - s.g(PAD) - (left + s.g(PAD));
        let lines = if self.settings.control {
            let running = found.running.or_else(running);
            let shown = running.map_or(Mode::Balanced, |r| r.mode);
            let game = running.is_some_and(|r| r.by == By::GameMode);
            summary(self.settings.preset(shown), shown, found, game)
        } else {
            PRESETS_OFF.map(str::to_owned)
        };
        for (k, line) in lines.iter().enumerate() {
            // tonish writes nothing with the presets off, which needs no
            // access.
            let alert = found.denied && k == 1 && self.settings.control;
            let (text, ink) = if alert {
                (
                    "Needs access to the devices: see the book",
                    s.faded(theme.alert),
                )
            } else {
                (line.as_str(), s.ink(if k == 0 { 0.8 } else { 0.55 }))
            };
            let size = s.g(10.0);
            let text = s.pen.fit_in(Family::Sans, text, room, size);
            let y = s.p0.y + s.g(SUMMARY + LINES[k]) - s.pen.capitals(0.0, size);
            let at = Point::new(left + s.g(PAD), y);
            s.pen.write(s.scene, &text, at, Align::Start, size, ink);
        }
        let look = s.pen.controls.choice;
        let width = s.g(BUTTON);
        let hover = lit == Some(Hit::Settings);
        crate::looks::button(s.scene, s.pen, look, b0, width, "Settings…", hover, ink);
    }
}

/// The panel's two lines where `nzxt.control` is off, in place of the
/// running preset's.
const PRESETS_OFF: [&str; 2] = ["Presets off", "The devices keep what they were last set"];

/// Whether a press on the chip of `mode` switches to it: a mode `offered`
/// that can be set, other than the `active` one.
fn switches(mode: Mode, offered: &powermode::Offered, active: Mode) -> bool {
    !offered.barred(mode) && mode != active
}

/// What `preset` does, in two lines, for the devices `state` found: what
/// the pump and the fan follow, then what the screen shows and the
/// lighting. While the game mode runs it, with a Kraken, the first line
/// names the mode it runs, which the power mode's chips don't show, and
/// the cooling takes the second: the two don't fit one line beside the
/// Settings… button at the shipped size.
fn summary(preset: &NzxtPreset, mode: Mode, state: &State, game: bool) -> [String; 2] {
    let of = |source: NzxtSource| match source {
        NzxtSource::Liquid => "the liquid",
        NzxtSource::Cpu => "the CPU",
    };
    let (pump, fan) = (preset.pump.source, preset.fan.source);
    let cooling = if pump == fan {
        format!("Pump and fan follow {}", of(pump))
    } else {
        format!("Pump follows {}, fan {}", of(pump), of(fan))
    };
    let screen = match preset.screen.show {
        NzxtShows::Liquid => "Screen shows the liquid".to_owned(),
        NzxtShows::Picture => format!("Screen shows {}", preset.screen.picture),
    };
    let lighting = match preset.lighting.effect {
        NzxtEffect::Off => "lighting off".to_owned(),
        effect => format!("{} lighting", effect.title()),
    };
    match (state.kraken.is_some(), state.rgb) {
        (true, _) if game => [format!("{} for {GAME_MODE}", mode.title()), cooling],
        (true, true) => [cooling, format!("{screen} · {lighting}")],
        (true, false) => [cooling, screen],
        // The lighting's line starts it, without the Kraken's before it.
        _ => {
            let mut lighting = lighting;
            lighting[..1].make_ascii_uppercase();
            [lighting, String::new()]
        }
    }
}

/// `rest`, or the alert's colour as the liquid at `t` °C nears the
/// Kraken's critical temperature, and the bad one's from it on, as the
/// drives' temperatures are tinted.
fn tint(t: f32, rest: Rgba, theme: &crate::theme::Theme) -> Rgba {
    let heat = t / LIQUID.1;
    if heat >= 1.0 {
        theme.bad
    } else if heat >= WARM {
        theme.alert
    } else {
        rest
    }
}

impl Widget for Nzxt {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let state = state();
        let status = (state.as_ref())
            .and_then(|s| s.kraken.as_ref())
            .and_then(|k| k.status);
        let side = self.side * self.k;
        // The running mode's colour, as the power mode's slider has it; the
        // bar's own, tinted by the heat, where no mode is known.
        let to = (state.as_ref())
            .and_then(|s| s.running)
            .filter(|r| r.by != By::Fallback)
            .map(|r| r.mode);
        let rest = pen.icons.rest(pen.theme);
        let rest = match status {
            Some(st) if to.is_none() => tint(st.liquid, rest, pen.theme),
            _ => rest,
        };
        let droplet = self.droplet(to, pen.theme, rest);
        let horizontal = self.orientation == Orientation::Horizontal;
        let c = if horizontal {
            Point::new(
                center.x - self.length / 2.0 + ROOM * self.k + side / 2.0,
                center.y,
            )
        } else {
            center
        };
        // Faded while no Kraken is read.
        let color = match status {
            Some(_) => droplet,
            None => droplet.faded(0.5),
        };
        pen.icon(scene, Symbol::Droplet, c, side, color);
        if !horizontal {
            return;
        }
        let size = self.size * self.k;
        let (text, ink) = match status {
            Some(st) => (
                format!("{:.0}°", st.liquid),
                tint(st.liquid, pen.theme.on_surface, pen.theme),
            ),
            None => ("–".to_owned(), pen.theme.on_surface.faded(0.5)),
        };
        let x = c.x + side / 2.0 + GAP * self.k;
        let at = Point::new(x, center.y - pen.capitals(0.0, size));
        pen.write(scene, &text, at, Align::Start, size, ink);
    }

    fn show(&self, _now: &Zoned) -> String {
        match state().and_then(|s| s.kraken).and_then(|k| k.status) {
            Some(st) => format!("{:.1} °C", st.liquid),
            None => "none".to_owned(),
        }
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = match Self::found(&state()) {
            Some(_) => SUMMARY + TILE + FOOT,
            None => BAND_ALONE,
        };
        (self.g(WIDTH), self.g(h))
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let state = state();
        let Some(kraken) = state.as_ref().and_then(|s| s.kraken.as_ref()) else {
            return Some(
                super::Hover::lead(Mark::Symbol(Symbol::Droplet), Tone::Faint, "Liquid", "none")
                    .titled("NZXT"),
            );
        };
        let Some(st) = kraken.status else {
            return Some(
                super::Hover::lead(Mark::Symbol(Symbol::Droplet), Tone::Faint, "Liquid", "–")
                    .titled(kraken.name),
            );
        };
        let speed = |sp: kraken::Speed| format!("{} rpm · {:.0} %", sp.rpm, sp.duty);
        let liquid = format!("{:.1} °C", st.liquid);
        let mut h = super::Hover::lead(
            Mark::Symbol(Symbol::Droplet),
            Tone::Accent,
            "Liquid",
            liquid,
        )
        .titled(kraken.name)
        .fact(Mark::Dot, Tone::Second, "Pump", speed(st.pump))
        .fact(Mark::Dot, Tone::Second, "Fan", speed(st.fan));
        let preset = match state.as_ref().and_then(|s| s.running) {
            _ if !self.settings.control => Some("Off".to_owned()),
            Some(r) if r.by == By::GameMode => Some(format!("{} · {GAME_MODE}", r.mode.title())),
            Some(r) => Some(r.mode.title().to_owned()),
            None => None,
        };
        if let Some(preset) = preset {
            h = h.fact(Mark::Dot, Tone::Faint, "Preset", preset);
        }
        Some(h)
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        reader::panel(true);
        if fade > 0.0 {
            self.draw_card(scene, p0, fade, pointer, pen);
        }
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if Self::found(&state()).is_none() {
            return Pressed::Nothing;
        }
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        match self.hit(p0, at) {
            // The mode switches as from the power mode's slider, and the
            // devices follow it once the daemon has switched.
            Some(Hit::Chip(mode))
                if switches(mode, &powermode::offered(), Self::mode()) && powermode::ask(mode) =>
            {
                Pressed::Redraw
            }
            Some(Hit::Settings) => Pressed::Settings(NAME),
            _ => Pressed::Nothing,
        }
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        if Self::found(&state()).is_none() {
            return false;
        }
        match self.hit(p0, at) {
            Some(Hit::Chip(mode)) => switches(mode, &powermode::offered(), Self::mode()),
            Some(Hit::Settings) => true,
            None => false,
        }
    }

    fn panel_closed(&self) {
        reader::panel(false);
        powermode::forget_refusals();
    }

    /// For the chips and the button lit under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// The thread nudges the shell as the readings change.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    /// While the droplet's colour glides to a new mode's.
    fn moving(&self) -> bool {
        (self.glide.get())
            .is_some_and(|g| g.since.is_some_and(|s| s.elapsed() < crate::theme::FADE))
    }
}
