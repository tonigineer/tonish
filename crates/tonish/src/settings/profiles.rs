//! The profile, at the sidebar's top, since it changes every area: a
//! button with the active profile's name, which opens a sheet of the
//! profiles over the window. A click on one switches to it; New makes a
//! copy of the active one and switches to that; and on the profile under
//! the pointer, Rename opens a field in its place, and Delete, for any but
//! the active one, deletes it.
//!
//! The settings hold a copy of the shell's profiles, which the shell hands
//! them after every change, and ask the shell for every change, in
//! [`Response::Profile`].

use renderer::{Circle, Point};

use super::draw::Card;
use super::field::{Edit, Field, Said};
use super::layout::{Hit, contains, rect};
use super::*;
use crate::icons::symbols::Symbol;
use crate::profiles::{self, Act, Profiles};
use crate::widgets::Align;

/// In the sheet: the middle of its title's line and where the profiles
/// start, from its top; the room in from its sides and under its last
/// line; and the room the buttons at a line's end take.
const TITLE: f32 = 16.0;
const LIST: f32 = 30.0;
const SIDE: f32 = 10.0;
const FOOT: f32 = 8.0;
const BUTTON: f32 = 58.0;

/// The open sheet as laid out in its box: each profile's line, with its
/// Rename and its Delete, where it may be deleted, the field in place of
/// the name being typed, and New under them. Drawing and finding what a
/// press is on both read it, so that the two never drift apart.
pub(super) struct Sheet {
    pub(super) lines: Vec<Line>,
    pub(super) new: [Point; 2],
    pub(super) field: Option<[Point; 2]>,
    pub(super) height: f32,
}

pub(super) struct Line {
    pub(super) r: [Point; 2],
    pub(super) rename: [Point; 2],
    pub(super) delete: Option<[Point; 2]>,
}

/// The sheet of `count` profiles, the first the active one, laid out in
/// the box `[s0, s1]`, with the field in place of line `renaming`'s name,
/// and room under it for what the field says.
pub(super) fn sheet_lines(
    m: Metrics,
    count: usize,
    renaming: Option<usize>,
    [s0, s1]: [Point; 2],
) -> Sheet {
    let (x0, x1) = (s0.x + SIDE, s1.x - SIDE);
    let mut y = s0.y + LIST;
    let mut lines = Vec::new();
    let mut field = None;
    for i in 0..count {
        let h = m.item() + if renaming == Some(i) { m.result() } else { 0.0 };
        let r = rect(x0, y, x1, y + h);
        let (mid0, mid1) = (y + 3.0, y + m.item() - 3.0);
        let delete = (i > 0).then(|| rect(x1 - BUTTON, mid0, x1, mid1));
        let end = delete.map_or(x1, |[d0, _]| d0.x - 4.0);
        let rename = rect(end - BUTTON, mid0, end, mid1);
        if renaming == Some(i) {
            let middle = y + m.item() / 2.0;
            let half = m.field_h() / 2.0;
            field = Some(rect(
                x0 + 22.0,
                middle - half,
                rename[0].x - 8.0,
                middle + half,
            ));
        }
        lines.push(Line { r, rename, delete });
        y += h;
    }
    let new = rect(x0, y + 2.0, x1, y + 2.0 + m.item());
    Sheet {
        lines,
        new,
        field,
        height: new[1].y + FOOT - s0.y,
    }
}

impl Settings {
    /// The shell's profiles, after a change of them: the open sheet lists
    /// them again.
    pub fn take_profiles(&mut self, profiles: Option<Profiles>) {
        if self.profile_list.is_some() {
            self.profile_list = profiles.as_ref().map(Profiles::names);
        }
        self.profiles = profiles;
    }

    /// Whether the profiles' button shows, which it does only beside a
    /// settings file, with the profiles it holds.
    pub(super) fn has_profiles(&self) -> bool {
        self.profiles.is_some()
    }

    /// The line whose name is being typed, while one is.
    pub(super) fn renaming(&self) -> Option<usize> {
        match self.editing.as_ref()?.field {
            Field::Profile(i) => Some(i),
            _ => None,
        }
    }

    /// The open sheet laid out in its box `sheet`.
    pub(super) fn laid_profiles(&self, sheet: [Point; 2]) -> Sheet {
        let count = self.profile_list.as_ref().map_or(0, Vec::len);
        sheet_lines(self.m, count, self.renaming(), sheet)
    }

    pub(super) fn profiles_height(&self) -> f32 {
        self.laid_profiles([Point::new(0.0, 0.0); 2]).height
    }

    pub(super) fn open_profiles(&mut self) {
        self.profile_list = self.profiles.as_ref().map(Profiles::names);
    }

    /// What is at `local` in the open sheet `sheet`.
    pub(super) fn profile_hit(&self, sheet: [Point; 2], local: (f32, f32)) -> Hit {
        let laid = self.laid_profiles(sheet);
        if contains(laid.new, local) {
            return Hit::ProfileNew;
        }
        if laid.field.is_some_and(|f| contains(f, local)) {
            return Hit::ProfileField;
        }
        for (i, line) in laid.lines.iter().enumerate() {
            if line.delete.is_some_and(|d| contains(d, local)) {
                return Hit::ProfileDelete(i);
            }
            if contains(line.rename, local) {
                return Hit::ProfileRename(i);
            }
            if contains(line.r, local) {
                return Hit::Profile(i);
            }
        }
        Hit::Sheet
    }

    /// A press on `hit` at `local`, in a window `size` large, while the
    /// profiles are open.
    pub(super) fn press_profiles(
        &mut self,
        hit: Option<Hit>,
        local: (f32, f32),
        size: (f32, f32),
    ) -> Response {
        let names = self.profile_list.clone().unwrap_or_default();
        let name = |i: usize| names.get(i).cloned();
        match hit {
            // The active one, which shows already.
            Some(Hit::Profile(0)) | Some(Hit::Sheet) => Response::Nothing,
            Some(Hit::Profile(i)) => {
                self.profile_list = None;
                name(i).map_or(Response::Redraw, |n| Response::Profile(Act::Switch(n)))
            }
            Some(Hit::ProfileNew) => Response::Profile(Act::New),
            Some(Hit::ProfileDelete(i)) => {
                name(i).map_or(Response::Redraw, |n| Response::Profile(Act::Delete(n)))
            }
            Some(Hit::ProfileRename(i)) => {
                let Some(n) = name(i) else {
                    return Response::Nothing;
                };
                let text: Vec<char> = n.chars().collect();
                self.editing = Some(Edit {
                    path: "profile",
                    field: Field::Profile(i),
                    caret: text.len(),
                    text,
                    wrong: None,
                });
                Response::Redraw
            }
            Some(Hit::ProfileField) => {
                let sheet = self.sheet(size);
                if let Some([f0, _]) = self.laid_profiles(sheet).field {
                    self.move_caret(local.0 - (f0.x + self.m.field_pad()));
                }
                Response::Redraw
            }
            _ => {
                self.profile_list = None;
                Response::Redraw
            }
        }
    }

    /// The name typed renames its profile, where it can name one. Wrong, it
    /// says so and stays, or with `!stay`, goes as it was.
    pub(super) fn commit_profile(&mut self, edit: Edit, i: usize, stay: bool) -> Response {
        let to: String = edit.text.iter().collect();
        let to = to.trim().to_owned();
        let names = self.profile_list.clone().unwrap_or_default();
        let Some(from) = names.get(i).cloned() else {
            return Response::Redraw;
        };
        if to == from {
            return Response::Redraw;
        }
        let free = (self.profiles.as_ref())
            .map_or_else(|| profiles::check(&to), |p| p.free(&to, Some(&from)));
        match free {
            Ok(()) => Response::Profile(Act::Rename { from, to }),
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

    /// The sidebar's button, with the active profile's name.
    pub(super) fn draw_profiles_button(&self, card: &mut Card) {
        let Some(r) = self.profile_rect() else {
            return;
        };
        let open = self.profile_list.is_some();
        let a = if self.lit(Hit::ProfilesButton) || open {
            0.1
        } else {
            0.06
        };
        card.fill(r, 8.0, card.ink(a));
        let [b0, b1] = r;
        let name = self
            .profiles
            .as_ref()
            .map_or(profiles::DEFAULT, Profiles::active);
        let middle = (b0.y + b1.y) / 2.0;
        // The name, cut short where it is longer than the button, before
        // what it is, which says so where no row's label does.
        let word = "profile";
        let small = self.m.small();
        let room = b1.x - b0.x - 46.0 - card.pen.width(word, small);
        let name = (card.pen).fit_in(crate::fonts::Family::Sans, name, room, self.m.label());
        let at = card.at(b0.x + 10.0, middle);
        card.write(&name, at, Align::Start, self.m.label(), card.ink(0.9));
        let end = card.at(b1.x - 24.0, middle);
        card.write(word, end, Align::End, small, card.ink(0.45));
        let arrow = card.at(b1.x - 12.0, middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::ChevronDown, arrow, small + 1.0, ink);
    }

    /// The open sheet, over the window.
    pub(super) fn draw_profiles(&mut self, card: &mut Card, size: (f32, f32)) {
        let Some(names) = self.profile_list.clone() else {
            return;
        };
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let small = self.m.small();
        let title = card.at(s0.x + 14.0, s0.y + TITLE);
        card.write("Profiles", title, Align::Start, small, card.ink(0.5));
        let laid = self.laid_profiles(s);
        let renaming = self.renaming();
        for (i, line) in laid.lines.iter().enumerate() {
            let [r0, r1] = line.r;
            let middle = r0.y + self.m.item() / 2.0;
            let lit = [
                Hit::Profile(i),
                Hit::ProfileRename(i),
                Hit::ProfileDelete(i),
            ]
            .into_iter()
            .any(|h| self.lit(h));
            if lit && i > 0 {
                card.fill(
                    rect(r0.x, r0.y, r1.x, r0.y + self.m.item()),
                    7.0,
                    card.ink(0.06),
                );
            }
            let dot = Circle {
                center: card.at(r0.x + 10.0, middle),
                r: 3.5,
                color: if i == 0 {
                    card.accent(1.0)
                } else {
                    card.ink(0.2)
                },
            };
            card.scene.push(dot);
            match laid.field.filter(|_| renaming == Some(i)) {
                Some(f) => {
                    let edit = self.editing.as_ref().expect("renaming types into a field");
                    let said = Said {
                        text: edit
                            .wrong
                            .clone()
                            .unwrap_or_else(|| "Enter renames it".into()),
                        loud: edit.wrong.is_some(),
                        width: f[1].x - f[0].x,
                    };
                    let carets = self.draw_box(card, f, (&edit.text, Some(edit.caret)), true, said);
                    if let Some(carets) = carets {
                        self.carets = carets;
                    }
                }
                None => {
                    let at = card.at(r0.x + 22.0, middle);
                    let ink = card.ink(if i == 0 { 0.92 } else { 0.75 });
                    card.write(&names[i], at, Align::Start, self.m.label(), ink);
                    if i == 0 {
                        let end = card.at(line.rename[0].x - 8.0, middle);
                        card.write("active", end, Align::End, small, card.accent(1.0));
                    }
                }
            }
            if lit || renaming == Some(i) {
                let buttons = [(Some(line.rename), "Rename", Hit::ProfileRename(i))];
                let delete = [(line.delete, "Delete", Hit::ProfileDelete(i))];
                for (r, word, hit) in buttons.into_iter().chain(delete) {
                    let Some(r) = r else { continue };
                    card.fill(r, 6.0, card.ink(if self.lit(hit) { 0.12 } else { 0.06 }));
                    let c = card.at((r[0].x + r[1].x) / 2.0, (r[0].y + r[1].y) / 2.0);
                    card.write(word, c, Align::Middle, small, card.ink(0.8));
                }
            }
        }
        let [n0, n1] = laid.new;
        if self.lit(Hit::ProfileNew) {
            card.fill(laid.new, 7.0, card.ink(0.06));
        }
        let middle = (n0.y + n1.y) / 2.0;
        let plus = card.at(n0.x + 10.0, middle);
        let ink = card.ink(0.7);
        card.icon(Symbol::Plus, plus, small + 1.0, ink);
        let at = card.at(n0.x + 22.0, middle);
        let new = "New, a copy of the active one";
        card.write(new, at, Align::Start, self.m.label(), card.ink(0.75));
    }
}
