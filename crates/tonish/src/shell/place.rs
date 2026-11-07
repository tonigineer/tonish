use engine::{Button, OutputId, PopupSpec, Side, SurfaceId};

use super::{Content, Shell, Spot};
use crate::frame;
use crate::liquid;
use crate::panel::{Anchor, Orientation};
use crate::settings;
use crate::widgets::{Pressed, Widget, launcher};

/// Where a card hangs from a panel, as [`Shell::place`] finds it.
pub(super) struct Place {
    /// The panel's own first, which the card opens from, then the other
    /// edges it may dock to.
    pub(super) docks: Vec<liquid::Dock>,
    /// Along the first, where the panel itself runs straight.
    pub(super) bar: (f32, f32),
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
        let home = home.clamp(bar.range.0, bar.range.1);
        let anim = self.monitors.get(&output)?.config.animation;
        let mut card = liquid::Card::new(place.spec, place.docks, place.bar, size, home, anim);
        // A step of no time, for the input region the engine needs before
        // the first frame.
        card.step(0.0);
        Some(card)
    }

    /// Where a card of `size` hangs from a panel: out of its inner edge, on
    /// the side away from the monitor's edge, so that it hangs from the
    /// panel rather than covers it, and docks no nearer the panel's ends
    /// than its straight inner edge allows, with room for the concave
    /// corners: past that, they would curve out of nothing. On a panel too
    /// short for that, it hangs from the panel's middle, and the panel
    /// stretches to it, as [`liquid::Look::bar_dock`] has it. It may dock to
    /// the other straight edges [`frame::edges`] finds too, where it fits.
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
        let length = panel.orientation.along(panel.size(area));
        let (first, last) = panel.far_corners();
        // Where the panel starts along the bar, and the bar's edge across, on
        // the monitor, which the popup covers.
        let (x, y) = panel.origin(area);
        let t = panel.thickness;
        // A bar that runs on into the frame's edge hangs cards from there,
        // past its own edge where it is the thinner.
        let merged = panel.frame.filter(|_| panel.merges());
        let reach = merged.map_or(t, |f| f.width);
        let (origin, edge) = match side {
            Side::Below => (x, y + reach),
            Side::Above => (x, y + t - reach),
            Side::Right => (y, x + reach),
            Side::Left => (y, x + t - reach),
        };
        // Where the bar's edge shows: the engine rounds a surface's edges to
        // whole logical pixels at the zoom, and a card hung from the edge
        // unrounded leaves a seam of up to half a pixel, or overlaps it.
        let zoom = config.scale;
        let edge = (edge * zoom).round() / zoom;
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
            // card's instead of beside it.
            overlap: panel.edges.border.ceil(),
            screen: area,
            bar: None,
        };
        let look = liquid::Look::new(config);
        let others = frame::edges(
            area,
            screen.frame.as_ref(),
            screen.corners.radius,
            &screen.panels,
        );
        // Merged into the frame, the bar is part of the frame's shape, and
        // spanning the monitor, it runs into the monitor's rounded corners,
        // which the card's surface would cover: those bars draw themselves.
        let shape = (merged.is_none() && !panel.spans()).then(|| liquid::Bar {
            ends: (bar_straight.0 - first, bar_straight.1 + last),
            rounded: (first, last),
            back: if panel.hangs() {
                (0.0, 0.0)
            } else {
                panel.back_corners()
            },
            past: panel.back_past(),
            thickness: t,
            // From the frame's inside where a frame runs along its edge.
            hangs: panel.hangs().then(|| {
                let from = t - panel.frame.map_or(0.0, |f| f.width);
                (from, panel.edges.inverse_radius)
            }),
            curves: (panel.frame.filter(|_| panel.hangs())).map(|f| self.theme.or_surface(f.color)),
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
            input: None,
            parent_at: (x as i32, y as i32),
        };
        Some(Place {
            docks,
            bar: bar_straight,
            spec,
        })
    }

    /// `card` in place of any card open now, showing `content`.
    pub(super) fn show(&mut self, card: liquid::Card, content: Content) -> &mut liquid::Card {
        self.content = content;
        self.popup.insert(card)
    }

    /// Folds the settings back into the bar. They let clicks and the
    /// keyboard go at once, while they fold.
    pub(super) fn close(&mut self) {
        self.settings.cancel();
        if let Some(w) = self.panel_widget() {
            w.panel_closed();
        }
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
        self.monitors.get(&output)?.widget(surface, name)
    }

    /// Whether the card's surface draws the bar that is surface `surface`
    /// of monitor `output`, in its place.
    pub(super) fn carried(&self, output: OutputId, surface: SurfaceId) -> bool {
        self.carrying == Some((output, surface))
            && (self.popup.as_ref())
                .is_some_and(|p| p.spec.parent == (output, surface) && p.bar().is_some())
    }

    /// Hangs the panel, `size` large, of the widget named `name` from where
    /// the widget is on the bar, in place of any card open now. Where it
    /// cannot hang, the card open now stays.
    pub(super) fn open(&mut self, name: &'static str, size: (f32, f32), at: Spot) {
        let (mut size, mut at) = (size, at);
        if name == launcher::NAME {
            launcher::open(at.output);
        }
        // Its size and where it hangs as the widget has them now, which for
        // the launcher are those of its field, opened.
        if let Some(m) = self.monitors.get(&at.output)
            && let Some(w) = m.widget(at.surface, name)
        {
            size = w.panel_size();
            let d = w.panel_offset();
            match m.config.bar.orientation {
                Orientation::Horizontal => at.middle.0 += d,
                Orientation::Vertical => at.middle.1 += d,
            }
        }
        let card = match (name == launcher::NAME).then(launcher::placement) {
            Some(launcher::Placement::Top) => self.hang_top(at, size),
            Some(launcher::Placement::Center) => self.hang_center(at, size),
            _ => self.hang(at.output, at.surface, at.middle, size),
        };
        match card {
            Some(card) => {
                let card = self.show(card, Content::Widget(name));
                // The launcher's list shows once something matches; until
                // then its card holds the keyboard folded into the bar,
                // where the field is on the bar.
                if name == launcher::NAME {
                    card.tuck(launcher::tucks());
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
        let mut place = self.place(at.output, at.surface, size)?;
        let i = place
            .docks
            .iter()
            .position(|d| d.edge.side == Side::Below)?;
        place.docks.swap(0, i);
        let dock = place.docks[0];
        let m = self.monitors.get(&at.output)?;
        let width = m.size().0;
        let home = dock.edge.local((width / 2.0, 0.0)).0;
        let home = home.clamp(dock.range.0, dock.range.1);
        let range = if i == 0 { place.bar } else { dock.range };
        let anim = m.config.animation;
        let mut card = liquid::Card::new(place.spec, place.docks, range, size, home, anim);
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
        if !self.shows(Content::Widget(launcher::NAME)) {
            let Some(at) = self.find_widget(launcher::NAME) else {
                return "error: there is no launcher on the bar".into();
            };
            self.from_key = true;
            self.open(launcher::NAME, (0.0, 0.0), at);
            if !self.shows(Content::Widget(launcher::NAME)) {
                return "error: the launcher cannot open there".into();
            }
        }
        if !launcher::start_command() {
            return "error: the command line is off in the launcher's settings".into();
        }
        self.launcher_changed(true);
        "ok".into()
    }

    /// Does what the command line asked, once it has closed.
    pub(super) fn shell_act(&mut self, act: launcher::Act) {
        self.close();
        match act {
            launcher::Act::Set(change) => self.set(change),
            launcher::Act::Hud => {
                self.toggle_hud();
            }
            launcher::Act::DrawAlways => {
                crate::about::set_draw_always(!crate::about::draw_always())
            }
            launcher::Act::CpuOnly => crate::about::set_cpu_only(!crate::about::cpu_only()),
            launcher::Act::Settings | launcher::Act::About => {
                let Some(at) = self.find_widget(launcher::NAME) else {
                    return;
                };
                let size = self.settings_size(at.output);
                self.popup = self.hang(at.output, at.surface, at.middle, size);
                self.unfilled = None;
                self.content = Content::Settings;
                self.settings.as_panel();
                if act == launcher::Act::About {
                    self.settings.show_about();
                }
                self.draw_popup_again();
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

    /// The launcher's field changed: the bar it is on draws again, and the
    /// card, which grows or shrinks to the apps that match where `resize`.
    pub(super) fn launcher_changed(&mut self, resize: bool) {
        let Some((output, surface)) = self.popup.as_ref().map(|p| p.spec.parent) else {
            return;
        };
        self.redraw_also(engine::On::Surface(output, surface));
        self.draw_popup_again();
        if !resize {
            return;
        }
        let Some(size) = self.panel_widget().map(|w| w.panel_size()) else {
            return;
        };
        let placement = launcher::placement();
        let changed = self.popup.as_ref().is_some_and(|p| p.size != size);
        let place = (changed && placement == launcher::Placement::Bar)
            .then(|| self.place(output, surface, size))
            .flatten();
        let middle = self.center_of(output, size);
        if let Some(p) = &mut self.popup {
            match placement {
                launcher::Placement::Bar => {
                    if let Some(place) = place {
                        p.resize(size, place.docks, place.bar, None);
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
            p.tuck(launcher::tucks());
        }
    }

    /// The hover of the widget named `name`, at a click on the widget,
    /// grows into its panel, `size` large, and takes the pointer and the
    /// grab, as the panel would have opened.
    pub(super) fn grow(&mut self, name: &'static str, size: (f32, f32), at: Spot) {
        let Some(place) = self.place(at.output, at.surface, size) else {
            return;
        };
        let Some(p) = &mut self.popup else {
            return;
        };
        p.resize(size, place.docks, place.bar, None);
        p.passive(false);
        self.content = Content::Widget(name);
        self.draw_popup_again();
    }

    /// The settings' card as a panel on monitor `output`, which grows with
    /// the font there.
    pub(super) fn settings_size(&self, output: OutputId) -> (f32, f32) {
        (self.monitors.get(&output)).map_or(settings::Metrics::default().size(), |m| {
            settings::card_size(&m.config.font)
        })
    }

    /// Grows the settings over the whole monitor, a card of their own, or
    /// shrinks them back into a panel on the bar, where they hung before if
    /// that was on the bar, as [`settings::Settings::full`] now says.
    pub(super) fn fill(&mut self) {
        let Some((output, surface)) = self.popup.as_ref().map(|p| p.spec.parent) else {
            return;
        };
        let size = self.settings_size(output);
        let (Some(place), Some(m)) = (
            self.place(output, surface, size),
            self.monitors.get(&output),
        ) else {
            return;
        };
        let (screen, radius) = (m.size(), m.config.corners.radius);
        let Some(p) = &mut self.popup else {
            return;
        };
        if self.settings.full() {
            let on_bar = !p.out() && !p.pinned();
            self.unfilled = on_bar.then(|| p.pose().along);
            p.cover(screen, radius);
        } else {
            p.uncover(size, place.docks, place.bar, self.unfilled.take());
        }
        self.draw_popup_again();
    }

    /// A press at `at` on the card's surface. `pinned` is whether the card
    /// was before the press, which letting go of a held grip changes.
    pub(super) fn press_card(&mut self, at: (f32, f32), button: Button, pinned: bool) {
        let kept = self.kept();
        let Some(p) = &mut self.popup else {
            return;
        };
        // A compositor that lost the release of the last drag,
        // which would leave the card on the pointer for good.
        if p.held() {
            p.release();
        }
        if !p.on_card(at) {
            // Hyprland sends a click outside the card to it while it
            // holds the grab, with a point outside it.
            // Filling a monitor, the settings stay for a click on another.
            if !pinned && !kept {
                self.close();
            }
            return;
        }
        if !p.out() && !p.closing() && !p.spec.grab && !p.pinned() {
            // Back on the bar after it was pulled off, it takes the
            // grab again at the first press on it, the grip's too,
            // the earliest it can: a grab has to start with a press.
            // Pinned elsewhere, it stays without, as a free card.
            p.spec.grab = true;
        }
        if button == Button::Left && p.press_pin(at) {
            return;
        }
        if button == Button::Left && p.on_grip(at) {
            p.hold(at);
            self.draw_popup_again();
            return;
        }
        // A widget's panel, or the settings panel's own controls, once it
        // has opened enough to show them, at the size they are laid out
        // for.
        let pose = p.pose();
        if let Content::Widget(_) = self.content
            && button == Button::Left
            && !p.closing()
            && pose.opened() >= 0.5
        {
            let rect = p.rect();
            let pressed = (self.panel_widget())
                .map(|w| w.press_panel(renderer::Point::new(at.0, at.1), rect));
            match pressed {
                Some(Pressed::Change(change)) => {
                    self.set(change);
                    self.draw_popup_again();
                }
                Some(Pressed::Redraw) => self.draw_popup_again(),
                Some(Pressed::Close) => self.close(),
                Some(Pressed::Shell(act)) => self.shell_act(act),
                _ => {}
            }
            return;
        }
        if self.content != Content::Settings
            || button != Button::Left
            || p.closing()
            || pose.opened() < 0.5
            || p.resized() < 0.5
        {
            return;
        }
        let rect = p.rect();
        let Some(m) = self.monitors.get(&p.spec.parent.0) else {
            return;
        };
        let response = self
            .settings
            .press(at, rect, &m.config, m.size(), &self.changes);
        self.respond(response);
    }
}
