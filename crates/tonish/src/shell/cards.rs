//! The cards beside the one the shell acts on. A card pinned away from the
//! bar, or let go free, stays while others open, so several can be open at
//! once, on one monitor or on several. The shell acts on one of them at a
//! time, the active card, in `Shell::popup`, which every event on a card
//! and every key goes to: the card opened last, or the one pressed last.
//! The others wait in `Shell::others` until a press, or the pointer while no
//! card is loose, makes one of them the active card in its place.
//!
//! At most one card is loose, neither pinned nor free: the one opened last
//! from a panel, which holds the grab and folds away at a click elsewhere.
//! It is always the active card, since anything that makes another card
//! active folds it first, as a click elsewhere would.

use engine::{OutputId, PopupSpec};

use super::{Content, Shell};
use renderer::Point;

use crate::liquid::{self, Edge};
use crate::widgets::{launcher, power, sheet};

/// A card waiting beside the active one, and what it shows.
pub(super) struct Open {
    pub(super) card: liquid::Card,
    pub(super) content: Content,
}

impl Shell {
    /// Whether the active card is loose: open, and neither pinned nor free.
    pub(super) fn loose(&self) -> bool {
        self.popup
            .as_ref()
            .is_some_and(|p| !p.closing() && !stays(p))
    }

    /// How long the active card stays once the pointer has gone from it and
    /// its bar: only a loose card, opened by a press, as one opened from a
    /// key is used from the keyboard, where the settings close it at all.
    /// The power menu closes when idle instead ([`Shell::power_due`]): two
    /// timers on one card would race. A card filling its monitor stays
    /// however long the pointer is on another monitor, as while a video
    /// plays there.
    pub(super) fn close_after(&self) -> Option<std::time::Duration> {
        let p = self.popup.as_ref()?;
        let power = self.content == Content::Widget(power::NAME);
        if !self.loose() || self.from_key || power || self.fullscreen_widget().is_some() {
            return None;
        }
        let seconds = self.monitor(p.spec.parent.0)?.config.panel.close_after;
        (seconds > 0.0).then(|| std::time::Duration::from_secs_f32(seconds))
    }

    /// Whether the pointer at `at` on `on` is on the active card or on the
    /// bar it hangs from. The power menu's home is its card alone: it opens
    /// from a key too, and the pointer resting on its widget on the bar is
    /// not at the menu. So is that of a panel that opened from another edge
    /// than the bar's, which the pointer crosses the monitor to reach.
    ///
    /// The bar counts on the popup too, where no card is. As the grab
    /// starts, Hyprland gives the pointer to the grab's surface, the whole
    /// monitor, and keeps it there over the bar while the grab lasts
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/managers/SeatManager.cpp#L645-L677>,
    /// <https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/managers/input/InputManager.cpp#L562-L578>).
    /// Sway leaves the pointer on the bar's own surface.
    pub(super) fn home(&self, on: engine::On, at: (f32, f32)) -> bool {
        let Some(p) = &self.popup else {
            return false;
        };
        let (output, surface) = p.spec.parent;
        let from_bar = (self.monitor(output))
            .and_then(|m| m.panel(surface))
            .is_some_and(|panel| panel.side() == p.home().side);
        let bar = self.content != Content::Widget(power::NAME) && from_bar;
        match on {
            engine::On::Surface(o, s) => bar && (o, s) == (output, surface),
            engine::On::Popup(o) if o == output => {
                self.filled(o)
                    || p.on_card(at)
                    || bar && self.bar_under(o, at).is_some_and(|(s, _)| s == surface)
            }
            engine::On::Popup(_) | engine::On::Window => false,
        }
    }

    /// The pointer is `home`, on the active card or the bar it hangs from,
    /// or has gone elsewhere, which sets the card's time going.
    pub(super) fn pointer_home(&mut self, home: bool) {
        if home {
            self.away = None;
        } else if self.away.is_none() && self.close_after().is_some() {
            self.away = Some(std::time::Instant::now());
        }
        self.power_pointer(home);
    }

    /// Makes the card at `at` on the popup of monitor `output` the active
    /// one, from among those waiting. A `press` folds a loose active card
    /// first, as a click elsewhere would; the pointer passing over a card
    /// leaves a loose one be, and one filling another monitor, as one
    /// would watch a video there; and the active card as it is. A held
    /// card keeps every event until it is let go. Returns whether the
    /// active card is the one at `at`.
    pub(super) fn activate(&mut self, output: OutputId, at: (f32, f32), press: bool) -> bool {
        // The cards waiting there are hidden under the panel filling it.
        if self.filled(output) {
            return true;
        }
        let on = |p: &liquid::Card| p.spec.parent.0 == output && p.on_card(at) && !p.closing();
        match &self.popup {
            Some(p) if p.held() => return true,
            Some(p) if on(p) => return true,
            _ => {}
        }
        let Some(i) = self.others.iter().rposition(|o| on(&o.card)) else {
            return false;
        };
        if !press && (self.loose() || self.fullscreen_widget().is_some()) {
            return false;
        }
        if self.loose() {
            self.close();
        }
        let open = self.others.remove(i);
        self.set_aside();
        self.content = open.content;
        self.popup = Some(open.card);
        self.panel_pointer = None;
        true
    }

    /// The bar under `at` on the popup of monitor `output`, where no card
    /// is, and `at` on it; none while a panel fills the monitor, over the
    /// bars.
    pub(super) fn bar_under(
        &self,
        output: OutputId,
        at: (f32, f32),
    ) -> Option<(engine::SurfaceId, (f32, f32))> {
        if self.filled(output) {
            return None;
        }
        // The row of the bar a panel's island holds is the bar's, with its
        // widgets on it.
        let on_card =
            (self.cards_on(output)).any(|p| p.on_card(at) && !p.on_row(at) && !p.closing());
        let m = self.monitors.get(&output)?;
        if on_card {
            return None;
        }
        let screen = m.size();
        let pieces = m.screen.pieces(screen);
        pieces.iter().enumerate().find_map(|(i, piece)| {
            let super::screen::Piece::Panel(p) = piece else {
                return None;
            };
            let [p0, p1] = p.rect(screen);
            let inside = (p0.x..p1.x).contains(&at.0) && (p0.y..p1.y).contains(&at.1);
            inside.then_some((engine::SurfaceId(i), (at.0 - p0.x, at.1 - p0.y)))
        })
    }

    /// Whether `on` is the popup the active card is on.
    pub(super) fn on_active(&self, on: engine::On) -> bool {
        matches!(on, engine::On::Popup(output)
            if self.popup.as_ref().is_some_and(|p| p.spec.parent.0 == output))
    }

    pub(super) fn set_aside(&mut self) {
        self.leave_fullscreen();
        self.drop_leaving();
        if let Some(mut card) = self.popup.take() {
            // Its monitor's whole input goes with the active card's place.
            if card.covers() {
                card.cover(false);
            }
            self.others.push(Open {
                card,
                content: self.content,
            });
        }
    }

    /// The card showing `content`, among those waiting, if one does and
    /// stays open, which it makes the active card, as [`Shell::activate`]
    /// does. Returns whether the active card shows it now.
    pub(super) fn bring(&mut self, content: Content) -> bool {
        if self.content == content && self.popup.as_ref().is_some_and(|p| !p.closing()) {
            return true;
        }
        let Some(i) = (self.others.iter()).rposition(|o| o.content == content && !o.card.closing())
        else {
            return false;
        };
        if self.loose() {
            self.close();
        }
        let open = self.others.remove(i);
        self.set_aside();
        self.content = open.content;
        self.popup = Some(open.card);
        self.panel_pointer = None;
        true
    }

    /// Every card on the popup of monitor `output`, those waiting first, in
    /// the order they wait, and the active card last, which is drawn over
    /// them.
    pub(super) fn cards_on(&self, output: OutputId) -> impl Iterator<Item = &liquid::Card> {
        (self.others.iter().map(|o| &o.card))
            .chain(&self.popup)
            .filter(move |p| p.spec.parent.0 == output)
    }

    /// The popup of every monitor with a card on it, which takes the pointer
    /// over each of its cards. The active card's holds the grab, if it asks
    /// for it, and hangs from the panel the active card opened from. The
    /// cards waiting hold none, as pinned or free cards hold none.
    pub(super) fn specs(&self) -> Vec<PopupSpec> {
        let mut specs: Vec<PopupSpec> = Vec::new();
        if let Some(p) = &self.popup {
            let mut spec = p.spec.clone();
            spec.input.extend(self.indicator_input(spec.parent.0));
            specs.push(spec);
        }
        for o in &self.others {
            let output = o.card.spec.parent.0;
            match specs.iter_mut().find(|s| s.parent.0 == output) {
                Some(spec) => spec.input.extend(&o.card.spec.input),
                None => specs.push(PopupSpec {
                    grab: false,
                    ..o.card.spec.clone()
                }),
            }
        }
        specs
    }

    /// Every card on monitor `output` goes, as when the engine closed its
    /// popup.
    pub(super) fn drop_cards(&mut self, output: OutputId) {
        let dropped = (self.cards_showing())
            .filter(|(p, _)| p.spec.parent.0 == output)
            .map(|(p, content)| (p.id(), content, p.spec.parent))
            .collect();
        self.others.retain(|o| o.card.spec.parent.0 != output);
        if self
            .popup
            .as_ref()
            .is_some_and(|p| p.spec.parent.0 == output)
        {
            self.popup = None;
        }
        self.cards_dropped(dropped);
    }
}

// ── Docked to one another ────────────────────────────────────────────────────

impl Shell {
    /// The sides of card `p` another may dock to, as its monitor's settings
    /// round and line them.
    fn sides_of(&self, p: &liquid::Card) -> Vec<Edge> {
        let Some(m) = self.monitors.get(&p.spec.parent.0) else {
            return Vec::new();
        };
        let round = m.config.panel.radius.iter().fold(0.0f32, |a, &r| a.max(r));
        p.sides(round, m.config.border.ceil())
    }

    pub(super) fn every(&self) -> impl Iterator<Item = &liquid::Card> {
        (self.others.iter().map(|o| &o.card)).chain(&self.popup)
    }

    fn every_mut(&mut self) -> impl Iterator<Item = &mut liquid::Card> {
        (self.others.iter_mut().map(|o| &mut o.card)).chain(&mut self.popup)
    }

    /// The cards that hang from a side of card `id`, which have yet to go.
    fn docked_to(&self, id: u64) -> Vec<u64> {
        let Some(base) = self.every().find(|p| p.id() == id) else {
            return Vec::new();
        };
        let sides = self.sides_of(base);
        (self.every())
            .filter(|p| p.id() != id && !p.gone() && sides.iter().any(|e| p.hangs_from(e)))
            .map(liquid::Card::id)
            .collect()
    }

    /// Card `id` and every card docked to it, and to those, which move with
    /// it.
    fn with_docked(&self, id: u64) -> Vec<u64> {
        let mut all = vec![id];
        let mut k = 0;
        while let Some(&next) = all.get(k) {
            for d in self.docked_to(next) {
                if !all.contains(&d) {
                    all.push(d);
                }
            }
            k += 1;
        }
        all
    }

    /// Before the cards on monitor `output` step: each may dock to the
    /// sides of the cards pinned at rest there, but not to its own, nor to
    /// those of cards docked to it, which would move away with it as it
    /// docks. Returns every card's sides now, for [`Shell::carry_docked`].
    pub(super) fn offer_sides(&mut self, output: OutputId) -> Vec<(u64, Vec<Edge>)> {
        let Some(m) = self.monitors.get(&output) else {
            return Vec::new();
        };
        let look = liquid::Look::new(&m.config, &m.animation());
        let on = |p: &liquid::Card| p.spec.parent.0 == output;
        let sides: Vec<_> = (self.every().filter(|p| on(p)))
            .map(|p| (p.id(), self.sides_of(p)))
            .collect();
        let offered: Vec<_> = (self.every().filter(|p| on(p)))
            .filter(|p| p.pinned() && !p.moving())
            .map(liquid::Card::id)
            .collect();
        let carried: Vec<_> = (self.every().filter(|p| on(p)))
            .map(|p| (p.id(), self.with_docked(p.id())))
            .collect();
        let screen = m.size();
        for p in self.every_mut().filter(|p| on(p)) {
            let mine = &carried.iter().find(|(id, _)| *id == p.id()).unwrap().1;
            // Only where it fits across too, on the monitor, which the
            // range along the side leaves out.
            let fits = |e: &Edge| {
                let [p0, p1] = liquid::Pose::hanging(0.0, p.size, e.side).rect(e);
                let (lo, hi) = match e.side {
                    engine::Side::Above | engine::Side::Below => ((p0.y, p1.y), screen.1),
                    engine::Side::Left | engine::Side::Right => ((p0.x, p1.x), screen.0),
                };
                lo.0 >= 0.0 && lo.1 <= hi
            };
            let docks = (sides.iter())
                .filter(|(id, _)| offered.contains(id) && !mine.contains(id))
                .flat_map(|(_, s)| s.iter().filter(|e| fits(e)).map(|e| look.dock(*e, p.size)))
                .filter(|d| d.range.1 > d.range.0)
                .collect();
            p.others(docks);
        }
        self.keep_held_off(output);
        sides
    }

    /// The card held on monitor `output`, if one is, keeps off the others
    /// there, and with it the cards docked to it: it may meet them, and dock
    /// to their sides, and meet the card it hangs from, but go into none.
    fn keep_held_off(&mut self, output: OutputId) {
        let on = |p: &liquid::Card| p.spec.parent.0 == output;
        let held = self
            .every()
            .find(|p| on(p) && p.held())
            .map(liquid::Card::id);
        for p in self.every_mut().filter(|p| on(p)) {
            p.keep_off(Vec::new(), [0.0; 4]);
        }
        let Some(id) = held else {
            return;
        };
        let group = self.with_docked(id);
        let Some(own) = (self.every().find(|p| p.id() == id)).map(liquid::Card::outline) else {
            return;
        };
        let union = (self.every().filter(|p| group.contains(&p.id())))
            .map(liquid::Card::outline)
            .fold(own, |a, b| {
                [
                    Point::new(a[0].x.min(b[0].x), a[0].y.min(b[0].y)),
                    Point::new(a[1].x.max(b[1].x), a[1].y.max(b[1].y)),
                ]
            });
        let reach = [
            own[0].x - union[0].x,
            own[0].y - union[0].y,
            union[1].x - own[1].x,
            union[1].y - own[1].y,
        ];
        let others: Vec<_> = (self.every())
            .filter(|p| on(p) && !group.contains(&p.id()))
            .filter(|p| !p.closing() && !p.is_passive())
            .map(|p| {
                let [p0, p1] = p.outline();
                [
                    Point::new(p0.x - APART, p0.y - APART),
                    Point::new(p1.x + APART, p1.y + APART),
                ]
            })
            .collect();
        if let Some(p) = self.every_mut().find(|p| p.id() == id) {
            p.keep_off(others, reach);
        }
    }

    /// After the cards on monitor `output` stepped from where `before` has
    /// their sides: a card that hangs from a side of one that moved moves
    /// with it, and so on down every card docked to that one.
    pub(super) fn carry_docked(&mut self, output: OutputId, before: &[(u64, Vec<Edge>)]) {
        for _ in 0..=before.len() {
            let mut moved = false;
            for (id, was) in before {
                let Some(base) = self.every().find(|p| p.id() == *id) else {
                    continue;
                };
                let now = self.sides_of(base);
                for p in self.every_mut() {
                    if p.id() == *id || p.spec.parent.0 != output {
                        continue;
                    }
                    let Some(from) = was.iter().find(|e| p.hangs_from(e)) else {
                        continue;
                    };
                    if let Some(to) = now.iter().find(|e| e.side == from.side && *e != from) {
                        p.carry(*to);
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }

    /// Folds the cards docked to card `id` first, those docked to them
    /// before them, and returns whether any have yet to go: card `id` folds
    /// once they have, as [`Shell::fold_waiting`] sees to.
    pub(super) fn fold_docked(&mut self, id: u64) -> bool {
        let docked = self.docked_to(id);
        if docked.is_empty() {
            return false;
        }
        for d in docked {
            self.fold(d);
        }
        if !self.fold_after.contains(&id) {
            self.fold_after.push(id);
        }
        true
    }

    /// Folds card `id`, active or waiting, once the cards docked to it have.
    fn fold(&mut self, id: u64) {
        if self.popup.as_ref().is_some_and(|p| p.id() == id) {
            self.close();
            return;
        }
        if self.fold_docked(id) {
            return;
        }
        let Some(i) = self.others.iter().position(|o| o.card.id() == id) else {
            return;
        };
        if self.others[i].card.closing() {
            return;
        }
        let (output, surface) = self.others[i].card.spec.parent;
        match self.others[i].content {
            Content::Widget(name) => {
                if let Some(w) = self
                    .monitors
                    .get(&output)
                    .and_then(|m| m.panel_widget(surface, name))
                {
                    w.panel_closed();
                }
                if name == launcher::NAME {
                    self.redraw_also(engine::On::Surface(output, surface));
                }
            }
            Content::Hover(_) => {}
        }
        self.others[i].card.close();
        self.redraw_also(engine::On::Popup(output));
    }

    /// The cards waiting for those docked to them to fold fold, once those
    /// have gone.
    pub(super) fn fold_waiting(&mut self) {
        let ready: Vec<_> = (self.fold_after.iter().copied())
            .filter(|&id| self.docked_to(id).is_empty())
            .collect();
        self.fold_after.retain(|id| !ready.contains(id));
        for id in ready {
            self.fold(id);
        }
    }
}

// ── The button ───────────────────────────────────────────────────────────────

impl Shell {
    /// Where the heading of card `p`, showing `content`, has the button
    /// that closes it, from its top right corner, as the widget whose panel
    /// it is grows it.
    fn button_of(&self, p: &liquid::Card, content: Content) -> (f32, f32) {
        let (output, surface) = p.spec.parent;
        match content {
            Content::Widget(name) => (self.monitors.get(&output))
                .and_then(|m| m.panel_widget(surface, name))
                .map_or(sheet::BUTTON, |w| w.panel_button()),
            Content::Hover(_) => sheet::BUTTON,
        }
    }

    /// Every card on monitor `output` has its button where its heading
    /// puts it, which may have grown or moved with the settings.
    pub(super) fn place_buttons(&mut self, output: OutputId) {
        let on = |p: &liquid::Card| p.spec.parent.0 == output;
        let waiting: Vec<_> = (self.others.iter())
            .filter(|o| on(&o.card))
            .map(|o| self.button_of(&o.card, o.content))
            .collect();
        let active = (self.popup.as_ref()).map(|p| self.button_of(p, self.content));
        for (o, b) in self.others.iter_mut().filter(|o| on(&o.card)).zip(waiting) {
            o.card.place_button(b);
        }
        if let (Some(p), Some(b)) = (self.popup.as_mut(), active) {
            p.place_button(b);
        }
    }
}

// ── Kept apart ───────────────────────────────────────────────────────────────

/// How far two cards may come to each other: a pixel into each other,
/// so that two side by side meet without the faint line two shapes
/// meeting at a fraction of a pixel leave, each half covering the pixel
/// between them. Their concave corners at an edge both meet melt into one
/// another, and nothing a card holds lies that near its side.
const APART: f32 = -1.0;

impl Shell {
    /// The card whose side card `id` hangs from, if it hangs from one.
    fn base_of(&self, id: u64) -> Option<u64> {
        let card = self.every().find(|p| p.id() == id)?;
        (self.every())
            .filter(|q| q.id() != id)
            .find(|q| self.sides_of(q).iter().any(|e| card.hangs_from(e)))
            .map(liquid::Card::id)
    }

    /// Card `id`, with the cards docked to it, comes to rest where it
    /// overlaps no other card on its monitor: along the edge it hangs from,
    /// as near as there is room, or, where there is none and it may `float`,
    /// off every edge, the least way out of the others and on the monitor.
    /// `at_once` moves a card that has yet to grow out without a motion.
    /// Cards that move about, held, folding, or showing a hover, are left
    /// out of it, and the one it hangs from, which it meets.
    pub(super) fn keep_apart(&mut self, id: u64, at_once: bool, float: bool) {
        let Some(card) = self.every().find(|p| p.id() == id) else {
            return;
        };
        let restless = |p: &liquid::Card| p.closing() || p.is_passive() || p.held();
        if restless(card) {
            return;
        }
        let output = card.spec.parent.0;
        let Some(m) = self.monitors.get(&output) else {
            return;
        };
        let gap = APART;
        let screen = m.size();
        let group = self.with_docked(id);
        let base = self.base_of(id);
        let union = (self.every())
            .filter(|p| group.contains(&p.id()))
            .map(liquid::Card::rest_outline)
            .reduce(|a, b| {
                [
                    Point::new(a[0].x.min(b[0].x), a[0].y.min(b[0].y)),
                    Point::new(a[1].x.max(b[1].x), a[1].y.max(b[1].y)),
                ]
            });
        let Some(union) = union else {
            return;
        };
        let others: Vec<_> = (self.every())
            .filter(|p| p.spec.parent.0 == output && !group.contains(&p.id()))
            .filter(|p| Some(p.id()) != base && !restless(p))
            .map(|p| {
                let [p0, p1] = p.rest_outline();
                [
                    Point::new(p0.x - gap, p0.y - gap),
                    Point::new(p1.x + gap, p1.y + gap),
                ]
            })
            .collect();
        if !others.iter().any(|o| overlap(&union, o)) {
            return;
        }
        let (edge, out) = (card.edge, card.out());
        let ((d0, d1), along) = card.along();
        let middle = {
            let [p0, p1] = card.rest_rect();
            ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
        };
        if !out && let Some(by) = slide(&edge, &union, &others, (d0 - along, d1 - along)) {
            if let Some(p) = self.every_mut().find(|p| p.id() == id) {
                p.slide(by, at_once);
            }
            return;
        }
        if !float {
            return;
        }
        if let Some((dx, dy)) = shift(&union, &others, screen)
            && let Some(p) = self.every_mut().find(|p| p.id() == id)
        {
            p.float((middle.0 + dx, middle.1 + dy), at_once);
        }
    }
}

fn overlap(a: &[Point; 2], b: &[Point; 2]) -> bool {
    a[0].x < b[1].x && b[0].x < a[1].x && a[0].y < b[1].y && b[0].y < a[1].y
}

/// How far along `edge` to move what lies in `union` for it to overlap
/// none of `others`, the least way, within `room`, if any way does.
fn slide(edge: &Edge, union: &[Point; 2], others: &[[Point; 2]], room: (f32, f32)) -> Option<f32> {
    // Along and across the edge, from least to most.
    let span = |r: &[Point; 2]| {
        let (a, b) = (edge.local((r[0].x, r[0].y)), edge.local((r[1].x, r[1].y)));
        ((a.0.min(b.0), a.0.max(b.0)), (a.1.min(b.1), a.1.max(b.1)))
    };
    let (ua, uc) = span(union);
    let blocked: Vec<_> = (others.iter().map(span))
        .filter(|(_, oc)| uc.0 < oc.1 && oc.0 < uc.1)
        .map(|(oa, _)| (oa.0 - ua.1, oa.1 - ua.0))
        .collect();
    let free = |by: f32| {
        by >= room.0 - 1e-3
            && by <= room.1 + 1e-3
            && blocked.iter().all(|&(lo, hi)| by <= lo || by >= hi)
    };
    let ends = blocked.iter().flat_map(|&(lo, hi)| [lo, hi]);
    ([0.0, room.0, room.1].into_iter().chain(ends))
        .map(|by| by.clamp(room.0.min(room.1), room.1.max(room.0)))
        .filter(|&by| free(by))
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// How far to move what lies in `union` for it to overlap none of
/// `others` and stay on a monitor `screen` large, the least way: straight
/// out of one of them, or out of two, across and along.
fn shift(union: &[Point; 2], others: &[[Point; 2]], screen: (f32, f32)) -> Option<(f32, f32)> {
    let moved = |(dx, dy): (f32, f32)| {
        [
            Point::new(union[0].x + dx, union[0].y + dy),
            Point::new(union[1].x + dx, union[1].y + dy),
        ]
    };
    let fits = |d: (f32, f32)| {
        let r = moved(d);
        r[0].x >= 0.0
            && r[0].y >= 0.0
            && r[1].x <= screen.0
            && r[1].y <= screen.1
            && !others.iter().any(|o| overlap(&r, o))
    };
    let outs: Vec<(f32, f32)> = (others.iter())
        .flat_map(|o| {
            [
                (o[0].x - union[1].x, 0.0),
                (o[1].x - union[0].x, 0.0),
                (0.0, o[0].y - union[1].y),
                (0.0, o[1].y - union[0].y),
            ]
        })
        .collect();
    let both = (outs.iter()).flat_map(|a| outs.iter().map(move |b| (a.0 + b.0, a.1 + b.1)));
    (outs.iter().copied().chain(both))
        .filter(|&d| fits(d))
        .min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
}

/// Pinned away from the bar or let go free, it stays as others open and at
/// a click elsewhere. A hover floats free too, but folds as any loose card.
fn stays(p: &liquid::Card) -> bool {
    !p.is_passive() && (p.pinned() || p.out())
}
