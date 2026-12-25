//! The find bar, which Ctrl+F brings down over the page's top, as a
//! browser's does: while it holds text, the main column shows every row
//! that matches in place of the area's part, each group under where it is,
//! and a row found works as it does in its place, since it is the same row
//! laid out elsewhere.
//!
//! The bar is out while the search holds text or is typed into, and goes
//! back up once neither is so, which is all that moves it: Escape, Enter
//! and a press elsewhere, which leave its field, and an area picked or the
//! window closing, which empty it, need nothing of their own for it.

use super::areas::{AREAS, Area, Group, Part, Row};
use super::draw::Card;
use super::field::{Edit, Field, ROUND, Said};
use super::layout::{Hit, Shown};
use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::Align;
use crate::widgets::sheet;

/// What the field says while it is empty.
const PROMPT: &str = "Find a setting";
/// What the bar says at its end while it is typed into, since no button
/// puts it away.
const LEAVE: &str = "Esc";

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

/// Words a setting is looked for by that are neither where it is, in its
/// label, in what the window says it does nor in its path: by the path, or
/// by a section of the settings, which stands for every row under it.
const KEYWORDS: &[(&str, &[&str])] = &[
    ("sound.step", &["volume", "loudness"]),
    ("sound.most", &["volume", "loudness"]),
    ("sound.indicator", &["osd"]),
    ("notifications.dnd", &["dnd", "silence", "mute"]),
    ("session.dnd", &["dnd", "silence", "mute"]),
    ("animation.max_fps", &["fps"]),
    ("session.cpu_only", &["gpu", "software"]),
    ("network", &["wifi", "vpn", "ethernet"]),
    ("net", &["speed", "upload", "download"]),
    ("bar.hide", &["autohide"]),
    ("theme", &["dark", "light"]),
    ("hyprland", &["gaps", "rounding"]),
    ("workspaces", &["desktops"]),
    ("power", &["shutdown", "reboot", "suspend"]),
    ("launcher", &["search", "run"]),
    ("corners", &["border", "rounded"]),
    ("frame", &["border", "rounded"]),
];

/// The [`KEYWORDS`] of the setting at `path`: its own, and those of every
/// section it is under, which ends at a dot, so that `net` is no section
/// of `network.capsule`.
fn keywords(path: &str) -> impl Iterator<Item = &'static str> {
    (KEYWORDS.iter())
        .filter(move |(key, _)| {
            (path.strip_prefix(key)).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
        .flat_map(|(_, words)| words.iter().copied())
}

/// Whether `row`, in `group` at `place`, is found by `words`, in lower
/// case with hyphens as spaces: by where it is, by its group, by its label,
/// by what the window says it does, by its name in the settings file, or
/// by one of its [`KEYWORDS`]. A hyphen in them reads as a space
/// and as nothing, since a word such as Auto-hide is written open and
/// closed too, so that "auto hide", "autohide" and "auto-hide" all find it.
fn matches(words: &str, place: &str, group: &Group, row: &Row) -> bool {
    let has = |text: &str| {
        let text = text.to_lowercase();
        let open = || text.replace('-', " ").contains(words);
        let closed = || text.replace('-', "").contains(words);
        text.contains(words) || (text.contains('-') && (open() || closed()))
    };
    row.found()
        && (has(place)
            || has(group.title)
            || has(row.label)
            || has(row.about)
            || has(row.path)
            || keywords(row.path).any(has))
}

impl Settings {
    /// Whether the search holds text, which then shows what it found.
    pub(super) fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The groups with a row the search finds, each titled by where it is,
    /// with those of its rows that match and apply.
    pub(super) fn found(&self) -> Vec<Shown> {
        let words = self.query.trim().to_lowercase().replace('-', " ");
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

    /// Whether the find bar is out: while the search holds text, or is
    /// typed into.
    pub(super) fn finding(&self) -> bool {
        self.searching() || self.typing_search()
    }

    fn typing_search(&self) -> bool {
        (self.editing.as_ref()).is_some_and(|e| e.field == Field::Search)
    }

    /// How far the find bar's bottom edge comes down, out: to the middle
    /// of the bar on the title's line.
    pub(super) fn find_out(&self) -> f32 {
        self.m.header() + self.m.field_h() / 2.0
    }

    /// Where the find bar's bottom edge goes: out while
    /// [`Settings::finding`], and else wholly above the window.
    pub(super) fn find_to(&self) -> f32 {
        if self.finding() { self.find_out() } else { 0.0 }
    }

    /// Ctrl+F: the find bar comes down, typed into from the end of what it
    /// holds. A field typed into elsewhere sets what it says first, as a
    /// press elsewhere would, which is the response, so that text typed is
    /// never lost unseen; and what is open over the page closes, since
    /// what the search finds takes the place of the page it was opened
    /// from. Typed into already, nothing happens.
    pub(super) fn open_search(&mut self) -> Response {
        if self.typing_search() {
            return Response::Nothing;
        }
        let set = self.commit(false);
        while self.close_over() {}
        if !self.moving() {
            self.stepped = Some(Instant::now());
        }
        self.find_going = true;
        self.type_search();
        match set {
            Response::Nothing => Response::Redraw,
            set => set,
        }
    }

    /// A press in the find bar: it is typed into from the end of what it
    /// holds, and typed into already, takes the caret where the press is,
    /// in a window `size` large.
    pub(super) fn press_search(&mut self, x: f32, size: (f32, f32)) {
        if self.typing_search() {
            let [f0, _] = self.search_rect(size);
            self.move_caret(x - (f0.x + self.search_lead()));
            return;
        }
        self.type_search();
    }

    /// The search is typed into from the end of what it holds.
    fn type_search(&mut self) {
        let text = self.query.chars().collect();
        self.editing = Some(Edit::new("search", Field::Search, text));
    }

    /// The search takes what its field holds now, and what it finds shows
    /// from its top.
    pub(super) fn take_query(&mut self) {
        let Some(edit) = (self.editing.as_ref()).filter(|e| e.field == Field::Search) else {
            return;
        };
        let query = edit.typing.text();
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
        if self.typing_search() {
            self.editing = None;
        }
    }

    /// Where the field's text starts, past its magnifying glass.
    fn search_lead(&self) -> f32 {
        self.m.field_pad() + self.m.small() + 8.0
    }

    /// The find bar, in a window `size` large with the settings `config`,
    /// while it is anywhere in sight: over the page, with the panels'
    /// shadow under it, a magnifying glass before what it holds, or its
    /// prompt while it holds nothing and isn't typed into, and while it is,
    /// how to put it away at its end. Returns where the caret goes between
    /// its characters while it is typed into, as [`Settings::draw_box`]
    /// does.
    pub(super) fn draw_search(
        &self,
        card: &mut Card,
        size: (f32, f32),
        config: &Config,
    ) -> Option<Vec<f32>> {
        if self.find_drop <= 0.0 {
            return None;
        }
        // It fades in as it comes, so that its shadow shows no line along
        // the window's top edge before the bar itself does.
        let card = &mut card.faint((self.find_drop / self.find_out()).min(1.0));
        let r @ [r0, r1] = self.search_rect(size);
        let edit = (self.editing.as_ref()).filter(|e| e.field == Field::Search);
        let lit = self.lit(Hit::Search);
        let middle = (r0.y + r1.y) / 2.0;
        let chars: Vec<char> = self.query.chars().collect();
        let said = Said {
            text: String::new(),
            loud: false,
            width: 0.0,
        };
        let shadow = config.shadow.faded(card.fade);
        let window = [card.at(0.0, 0.0), card.at(size.0, size.1)];
        let bar = [card.at(r0.x, r0.y), card.at(r1.x, r1.y)];
        sheet::shadow(card.scene, bar, ROUND, &shadow, window);
        // Opaque, so that the page under it doesn't show through.
        card.fill(r, ROUND, card.pen.theme.surface.alpha(card.fade));
        card.fill(
            r,
            ROUND,
            card.ink(if lit || edit.is_some() { 0.1 } else { 0.06 }),
        );
        if edit.is_some() {
            card.ring(r, [ROUND; 4], 1.2, card.accent(1.0));
        }
        let glass = card.at(r0.x + self.m.field_pad() + self.m.small() / 2.0, middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::Search, glass, self.m.small() + 3.0, ink);
        if edit.is_none() && chars.is_empty() {
            let at = card.at(r0.x + self.search_lead(), middle);
            let size = self.m.field_text();
            card.write(PROMPT, at, Align::Start, size, card.ink(0.4));
            return None;
        }
        // The box's text starts past the glass, so the box is drawn round
        // a field that starts there, and the glass before it; typed into,
        // it ends before the hint, so that a long query never runs under
        // it.
        let mut end = r1.x;
        if edit.is_some() {
            let at = card.at(r1.x - self.m.field_pad(), middle);
            let small = self.m.small();
            card.write(LEAVE, at, Align::End, small, card.ink(0.4));
            end -= self.m.field_pad() + card.pen.width(LEAVE, small);
        }
        let inner = [
            Point::new(r0.x + self.search_lead() - self.m.field_pad(), r0.y),
            Point::new(end, r1.y),
        ];
        self.draw_text(card, inner, (&chars, edit.map(|e| &e.typing)), said)
    }
}

#[cfg(test)]
mod tests {
    use super::super::areas::rows;
    use super::*;

    /// A key no setting is at or under finds nothing, and nobody would
    /// know: a setting renamed would lose its words.
    #[test]
    fn every_keyword_s_path_is_a_setting_s_or_a_prefix_of_one() {
        for (key, words) in KEYWORDS {
            assert!(
                rows().any(|row| keywords(row.path).any(|w| words.contains(&w))),
                "no setting at or under {key}"
            );
            assert!(!words.is_empty(), "{key}");
            for word in *words {
                assert_eq!(*word, word.to_lowercase(), "{key}: as the search reads");
            }
        }
        // A section ends at a dot: the traffic's words are not the
        // connection's.
        let net: Vec<_> = keywords("net.sample").collect();
        assert!(net.contains(&"upload") && !net.contains(&"wifi"), "{net:?}");
        let network: Vec<_> = keywords("network.label").collect();
        assert!(network.contains(&"wifi") && !network.contains(&"upload"));
    }
}
