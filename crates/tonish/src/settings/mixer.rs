//! Any colour, in the sheet of colours under Yours: a square of saturation
//! across and brightness up at one hue, a strip of the hues beside it,
//! under them the buttons that change the colour in steps, in `steps.rs`,
//! and under those the colour's hex and a button that keeps it among the
//! user's own colours, or takes it out again.
//!
//! The square and the strip are pixels the shell works out, drawn as a
//! [`Bitmap`], because the renderer has no gradients, and a bitmap stays on
//! the GPU as a texture from frame to frame.

use std::sync::Arc;

use renderer::{Bitmap, Circle, Pixmap, Point, Rgba};

use super::areas::{Control, row_of};
use super::draw::Card;
use super::field::{Edit, Field, Said};
use super::layout::{Hit, contains, rect};
use super::steps::{self, Stepper};
use super::*;
use crate::changes::Value;
use crate::config::{self, Config, PALETTE, color_text, parse_paint};
use crate::widgets::Align;
use crate::widgets::icon_badge;

/// The square's height, the strip's width, the room between them and under
/// them, and the line under the steps' buttons: its height and the hex's
/// field's width, wide enough for a hex with its opacity; and the line
/// under that, for what the hex typed comes to.
const SQUARE: f32 = 120.0;
const STRIP: f32 = 22.0;
const GAP: f32 = 8.0;
const LINE: f32 = 24.0;
const FIELD: f32 = 96.0;
const SAID: f32 = 16.0;
/// The square's and the strip's corners, and a knob's radius.
const RADIUS: f32 = 8.0;
const KNOB: f32 = 6.0;

/// A colour as the picker holds it, rather than as RGB, which forgets the
/// hue of a grey: the square dragged to its bottom edge would otherwise
/// turn the strip back to red. `h` in degrees, `s` and `v` from 0 to 1,
/// and `a`, its opacity, from 0 to 1, which the square and the strip leave
/// as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hsv {
    pub(super) h: f32,
    pub(super) s: f32,
    pub(super) v: f32,
    pub(super) a: f32,
}

impl Hsv {
    pub(super) fn of(c: Rgba) -> Self {
        let [r, g, b] = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        let s = if max == 0.0 { 0.0 } else { d / max };
        let a = f32::from(c.a) / 255.0;
        Self { h, s, v: max, a }
    }

    /// `c`, at this one's hue where `c` is a grey and has none, so that a
    /// step to a grey leaves the strip where it is.
    pub(super) fn at(self, c: Rgba) -> Self {
        let to = Self::of(c);
        if to.s == 0.0 {
            Self { h: self.h, ..to }
        } else {
            to
        }
    }

    pub(super) fn rgba(self) -> Rgba {
        let [r, g, b] = rgb(self.h, self.s, self.v);
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgba::from_rgb(byte(r), byte(g), byte(b), self.a)
    }
}

fn rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

/// The part of the picker held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mix {
    Square,
    Strip,
}

/// The picker as laid out in the sheet: the square, the strip, the steps'
/// buttons, the hex's field and the button.
#[derive(Clone, Copy, Debug)]
pub(super) struct Picker {
    pub(super) square: [Point; 2],
    pub(super) strip: [Point; 2],
    pub(super) stepper: Stepper,
    pub(super) field: [Point; 2],
    pub(super) keep: [Point; 2],
}

/// The picker from `x0` to `x1` across, from `top` down, and where it
/// ends.
pub(super) fn lay(x0: f32, x1: f32, top: f32) -> (Picker, f32) {
    let bottom = top + SQUARE;
    let (stepper, bottom_of_steps) = steps::lay(x0, x1, bottom + GAP);
    let line = bottom_of_steps + GAP;
    let picker = Picker {
        square: rect(x0, top, x1 - STRIP - GAP, bottom),
        strip: rect(x1 - STRIP, top, x1, bottom),
        stepper,
        field: rect(x0, line, x0 + FIELD, line + LINE),
        keep: rect(x0 + FIELD + GAP, line, x1, line + LINE),
    };
    (picker, line + LINE + SAID)
}

impl Picker {
    /// What is at `local`.
    pub(super) fn hit(&self, local: (f32, f32)) -> Option<Hit> {
        // A little past the square's and the strip's edges, where a knob
        // dragged to the very end is let go of.
        let grown = |[a, b]: [Point; 2]| rect(a.x - 4.0, a.y - 4.0, b.x + 4.0, b.y + 4.0);
        if contains(grown(self.square), local) {
            Some(Hit::Mix(Mix::Square))
        } else if contains(grown(self.strip), local) {
            Some(Hit::Mix(Mix::Strip))
        } else if contains(self.field, local) {
            Some(Hit::HexField)
        } else if contains(self.keep, local) {
            Some(Hit::Keep)
        } else {
            self.stepper.hit(local)
        }
    }

    /// `hsv` with the part `part` moved to `local`, as far as its ends.
    fn moved(&self, hsv: Hsv, part: Mix, (x, y): (f32, f32)) -> Hsv {
        let share = |v: f32, a: f32, b: f32| ((v - a) / (b - a)).clamp(0.0, 1.0);
        match part {
            Mix::Square => {
                let [a, b] = self.square;
                Hsv {
                    s: share(x, a.x, b.x),
                    v: 1.0 - share(y, a.y, b.y),
                    ..hsv
                }
            }
            Mix::Strip => {
                let [a, b] = self.strip;
                Hsv {
                    h: 360.0 * share(y, a.y, b.y),
                    ..hsv
                }
            }
        }
    }
}

/// How much of the physical pixel at `(x, y)`, from a box `w` by `h`, is
/// inside it with its corners rounded `r`, all in physical pixels.
fn coverage((x, y): (usize, usize), (w, h): (usize, usize), r: f32) -> f32 {
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let (w, h) = (w as f32, h as f32);
    let dx = (r - cx).max(cx - (w - r)).max(0.0);
    let dy = (r - cy).max(cy - (h - r)).max(0.0);
    (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
}

/// `size` physical pixels, each the colour `at` gives its place from 0 to
/// 1 across and down, with its corners rounded `r` physical pixels.
fn pixels(size: (usize, usize), r: f32, at: impl Fn(f32, f32) -> [f32; 3]) -> Arc<Pixmap> {
    let (w, h) = size;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let [r0, g0, b0] = at(
                x as f32 / (w - 1).max(1) as f32,
                y as f32 / (h - 1).max(1) as f32,
            );
            let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
            let a = coverage((x, y), size, r);
            rgba.extend([byte(r0), byte(g0), byte(b0), byte(a)]);
        }
    }
    Pixmap::new(size, rgba)
}

/// The square's and the strip's pixels as last drawn: at the hue the square
/// shows, each at its size in physical pixels, worked out again only when
/// those change.
#[derive(Debug)]
pub(super) struct Swatches {
    hue: f32,
    square: ((usize, usize), Arc<Pixmap>),
    strip: ((usize, usize), Arc<Pixmap>),
}

/// `[a, b]` in whole physical pixels at `scale`.
fn physical([a, b]: [Point; 2], scale: f32) -> (usize, usize) {
    let px = |v: f32| (v * scale).round().max(1.0) as usize;
    (px(b.x - a.x), px(b.y - a.y))
}

impl Swatches {
    fn new(hue: f32, square: (usize, usize), strip: (usize, usize), r: f32) -> Self {
        Self {
            hue,
            square: (square, square_pixels(hue, square, r)),
            strip: (strip, pixels(strip, r, |_, y| rgb(360.0 * y, 1.0, 1.0))),
        }
    }
}

fn square_pixels(hue: f32, size: (usize, usize), r: f32) -> Arc<Pixmap> {
    pixels(size, r, |x, y| rgb(hue, x, 1.0 - y))
}

impl Settings {
    /// The colour row `path` has now, which the picker opens at.
    fn colour_now(&self, path: &str, config: &Config) -> Rgba {
        let Some(row) = row_of(path) else {
            return self.scheme().primary;
        };
        let theme = self.colours_of(row.control);
        let place = match row.control {
            Control::Paint(role) => super::paints::scheme_colour(&theme, role),
            Control::Override { role, .. } => role.of(&theme),
            Control::Badge(kind) => icon_badge::role(kind).of(&theme),
            _ => theme.on_surface,
        };
        parse_paint((row.get)(config).text())
            .unwrap_or_default()
            .resolve(&theme, place)
    }

    /// The + opens the picker at row `path`'s colour, or closes it.
    pub(super) fn toggle_mixer(&mut self, path: &str, config: &Config) -> Response {
        match self.mixing {
            Some(_) => self.close_mixer(),
            None => self.mixing = Some(Hsv::of(self.colour_now(path, config))),
        }
        Response::Redraw
    }

    /// Closes the picker, and lets go of its pixels and of the hex typed.
    pub(super) fn close_mixer(&mut self) {
        self.mixing = None;
        self.stepped_from = None;
        self.held_mix = None;
        self.swatches = None;
        if self.editing.as_ref().is_some_and(|e| e.field == Field::Hex) {
            self.editing = None;
        }
    }

    /// A press at `local` on the hex's field in the sheet `sheet` for row
    /// `path`: it is typed into, from the end of the colour's hex, or
    /// where it is already, its caret moves.
    pub(super) fn press_hex(
        &mut self,
        path: &'static str,
        local: (f32, f32),
        sheet: [Point; 2],
    ) -> Response {
        let (Some(hsv), Some(picker)) = (self.mixing, self.laid_sheet(sheet).picker) else {
            return Response::Nothing;
        };
        if self.editing.is_some() {
            self.move_caret(local.0 - (picker.field[0].x + self.m.field_pad()));
            return Response::Redraw;
        }
        let text = color_text(hsv.rgba()).chars().collect();
        self.editing = Some(Edit::new(path, Field::Hex, text));
        Response::Redraw
    }

    /// The hex typed sets its row's colour and moves the picker to it, if
    /// it is a colour. Wrong, it says so and stays, or with `!stay`, goes.
    pub(super) fn commit_hex(&mut self, edit: Edit, stay: bool) -> Response {
        match hex(&edit.typing.text()) {
            Ok(c) => {
                if self.mixing.is_some() {
                    self.mixing = Some(Hsv::of(c));
                }
                Response::Change(vec![(edit.path, Value::Text(color_text(c)))])
            }
            Err(wrong) if stay => {
                self.editing = Some(Edit {
                    wrong: Some(wrong),
                    ..edit
                });
                Response::Redraw
            }
            Err(_) => Response::Redraw,
        }
    }

    /// A press on the picker's `part` at `local` in the sheet `sheet`: it
    /// is held, and its knob goes there.
    pub(super) fn press_mix(
        &mut self,
        part: Mix,
        local: (f32, f32),
        sheet: [Point; 2],
    ) -> Response {
        self.held_mix = Some(part);
        self.mix_to(part, local, sheet);
        Response::Redraw
    }

    /// The knob of `part` to `local`. Returns whether the colour changed.
    pub(super) fn mix_to(&mut self, part: Mix, local: (f32, f32), sheet: [Point; 2]) -> bool {
        let (Some(hsv), Some(picker)) = (self.mixing, self.laid_sheet(sheet).picker) else {
            return false;
        };
        let now = picker.moved(hsv, part, local);
        self.mixing = Some(now);
        now != hsv
    }

    /// The picker let go: the row whose sheet is open takes its colour.
    pub(super) fn let_go_mix(&mut self) -> Response {
        match (self.held_mix.take(), self.mixing, self.painting) {
            (Some(_), Some(hsv), Some(path)) => {
                Response::Change(vec![(path, Value::Text(color_text(hsv.rgba())))])
            }
            _ => Response::Nothing,
        }
    }

    /// The user's colours for the scheme with the picker's added, or
    /// without it where it is one of them already; none where it isn't and
    /// they are as many as are kept.
    fn kept(&self, config: &Config) -> Option<Vec<Rgba>> {
        let c = self.mixing?.rgba();
        let mut yours = yours(config).to_vec();
        match yours.iter().position(|&y| y == c) {
            Some(i) => {
                yours.remove(i);
            }
            None if yours.len() >= PALETTE => return None,
            None => yours.push(c),
        }
        Some(yours)
    }

    /// Keep among yours: the picker's colour joins the user's for the
    /// scheme, or leaves them. The other schemes' stay as they are.
    pub(super) fn keep(&self, config: &Config) -> Response {
        let Some(yours) = self.kept(config) else {
            return Response::Nothing;
        };
        let yours = yours.into_iter().map(color_text).collect();
        let lists = [(config.theme.scheme.clone(), yours)].into();
        Response::Change(vec![("theme.palette", Value::Lists(lists))])
    }

    /// The picker at `picker`, at the colour it holds, with its knobs.
    pub(super) fn draw_mixer(&mut self, card: &mut Card, picker: Picker, config: &Config) {
        let Some(hsv) = self.mixing else {
            return;
        };
        let scale = card.pen.scale;
        let (square, strip) = (
            physical(picker.square, scale),
            physical(picker.strip, scale),
        );
        let r = RADIUS * scale;
        // At another size, as at another scale, both again.
        if (self.swatches.as_ref()).is_some_and(|s| s.square.0 != square || s.strip.0 != strip) {
            self.swatches = None;
        }
        let swatches =
            (self.swatches).get_or_insert_with(|| Swatches::new(hsv.h, square, strip, r));
        if swatches.hue != hsv.h {
            swatches.hue = hsv.h;
            swatches.square.1 = square_pixels(hsv.h, square, r);
        }
        for (pixmap, [a, _]) in [
            (swatches.square.1.clone(), picker.square),
            (swatches.strip.1.clone(), picker.strip),
        ] {
            card.scene
                .push(Bitmap::new(pixmap, card.at(a.x, a.y), scale, card.fade));
        }
        let along = |[a, b]: [Point; 2], x: f32, y: f32| {
            Point::new(a.x + (b.x - a.x) * x, a.y + (b.y - a.y) * y)
        };
        let knob = along(picker.square, hsv.s, 1.0 - hsv.v);
        draw_knob(card, knob, hsv.rgba());
        let on_strip = along(picker.strip, 0.5, hsv.h / 360.0);
        draw_knob(
            card,
            on_strip,
            Hsv {
                s: 1.0,
                v: 1.0,
                ..hsv
            }
            .rgba(),
        );
        self.draw_steps(card, picker.stepper, hsv.rgba());
        let width = picker.strip[1].x - picker.square[0].x;
        if let Some(carets) = self.draw_hex(card, picker.field, hsv.rgba(), width) {
            self.carets = carets;
        }
        let (word, live) = match self.kept(config) {
            Some(kept) if kept.len() < yours(config).len() => ("Remove from yours", true),
            Some(_) => ("Keep among yours", true),
            None => ("Yours is full", false),
        };
        let lit = live && self.lit(Hit::Keep);
        let fill = if !live {
            card.ink(0.04)
        } else if lit {
            card.accent(0.3)
        } else {
            card.accent(0.18)
        };
        card.fill(picker.keep, 7.0, fill);
        let [k0, k1] = picker.keep;
        let at = card.at((k0.x + k1.x) / 2.0, (k0.y + k1.y) / 2.0);
        let ink = card.ink(if live { 0.9 } else { 0.4 });
        card.write(word, at, Align::Middle, self.m.small(), ink);
    }

    /// The picker's colour `c` as the settings write it, in a field that
    /// takes another typed, and under it, while one is, what it comes to,
    /// as wide as the picker, `width`. Returns where the caret goes, as
    /// [`Settings::draw_box`] does.
    fn draw_hex(
        &self,
        card: &mut Card,
        field: [Point; 2],
        c: Rgba,
        width: f32,
    ) -> Option<Vec<f32>> {
        let edit = (self.editing.as_ref()).filter(|e| e.field == Field::Hex);
        let chars: Vec<char> = match edit {
            Some(e) => e.typing.text.clone(),
            None => color_text(c).chars().collect(),
        };
        let typed: String = chars.iter().collect();
        let wrong = edit.and_then(|e| e.wrong.clone());
        let (text, loud) = match (wrong, edit.map(|_| hex(&typed))) {
            (Some(wrong), _) => (wrong, true),
            (None, Some(Ok(_))) => ("Enter sets it, Escape leaves it".to_owned(), false),
            (None, Some(Err(wrong))) => (wrong, false),
            (None, None) => (String::new(), false),
        };
        let said = Said { text, loud, width };
        let lit = self.lit(Hit::HexField);
        self.draw_box(card, field, (&chars, edit.map(|e| &e.typing)), lit, said)
    }
}

/// The user's own colours for the scheme the settings name.
fn yours(config: &Config) -> &[Rgba] {
    config.theme.palette.of(&config.theme.scheme)
}

/// `text` as a colour, or what is wrong with it.
fn hex(text: &str) -> Result<Rgba, String> {
    config::parse_color(text.trim()).ok_or_else(|| "a colour is #rrggbb, or #rrggbbaa".to_owned())
}

/// A knob in `color` at `at` in the window, ringed in white with a dark
/// edge, which shows on any colour under it.
fn draw_knob(card: &mut Card, at: Point, color: Rgba) {
    let (center, fade) = (card.at(at.x, at.y), card.fade);
    for (r, c) in [
        (KNOB + 1.0, Rgba::from_hex(0x000000, 0.5 * fade)),
        (KNOB, Rgba::from_hex(0xffffff, fade)),
        (KNOB - 2.0, color.alpha(fade)),
    ] {
        card.scene.push(Circle {
            center,
            r,
            color: c,
        });
    }
}
