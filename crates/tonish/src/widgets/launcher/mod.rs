//! The launcher: an icon on the bar, which a click opens into a field to
//! type into, with what matches it in the card below. Its modes go by what is
//! typed first: apps by their names, as their desktop files describe them,
//! with the open windows, or those after an `@` where the settings set them
//! apart; after a `!`, a command for bash; after a `:`, the shell's own
//! command line; and a sum, which shows its result. Each has its colour and
//! its tag in the field, and the commands of bash and the shell are kept.
//!
//! The field lies along a bar along the top, or, on a bar down a side, off
//! the bar or where the settings ask, in the card, which then drops from the
//! top of the monitor or floats in its middle.

pub(crate) mod apps;
mod command;
mod draw;
mod history;
mod run;
mod state;
mod sum;
#[cfg(test)]
mod tests;
mod used;
mod windows;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Rgba, Scene, Window};

use super::hover::{Mark, Tone};
use super::{Card, Fit, Line, Pen, Pressed, Widget};
use crate::config::{
    self, LauncherPosition, LauncherRoom, SumShow, SumsMode, WindowList, WindowsMode,
};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::theme::Theme;
pub use command::{Act, With};
use state::{Found, State, state};
pub use state::{Typed, close, key, on_monitor, open, output, paste, start_command};

pub const NAME: &str = "launcher";

/// At the shipped text size, [`fonts::SHIPPED`](crate::fonts::SHIPPED): a
/// row of the list with its description and without, a window's under its
/// app, a heading and a large sum; the room a line takes between an app's
/// windows and the next app; the room above the rows, below them and at
/// their sides; and the field's band in a card that holds it.
const ROW_TALL: f32 = 44.0;
const ROW_SHORT: f32 = 32.0;
const ROW_UNDER: f32 = 28.0;
const HEADING: f32 = 22.0;
const ROW_LARGE: f32 = 64.0;
const SEPARATOR: f32 = 7.0;
const TOP: f32 = 8.0;
const BOTTOM: f32 = 10.0;
const SIDE: f32 = 10.0;
const FIELD: f32 = 40.0;

/// What the launcher does with what is typed, by how it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Apps,
    Run,
    Command,
    Sum,
    Windows,
}

/// Where the card opens: hanging from the field on the bar, dropping from
/// the top of the monitor, or floating in its middle, the field in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Bar,
    Top,
    Center,
}

impl Placement {
    /// Where the settings ask, on a bar down a side where `vertical`, which
    /// has no room for the field along it, as a bar has none for a launcher
    /// not `held` on it.
    fn of(settings: &config::LauncherSettings, vertical: bool, held: bool) -> Self {
        let position = if vertical {
            settings.position.vertical
        } else {
            settings.position.horizontal
        };
        match position {
            LauncherPosition::Center => Self::Center,
            LauncherPosition::Bar if held && !vertical => Self::Bar,
            LauncherPosition::Top | LauncherPosition::Bar => Self::Top,
        }
    }
}

/// A mode as the settings have it look.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    label: String,
    color: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launcher {
    /// Its length on the bar: none without its icon.
    length: f32,
    /// The icon's scale to fit the bar.
    k: f32,
    /// The bar's text, to the em.
    size: f32,
    /// The box the glass fills.
    side: f32,
    /// The room across the bar.
    across: f32,
    orientation: Orientation,
    /// Without it, the widget takes no room on the bar.
    icon: bool,
    /// How far the field grows over the bar as it opens, which the bar
    /// gives the launcher it holds. One no bar holds has none, and its card
    /// holds the field.
    room: Option<LauncherRoom>,
    width: f32,
    placeholder: String,
    descriptions: bool,
    tiles: bool,
    border: f32,
    fill: f32,
    /// Each mode's, by [`Mode`].
    looks: [Look; 5],
    windows: WindowsMode,
    sums: SumsMode,
    placement: Placement,
}

/// What the launcher finds and runs follows `settings` from now, on a bar
/// fitted to `fit`.
pub fn configure(settings: &config::LauncherSettings, fit: Fit) {
    state().configure(settings, fit.orientation == Orientation::Vertical);
}

impl Launcher {
    /// How far across the bar it reaches: its glass, or a line of the bar's
    /// text where that reaches further, as for every widget with an icon.
    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    /// One drawn as `settings` have it, on no bar until one
    /// [holds](Launcher::hold) it. What it finds and runs is not its own:
    /// every monitor makes a launcher, and they share the one state that
    /// [`configure`] sets.
    pub fn new(
        settings: &config::LauncherSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
    ) -> Self {
        let k = fit.scale(symbols.side.max(size * super::LINE));
        let placement = Placement::of(settings, fit.orientation == Orientation::Vertical, false);
        let look = |label: &str, color: &str| Look {
            label: label.to_owned(),
            color: color.to_owned(),
        };
        Self {
            length: if settings.icon {
                (symbols.side + 10.0) * k
            } else {
                0.0
            },
            k,
            size,
            side: symbols.side,
            across: fit.inner(),
            orientation: fit.orientation,
            icon: settings.icon,
            room: None,
            width: settings.width,
            placeholder: settings.placeholder.clone(),
            descriptions: settings.descriptions,
            tiles: settings.tiles,
            border: settings.border,
            fill: settings.fill,
            looks: [
                look(&settings.apps.label, &settings.apps.color),
                look(&settings.run.label, &settings.run.color),
                look(&settings.command.label, &settings.command.color),
                look(&settings.sums.label, &settings.sums.color),
                look(&settings.windows.label, &settings.windows.color),
            ],
            windows: settings.windows.clone(),
            sums: settings.sums.clone(),
            placement,
        }
    }

    /// Puts it on the bar, which gives the field the room `settings` ask.
    pub fn hold(&mut self, settings: &config::LauncherSettings) {
        let vertical = self.orientation == Orientation::Vertical;
        self.room = Some(settings.room);
        self.placement = Placement::of(settings, vertical, true);
    }

    /// Where its card opens. Its own, not the state's that the launchers
    /// share: one monitor's bar may hold a launcher and another's none.
    pub fn placement(&self) -> Placement {
        self.placement
    }

    /// Whether the card folds into the bar for now: with nothing to show,
    /// and the field on the bar, not in the card.
    pub fn tucks(&self) -> bool {
        !self.inline() && self.list_height(&state()) == 0.0
    }

    /// How high the row of `found` is: none for a sum the field shows.
    fn height(&self, found: &Found) -> f32 {
        match found {
            Found::App(_) | Found::Window { under: false, .. } => self.row(),
            Found::Window { under: true, .. } => self.grown(ROW_UNDER),
            Found::Sum(_) => match self.sums.show {
                SumShow::Row => self.row(),
                SumShow::Large => self.grown(ROW_LARGE),
                SumShow::Field => 0.0,
            },
            Found::Heading(_) => self.grown(HEADING),
        }
    }

    /// How high row `i` of `s` is, by its place among every row that
    /// matches.
    fn row_height(&self, s: &State, i: usize) -> f32 {
        s.found.get(i).map_or(self.row(), |f| self.height(f))
    }

    /// The rows the list shows, each by its place among every row that
    /// matches, with its top and its bottom from the list's top. What a line
    /// over a row takes is no row's.
    fn laid_out(&self, s: &State) -> impl Iterator<Item = (usize, f32, f32)> {
        let mut below = 0.0;
        s.shown().map(move |i| {
            if s.separated(i) {
                below += self.grown(SEPARATOR);
            }
            let top = below;
            below += self.row_height(s, i);
            (i, top, below)
        })
    }

    /// How high the rows the list shows are together, with the lines
    /// between them.
    fn list_height(&self, s: &State) -> f32 {
        self.laid_out(s).last().map_or(0.0, |(.., bottom)| bottom)
    }

    fn row(&self) -> f32 {
        self.grown(if self.descriptions {
            ROW_TALL
        } else {
            ROW_SHORT
        })
    }

    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// Whether the card holds the field, rather than the bar.
    fn inline(&self) -> bool {
        self.placement != Placement::Bar
    }

    /// Whether the bar holds the field, rather than the card.
    fn along(&self) -> bool {
        !self.inline() && self.orientation == Orientation::Horizontal
    }

    /// Its room where the bar holds the field: none where the card does.
    pub(crate) fn room_on_bar(&self) -> Option<LauncherRoom> {
        self.room.filter(|_| self.along())
    }

    /// The field's length along the bar fully open, where its room allows:
    /// its width, or the widget's own length where that is longer.
    pub(crate) fn reach(&self) -> f32 {
        self.width.max(self.length)
    }

    /// How far the field has opened on the bar being drawn or pressed, from
    /// 0 to 1: shut on another monitor's, and wherever the card holds it.
    pub(crate) fn opened(&self) -> f32 {
        if self.room_on_bar().is_none() {
            return 0.0;
        }
        let s = state();
        if s.here() { s.openness() } else { 0.0 }
    }

    /// The field on the bar, opened by `g`, from the widget's own place
    /// round `center` to `room`, its ends fully open from `center` along
    /// the bar, which the panel works out from what else the bar holds.
    pub(crate) fn draw_on_bar(
        &self,
        scene: &mut Scene,
        center: Point,
        (r0, r1): (f32, f32),
        g: f32,
        pen: &mut Pen,
    ) {
        let half = self.length / 2.0;
        let x0 = center.x - half + (r0 + half) * g;
        let x1 = center.x + half + (r1 - half) * g;
        let h = self.across.min(self.grown(26.0)).max(12.0);
        // Unrolling from nothing, it fades in faster than it opens, or it
        // would read as a fade rather than a movement.
        let fade = if self.icon { g } else { (g * 2.0).min(1.0) };
        let s = state();
        self.draw_field(scene, pen, &s, (x0, x1), center.y, h, fade);
    }

    /// Mode `mode`'s colour: one of the scheme's, by its role, or its own,
    /// which falls back on the mode's role where it cannot be read.
    fn color(&self, t: &Theme, mode: Mode) -> Rgba {
        let role = [t.primary, t.alert, t.secondary, t.secondary, t.primary][mode as usize];
        match self.looks[mode as usize].color.as_str() {
            "accent" => t.primary,
            "second" => t.secondary,
            "alert" => t.alert,
            hex => config::parse_color(hex).unwrap_or(role),
        }
    }

    /// The row of the list at `at`, on the card `rect`, of those `s` shows,
    /// by its place among every row that matches: none on a heading, or on a
    /// line between two rows.
    fn row_at(&self, s: &State, at: Point, [p0, p1]: [Point; 2]) -> Option<usize> {
        let inside = at.x >= p0.x + self.grown(SIDE) && at.x <= p1.x - self.grown(SIDE);
        if !inside {
            return None;
        }
        let y = at.y - p0.y - self.list_top();
        let (row, ..) = (self.laid_out(s)).find(|&(_, top, bottom)| top <= y && y < bottom)?;
        s.can_choose(row).then_some(row)
    }

    /// Where the list starts below the card's top: below its grip, and
    /// below the field where the card holds it.
    fn list_top(&self) -> f32 {
        let field = if self.inline() {
            self.grown(FIELD) + self.grown(6.0)
        } else {
            0.0
        };
        self.grown(TOP) + field
    }
}

impl Launcher {
    /// What its field finds without a sign.
    fn finds(&self) -> &'static str {
        match self.windows.enabled && !self.apart() {
            true => "an app or a window",
            false => "an app",
        }
    }

    /// Whether the windows are found only after their sign.
    fn apart(&self) -> bool {
        self.windows.enabled && self.windows.list == WindowList::Sign
    }

    /// Whether sums are worked out only after their sign.
    fn signed(&self) -> bool {
        self.sums.enabled && self.sums.sign
    }
}

impl Widget for Launcher {
    fn name(&self) -> &'static str {
        NAME
    }

    /// What its field finds, and the signs that start its other modes.
    fn hover_line(&self, _now: &Zoned) -> Option<Line> {
        let signs = match (self.apart(), self.signed()) {
            (false, false) => "! or :",
            (true, false) => "!, : or @",
            (false, true) => "!, : or =",
            (true, true) => "!, :, @ or =",
        };
        Some(
            Line::new()
                .figure(
                    Mark::Symbol(Symbol::Search),
                    Tone::Accent,
                    "",
                    format!("Find {}", self.finds()),
                )
                .figure(None, Tone::Second, "Start with", signs),
        )
    }

    /// What its field finds, and what each sign that starts a mode runs.
    fn hover_card(&self, _now: &Zoned) -> Option<Card> {
        // In one row together, as a card has room for no more.
        let more = match (self.apart(), self.signed()) {
            (false, false) => None,
            (true, false) => Some(("@", "Start with @", "find a window")),
            (false, true) => Some(("=", "Start with =", "work out a sum")),
            (true, true) => Some(("@", "With @ or =", "a window or a sum")),
        };
        let card = Card::new("Launcher")
            .aside("click to open")
            .row(
                Mark::Symbol(Symbol::Search),
                Tone::Accent,
                "Type",
                format!("find {}", self.finds()),
            )
            .row(
                Mark::Sign("!"),
                Tone::Second,
                "Start with !",
                "run a command",
            )
            .row(
                Mark::Sign(":"),
                Tone::Alert,
                "Start with :",
                "tonish's commands",
            );
        Some(match more {
            Some((sign, label, value)) => card.row(Mark::Sign(sign), Tone::Accent, label, value),
            None => card,
        })
    }

    /// None, so that this form shows no hover: it has no picture to show,
    /// and a press opens its field, which says the rest.
    fn hover_pictures(&self, _now: &Zoned) -> Option<Card> {
        None
    }

    /// The glass's, or none without it, however far the field has opened:
    /// the field grows over the widgets beside it rather than pushing them.
    fn length(&self) -> f32 {
        self.length
    }

    /// The icon, which takes the mode's colour while it is open where the
    /// card holds the field. The field on the bar is `draw_on_bar`'s, since
    /// its room depends on what else the bar holds.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        if !self.icon {
            return;
        }
        let t = pen.theme;
        let s = state();
        let color = if !self.along() && s.here() && s.opened.is_some() {
            self.color(t, s.mode())
        } else {
            pen.icons.rest(t)
        };
        self.icon(scene, pen, center, color);
    }

    /// While the field opens or closes along the bar.
    fn moving(&self) -> bool {
        let s = state();
        self.along() && s.here() && s.unrolling()
    }

    /// What is typed, `open` while the field is empty, or `closed`: a
    /// message's answer is never empty, which would read as none.
    fn show(&self, _now: &Zoned) -> String {
        let s = state();
        match s.typed() {
            _ if s.opened.is_none() => "closed".into(),
            typed if typed.is_empty() => "open".into(),
            typed => typed,
        }
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::BUTTON;
        (self.grown(x), self.grown(y))
    }

    /// As tall as what the list shows, which stays as tall as the list
    /// moves along; on the bar, one row while it shows nothing, folded into
    /// it; holding the field, the field alone.
    fn panel_size(&self) -> (f32, f32) {
        let rows = self.list_height(&state());
        if self.inline() {
            let list = if rows > 0.0 {
                self.grown(6.0) + rows
            } else {
                0.0
            };
            (self.width, self.grown(TOP + FIELD + BOTTOM) + list)
        } else {
            let rows = if rows > 0.0 { rows } else { self.row() };
            (self.width, self.grown(TOP + BOTTOM) + rows)
        }
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if fade <= 0.0 {
            return;
        }
        let [p0, p1] = rect;
        let s = state();
        let before = scene.set_window(Some(Window::new(rect)));
        if self.inline() {
            let side = self.grown(SIDE);
            let cy = p0.y + self.grown(TOP) + self.grown(FIELD) / 2.0;
            let h = self.grown(FIELD) - self.grown(8.0);
            self.draw_field(scene, pen, &s, (p0.x + side, p1.x - side), cy, h, fade);
        }
        let hovered = pointer.and_then(|at| self.row_at(&s, at, rect));
        self.draw_rows(scene, pen, &s, rect, hovered, fade);
        scene.set_window(before);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let row = self.row_at(&state(), at, rect);
        row.map_or(Pressed::Nothing, state::press)
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.row_at(&state(), at, rect).is_some()
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        close();
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}
