use engine::{Button, OutputId, PopupSpec, Side, SurfaceId};
use tracing::{debug, info, warn};

use super::{Content, Shell, Spot};
use crate::config::{Along, HoverLook, Opens};
use crate::frame;
use crate::hud;
use crate::hyprland;
use crate::landing;
use crate::liquid;
use crate::motion::smoothstep;
use crate::panel::{Anchor, Orientation, bar_edges};
use crate::settings;
use crate::widgets::{Pressed, Widget, brightness, hover, launcher, nzxt, power};

/// Where a card hangs from a panel, as [`Shell::place`] finds it.
pub(super) struct Place {
    /// The panel's own first, which the card opens from, then the other
    /// edges it may dock to.
    pub(super) docks: Vec<liquid::Dock>,
    pub(super) spec: PopupSpec,
}

impl Shell {
    /// A card of `size` out of the panel's inner edge at `at` on the panel,
    /// centred there, but no nearer the panel's ends than where it may dock.
    pub(super) fn hang(
        &self,
        output: OutputId,
        surface: SurfaceId,
        at: (f32, f32),
        size: (f32, f32),
    ) -> Option<liquid::Card> {
        let place = self.place(output, surface, size)?;
        let (x, y) = place.spec.parent_at;
        let bar = place.docks[0];
        let home = bar.edge.local((x as f32 + at.0, y as f32 + at.1)).0;
        let m = self.monitors.get(&output)?;
        let (anim, border) = (m.animation(), m.config.border);
        // Near a corner, in it, against the frame's side too, as a card let
        // go there settles: kept off the side by its concave corners alone,
        // it left a sliver of the bar beside it that looked like a gap.
        let half = liquid::along_across(bar.edge.side, size).0 / 2.0 + border;
        let flush = liquid::flush_at(&bar.corners, half);
        let home = liquid::rest(home, bar.range, flush, anim.detaching.distance);
        let mut card = liquid::Card::new(place.spec, place.docks, size, home, anim, border);
        // As the bar's island, it holds the bar's row above what it holds,
        // as a hover the bar grows into does, so that the bar's widgets
        // keep their place on it and a press on one reaches it.
        if let Some(s) = bar.edge.bar.filter(|_| bar.island) {
            card.keep_row(s.behind());
        }
        // A step of no time, for the input region the engine needs before
        // the first frame.
        card.step(0.0);
        Some(card)
    }

    /// A hover's badge of `size`, its near side on the bar's inner edge,
    /// under `at`, but no nearer the bar's ends than its straight edge
    /// leaves room for the badge's line and concave corners: past that,
    /// they would curve out of nothing. Nearer an end with an edge across
    /// it, it lies in the corner, its side on that edge, as a panel that
    /// opens there does. On a bar too short for its corners, the bar grows
    /// into it as its island, as [`Shell::hover_island`] has it, or where
    /// the bar can't, as one merged into the frame, it hangs from the bar's
    /// middle, and its corners shrink to the room left beside it as it is
    /// drawn. Its card is free and passive, so that it never docks, moves
    /// another card or takes the pointer as a panel does.
    pub(super) fn hang_hover(
        &self,
        at: Spot,
        size: (f32, f32),
        look: &HoverLook,
    ) -> Option<liquid::Card> {
        let m = self.monitors.get(&at.output)?;
        let (anim, border) = (m.animation(), m.config.border);
        if let Some((place, island)) = self.hover_island(at.output, at.surface, size, look, false) {
            let middle = place.docks[0].range.0;
            let mut card = liquid::Card::new(place.spec, place.docks, island, middle, anim, border);
            card.passive(true);
            return Some(card);
        }
        let place = self.place(at.output, at.surface, size)?;
        let (x, y) = place.spec.parent_at;
        let liquid::Dock {
            edge: bar, corners, ..
        } = place.docks[0];
        let (along, _) = bar.local((x as f32 + at.middle.0, y as f32 + at.middle.1));
        let (first, last) = self.hover_room(at.output, &bar, size, look)?;
        let (length, depth) = liquid::along_across(bar.side, size);
        // Kept clear of the frame's curve by its concave corner, it would
        // hang that far along the bar from a widget at the bar's end. Only
        // on a bar whose own surface draws it into the corner: the popup
        // draws the others, and stretches them to a panel there, but to no
        // badge.
        let half = length / 2.0 + hover::line(look, bar_edges(&m.config));
        let flush = match bar.bar {
            None => liquid::flush_at(&corners, half),
            Some(_) => [None, None],
        };
        let along = match flush {
            _ if first > last => (bar.straight.0 + bar.straight.1) / 2.0,
            [Some(flush), _] if along < first => flush,
            [_, Some(flush)] if along > last => flush,
            _ => along.clamp(first, last),
        };
        let mut card = liquid::Card::new(place.spec, place.docks, size, along, anim, border);
        let middle = bar.at(along, depth / 2.0);
        // Passive first: floating that near the bar, a card that takes the
        // pointer is pulled onto it, as one let go there is.
        card.passive(true);
        card.float((middle.x, middle.y), true);
        Some(card)
    }

    /// Along the bar's edge `bar` on monitor `output`, between where the
    /// middle of a hover's badge of `size` may hang, with room beside it for
    /// its line and concave corners. The first is past the second on a bar
    /// too short for it.
    fn hover_room(
        &self,
        output: OutputId,
        bar: &liquid::Edge,
        size: (f32, f32),
        look: &HoverLook,
    ) -> Option<(f32, f32)> {
        let (length, depth) = liquid::along_across(bar.side, size);
        let edges = bar_edges(&self.monitors.get(&output)?.config);
        let half = length / 2.0 + hover::beside(look, edges, depth, bar.side);
        Some((bar.straight.0 + half, bar.straight.1 - half))
    }

    /// Where a hover of `size` too long for the bar that is `surface` of
    /// monitor `output` hangs as the bar's island, with the island's size:
    /// as long as the hover, and no shorter than the bar, which the island
    /// is at its start, and as deep as the bar and the hover under it, so
    /// that the bar's widgets keep their place on it. A badge there would
    /// jut past the bar's round ends with its concave corners gone. None
    /// for a hover that fits, unless `keep`, for one that is the island
    /// already, and for a bar the popup doesn't draw, which can't be one.
    pub(super) fn hover_island(
        &self,
        output: OutputId,
        surface: SurfaceId,
        size: (f32, f32),
        look: &HoverLook,
        keep: bool,
    ) -> Option<(Place, (f32, f32))> {
        let bar = self.place(output, surface, size)?.docks[0].edge;
        let s = bar.bar?;
        // On the bar's own straight edge: the dock's runs on over the bar's
        // corners, which `Look::bar_dock` squares off for a panel, but a
        // badge would leave round under its concave corners.
        let own = liquid::Edge {
            straight: s.straight(),
            ..bar
        };
        let (first, last) = self.hover_room(output, &own, size, look)?;
        if first <= last && !keep {
            return None;
        }
        let (length, depth) = liquid::along_across(bar.side, size);
        // No shorter than the bar, line and all, which it keeps to exactly,
        // so that its ends and what it holds stay where the bar's are.
        let line = self.monitors.get(&output)?.config.border;
        let length = length.max(s.ends.1 - s.ends.0 - 2.0 * line);
        let island = liquid::along_across(bar.side, (length, depth + s.behind()));
        let mut place = self.place(output, surface, island)?;
        // `Look::bar_dock` gives a card as long as the bar the island's edge,
        // straight from end to end, but makes only a longer one the island.
        let dock = &mut place.docks[0];
        dock.island |= dock.edge.bar.is_some();
        dock.island.then_some((place, island))
    }

    /// Where a card of `size` hangs from a panel: out of its inner edge, on
    /// the side away from the monitor's edge, so that it hangs from the
    /// panel rather than covers it, and docks no nearer the panel's ends
    /// than its straight inner edge allows, with room for the concave
    /// corners: past that, they would curve out of nothing. On a panel too
    /// short for that, it hangs from the panel's middle, and a panel shorter
    /// than the card becomes it, as [`liquid::Look::bar_dock`] has it. It may
    /// dock to the other straight edges [`frame::edges`] finds too, where it
    /// fits.
    pub(super) fn place(
        &self,
        output: OutputId,
        surface: SurfaceId,
        size: (f32, f32),
    ) -> Option<Place> {
        let monitor = self.monitors.get(&output)?;
        let (area, config) = (monitor.size(), &monitor.config);
        let screen = &monitor.screen;
        let panel = monitor.panel(surface)?;
        let side = match (panel.orientation, panel.anchor) {
            (Orientation::Horizontal, Anchor::Bottom) => Side::Above,
            (Orientation::Horizontal, _) => Side::Below,
            (Orientation::Vertical, Anchor::Right) => Side::Left,
            (Orientation::Vertical, _) => Side::Right,
        };
        // Where the panel starts along the bar, and the bar's edge across, on
        // the monitor, which the popup covers, where its box shows, as long
        // as the engine lands it.
        let [near, far] = monitor.shows(panel);
        let (x, y) = (near.x, near.y);
        let length = liquid::along_across(side, (far.x - near.x, far.y - near.y)).0;
        let (first, last) = panel.far_corners();
        // Its box's corner as the engine zooms it, in whole pixels of
        // tonish's, which the popup is placed from.
        let l = monitor.landing(panel);
        let corner = |at: i32, band: i32| ((at + band) as f32 / config.scale).round() as i32;
        let parent_at = (corner(l.at.0, l.band.0), corner(l.at.1, l.band.1));
        // The bar's edge is its line's outside, which cards hang from and
        // whose line runs on round them, and its back the surface's.
        let t = panel.depth();
        // A bar that runs on into the frame's edge hangs cards from there,
        // past its own edge where it is the thinner.
        let merged = panel.frame.filter(|_| panel.merges());
        let reach = merged.map_or(t, |f| f.inner_edge());
        let (origin, edge, back) = match side {
            Side::Below => (x, y + reach, y),
            Side::Above => (x, y + t - reach, y + t),
            Side::Right => (y, x + reach, x),
            Side::Left => (y, x + t - reach, x + t),
        };
        // Where the bar's edge and its back show: the engine rounds a
        // surface's edges to whole logical pixels at the zoom, and a card
        // hung from the edge unrounded leaves a seam of up to half a pixel,
        // or overlaps it. The bar's own runs on to its box's inner end, as
        // it lands, and a frame's inner edge lies where the frame's shape
        // has it ([`frame::Frame::lands`]).
        let landed = |v: f32| landing::landed(v, config.scale);
        let shown = match side {
            Side::Below => (far.y, near.y),
            Side::Above => (near.y, far.y),
            Side::Right => (far.x, near.x),
            Side::Left => (near.x, far.x),
        };
        let shown = match merged {
            Some(f) => (f.lands(edge), landed(back)),
            None => shown,
        };
        // The bar's surface draws its line from where its own top or left
        // lands, so the line lies up to this far from the edge as it lands.
        let moved = (shown.0 - edge).abs() + (shown.1 - back).abs();
        let (edge, back) = shown;
        // Inside a frame its body is part of the frame's shape, whose edges
        // lie on whole physical pixels on a grid, the bar's with them. The
        // line lies inside that edge, so this moves nothing off it.
        let edge = panel.frame.map_or(edge, |f| f.on_pixel(edge));
        let pixel = monitor.own_scale() * config.scale;
        let reach = panel.edges.border + moved;
        // An edge on a whole pixel comes back a rounding error off it, and
        // would otherwise reach a whole pixel further.
        let overlap = match side {
            Side::Below | Side::Right => {
                edge - ((edge - reach) * pixel + frame::ON_PIXEL).floor() / pixel
            }
            Side::Above | Side::Left => {
                ((edge + reach) * pixel - frame::ON_PIXEL).ceil() / pixel - edge
            }
        };
        let bar_straight = (
            origin + panel.room() + first,
            origin + length - panel.room() - last,
        );
        let mut straight = bar_straight;
        if let Some(f) = merged {
            let along = liquid::along_across(side, area).0;
            let cut = frame::cut(Some(&f), screen.corners.radius);
            straight = (cut, along - cut);
        }
        let bar = liquid::Edge {
            side,
            edge,
            straight,
            // Over the bar's border, so that its line runs into the
            // card's instead of beside it, wherever the landing moved the
            // two apart: at a `scale` of 1.25, a bar 22 thick with a border
            // of 4 lands its edge on 33 logical pixels and draws its line
            // from 27.5, and an overlap of the border alone left a row of
            // the line across every card and notification. On to the whole
            // physical pixel the line starts in: at a `scale` such as 1.4,
            // or on a monitor at 1.25, one of tonish's pixels ends inside
            // one, and a fill that ended where the line starts left that
            // pixel a blend of the two, a faint line across every badge.
            overlap,
            screen: area,
            bar: None,
        };
        let look = liquid::Look::new(config, &monitor.animation());
        let others = frame::edges(
            area,
            screen.frame.as_ref(),
            screen.corners.radius,
            &screen.panels,
        );
        // Only a bar that hangs closes off a pocket beside it: with a gap,
        // the strip above it runs on round its far end.
        let curve = screen.frame.as_ref().map_or(0.0, |f| f.inner_radius());
        let sides = match panel.hangs() {
            true => [0, 1].map(|end| bar.across_end(end, &others).map(|c| (c.edge, curve))),
            false => [None, None],
        };
        // Without a gap or concave corners, the bar hangs from what it touches
        // too, with a radius of 0, unless round corners of its own show there,
        // which the frame would cover.
        let square = panel.frame.is_some() || panel.back_corners() == (0.0, 0.0);
        let hangs = panel.hangs() || (panel.touches() && square);
        // As the whole shape, line and all, which the popup draws with its
        // fill a border in.
        let outside = panel.edges.outside();
        let b = outside.border;
        // Merged into the frame, the bar is part of the frame's shape, and
        // spanning the monitor, it runs into the monitor's rounded corners
        // all along their curves, which the card's surface would cover and
        // lay again exactly only in an opaque colour (`frame::corners_over`):
        // those bars draw themselves.
        let shape = (merged.is_none() && !panel.spans()).then(|| liquid::Bar {
            ends: (bar_straight.0 - first - b, bar_straight.1 + last + b),
            rounded: (first + b, last + b),
            back: if hangs {
                (0.0, 0.0)
            } else {
                let (a, c) = panel.back_corners();
                (a + b, c + b)
            },
            past: panel.back_past(),
            // Its back shows only where it hangs from nothing.
            thickness: if hangs { t } else { (edge - back).abs() },
            // From the frame's inside where a frame runs along its edge.
            hangs: hangs.then(|| {
                let from = t - panel.frame.map_or(0.0, |f| f.inner_edge());
                let curve = if panel.hangs() {
                    outside.inverse_radius
                } else {
                    0.0
                };
                (from, curve)
            }),
            curves: (panel.frame.filter(|_| hangs)).map(|f| self.theme.or_surface(f.color)),
            reach: (0.0, 0.0),
            sides,
            casts: panel.frame.is_none(),
        });
        let mut docks = vec![look.bar_dock(bar, size, shape)];
        docks.extend(
            (others.into_iter())
                .map(|e| look.dock(e, size))
                .filter(|d| d.range.1 > d.range.0),
        );
        let edges: Vec<_> = docks.iter().map(|d| d.edge).collect();
        for d in &mut docks {
            d.corners = [0, 1].map(|end| d.edge.across_end(end, &edges));
        }
        let spec = PopupSpec {
            parent: (output, surface),
            at: (0, 0),
            // Up rather than down, so that at a scale that leaves the
            // monitor a fraction of a pixel over, the card still covers it.
            size: (area.0.ceil() as u32, area.1.ceil() as u32),
            grab: true,
            on_demand: false,
            input: Vec::new(),
            parent_at,
        };
        Some(Place { docks, spec })
    }

    /// How far the ends of the bar whose edge is `bar` run on toward the
    /// edges across them, as [`liquid::Bar::reach`] has it, from where the
    /// cards on monitor `output` are drawn now: a card in a corner beside
    /// the bar, hanging from it or from the edge across, takes that end to
    /// its near side, and no further than the edge across. It follows the
    /// cards rather than a spring of its own, as a stretched bar follows its
    /// card, so that the end moves exactly as they do and never lags or
    /// overshoots them.
    pub(super) fn bar_reach(
        &self,
        output: OutputId,
        bar: &liquid::Edge,
        look: &liquid::Look,
    ) -> (f32, f32) {
        let Some(s) = bar.bar else {
            return (0.0, 0.0);
        };
        let straight = s.straight();
        let mut reach = (0.0f32, 0.0f32);
        for p in self.cards_on(output).filter(|p| !p.is_passive()) {
            let [p0, p1] = liquid::drawn_box(&p.edge, look, &p.pose());
            let (u, v) = (bar.local((p0.x, p0.y)), bar.local((p1.x, p1.y)));
            let (lo, hi) = (u.0.min(v.0), u.0.max(v.0));
            let (near, far) = (u.1.min(v.1), u.1.max(v.1));
            // Against the bar's edge, or over it, and grown out of it: the
            // end draws back as the card leaves the edge, or folds into it,
            // over as far as the bar is thick.
            let t = s.thickness;
            let held = (1.0 - smoothstep(0.0, t, near)) * smoothstep(0.0, t, far);
            if let Some((side, _)) = s.sides[0] {
                reach.0 = reach.0.max((straight.0 - lo.max(side)).max(0.0) * held);
            }
            if let Some((side, _)) = s.sides[1] {
                reach.1 = reach.1.max((hi.min(side) - straight.1).max(0.0) * held);
            }
        }
        reach
    }

    /// `card`, showing `content`, as the active card: in place of a loose
    /// card, which folds away beside it, or goes where `card` hangs instead
    /// where it may ([`Shell::moves_to`]), and beside one that stays, which
    /// waits.
    pub(super) fn show(&mut self, card: liquid::Card, content: Content) -> &mut liquid::Card {
        if self.moves_to(&card, content) {
            self.move_to(card, content);
            return (self.popup.as_mut()).expect("moves_to holds only with an active card");
        }
        if self.loose() {
            self.close();
        }
        self.set_aside();
        self.content = content;
        self.panel_pointer = None;
        self.away = None;
        let id = card.id();
        self.popup = Some(card);
        // Hanging from the bar where it is asked for, as long as no card
        // already there is in the way: it folds at the next click
        // elsewhere, so it rather overlaps one than leaves the bar.
        self.keep_apart(id, true, false);
        self.popup.as_mut().unwrap()
    }

    /// Whether the active card goes where `card`, to show `content`, hangs,
    /// rather than fold while `card` grows: a loose card with a widget's
    /// panel, for another widget's panel from the same edge of the same
    /// bar. One pinned or free stays where the user put it, one folding is
    /// on its way back already, and from another edge, as the power menu's
    /// right one, it would turn a corner, which no card does. The launcher
    /// folds into the bar in a way of its own ([`liquid::Card::tuck`]).
    fn moves_to(&self, card: &liquid::Card, content: Content) -> bool {
        let panel = |c: Content| matches!(c, Content::Widget(n) if n != launcher::NAME);
        self.loose()
            && panel(self.content)
            && panel(content)
            && (self.popup.as_ref()).is_some_and(|p| p.rehangs_to(card))
    }

    /// The active card goes where `card` hangs, in its place, to show
    /// `content`, which fades in as it gets there while what it showed
    /// fades out, in `leaving` until then.
    fn move_to(&mut self, card: liquid::Card, content: Content) {
        self.leave_fullscreen();
        let from = self.content;
        let id = self.popup.as_ref().map(liquid::Card::id);
        let bar = self.popup.as_ref().map(|p| p.spec.parent);
        let mut skipped = false;
        match self.leaving.take().filter(|&(_, l)| Some(l) == id) {
            // Sent on before what it showed has faded out, it goes on fading
            // that out: the panel it was on its way to has yet to show. Sent
            // back to what it showed, that panel never closed.
            Some(left) => {
                if let Some(w) = self.panel_widget() {
                    w.panel_closed();
                }
                skipped = true;
                self.leaving = Some(left).filter(|&(c, _)| c != content);
            }
            None => self.leaving = id.map(|id| (from, id)),
        }
        self.content = content;
        if skipped && let Some(bar) = bar {
            self.panel_has_gone(from, bar);
        }
        self.panel_pointer = None;
        self.away = None;
        let Some(p) = &mut self.popup else {
            return;
        };
        p.rehang(card);
        let (id, output) = (p.id(), p.spec.parent.0);
        if let (Content::Widget(from), Content::Widget(to), Some(m)) =
            (from, content, self.monitors.get(&output))
        {
            let monitor = hud::name(&m.output);
            debug!(from = %from, to = %to, monitor = %monitor, "panel moved to another widget");
        }
        // Where it goes, as any card that grows or shrinks there, not at
        // once as a card yet to grow out: it is out already.
        self.keep_apart(id, false, false);
        self.draw_popup_again();
    }

    /// What the active card showed before it moved has gone, and its
    /// widget hears only now that its panel closed: it draws its panel as
    /// open, as the system's graph slides on, and drawn after closing, it
    /// would take it for open again.
    pub(super) fn drop_leaving(&mut self) {
        let Some((Content::Widget(name), id)) = self.leaving.take() else {
            return;
        };
        let parent = self.every().find(|p| p.id() == id).map(|p| p.spec.parent);
        if let Some((output, surface)) = parent
            && let Some(w) =
                (self.monitors.get(&output)).and_then(|m| m.panel_widget(surface, name))
        {
            w.panel_closed();
        }
        if let Some(bar) = parent {
            self.panel_has_gone(Content::Widget(name), bar);
        }
    }

    /// `content`, which a card hanging from bar `bar` showed, shows there
    /// no more: where it is a widget's panel that no other card shows,
    /// folding or fading out included, its widget hears that it has gone.
    fn panel_has_gone(&self, content: Content, bar: (OutputId, SurfaceId)) {
        let Content::Widget(name) = content else {
            return;
        };
        let shows = |p: &liquid::Card, c: Content| c == content && p.spec.parent == bar;
        let leaving =
            (self.leaving).is_some_and(|(c, id)| self.every().any(|p| p.id() == id && shows(p, c)));
        if leaving || self.cards_showing().any(|(p, c)| shows(p, c)) {
            return;
        }
        let (output, surface) = bar;
        if let Some(w) = (self.monitors.get(&output)).and_then(|m| m.panel_widget(surface, name)) {
            w.panel_gone();
        }
    }

    /// The cards `dropped`, each with its id, what it showed and the bar it
    /// hung from, have gone, and what they showed with them, the panel one
    /// of them was still fading out as it moved included.
    pub(super) fn cards_dropped(
        &mut self,
        mut dropped: Vec<(u64, Content, (OutputId, SurfaceId))>,
    ) {
        if let Some((content, id)) = self.leaving
            && let Some(&(_, _, bar)) = dropped.iter().find(|d| d.0 == id)
        {
            self.leaving = None;
            dropped.push((id, content, bar));
        }
        for (i, &(_, content, bar)) in dropped.iter().enumerate() {
            if !dropped[..i].iter().any(|d| (d.1, d.2) == (content, bar)) {
                self.panel_has_gone(content, bar);
            }
        }
    }

    /// Folds the active card back into the edge it hangs from, once the
    /// cards docked to it have folded into it. It lets clicks and the
    /// keyboard go at once, while it folds.
    pub(super) fn close(&mut self) {
        self.leave_fullscreen();
        if let Some(id) = (self.popup.as_ref())
            .filter(|p| !p.closing())
            .map(liquid::Card::id)
            && self.fold_docked(id)
        {
            return;
        }
        if let Some(w) = self.panel_widget() {
            w.panel_closed();
        }
        self.drop_leaving();
        // The bar's own surface draws the field as it closes, a frame at a
        // time once it draws the first.
        if self.content == Content::Widget(launcher::NAME)
            && let Some((output, surface)) = self.popup.as_ref().map(|p| p.spec.parent)
        {
            self.redraw_also(engine::On::Surface(output, surface));
        }
        let Some(p) = &mut self.popup else {
            return;
        };
        if p.closing() {
            return;
        }
        p.close();
        self.draw_popup_again();
    }

    /// The widget whose panel the card shows, if it shows one.
    pub(super) fn panel_widget(&self) -> Option<&dyn Widget> {
        let Content::Widget(name) = self.content else {
            return None;
        };
        let (output, surface) = self.popup.as_ref()?.spec.parent;
        self.monitors.get(&output)?.panel_widget(surface, name)
    }

    /// The widget whose panel the active card shows, while that panel fills
    /// the card's monitor.
    pub(super) fn fullscreen_widget(&self) -> Option<&dyn Widget> {
        let open = self.popup.as_ref().is_some_and(|p| !p.closing());
        self.panel_widget().filter(|w| open && w.fullscreen())
    }

    /// Whether a widget's panel fills monitor `output`, which then takes
    /// every press and the pointer anywhere on its popup.
    pub(super) fn filled(&self, output: OutputId) -> bool {
        self.popup
            .as_ref()
            .is_some_and(|p| p.spec.parent.0 == output)
            && self.fullscreen_widget().is_some()
    }

    /// The panel filling its monitor goes back to its card.
    pub(super) fn leave_fullscreen(&mut self) {
        if let Some(w) = self.fullscreen_widget() {
            w.leave_fullscreen();
            self.draw_popup_again();
        }
    }

    /// Whether the popup on monitor `output` draws the bar that is surface
    /// `surface` there, in its place, with a card that hangs from it.
    pub(super) fn carried(&self, output: OutputId, surface: SurfaceId) -> bool {
        self.carrying.contains(&(output, surface))
            && (self.cards_on(output))
                .any(|p| p.spec.parent.1 == surface && p.bar().is_some() && !p.gone())
    }

    /// Hangs the panel, `size` large, of the widget named `name` from where
    /// the widget is on the bar, or from the edge [`Shell::opens_at`] gives
    /// it, in place of any card open now. Where it cannot hang, or the
    /// widget has no panel, the card open now stays.
    pub(super) fn open(&mut self, name: &'static str, size: (f32, f32), at: Spot) {
        if self.without_panel(at.output, at.surface, name) || self.wait_for_bar(name, size, at) {
            return;
        }
        self.by_line = self.from_line;
        self.unheld = self.widget_on(at.output, name).is_none();
        if name == power::NAME {
            power::reset();
            self.power_idle = Some(std::time::Instant::now());
        }
        // A change made with a monitor's own buttons shows at each opening,
        // as nothing polls the monitors.
        if name == brightness::NAME {
            brightness::ask();
        }
        let (mut size, mut at) = (size, at);
        if name == launcher::NAME {
            launcher::open(at.output, self.launcher_with(at.output));
        }
        // Its size and where it hangs as the widget has them now, which for
        // the launcher are those of its field, opened. It hears that it opens
        // first, as the updates choose their page then, which sets the
        // card's size, and so before the card it replaces closes, which
        // waits until this one hangs. Sent back to it before its panel has
        // faded out, the card goes back to a panel that never closed
        // ([`Shell::move_to`]), and so does not open again; the same widget
        // on another bar has a panel of its own.
        let back = self.leaving.is_some_and(|(left, id)| {
            left == Content::Widget(name)
                && (self.popup.as_ref())
                    .is_some_and(|p| p.id() == id && p.spec.parent == (at.output, at.surface))
        });
        if let Some(m) = self.monitors.get(&at.output)
            && let Some(w) = m.panel_widget(at.surface, name)
        {
            if !back {
                w.panel_opened();
            }
            size = w.panel_size();
            // The launcher's list hangs under the middle of the room its
            // field opens into, which only the bar knows.
            let field = (m.panel(at.surface)).and_then(|p| p.field_middle(name, p.size(m.size())));
            let d = field.unwrap_or_else(|| w.panel_offset());
            match m.config.bar.orientation {
                Orientation::Horizontal => at.middle.0 += d,
                Orientation::Vertical => at.middle.1 += d,
            }
        }
        let widget = (self.monitors.get(&at.output)).and_then(|m| m.panel_widget(at.surface, name));
        let by_setting = opens_by_setting(name, widget);
        let field = (self.monitors.get(&at.output))
            .filter(|_| name == launcher::NAME)
            .and_then(|m| m.launcher(at.surface));
        let placement = field.map(|l| l.placement());
        let tucks = field.is_some_and(|l| l.tucks());
        let card = match placement {
            Some(launcher::Placement::Top) => self.hang_top(at, size),
            Some(launcher::Placement::Center) => self.hang_center(at, size),
            // From the bar where the right edge is too short for it.
            _ if name == power::NAME => (self.hang_right(at, size))
                .or_else(|| self.hang(at.output, at.surface, at.middle, size)),
            // At its widget where it can't dock to the edge the settings
            // name, rather than free of every edge.
            _ if by_setting => (self.hang_edge(at, size))
                .or_else(|| self.hang(at.output, at.surface, at.middle, size)),
            _ => self.hang(at.output, at.surface, at.middle, size),
        };
        match card {
            Some(mut card) => {
                // Its fold into the bar is its own, where the field is on
                // the bar.
                if placement == Some(launcher::Placement::Bar) {
                    card.apart();
                }
                let card = self.show(card, Content::Widget(name));
                // The launcher's list shows once something matches; until
                // then its card holds the keyboard folded into the bar,
                // where the field is on the bar.
                if name == launcher::NAME {
                    card.tuck(tucks);
                    card.bare(true);
                }
                // A tray menu is a menu, and so is the power menu: they
                // stay where they open.
                if name == crate::widgets::tray::NAME || name == power::NAME {
                    card.bare(true);
                }
                self.redraw_also(engine::On::Surface(at.output, at.surface));
            }
            None if name == launcher::NAME => launcher::close(),
            None => {}
        }
    }

    /// A card `size` large that drops from the top of the monitor, in its
    /// middle across: from the bar where the bar is along the top, or else
    /// from the monitor's top edge. The bar's surface holds its grab, as
    /// any card's.
    fn hang_top(&self, at: Spot, size: (f32, f32)) -> Option<liquid::Card> {
        let place = self.place_top(at.output, at.surface, size)?;
        let dock = place.docks[0];
        let m = self.monitors.get(&at.output)?;
        let width = m.size().0;
        let home = dock.edge.local((width / 2.0, 0.0)).0;
        let home = home.clamp(dock.range.0, dock.range.1);
        let (anim, border) = (m.animation(), m.config.border);
        let mut card = liquid::Card::new(place.spec, place.docks, size, home, anim, border);
        card.step(0.0);
        Some(card)
    }

    /// As [`Shell::place`], with the edge along the monitor's top first,
    /// the bar's where the bar is there, for a card that drops from it. None
    /// where no edge runs along the top.
    fn place_top(&self, output: OutputId, surface: SurfaceId, size: (f32, f32)) -> Option<Place> {
        let mut place = self.place(output, surface, size)?;
        let i = place
            .docks
            .iter()
            .position(|d| d.edge.side == Side::Below)?;
        place.docks.swap(0, i);
        Some(place)
    }

    /// As [`Shell::place`], with the monitor's right edge first, the one
    /// the sound's indicator comes out of, for a card that grows out of it
    /// rather than out of the panel. None where the card is too long for
    /// that edge.
    fn place_right(&self, output: OutputId, surface: SurfaceId, size: (f32, f32)) -> Option<Place> {
        let mut place = self.place(output, surface, size)?;
        let right = super::indicator::right_edge(self.monitors.get(&output)?);
        let i = place.docks.iter().position(|d| d.edge == right)?;
        place.docks.swap(0, i);
        Some(place)
    }

    /// A card `size` large out of the monitor's right edge, as
    /// [`Shell::place_right`] has it, halfway along its straight part:
    /// between the bar and the bottom corner, where the bar runs along the
    /// top. The bar's surface holds its grab, as any card's.
    fn hang_right(&self, at: Spot, size: (f32, f32)) -> Option<liquid::Card> {
        let place = self.place_right(at.output, at.surface, size)?;
        let dock = place.docks[0];
        let home = (dock.edge.straight.0 + dock.edge.straight.1) / 2.0;
        let home = home.clamp(dock.range.0, dock.range.1);
        let m = self.monitors.get(&at.output)?;
        let (anim, border) = (m.animation(), m.config.border);
        let mut card = liquid::Card::new(place.spec, place.docks, size, home, anim, border);
        card.step(0.0);
        Some(card)
    }

    /// The edge a widget's panel opens at from a bar whose cards hang on
    /// its `bar` side, on monitor `output`, by the side a card hangs on it,
    /// and where along it, as `panel.opens` and `panel.along` have it, or
    /// `panel.unheld` for a widget the monitor's bar doesn't hold. None
    /// where it opens at its widget, as on the side the bar lies along,
    /// which is the bar's. A panel opened from the command line opens in
    /// the monitor's top left corner instead, whatever the settings say:
    /// on the top edge, or on the left one under a bar along the top.
    fn opens_at(&self, output: OutputId, bar: Side) -> Option<(Side, Along)> {
        let panel = self.monitors.get(&output)?.config.panel;
        let opens = match panel.unheld {
            Opens::Auto => panel.opens,
            unheld if self.unheld => unheld,
            _ => panel.opens,
        };
        let (side, along) = match opens {
            _ if self.by_line && bar == Side::Below => (Side::Right, Along::Start),
            _ if self.by_line => (Side::Below, Along::Start),
            Opens::Widget => return None,
            Opens::Auto => match bar {
                Side::Below | Side::Above => return None,
                Side::Right => (Side::Below, Along::End),
                Side::Left => (Side::Below, Along::Start),
            },
            Opens::Top => (Side::Below, panel.along),
            Opens::Right => (Side::Left, panel.along),
            Opens::Bottom => (Side::Above, panel.along),
            Opens::Left => (Side::Right, panel.along),
        };
        (side != bar).then_some((side, along))
    }

    /// As [`Shell::place`], with the edge [`Shell::opens_at`] has a widget's
    /// panel open at first, for a card that grows out of it rather than out of
    /// the bar, and where along it the card's middle hangs: at the edge's
    /// start or end in the corner, against the edge across, as a card let go
    /// there settles, and short of the corner where no edge meets it. None
    /// where panels open at their widget, and where the card is too long
    /// for the edge.
    fn place_edge(
        &self,
        output: OutputId,
        surface: SurfaceId,
        size: (f32, f32),
    ) -> Option<(Place, f32)> {
        let mut place = self.place(output, surface, size)?;
        let (side, along) = self.opens_at(output, place.docks[0].edge.side)?;
        let i = place.docks.iter().position(|d| d.edge.side == side)?;
        place.docks.swap(0, i);
        let dock = place.docks[0];
        let border = self.monitors.get(&output)?.config.border;
        let half = liquid::along_across(side, size).0 / 2.0 + border;
        let flush = liquid::flush_at(&dock.corners, half);
        let home = match along {
            Along::Start => flush[0].unwrap_or(dock.range.0),
            Along::Middle => (dock.range.0 + dock.range.1) / 2.0,
            Along::End => flush[1].unwrap_or(dock.range.1),
        };
        Some((place, home))
    }

    /// As [`Shell::place`] for a card that shows `content`, with the edge it
    /// opens from first, chosen as [`Shell::open`] chooses it, so that a
    /// card hung again stays on the edge it opened from: the right edge for
    /// the power menu, the top for a launcher that drops from it, the one
    /// [`Shell::place_edge`] finds for a widget's panel, and the bar's for
    /// every other card and wherever that edge has no room.
    pub(super) fn place_for(
        &self,
        content: Content,
        output: OutputId,
        surface: SurfaceId,
        size: (f32, f32),
    ) -> Option<Place> {
        let drops = (self.monitors.get(&output))
            .and_then(|m| m.launcher(surface))
            .is_some_and(|l| l.placement() == launcher::Placement::Top);
        let by_setting = |name| {
            let widget = (self.monitors.get(&output)).and_then(|m| m.panel_widget(surface, name));
            opens_by_setting(name, widget)
        };
        let place = match content {
            Content::Widget(name) if name == power::NAME => self.place_right(output, surface, size),
            Content::Widget(name) if name == launcher::NAME => {
                (drops.then(|| self.place_top(output, surface, size))).flatten()
            }
            Content::Widget(name) if by_setting(name) => {
                (self.place_edge(output, surface, size)).map(|(place, _)| place)
            }
            _ => None,
        };
        place.or_else(|| self.place(output, surface, size))
    }

    /// A card `size` large out of the edge [`Shell::place_edge`] finds, where
    /// it has it hang. The bar's surface holds its grab, as any card's.
    fn hang_edge(&self, at: Spot, size: (f32, f32)) -> Option<liquid::Card> {
        let (place, home) = self.place_edge(at.output, at.surface, size)?;
        let bar = place.docks.iter().find(|d| d.edge.bar.is_some()).copied();
        let m = self.monitors.get(&at.output)?;
        let (anim, border) = (m.animation(), m.config.border);
        let mut card = liquid::Card::new(place.spec, place.docks, size, home, anim, border);
        // Pulled onto a bar shorter than it, it becomes the bar's island as
        // a card opened there, with the bar's row above what it holds.
        if let Some(s) = bar.filter(|d| d.island).and_then(|d| d.edge.bar) {
            card.keep_row(s.behind());
        }
        card.step(0.0);
        Some(card)
    }

    /// A card `size` large free in the monitor's middle, a little above
    /// it, as a card let go there, growing where it is.
    fn hang_center(&self, at: Spot, size: (f32, f32)) -> Option<liquid::Card> {
        let mut card = self.hang(at.output, at.surface, at.middle, size)?;
        card.float(self.center_of(at.output, size)?, true);
        Some(card)
    }

    /// Where a card `size` large floats on monitor `output`: its top a
    /// third of the way down, so that it grows downwards as the list does.
    fn center_of(&self, output: OutputId, size: (f32, f32)) -> Option<(f32, f32)> {
        let (w, h) = self.monitors.get(&output)?.size();
        Some((w / 2.0, h * 0.3 + size.1 / 2.0))
    }

    /// The command line: the launcher, opened with a `:` from a key, or
    /// given one while it is open.
    pub(super) fn vim(&mut self) -> String {
        if !self.bring(Content::Widget(launcher::NAME)) {
            let Some(at) = self.find_panel(launcher::NAME) else {
                return "error: there is no monitor".into();
            };
            self.from_key = true;
            self.open(launcher::NAME, (0.0, 0.0), at);
            if !self.bring(Content::Widget(launcher::NAME)) {
                return "error: the launcher cannot open there".into();
            }
        }
        if !launcher::start_command() {
            return "error: the command line is off in the launcher's settings".into();
        }
        self.launcher_changed();
        "ok".into()
    }

    /// What the command line offers on monitor `output` beyond its own
    /// commands, with the settings as they are there now, and what it says
    /// of the messages' rows: what the NZXT modes run at, and which
    /// rows can't run now. Asked as the line opens, so it is as of then.
    fn launcher_with(&self, output: OutputId) -> launcher::With {
        let config = super::window::monitor_of(&self.monitors, Some(output)).map(|m| &m.config);
        let mut barred = command_barred();
        barred.extend(self.window_barred());
        launcher::With {
            settings: config.map_or_else(Vec::new, |c| settings::offer(c, &self.changes)),
            widgets: config.map_or_else(Vec::new, settings::widgets),
            active: (self.profiles.as_ref()).map(|p| p.active().to_owned()),
            profiles: (self.profiles.as_ref()).map_or_else(Vec::new, |p| p.others()),
            abouts: config.map_or_else(Vec::new, |c| nzxt::command_abouts(&c.nzxt)),
            barred,
        }
    }

    /// Does what the command line asked, once it has closed.
    pub(super) fn shell_act(&mut self, act: launcher::Act) {
        self.close();
        match act {
            launcher::Act::Set(change) => {
                // As the settings' window sets a row, a radius's corners
                // and all, with the settings of the monitor it opened on.
                let monitor = super::window::monitor_of(&self.monitors, launcher::output());
                let Some(config) = monitor.map(|m| &m.config) else {
                    return;
                };
                let change: Vec<_> = (change.into_iter())
                    .flat_map(|(path, value)| settings::change(path, value, config))
                    .collect();
                for (path, _) in &change {
                    info!(setting = %path, "setting set from the command line");
                }
                self.respond(settings::Response::Change(change));
            }
            launcher::Act::Unset(paths) => self.respond(settings::Response::Unset(paths)),
            launcher::Act::Hud => {
                self.toggle_hud();
            }
            launcher::Act::DrawAlways => {
                crate::about::set_draw_always(!crate::about::draw_always())
            }
            launcher::Act::CpuOnly => crate::about::set_cpu_only(!crate::about::cpu_only()),
            launcher::Act::Settings | launcher::Act::About => {
                self.open_window(launcher::output());
                if act == launcher::Act::About {
                    self.settings.show_about();
                }
                self.redraw_window();
            }
            launcher::Act::Brightness => {
                let spot = launcher::output().and_then(|o| self.message_spot(o, brightness::NAME));
                let Some((at, size)) = spot else {
                    return;
                };
                // Enter opened it, not a press.
                self.from_key = true;
                self.from_line = true;
                self.open(brightness::NAME, size, at);
                self.from_line = false;
            }
            launcher::Act::Profile(act) => self.profile_act(act),
            // After the launcher closed above, whose keyboard grab would
            // take the focus back.
            launcher::Act::Show(client) => hyprland::show_window(&client),
            launcher::Act::Message(text) => {
                // Enter runs it, not a press, so that a panel it opens
                // takes the keyboard without the grab, as from a key.
                self.from_key = true;
                self.from_line = true;
                let reply = engine::App::message(self, &text);
                self.from_line = false;
                self.quit |= reply.quit;
                if let Some(answer) = reply.text.strip_prefix("error:") {
                    // Not `message`, which is tracing's own field for the
                    // line's text.
                    warn!(command = %text, "a command line's message failed:{answer}");
                }
            }
        }
    }

    /// Shows or hides the figures in the corner, on every monitor: shown
    /// on any counts as shown, so that the first toggle hides them
    /// everywhere. Returns whether they show now.
    pub(super) fn toggle_hud(&mut self) -> bool {
        let show = !self.monitors.values().any(|m| self.hud_shown(m));
        self.hud.toggled = Some(show);
        self.reshape = true;
        show
    }

    /// The open panel's widget may have changed its size, as the sound's
    /// does as apps start and stop playing: the card follows it, along the
    /// bar where it hangs there, or where it is where it was pulled off.
    pub(super) fn panel_resized(&mut self) {
        let Some(p) = &self.popup else {
            return;
        };
        let (output, surface) = p.spec.parent;
        let Some(size) = self.panel_widget().map(|w| w.panel_size()) else {
            return;
        };
        if p.content_size() == size || p.closing() {
            return;
        }
        let on_bar = !p.out() && !p.pinned();
        let place = match on_bar {
            true if self.content == Content::Widget(power::NAME) => {
                self.place_right(output, surface, size)
            }
            true => self.place_for(self.content, output, surface, size),
            false => None,
        };
        let Some(p) = &mut self.popup else {
            return;
        };
        match place {
            Some(place) => p.resize(size, place.docks, None),
            None => p.regrow(size),
        }
        let id = p.id();
        self.keep_apart(id, false, false);
        self.draw_popup_again();
    }

    /// The launcher's field changed, or the row chosen: the bar it is on
    /// draws again, and the card, which grows or shrinks to the rows it
    /// shows. Moving along the list changes them too, as not every row is
    /// as high.
    pub(super) fn launcher_changed(&mut self) {
        let Some((output, surface)) = self.popup.as_ref().map(|p| p.spec.parent) else {
            return;
        };
        self.redraw_also(engine::On::Surface(output, surface));
        self.draw_popup_again();
        let Some(l) = (self.monitors.get(&output)).and_then(|m| m.launcher(surface)) else {
            return;
        };
        let (size, placement, tucks) = (l.panel_size(), l.placement(), l.tucks());
        let changed = self.popup.as_ref().is_some_and(|p| p.size != size);
        let place = (changed && placement == launcher::Placement::Bar)
            .then(|| self.place(output, surface, size))
            .flatten();
        let middle = self.center_of(output, size);
        if let Some(p) = &mut self.popup {
            match placement {
                launcher::Placement::Bar => {
                    if let Some(place) = place {
                        p.resize(size, place.docks, None);
                    }
                }
                // Where it is, on the top edge it dropped from, or free.
                _ if changed => {
                    p.regrow(size);
                    if let (launcher::Placement::Center, Some(middle)) = (placement, middle) {
                        p.float(middle, false);
                    }
                }
                _ => {}
            }
            p.tuck(tucks);
            let id = p.id();
            self.keep_apart(id, false, false);
        }
    }

    /// Does what a press on the active card's widget's panel asked for.
    pub(super) fn answer(&mut self, pressed: Pressed) {
        match pressed {
            Pressed::Change(change) => {
                self.set(change);
                self.draw_popup_again();
            }
            // What the launcher's list holds shows in its field too, which
            // may be on the bar.
            Pressed::Redraw if self.content == Content::Widget(launcher::NAME) => {
                self.launcher_changed();
            }
            // A press may change what the panel holds, such as the sound's
            // list unrolling.
            Pressed::Redraw => {
                self.draw_popup_again();
                self.panel_resized();
                // And it may start to move by itself, as the list does.
                self.tick = None;
            }
            Pressed::Close => self.close(),
            Pressed::ChangeAndClose(change) => {
                self.close();
                self.set(change);
            }
            Pressed::Shell(act) => self.shell_act(act),
            Pressed::Settings(name) => {
                let output = self.popup.as_ref().map(|p| p.spec.parent.0);
                self.close();
                self.open_window_at(output, name);
            }
            Pressed::Nothing | Pressed::Hold => {}
        }
    }

    /// A press at `at` on the card's surface. `pinned` is whether the card
    /// was before the press, which letting go of a held grip changes.
    pub(super) fn press_card(&mut self, at: (f32, f32), button: Button, pinned: bool) {
        let Some(p) = &mut self.popup else {
            return;
        };
        // A compositor that lost the release of the last drag,
        // which would leave the card on the pointer for good.
        if p.held() {
            p.release();
        }
        let (output, surface) = p.spec.parent;
        // Over the card and everything else on the monitor, hiding them.
        if let Content::Widget(name) = self.content
            && let Some(w) = self.fullscreen_widget()
        {
            match w.press_fullscreen(renderer::Point::new(at.0, at.1), button) {
                Pressed::Hold => self.hold(output, surface, name),
                pressed => self.answer(pressed),
            }
            return;
        }
        let Some(p) = &mut self.popup else {
            return;
        };
        if !p.on_card(at) {
            // Hyprland sends a click outside the card to it while it
            // holds the grab, with a point outside it.
            if !pinned {
                self.close();
            }
            return;
        }
        // Past the bar's ends on the island's row, beside the bar's widgets,
        // where nothing is to press.
        if p.on_row(at) {
            return;
        }
        if button == Button::Left && p.press_button(at) {
            return;
        }
        if button == Button::Left && p.on_grip(at) {
            p.hold(at);
            self.draw_popup_again();
            return;
        }
        // A widget's panel, once it has opened enough to show its controls,
        // at the size they are laid out for.
        let pose = p.pose();
        if let Content::Widget(name) = self.content
            && matches!(button, Button::Left | Button::Right)
            && !p.closing()
            && pose.opened() >= 0.5
        {
            let rect = p.rect();
            let pressed = (self.panel_widget())
                .map(|w| w.press_panel(renderer::Point::new(at.0, at.1), rect, button));
            match pressed {
                Some(Pressed::Hold) => self.hold(output, surface, name),
                Some(pressed) => self.answer(pressed),
                None => {}
            }
        }
    }
}

/// How far the side of a hover's badge may be from the edge across and
/// still lie on it, in tonish's pixels: the sums that put it there round.
const FLUSH: f32 = 0.01;

/// The end of its bar's edge, 0 for its start, at which the hover's badge
/// on `card` comes to rest in the corner, with the edge across there, as
/// [`Shell::hang_hover`] hangs it: where its side, its line `line` wide
/// past what it holds, lies on that edge. Read from where the card is
/// rather than kept beside it, so that the two can't come apart.
pub(super) fn hover_flush(card: &liquid::Card, line: f32) -> Option<(usize, liquid::Edge)> {
    if card.edge.bar.is_some() {
        return None;
    }
    let [a, b] = card.rest_rect().map(|p| card.edge.local((p.x, p.y)));
    let sides = [a.0.min(b.0) - line, a.0.max(b.0) + line];
    let corners = card.pose().corners;
    (0..2).find_map(|end| {
        let c = corners[end].filter(|c| (sides[end] - c.edge).abs() <= FLUSH)?;
        Some((end, c))
    })
}

/// Whether the panel of the widget named `name` opens where `panel.opens`
/// says. The launcher has a position of its own, the power menu comes out of
/// the right edge, and `widget` says so of the panel it is about to show,
/// as the tray does not of a menu from an icon on the bar, which belongs to
/// that icon. A widget not found counts as opening where the setting says.
fn opens_by_setting(name: &str, widget: Option<&dyn Widget>) -> bool {
    ![launcher::NAME, power::NAME].contains(&name) && widget.is_none_or(|w| w.panel_by_setting())
}

/// The command line's rows of the messages that can't do what they say
/// now, by their lines, each with why, which it crosses out: each from the
/// side of the shell whose message it is, as far as the shell's thread
/// knows without asking anyone, so that the line opens at once.
fn command_barred() -> Vec<(String, String)> {
    let mut all = super::powermode::barred();
    all.extend(super::nzxt::barred());
    all.extend(super::power::barred());
    all.extend(super::notifications::barred());
    all.extend(super::layout::barred());
    all
}
