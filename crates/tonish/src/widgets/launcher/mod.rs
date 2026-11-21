//! The launcher: an icon on the bar, which a click opens into a field to
//! type into, with what matches it in the card below. It has three modes,
//! by what is typed first: apps by their names, as their desktop files
//! describe them; after a `!`, a command for bash; after a `:`, the shell's
//! own command line. Each has its colour, its tag in the field, the most
//! rows it shows, and the commands of the last two are kept.
//!
//! The field lies along a bar along the top, or, on a bar down a side or
//! where the settings ask, in the card, which then drops from the top of
//! the monitor or floats in its middle.

pub(crate) mod apps;
mod command;
mod draw;
mod history;
mod run;
mod state;
#[cfg(test)]
mod tests;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Rgba, Scene, Window};

use super::{Fit, Pen, Pressed, Widget};
use crate::config::{self, LauncherPosition};
use crate::icons::symbols::Symbols;
use crate::panel::{Orientation, Part};
use crate::theme::Theme;
pub use command::Act;
use state::state;
pub use state::{
    Typed, close, drawing_on, key, moving, open, output, placement, start_command, tucks,
};

pub const NAME: &str = "launcher";

/// At the shipped text size, [`fonts::SHIPPED`](crate::fonts::SHIPPED): a row of the list with its description and without; the
/// room above the rows, for the heading every panel has, below them and at
/// their sides; and the field's band in a card that holds it.
const ROW_TALL: f32 = 44.0;
const ROW_SHORT: f32 = 32.0;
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
    /// has no room for the field along it.
    fn of(settings: &config::LauncherSettings, vertical: bool) -> Self {
        let position = if vertical {
            settings.position.vertical
        } else {
            settings.position.horizontal
        };
        match (position, vertical) {
            (LauncherPosition::Center, _) => Self::Center,
            (LauncherPosition::Top, _) | (LauncherPosition::Bar, true) => Self::Top,
            (LauncherPosition::Bar, false) => Self::Bar,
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
    /// The part of the bar it is in, which the field opens away from the
    /// end of: from the start toward the middle, from the end toward it,
    /// and from the middle both ways.
    pub toward: Part,
    /// Without it, the widget takes no room on the bar, and the field
    /// unrolls from its left end, since there is no icon to grow out of.
    icon: bool,
    width: f32,
    placeholder: String,
    descriptions: bool,
    tiles: bool,
    border: f32,
    fill: f32,
    /// Each mode's, by [`Mode`].
    looks: [Look; 3],
    placement: Placement,
}

/// What the launcher finds and runs, and where its card opens, follows
/// `settings` from now, on a bar fitted to `fit`.
pub fn configure(settings: &config::LauncherSettings, fit: Fit) {
    let vertical = fit.orientation == Orientation::Vertical;
    let placement = Placement::of(settings, vertical);
    state().configure(settings, placement, vertical);
}

impl Launcher {
    /// How far across the bar it reaches: its glass, or a line of the bar's
    /// text where that reaches further, as for every widget with an icon.
    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    /// One drawn as `settings` have it. What it finds and runs follows
    /// the bar's, which [`configure`] sets, since the settings panel draws
    /// launchers of its own, on a bar that runs along the top wherever the
    /// real one runs.
    pub fn new(
        settings: &config::LauncherSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
    ) -> Self {
        let k = fit.scale(symbols.side.max(size * super::LINE));
        let placement = Placement::of(settings, fit.orientation == Orientation::Vertical);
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
            toward: Part::Start,
            icon: settings.icon,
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
            ],
            placement,
        }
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

    /// The field's ends along the bar, opened by `g`, around the widget
    /// whose middle is at `c` along it.
    fn field(&self, c: f32, g: f32) -> (f32, f32) {
        let (a, b) = (c - self.length / 2.0, c + self.length / 2.0);
        let w = self.width;
        let (ta, tb) = match self.toward {
            Part::Start => (a, a + w),
            Part::End => (b - w, b),
            Part::Middle => (c - w / 2.0, c + w / 2.0),
        };
        if !self.icon {
            return (ta, ta + w * g);
        }
        (a + (ta - a) * g, b + (tb - b) * g)
    }

    /// Mode `mode`'s colour: one of the scheme's, by its role, or its own,
    /// which falls back on the mode's role where it cannot be read.
    fn color(&self, t: &Theme, mode: Mode) -> Rgba {
        let role = [t.primary, t.alert, t.secondary][mode as usize];
        match self.looks[mode as usize].color.as_str() {
            "accent" => t.primary,
            "second" => t.secondary,
            "alert" => t.alert,
            hex => config::parse_color(hex).unwrap_or(role),
        }
    }

    /// The row of the list at `at`, on the card `rect`, of `rows`.
    fn row_at(&self, rows: usize, at: Point, [p0, p1]: [Point; 2]) -> Option<usize> {
        let top = p0.y + self.list_top();
        let i = ((at.y - top) / self.row()).floor();
        let inside = at.x >= p0.x + self.grown(SIDE) && at.x <= p1.x - self.grown(SIDE);
        (inside && i >= 0.0 && (i as usize) < rows).then_some(i as usize)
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

impl Widget for Launcher {
    fn name(&self) -> &'static str {
        NAME
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::icons::symbols::Symbol;
        // What the field takes, by the signs that start each mode.
        Some(
            super::Hover::lead(
                Mark::Symbol(Symbol::Search),
                Tone::Accent,
                "Launcher",
                "apps",
            )
            .fact(Mark::Sign("!"), Tone::Second, "run a command", "")
            .fact(Mark::Sign(":"), Tone::Alert, "tonish's command line", ""),
        )
    }

    fn length(&self) -> f32 {
        self.length
    }

    /// The icon, and on a bar along the top that holds the field, the
    /// field as it opens along it. Where the card holds the field, the icon
    /// takes the mode's colour while it is open.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let t = pen.theme;
        let s = state();
        let here = s.here();
        if self.inline() || self.orientation != Orientation::Horizontal {
            if !self.icon {
                return;
            }
            let color = if here && s.opened.is_some() {
                self.color(t, s.mode())
            } else {
                pen.icons.rest(t)
            };
            self.icon(scene, pen, center, color);
            return;
        }
        let g = if here { s.openness() } else { 0.0 };
        if g <= 0.0 {
            if self.icon {
                self.icon(scene, pen, center, pen.icons.rest(t));
            }
            return;
        }
        let (x0, x1) = self.field(center.x, g);
        let h = self.across.min(self.grown(26.0)).max(12.0);
        // Unrolling from nothing, it fades in faster than it opens, or it
        // would read as a fade rather than a movement.
        let fade = if self.icon { g } else { (g * 2.0).min(1.0) };
        self.draw_field(scene, pen, &s, (x0, x1), center.y, h, fade);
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

    /// As tall as what the list shows; on the bar, one row while it shows
    /// nothing, folded into it; holding the field, the field alone.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let rows = state().rows();
        if self.inline() {
            let list = if rows > 0 {
                self.grown(6.0) + rows as f32 * self.row()
            } else {
                0.0
            };
            (self.width, self.grown(TOP + FIELD + BOTTOM) + list)
        } else {
            let h = self.grown(TOP + BOTTOM) + rows.max(1) as f32 * self.row();
            (self.width, h)
        }
    }

    fn panel_offset(&self) -> f32 {
        if self.inline() || self.orientation != Orientation::Horizontal {
            return 0.0;
        }
        let (a, b) = self.field(0.0, 1.0);
        (a + b) / 2.0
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
        let hovered = pointer.and_then(|at| self.row_at(s.rows(), at, rect));
        self.draw_rows(scene, pen, &s, rect, hovered, fade);
        scene.set_window(before);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2]) -> Pressed {
        let rows = state().rows();
        self.row_at(rows, at, rect)
            .map_or(Pressed::Nothing, state::press)
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.row_at(state().rows(), at, rect).is_some()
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
