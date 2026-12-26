use engine::Key;
use jiff::fmt::strtime;
use renderer::{Point, RoundedRect};

use super::areas::{Check, Control, Row, row_of};
use super::draw::{Card, draw_said};
use super::layout::{Hit, Placed, button_rect, command_said, field_rect, label_x};
use super::*;
use crate::changes::Value;
use crate::clipboard::{self, To};
use crate::config::Config;
use crate::fonts::Family;
use crate::typing::{Keyed, Typing};
use crate::widgets::Align;

/// The rounding of a text field's corners, the find bar's too.
pub(super) const ROUND: f32 = 6.0;

/// A text field as it is typed into: its row's path, which of the row's
/// fields it is, what is typed, whose text shows a line break as `\n`, and
/// what is wrong with the text, once Enter found it wrong.
#[derive(Clone, Debug)]
pub(super) struct Edit {
    pub(super) path: &'static str,
    pub(super) field: Field,
    pub(super) typing: Typing,
    pub(super) wrong: Option<String>,
}

/// Which field of a row is typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    /// The row's own, for a setting of text.
    Row,
    /// The hex of the picker of any colour, in the sheet of colours the
    /// row's button opened.
    Hex,
    /// The name of the profile on line `usize` of the profiles' sheet.
    Profile(usize),
    /// The find bar's, which finds a setting.
    Search,
}

/// What a field says under it, as wide as `width`: what its text comes
/// to, or what is wrong with it, `loud` once Enter found it wrong.
pub(super) struct Said {
    pub(super) text: String,
    pub(super) loud: bool,
    pub(super) width: f32,
}

impl Edit {
    /// Field `field` of row `path` typed into, from the end of `text`.
    pub(super) fn new(path: &'static str, field: Field, text: Vec<char>) -> Self {
        Self {
            path,
            field,
            typing: Typing::new(text),
            wrong: None,
        }
    }

    /// Where a press keeps it going, rather than setting what it says.
    pub(super) fn hit(&self) -> Hit {
        match self.field {
            Field::Row => Hit::Field(self.path),
            Field::Hex => Hit::HexField,
            Field::Profile(_) => Hit::ProfileField,
            Field::Search => Hit::Search,
        }
    }
}

/// As a field shows a setting's text: a line break, which a field has no
/// room for, as `\n`.
pub(super) fn escape(value: &Value) -> Vec<char> {
    value.text().replace('\n', "\\n").chars().collect()
}

pub(super) fn unescape(chars: &[char]) -> String {
    chars.iter().collect::<String>().replace("\\n", "\n")
}

/// What the file chooser's `files` for setting `path` set, with the
/// settings `config`: a path's field takes the first, as though it were
/// typed, and the NZXT pictures every one they don't hold yet.
pub(crate) fn chosen(
    path: &str,
    files: Vec<String>,
    config: &Config,
) -> Result<Vec<(&'static str, Value)>, String> {
    if path == super::nzxt::PICTURES {
        return super::nzxt::added(&config.nzxt.pictures, files);
    }
    typed(path, files.into_iter().next().unwrap_or_default())
}

/// What `text` typed into the field of row `path` sets, where the row's
/// check takes it, or what is wrong with it: the same whether it was typed
/// or the file chooser chose it.
fn typed(path: &str, text: String) -> Result<Vec<(&'static str, Value)>, String> {
    let row = row_of(path).ok_or_else(|| format!("there is no setting {path}"))?;
    let check = (row.control.check()).ok_or_else(|| format!("{path} takes no text"))?;
    check(&text)?;
    Ok(vec![(row.path, Value::Text(text))])
}

impl Settings {
    /// A text field, with `value` in it or what is being typed into it, and
    /// under it what `check` says of that: what it shows, or what is wrong
    /// with it. Returns where the caret goes between its characters, from
    /// its text's start, while it is typed into.
    pub(super) fn draw_field(
        &self,
        card: &mut Card,
        p: &Placed,
        (value, check): (&Value, Check),
        lit: bool,
    ) -> Option<Vec<f32>> {
        let (edit, chars) = self.field_chars(p, value);
        let failed =
            crate::chooser::failed(p.row.path).map(|why| format!("Choosing failed: {why}"));
        let does = match p.row.control {
            Control::Path(_, choose) => choose.does(),
            _ => "Shows",
        };
        let (text, loud) = match (
            edit.and_then(|e| e.wrong.clone()).or(failed),
            check(&unescape(&chars)),
        ) {
            (Some(wrong), _) => (wrong, true),
            (None, Ok(shows)) => (format!("{does} {shows}"), false),
            (None, Err(wrong)) => (wrong, false),
        };
        let r = field_rect(p);
        // A path's line runs on under its button, as wide as the room the
        // field would have had without it.
        let end = match p.row.control {
            Control::Path(..) => button_rect(p)[1].x,
            _ => r[1].x,
        };
        let said = Said {
            text,
            loud,
            width: end - r[0].x,
        };
        self.draw_box(card, r, (&chars, edit.map(|e| &e.typing)), lit, said)
    }

    /// Command row `p`'s field, with `value` in it or what is being typed
    /// into it, and under it what the row does, or in its place, loud, what
    /// `check` finds wrong with the text. A command shows itself alone,
    /// which is what runs, and an empty one what `check` says of it, faint,
    /// as the find bar shows what it is for. Returns where the caret
    /// goes, as [`Settings::draw_field`] does.
    pub(super) fn draw_command(
        &self,
        card: &mut Card,
        p: &Placed,
        (value, check): (&Value, Check),
        lit: bool,
    ) -> Option<Vec<f32>> {
        let (edit, chars) = self.field_chars(p, value);
        let typing = edit.map(|e| &e.typing);
        let wrong = (edit.and_then(|e| e.wrong.clone())).or_else(|| check(&unescape(&chars)).err());
        let r @ [r0, r1] = field_rect(p);
        let said = Said {
            text: String::new(),
            loud: false,
            width: 0.0,
        };
        let carets = self.draw_box(card, r, (&chars, typing), lit, said);
        if typing.is_none()
            && chars.is_empty()
            && let Ok(empty) = check("")
        {
            let at = card.at(r0.x + self.m.field_pad(), (r0.y + r1.y) / 2.0);
            let size = self.m.field_text();
            card.write(&empty, at, Align::Start, size, card.ink(0.4));
        }
        let top = card.at(label_x(p), command_said(p));
        let words = self.words(p.row, (p.group[0].x, p.group[1].x));
        match wrong {
            Some(wrong) => {
                let size = self.m.about_size();
                let wrong = (card.pen).fit_in(Family::Sans, &wrong, words, size);
                let at = Point::new(top.x, top.y + self.m.about_line() / 2.0);
                card.write(&wrong, at, Align::Start, size, card.accent(1.0));
            }
            None => draw_said(card, p, top, words),
        }
        carets
    }

    /// Whether row `p`'s own field is typed into, and the characters it
    /// holds: those typed, or `value`'s.
    fn field_chars(&self, p: &Placed, value: &Value) -> (Option<&Edit>, Vec<char>) {
        let edit =
            (self.editing.as_ref()).filter(|e| e.path == p.row.path && e.field == Field::Row);
        let chars = match edit {
            Some(e) => e.typing.text.clone(),
            None => escape(value),
        };
        (edit, chars)
    }

    /// A text field in the box `r`, with `chars` in it, and while it is
    /// typed into, `typing`'s caret or selection; under it what it says.
    /// Returns where the caret goes between its characters, from its text's
    /// start, while it is typed into.
    pub(super) fn draw_box(
        &self,
        card: &mut Card,
        r: [Point; 2],
        (chars, typing): (&[char], Option<&Typing>),
        lit: bool,
        said: Said,
    ) -> Option<Vec<f32>> {
        let a = if lit || typing.is_some() { 0.1 } else { 0.06 };
        card.fill(r, ROUND, card.ink(a));
        if typing.is_some() {
            card.ring(r, [ROUND; 4], 1.2, card.accent(1.0));
        }
        self.draw_text(card, r, (chars, typing), said)
    }

    /// What a text field in the box `r` holds, without the box, as
    /// [`Settings::draw_box`] draws it in one.
    pub(super) fn draw_text(
        &self,
        card: &mut Card,
        [r0, r1]: [Point; 2],
        (chars, typing): (&[char], Option<&Typing>),
        said: Said,
    ) -> Option<Vec<f32>> {
        let caret = typing.map(|t| t.caret);
        let selected = typing.and_then(Typing::selected);
        // Where each gap between characters is, from the text's start, and
        // the part of a text too long for the field that shows: the caret's
        // part, typed into, and else its end, which of a path is the file's
        // name, after an ellipsis that marks the cut.
        let mut gaps = vec![0.0f32];
        let mut line = String::new();
        for c in chars {
            line.push(*c);
            gaps.push(card.pen.width(&line, self.m.field_text()));
        }
        let room = r1.x - r0.x - 2.0 * self.m.field_pad();
        let n = chars.len();
        let cut = caret.is_none() && gaps[n] > room;
        let ellipsis = if cut {
            card.pen.width("…", self.m.field_text())
        } else {
            0.0
        };
        let at = caret.map_or(n, |c| c.min(n));
        let from = (0..=at)
            .find(|&s| ellipsis + gaps[at] - gaps[s] <= room)
            .unwrap_or(at);
        let to = (from..=n)
            .rev()
            .find(|&e| gaps[e] - gaps[from] <= room)
            .unwrap_or(from);
        let mut shown = String::from(if cut { "…" } else { "" });
        shown.extend(&chars[from..to]);
        let x = card.p0.x + r0.x + self.m.field_pad();
        let y = card.p0.y + (r0.y + r1.y) / 2.0;
        let h = self.m.field_text() * 0.75;
        let mid = card.pen.capitals(y, self.m.field_text());
        // Under the text, over the part of it that shows, and in place of
        // the caret.
        if let Some(s) = &selected {
            let (a, b) = (s.start.clamp(from, to), s.end.clamp(from, to));
            card.scene.push(RoundedRect {
                p0: Point::new(x + gaps[a] - gaps[from] - 1.0, mid - h / 2.0 - 3.0),
                p1: Point::new(x + gaps[b] - gaps[from] + 1.0, mid + h / 2.0 + 3.0),
                radii: [2.0; 4],
                color: card.accent(0.3),
            });
        }
        card.write(
            &shown,
            Point::new(x, y),
            Align::Start,
            self.m.field_text(),
            card.ink(0.9),
        );
        let mut carets = None;
        if caret.is_some() {
            if selected.is_none() {
                let cx = x + gaps[at] - gaps[from];
                card.scene.push(RoundedRect {
                    p0: Point::new(cx - 0.6, mid - h / 2.0 - 1.0),
                    p1: Point::new(cx + 0.6, mid + h / 2.0 + 1.0),
                    radii: [0.6; 4],
                    color: card.accent(1.0),
                });
            }
            carets = Some(gaps.iter().map(|g| g - gaps[from]).collect());
        }
        if said.text.is_empty() {
            return carets;
        }
        let at = card.at(r0.x + 2.0, r1.y + self.m.result() / 2.0 + 1.0);
        let color = if said.loud {
            card.accent(1.0)
        } else {
            card.ink(0.45)
        };
        let text = (card.pen).fit_in(Family::Sans, &said.text, said.width, self.m.small());
        card.write(&text, at, Align::Start, self.m.small(), color);
        carets
    }

    /// The codes a part's text fields take, each with what it shows now,
    /// in row `p`.
    pub(super) fn draw_codes(&self, card: &mut Card, p: &Placed, codes: &[(&str, &str)]) {
        let now = card.pen.now.clone();
        for (i, ([a, b], (code, _))) in self.code_rects(p).into_iter().zip(codes).enumerate() {
            if self.lit(Hit::Code(i)) {
                card.fill([a, b], 5.0, card.accent(0.16));
            }
            let y = card.p0.y + (a.y + b.y) / 2.0;
            let at = Point::new(card.p0.x + a.x + 6.0, y);
            card.write(code, at, Align::Start, self.m.small(), card.accent(1.0));
            let shows = strtime::format(code, &now).unwrap_or_default();
            let end = Point::new(card.p0.x + b.x - 6.0, y);
            card.write(&shows, end, Align::End, self.m.small(), card.ink(0.6));
        }
    }

    /// A press on code `i`, in a window `size` large: into the field typed
    /// into, or else the one typed into last, or the part's first, at the
    /// end of what it says.
    pub(super) fn press_code(&mut self, i: usize, size: (f32, f32), config: &Config) -> Response {
        let Some(&(code, _)) = self.codes().get(i) else {
            return Response::Nothing;
        };
        if self.editing.is_none() {
            let rows = self.rows(size);
            // Of the codes' own part: the page holds every part of its
            // area, and the fields of the others take no such codes.
            let codes = |r: &Row| matches!(r.control, Control::Codes(_));
            let part = (self.area().parts.iter())
                .find(|part| part.groups.iter().flat_map(|g| g.rows).any(codes));
            let own = |p: &&Placed| {
                let same = |r: &Row| r.path == p.row.path;
                part.is_some_and(|part| part.groups.iter().flat_map(|g| g.rows).any(same))
            };
            let text = |p: &&Placed| matches!(p.row.control, Control::Text(_)) && own(p);
            let Some(p) = (rows.iter())
                .filter(text)
                .find(|p| Some(p.row.path) == self.last)
                .or_else(|| rows.iter().find(text))
            else {
                return Response::Nothing;
            };
            self.start(p.row, config);
        }
        self.insert(code);
        Response::Redraw
    }

    /// A press at `local` in the text field of row `path`.
    pub(super) fn press_field(
        &mut self,
        path: &str,
        local: (f32, f32),
        size: (f32, f32),
        config: &Config,
    ) -> Response {
        let Some(p) = self.placed(size, path) else {
            return Response::Nothing;
        };
        match self.editing {
            Some(_) => self.move_caret(local.0 - (field_rect(&p)[0].x + self.m.field_pad())),
            None => self.start(p.row, config),
        }
        Response::Redraw
    }

    /// Another press in the field typed into moves the caret to the gap
    /// between two characters nearest `x` from its text's start.
    pub(super) fn move_caret(&mut self, x: f32) {
        let Some(edit) = &mut self.editing else {
            return;
        };
        let caret = (0..self.carets.len()).min_by(|&a, &b| {
            (self.carets[a] - x)
                .abs()
                .total_cmp(&(self.carets[b] - x).abs())
        });
        edit.typing.place(caret.unwrap_or(edit.typing.text.len()));
    }

    /// Types into the text field of `row`, from the end of what it says now.
    pub(super) fn start(&mut self, row: &'static Row, config: &Config) {
        self.last = Some(row.path);
        self.editing = Some(Edit::new(row.path, Field::Row, escape(&(row.get)(config))));
    }

    /// `code` at the caret of the field typed into: in braces of its own,
    /// after a space, outside braces, and as it is inside them.
    pub(super) fn insert(&mut self, code: &str) {
        let Some(edit) = &mut self.editing else {
            return;
        };
        let before = edit.typing.before();
        let inside = before
            .rfind("{:")
            .is_some_and(|open| before.rfind('}').is_none_or(|close| close < open));
        let mut ins = if inside {
            code.to_string()
        } else {
            format!("{{:{code}}}")
        };
        if !inside && before.chars().last().is_some_and(|c| !c.is_whitespace()) {
            ins.insert(0, ' ');
        }
        edit.typing.insert(&ins);
        edit.wrong = None;
    }

    /// Whether a text field is being typed into, which takes the keys.
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// A key, for the text field being typed into; and where none is, the
    /// list of fonts' keys while it is open, Escape for what is open: a
    /// list or a sheet, the sidebar folded out, or what the search found,
    /// and `:` for the shell's command line. Ctrl+F, anywhere, brings the
    /// find bar down. `None` for a key that does nothing here, as Escape
    /// with nothing open: it never closes the window.
    pub fn key(&mut self, key: Key) -> Option<Response> {
        if key == Key::Ctrl('f') {
            return Some(self.open_search());
        }
        let Some(edit) = self.editing.as_mut() else {
            // Only here: no field is typed into while the list is open,
            // since a press on a family's button commits the field first
            // and Ctrl+F closes the list.
            if let Some(response) = self.key_fonts(key, Instant::now()) {
                return Some(response);
            }
            return match key {
                Key::Escape => self.close_one().then_some(Response::Redraw),
                Key::Char(':') => Some(Response::CommandLine),
                _ => None,
            };
        };
        let search = edit.field == Field::Search;
        match edit.typing.key(key) {
            Keyed::Text | Keyed::Moved => {}
            Keyed::Paste => {
                clipboard::paste(To::Settings(edit.path, edit.field));
                return Some(Response::Nothing);
            }
            Keyed::Other => match key {
                Key::Enter | Key::ShiftEnter => return Some(self.commit(true)),
                // Escape leaves a field as it was, and the search's empty,
                // with the part back in place of what it found.
                Key::Escape => {
                    self.editing = None;
                    if search {
                        self.clear_search();
                    }
                    return Some(Response::Redraw);
                }
                _ => return Some(Response::Nothing),
            },
        }
        edit.wrong = None;
        // The search finds as it is typed.
        self.take_query();
        Some(Response::Redraw)
    }

    /// `text` pasted into field `field` of row `path`, where it is still
    /// typed into, as though it were typed: the search finds it.
    pub(crate) fn paste(&mut self, path: &str, field: Field, text: &str) -> Response {
        let Some(edit) = (self.editing.as_mut()).filter(|e| e.path == path && e.field == field)
        else {
            return Response::Nothing;
        };
        edit.typing.insert(text);
        edit.wrong = None;
        self.take_query();
        Response::Redraw
    }

    /// Closes what is open over the part, the nearest first: a sheet or a
    /// list, then the sidebar folded out over it, then the lit kind of
    /// spacer goes out, then what the search found, then the widgets'
    /// index. Returns whether anything was.
    fn close_one(&mut self) -> bool {
        if self.close_over() {
            return true;
        }
        if self.spacer_lit.take().is_some() {
            return true;
        }
        if self.searching() {
            self.clear_search();
            return true;
        }
        std::mem::take(&mut self.index)
    }

    /// Closes the nearest of what lies over the part: a sheet or a list,
    /// then the sidebar folded out over it. Returns whether anything did.
    pub(super) fn close_over(&mut self) -> bool {
        if self.painting.is_some() {
            self.close_paints();
            return true;
        }
        self.picking.take().is_some()
            || std::mem::take(&mut self.schemes)
            || self.profile_list.take().is_some()
            || self.overriding.take().is_some()
            || self.font_list.take().is_some()
            || self.adding.take().is_some()
            || std::mem::take(&mut self.drawer)
    }

    /// The text field being typed into sets its setting, if its text passes
    /// the row's check. Wrong, it says so and stays, or with `!stay`, as at a
    /// press elsewhere, goes as it was.
    pub(super) fn commit(&mut self, stay: bool) -> Response {
        let Some(edit) = self.editing.take() else {
            return Response::Nothing;
        };
        if edit.field == Field::Hex {
            return self.commit_hex(edit, stay);
        }
        if let Field::Profile(i) = edit.field {
            return self.commit_profile(edit, i, stay);
        }
        // The search has taken every key already; what it found shows
        // without the sidebar over it.
        if edit.field == Field::Search {
            self.drawer = false;
            return Response::Redraw;
        }
        match typed(edit.path, unescape(&edit.typing.text)) {
            Ok(change) => Response::Change(change),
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

    /// As the window closes: leaves the text field being typed into as it
    /// was, lets go of what is held where it was, and closes what is open
    /// over the part, so that the settings open again on the part alone.
    /// The picker's pixels go too, which its next draw works out again, the
    /// About area's graphs forget their zooms, as a panel's does, the
    /// previews play again when they next show, the NZXT presets open
    /// on the running mode's again, and the card and the shipped settings
    /// it reads go.
    pub fn cancel(&mut self) {
        self.editing = None;
        crate::chooser::forget();
        self.dragging = None;
        self.marker = None;
        self.held = None;
        self.flag_held = None;
        self.bar = None;
        while self.close_one() {}
        // The find bar goes up at once rather than gliding, so that the
        // next opening starts with it at rest.
        self.find_drop = 0.0;
        self.find_going = false;
        self.swatches = None;
        self.plots.reset();
        self.previews.reset();
        self.forget_presets();
        self.described = None;
        self.shipped = None;
    }
}
