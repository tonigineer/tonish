//! What is typed into a text field, with the keys every text field of
//! tonish shares, so that a field added later takes them all without
//! repeating them. Each field hands its keys here first and keeps its own
//! for the rest, as Enter, Escape and Tab.

use std::ops::Range;

use engine::Key;

use crate::clipboard;

/// The text typed, where the caret is in it, as a number of characters,
/// and whether the whole text is selected. A selection is the whole text or
/// nothing, since only Ctrl+A makes one: the engine tells no Shift with the
/// arrows, and no field takes a drag. It is never set on an empty text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Typing {
    pub(crate) text: Vec<char>,
    pub(crate) caret: usize,
    pub(crate) all: bool,
}

/// What a key did to a [`Typing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keyed {
    /// The text changed.
    Text,
    /// The caret or the selection moved.
    Moved,
    /// Ctrl+V: the field asks for the clipboard, with
    /// [`clipboard::paste`], and [`Typing::insert`] puts in what comes.
    Paste,
    /// Nothing changed: a key the field handles itself, as Enter, or one
    /// with nothing to do, as Backspace at the start.
    Other,
}

impl Typing {
    /// Nothing typed, as a field starts, and as a static holds it.
    pub(crate) const fn empty() -> Self {
        Self {
            text: Vec::new(),
            caret: 0,
            all: false,
        }
    }

    /// `text`, with the caret at its end.
    pub(crate) fn new(text: Vec<char>) -> Self {
        Self {
            caret: text.len(),
            text,
            all: false,
        }
    }

    pub(crate) fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// The text before the caret, as typing leaves it: none while the
    /// whole text is selected, which typing replaces.
    pub(crate) fn before(&self) -> String {
        match self.all {
            true => String::new(),
            false => self.text[..self.caret].iter().collect(),
        }
    }

    /// The characters selected, for drawing.
    pub(crate) fn selected(&self) -> Option<Range<usize>> {
        self.all.then_some(0..self.text.len())
    }

    /// `text` at the caret, or in place of the whole text while it is
    /// selected, as typed; the caret goes on past it.
    pub(crate) fn insert(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.all {
            self.clear();
        }
        for c in text.chars() {
            self.text.insert(self.caret, c);
            self.caret += 1;
        }
    }

    /// The caret to the gap after `caret` characters, as a click puts it,
    /// which drops the selection.
    pub(crate) fn place(&mut self, caret: usize) {
        self.caret = caret.min(self.text.len());
        self.all = false;
    }

    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.place(0);
    }

    pub(crate) fn key(&mut self, key: Key) -> Keyed {
        let n = self.text.len();
        match key {
            Key::Char(c) => {
                self.insert(c.encode_utf8(&mut [0; 4]));
                Keyed::Text
            }
            Key::Backspace | Key::Delete if self.all => {
                self.clear();
                Keyed::Text
            }
            Key::Backspace if self.caret > 0 => {
                self.caret -= 1;
                self.text.remove(self.caret);
                Keyed::Text
            }
            Key::Delete if self.caret < n => {
                self.text.remove(self.caret);
                Keyed::Text
            }
            // An arrow drops the selection, with the caret at the end it
            // points to.
            Key::Left if self.all => {
                self.place(0);
                Keyed::Moved
            }
            Key::Right if self.all => {
                self.place(n);
                Keyed::Moved
            }
            Key::Left if self.caret > 0 => {
                self.caret -= 1;
                Keyed::Moved
            }
            Key::Right if self.caret < n => {
                self.caret += 1;
                Keyed::Moved
            }
            Key::Home => {
                self.place(0);
                Keyed::Moved
            }
            Key::End => {
                self.place(n);
                Keyed::Moved
            }
            Key::Ctrl('a') if n > 0 => {
                self.all = true;
                Keyed::Moved
            }
            // The whole text, whether it is selected or not: what a field
            // without a selection has to copy.
            Key::Ctrl('c') => {
                if n > 0 {
                    clipboard::copy(self.text());
                }
                Keyed::Other
            }
            Key::Ctrl('x') if self.all => {
                clipboard::copy(self.text());
                self.clear();
                Keyed::Text
            }
            Key::Ctrl('v') => Keyed::Paste,
            _ => Keyed::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` typed into an empty field, the caret at its end.
    fn typed(text: &str) -> Typing {
        let mut typing = Typing::empty();
        for c in text.chars() {
            assert_eq!(typing.key(Key::Char(c)), Keyed::Text);
        }
        typing
    }

    #[test]
    fn typing_inserts_at_the_caret() {
        let mut typing = typed("fx");
        assert_eq!(typing.key(Key::Left), Keyed::Moved);
        typing.key(Key::Char('o'));
        assert_eq!((typing.text().as_str(), typing.caret), ("fox", 2));
        typing.insert("");
        typing.key(Key::End);
        typing.insert(" and hound");
        assert_eq!(
            (typing.text().as_str(), typing.caret),
            ("fox and hound", 13)
        );
    }

    #[test]
    fn backspace_and_delete_take_the_character_before_and_after() {
        let mut typing = typed("abcd");
        typing.key(Key::Left);
        typing.key(Key::Left);
        assert_eq!(typing.key(Key::Backspace), Keyed::Text);
        assert_eq!((typing.text().as_str(), typing.caret), ("acd", 1));
        assert_eq!(typing.key(Key::Delete), Keyed::Text);
        assert_eq!((typing.text().as_str(), typing.caret), ("ad", 1));
        // Past either end, they have nothing to take.
        typing.key(Key::Home);
        assert_eq!(typing.key(Key::Backspace), Keyed::Other);
        typing.key(Key::End);
        assert_eq!(typing.key(Key::Delete), Keyed::Other);
        assert_eq!(typing.text(), "ad");
    }

    #[test]
    fn home_and_end_move_the_caret_to_the_ends() {
        let mut typing = typed("abc");
        typing.key(Key::Left);
        assert_eq!(typing.key(Key::Home), Keyed::Moved);
        assert_eq!(typing.caret, 0);
        assert_eq!(typing.key(Key::Left), Keyed::Other, "nowhere to go");
        assert_eq!(typing.key(Key::End), Keyed::Moved);
        assert_eq!(typing.caret, 3);
        assert_eq!(typing.key(Key::Right), Keyed::Other, "nowhere to go");
        assert_eq!(typing.before(), "abc");
    }

    #[test]
    fn ctrl_a_then_typing_replaces_the_text() {
        let mut typing = typed("old");
        typing.key(Key::Left);
        assert_eq!(typing.key(Key::Ctrl('a')), Keyed::Moved);
        assert_eq!(typing.selected(), Some(0..3));
        assert_eq!(typing.before(), "", "what typing leaves before the caret");
        assert_eq!(typing.key(Key::Char('n')), Keyed::Text);
        assert_eq!((typing.text().as_str(), typing.caret), ("n", 1));
        assert_eq!(typing.selected(), None);
        // And a paste, as typed.
        typing.key(Key::Ctrl('a'));
        typing.insert("new");
        assert_eq!((typing.text().as_str(), typing.caret), ("new", 3));
        assert_eq!(typing.selected(), None);
        // With nothing typed, there is nothing to select.
        let mut empty = Typing::empty();
        assert_eq!(empty.key(Key::Ctrl('a')), Keyed::Other);
        assert_eq!(empty.selected(), None);
    }

    #[test]
    fn ctrl_a_then_backspace_empties_the_field() {
        for key in [Key::Backspace, Key::Delete] {
            // From either end, where the key alone would take nothing.
            for end in [Key::Home, Key::End] {
                let mut typing = typed("old");
                typing.key(end);
                typing.key(Key::Ctrl('a'));
                assert_eq!(typing.key(key), Keyed::Text, "{key:?} at {end:?}");
                assert_eq!(typing, Typing::empty(), "{key:?} at {end:?}");
            }
        }
    }

    #[test]
    fn an_arrow_drops_the_selection() {
        for (key, caret) in [
            (Key::Left, 0),
            (Key::Right, 3),
            (Key::Home, 0),
            (Key::End, 3),
        ] {
            let mut typing = typed("abc");
            typing.key(Key::Left);
            typing.key(Key::Ctrl('a'));
            assert_eq!(typing.key(key), Keyed::Moved, "{key:?}");
            assert_eq!((typing.selected(), typing.caret), (None, caret), "{key:?}");
        }
        // As does a click.
        let mut typing = typed("abc");
        typing.key(Key::Ctrl('a'));
        typing.place(1);
        assert_eq!((typing.selected(), typing.caret), (None, 1));
    }

    #[test]
    fn ctrl_x_cuts_the_selection_to_the_clipboard() {
        clipboard::stand_in("before");
        let mut typing = typed("cut me");
        assert_eq!(typing.key(Key::Ctrl('x')), Keyed::Other, "nothing selected");
        assert_eq!(
            (typing.text().as_str(), clipboard::held().as_str()),
            ("cut me", "before")
        );
        typing.key(Key::Ctrl('a'));
        assert_eq!(typing.key(Key::Ctrl('x')), Keyed::Text);
        assert_eq!(typing, Typing::empty());
        assert_eq!(clipboard::held(), "cut me");
    }

    /// Or the whole text where nothing is selected, and nothing where
    /// nothing is typed, which leaves the clipboard as it was.
    #[test]
    fn ctrl_c_copies_the_selection() {
        let mut typing = typed("copy");
        typing.key(Key::Ctrl('a'));
        assert_eq!(typing.key(Key::Ctrl('c')), Keyed::Other);
        assert_eq!(clipboard::held(), "copy");
        assert_eq!(typing.selected(), Some(0..4), "still selected");
        clipboard::stand_in("");
        typing.key(Key::Left);
        typing.key(Key::Ctrl('c'));
        assert_eq!(clipboard::held(), "copy");
        assert_eq!(Typing::empty().key(Key::Ctrl('c')), Keyed::Other);
        assert_eq!(clipboard::held(), "copy");
    }

    /// The field asks for the clipboard, and what is typed waits for what
    /// comes.
    #[test]
    fn ctrl_v_asks_for_a_paste_and_changes_nothing_yet() {
        let mut typing = typed("abc");
        typing.key(Key::Ctrl('a'));
        let before = typing.clone();
        assert_eq!(typing.key(Key::Ctrl('v')), Keyed::Paste);
        assert_eq!(typing, before);
    }
}
