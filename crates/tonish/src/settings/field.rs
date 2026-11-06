use engine::Key;
use jiff::fmt::strtime;
use renderer::{Point, RoundedRect};

use super::draw::Card;
use super::layout::{Hit, Placed, field_rect, rect};
use super::pages::{Check, Control, Row, row_of};
use super::*;
use crate::changes::Value;
use crate::config::Config;
use crate::widgets::{Align, Pen};

/// A text field as it is typed into: its row's path, its text, which shows
/// a line break as `\n`, where the caret is, as a number of characters, and
/// what is wrong with the text, once Enter found it wrong.
#[derive(Clone, Debug)]
pub(super) struct Edit {
    pub(super) path: &'static str,
    pub(super) text: Vec<char>,
    pub(super) caret: usize,
    pub(super) wrong: Option<String>,
}

/// As a field shows a setting's text: a line break, which a field has no
/// room for, as `\n`.
fn escape(value: &Value) -> Vec<char> {
    value.text().replace('\n', "\\n").chars().collect()
}

fn unescape(chars: &[char]) -> String {
    chars.iter().collect::<String>().replace("\\n", "\n")
}

impl Settings {
    /// A text field, with `value` in it or what is being typed into it, and
    /// under it what `check` says of that: what it shows, or what is wrong
    /// with it.
    /// Returns where the caret goes between its characters, from its
    /// text's start, while it is typed into.
    pub(super) fn draw_field(
        &self,
        card: &mut Card,
        p: &Placed,
        (value, check): (&Value, Check),
        lit: bool,
    ) -> Option<Vec<f32>> {
        let r = field_rect(p);
        let edit = self.editing.as_ref().filter(|e| e.path == p.row.path);
        let a = if lit || edit.is_some() { 0.1 } else { 0.06 };
        card.fill(r, 6.0, card.ink(a));
        let [r0, r1] = r;
        if edit.is_some() {
            card.ring(r, [6.0; 4], 1.2, card.accent(1.0));
        }
        let chars: Vec<char> = match edit {
            Some(e) => e.text.clone(),
            None => escape(value),
        };
        // Where each gap between characters is, from the text's start, and
        // the part of a text too long for the field that shows: the caret's
        // part, typed into, or its start, with an ellipsis.
        let mut gaps = vec![0.0f32];
        let mut line = String::new();
        for c in &chars {
            line.push(*c);
            gaps.push(card.pen.width(&line, self.m.field_text()));
        }
        let room = r1.x - r0.x - 2.0 * self.m.field_pad();
        let n = chars.len();
        let caret = edit.map_or(n, |e| e.caret.min(n));
        let from = (0..=caret)
            .find(|&s| gaps[caret] - gaps[s] <= room)
            .unwrap_or(caret);
        let to = (from..=n)
            .rev()
            .find(|&e| gaps[e] - gaps[from] <= room)
            .unwrap_or(from);
        let mut shown: String = chars[from..to].iter().collect();
        if edit.is_none() && to < n {
            shown.pop();
            shown.push('…');
        }
        let x = card.p0.x + r0.x + self.m.field_pad();
        let y = card.p0.y + p.field_y;
        card.write(
            &shown,
            Point::new(x, y),
            Align::Start,
            self.m.field_text(),
            card.ink(0.9),
        );
        let mut carets = None;
        if edit.is_some() {
            let cx = x + gaps[caret] - gaps[from];
            let h = self.m.field_text() * 0.75;
            let y = card.pen.capitals(y, self.m.field_text());
            let color = card.accent(1.0);
            card.scene.push(RoundedRect {
                p0: Point::new(cx - 0.6, y - h / 2.0 - 1.0),
                p1: Point::new(cx + 0.6, y + h / 2.0 + 1.0),
                radii: [0.6; 4],
                color,
            });
            carets = Some(gaps.iter().map(|g| g - gaps[from]).collect());
        }
        // What it comes to, under it.
        let typed = unescape(&chars);
        let (said, a) = match (edit.and_then(|e| e.wrong.clone()), check(&typed)) {
            (Some(wrong), _) => (wrong, 0.8),
            (None, Ok(shows)) => (format!("Shows {shows}"), 0.45),
            (None, Err(wrong)) => (wrong, 0.45),
        };
        let at = Point::new(
            x - self.m.field_pad() + 2.0,
            y + self.m.field_h() / 2.0 + self.m.result() / 2.0 + 1.0,
        );
        let color = if a > 0.5 {
            card.accent(1.0)
        } else {
            card.ink(a)
        };
        let said = fit(card.pen, &said, r1.x - r0.x, self.m.small());
        card.write(&said, at, Align::Start, self.m.small(), color);
        carets
    }

    /// As a panel, the codes the page's text fields take, each with
    /// what it shows now, in a column beside the rows.
    pub(super) fn draw_codes(&self, card: &mut Card, size: (f32, f32)) {
        let codes = self.codes();
        if codes.is_empty() {
            return;
        }
        let [c0, _] = self.code_rect(size.0, 0);
        let x0 = c0.x - 6.0;
        let rule = rect(
            x0,
            self.m.top() + 2.0,
            x0 + 1.0,
            self.code_rect(size.0, codes.len() - 1)[1].y,
        );
        card.fill(rule, 0.5, card.ink(0.06));
        let title = Point::new(
            card.p0.x + x0 + 10.0,
            card.p0.y + self.m.top() + self.m.codes_title() / 2.0,
        );
        card.write("Codes, now", title, Align::Start, 10.0, card.ink(0.35));
        let now = card.pen.now.clone();
        for (i, (code, _)) in codes.iter().enumerate() {
            let [a, b] = self.code_rect(size.0, i);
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

    /// A press on code `i`, on a card `size` large: into the field typed
    /// into, or else the one typed into last, or the tab's first, at the end
    /// of what it says.
    pub(super) fn press_code(&mut self, i: usize, size: (f32, f32), config: &Config) -> Response {
        if self.editing.is_none() {
            let rows = self.rows(size);
            let text = |p: &&Placed| matches!(p.row.control, Control::Text { .. });
            let Some(p) = (rows.iter())
                .filter(text)
                .find(|p| Some(p.row.path) == self.last)
                .or_else(|| rows.iter().find(text))
            else {
                return Response::Nothing;
            };
            self.start(p.row, config);
        }
        self.insert(self.codes()[i].0);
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
        match &mut self.editing {
            // Another press in it moves the caret to the gap between two
            // characters nearest it.
            Some(edit) => {
                let x = local.0 - (p.field + self.m.field_pad());
                edit.caret = (0..self.carets.len())
                    .min_by(|&a, &b| {
                        (self.carets[a] - x)
                            .abs()
                            .total_cmp(&(self.carets[b] - x).abs())
                    })
                    .unwrap_or(edit.text.len())
                    .min(edit.text.len());
            }
            None => self.start(p.row, config),
        }
        Response::Redraw
    }

    /// Types into the text field of `row`, from the end of what it says now.
    pub(super) fn start(&mut self, row: &'static Row, config: &Config) {
        let text = escape(&(row.get)(config));
        self.last = Some(row.path);
        self.editing = Some(Edit {
            path: row.path,
            caret: text.len(),
            text,
            wrong: None,
        });
    }

    /// `code` at the caret of the field typed into: in braces of its own,
    /// after a space, outside braces, and as it is inside them.
    pub(super) fn insert(&mut self, code: &str) {
        let Some(edit) = &mut self.editing else {
            return;
        };
        let before: String = edit.text[..edit.caret].iter().collect();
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
        for c in ins.chars() {
            edit.text.insert(edit.caret, c);
            edit.caret += 1;
        }
        edit.wrong = None;
    }

    /// Whether a text field is being typed into, which takes the keys.
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// A key, for the text field being typed into: `None` where none is,
    /// and the key is the panel's to handle, as Escape closes it.
    pub fn key(&mut self, key: Key) -> Option<Response> {
        let edit = self.editing.as_mut()?;
        let n = edit.text.len();
        match key {
            Key::Char(c) => {
                edit.text.insert(edit.caret, c);
                edit.caret += 1;
            }
            Key::Backspace if edit.caret > 0 => {
                edit.caret -= 1;
                edit.text.remove(edit.caret);
            }
            Key::Delete if edit.caret < n => {
                edit.text.remove(edit.caret);
            }
            Key::Left => edit.caret = edit.caret.saturating_sub(1),
            Key::Right => edit.caret = (edit.caret + 1).min(n),
            Key::Home => edit.caret = 0,
            Key::End => edit.caret = n,
            Key::Enter | Key::ShiftEnter => return Some(self.commit(true)),
            Key::Escape => {
                self.editing = None;
                return Some(Response::Redraw);
            }
            Key::Backspace | Key::Delete | Key::Up | Key::Down | Key::Tab | Key::ShiftTab => {
                return Some(Response::Nothing);
            }
        }
        edit.wrong = None;
        Some(Response::Redraw)
    }

    /// The text field being typed into sets its setting, if its text passes
    /// the row's check. Wrong, it says so and stays, or with `!stay`, as at a
    /// press elsewhere, goes as it was.
    pub(super) fn commit(&mut self, stay: bool) -> Response {
        let Some(edit) = self.editing.take() else {
            return Response::Nothing;
        };
        let Some(Row {
            control: Control::Text { check, .. },
            path,
            ..
        }) = row_of(edit.path)
        else {
            return Response::Redraw;
        };
        let text = unescape(&edit.text);
        match check(&text) {
            Ok(_) => Response::Change(vec![(path, Value::Text(text))]),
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

    /// Leaves the text field being typed into as it was, as the panel
    /// closes.
    pub fn cancel(&mut self) {
        self.editing = None;
    }
}

/// `text` cut to `width` at `size`, with an ellipsis where it is.
fn fit(pen: &mut Pen, text: &str, width: f32, size: f32) -> String {
    if pen.width(text, size) <= width {
        return text.into();
    }
    let mut cut: String = text.into();
    while !cut.is_empty() && pen.width(&format!("{cut}…"), size) > width {
        cut.pop();
    }
    format!("{}…", cut.trim_end())
}
