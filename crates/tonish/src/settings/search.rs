//! The field at the sidebar's top that finds a setting: while it holds
//! text, the main column shows every row that matches in place of the
//! area's part, each group under where it is, and a row found works as it
//! does in its place, since it is the same row laid out elsewhere.

use super::areas::{AREAS, Area, Group, Part, Row};
use super::draw::Card;
use super::field::{Edit, Field, Said};
use super::layout::{Hit, Shown};
use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::Align;

/// What the field says while it is empty.
const PROMPT: &str = "Find a setting";

/// Between an area, its part and its group, in what a group found is
/// titled by.
pub(super) const UNDER: &str = " › ";

/// Where `part` of `area` is, as its groups found are titled: the area
/// alone where it has one part, which then needs no name of its own.
pub(super) fn place(area: &Area, part: &Part) -> String {
    if area.parts.len() > 1 {
        format!("{}{UNDER}{}", area.name, part.name)
    } else {
        area.name.to_owned()
    }
}

/// Whether `row`, in `group` at `place`, is found by `words`, in lower
/// case: by where it is, by its group, by its label, or by its name in the
/// settings file.
fn matches(words: &str, place: &str, group: &Group, row: &Row) -> bool {
    let has = |text: &str| text.to_lowercase().contains(words);
    row.found() && (has(place) || has(group.title) || has(row.label) || has(row.path))
}

impl Settings {
    /// Whether the search holds text, which then shows what it found.
    pub(super) fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The groups with a row the search finds, each titled by where it is,
    /// with those of its rows that match and apply.
    pub(super) fn found(&self) -> Vec<Shown> {
        let words = self.query.trim().to_lowercase();
        let mut found = Vec::new();
        for area in &AREAS {
            for part in area.parts {
                let place = place(area, part);
                for group in part.groups {
                    let rows: Vec<_> = (self.applying(group.rows).into_iter())
                        .filter(|row| matches(&words, &place, group, row))
                        .collect();
                    if !rows.is_empty() {
                        found.push(Shown {
                            title: format!("{place}{UNDER}{}", group.title),
                            rows,
                        });
                    }
                }
            }
        }
        found
    }

    /// A press in the field: it is typed into from the end of what it
    /// holds, and typed into already, takes the caret where the press is.
    pub(super) fn press_search(&mut self, x: f32) {
        if self
            .editing
            .as_ref()
            .is_some_and(|e| e.field == Field::Search)
        {
            let [f0, _] = self.search_rect();
            self.move_caret(x - (f0.x + self.search_lead()));
            return;
        }
        let text: Vec<char> = self.query.chars().collect();
        self.editing = Some(Edit {
            path: "search",
            field: Field::Search,
            caret: text.len(),
            text,
            wrong: None,
        });
    }

    /// The search takes what its field holds now, and what it finds shows
    /// from its top.
    pub(super) fn take_query(&mut self) {
        let Some(edit) = (self.editing.as_ref()).filter(|e| e.field == Field::Search) else {
            return;
        };
        let query: String = edit.text.iter().collect();
        if query != self.query {
            self.query = query;
            self.found_scroll = Default::default();
            // What it found shows in place of the area's part, the About
            // area's too, whose graphs then open as they first did, and the
            // previews play again once the part shows again.
            self.plots.reset();
            self.previews.reset();
        }
    }

    /// Empties the search, which shows the area's part again.
    pub(super) fn clear_search(&mut self) {
        self.query.clear();
        if self
            .editing
            .as_ref()
            .is_some_and(|e| e.field == Field::Search)
        {
            self.editing = None;
        }
    }

    /// Where the field's text starts, past its magnifying glass.
    fn search_lead(&self) -> f32 {
        self.m.field_pad() + self.m.small() + 8.0
    }

    /// The field, with a magnifying glass before what it holds, or its
    /// prompt while it holds nothing and isn't typed into. Returns where
    /// the caret goes between its characters while it is typed into, as
    /// [`Settings::draw_box`] does.
    pub(super) fn draw_search(&self, card: &mut Card) -> Option<Vec<f32>> {
        let r @ [r0, r1] = self.search_rect();
        let edit = (self.editing.as_ref()).filter(|e| e.field == Field::Search);
        let lit = self.lit(Hit::Search);
        let middle = (r0.y + r1.y) / 2.0;
        let chars: Vec<char> = self.query.chars().collect();
        let said = Said {
            text: String::new(),
            loud: false,
            width: 0.0,
        };
        // The box's text starts past the glass, so the box is drawn round
        // a field that starts there, and the glass before it.
        let inner = [
            Point::new(r0.x + self.search_lead() - self.m.field_pad(), r0.y),
            r1,
        ];
        card.fill(
            r,
            6.0,
            card.ink(if lit || edit.is_some() { 0.1 } else { 0.06 }),
        );
        if edit.is_some() {
            card.ring(r, [6.0; 4], 1.2, card.accent(1.0));
        }
        let glass = card.at(r0.x + self.m.field_pad() + self.m.small() / 2.0, middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::Search, glass, self.m.small() + 3.0, ink);
        if edit.is_none() && chars.is_empty() {
            let at = card.at(inner[0].x + self.m.field_pad(), middle);
            let size = self.m.field_text();
            card.write(PROMPT, at, Align::Start, size, card.ink(0.4));
            return None;
        }
        self.draw_text(card, inner, (&chars, edit.map(|e| e.caret)), said)
    }
}
