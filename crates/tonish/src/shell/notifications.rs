//! The notifications' column as the shell shows it: on which monitor and
//! where along its bar it hangs, its surface, its time, and the pointer on
//! it, as `indicator.rs` does for the sound's indicator.

use std::time::{Duration, Instant};

use engine::{Button, On, OutputId, Paint, SurfaceId, SurfaceSpec};
use jiff::Zoned;
use tracing::debug;

use super::{Content, Extra, HANDING_BACK, Piece, Shell};
use crate::config::{NotificationsFrom, Rule};
use crate::frame;
use crate::hud;
use crate::icons::symbols::Symbols;
use crate::ipc::{Action, Message, NotificationAction};
use crate::liquid;
use crate::widgets::Pen;
use crate::widgets::notifications::column::{self, Column, Hang, Hit, Look};
use crate::widgets::notifications::server::{self, Event, Notification, Reason, Urgency};
use crate::widgets::notifications::{self as notes, NAME, Quiet, dnd, set_dnd};
use crate::xdg;

/// The most frames a second the column takes while only its time drains,
/// which a thin line shows smoothly enough at.
const DRAIN_FPS: f32 = 30.0;

/// How long after a notification's sound no other plays: a burst, such as
/// a mail client's as it fetches, would otherwise start a player for each,
/// one over another.
const SOUND_GAP: Duration = Duration::from_millis(500);

/// The command line's row of the test notification while tonish shows no
/// notifications, by its line, with why, as [`Shell::send_test`] refuses.
pub(super) fn barred() -> Option<(String, String)> {
    let mut why = server::serving().why_not()?.to_owned();
    why[..1].make_ascii_uppercase();
    let action = NotificationAction::Test;
    Some((Message::Notifications { action }.line(), why))
}

impl Shell {
    /// Where a notification comes out: Hyprland's focused monitor where
    /// its bar holds the bell, else the first whose bar does, else the
    /// focused monitor, from its bar's middle. It comes where you look,
    /// and from the bell where there is one.
    fn column_monitor(&self) -> Option<OutputId> {
        let focused = self.focused_monitor();
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        (focused.filter(|&id| self.widget_on(id, NAME).is_some()))
            .or_else(|| {
                ids.into_iter()
                    .find(|&id| self.widget_on(id, NAME).is_some())
            })
            .or(focused)
    }

    /// Where the column hangs on monitor `output`: from the edge
    /// `notifications.edge` names, which for the bar's is the bar that
    /// holds the bell, or else the monitor's first bar, where
    /// `notifications.from` says along it, or out of the way of the open
    /// cards that cover that place.
    pub(super) fn column_hang(&self, output: OutputId) -> Option<Hang> {
        let hang = self.column_place(output)?;
        Some(self.column.as_ref()?.lifted(hang))
    }

    /// The column on monitor `output` sets out for where the bar it hangs
    /// from now has it hang, and draws. At rest it draws no frames of its
    /// own, and would hang where the bar was until something else drew it.
    /// Set out here rather than in its next frame, its surface is listed
    /// round the whole motion before that frame: set out in the frame, the
    /// frame would be drawn for the surface it is about to get, on the one
    /// it has.
    pub(super) fn column_follows(&mut self, output: OutputId) {
        let Some(place) = self.column_place(output) else {
            return;
        };
        let Some(c) = (self.column.as_mut()).filter(|c| c.lifts_elsewhere(&place)) else {
            return;
        };
        c.lift_to(&place);
        self.column_resized();
        self.redraw_column();
    }

    /// Where the column is to hang on monitor `output`, before its lift
    /// eases it there.
    fn column_place(&self, output: OutputId) -> Option<Hang> {
        let hang = self.clear_hang(output)?;
        let below = self.column.as_ref().and_then(|c| c.below);
        Some(below.map_or(hang, |by| hang.below(by)))
    }

    /// Where the column would hang on monitor `output` with nothing in its
    /// way: from the edge `notifications.edge` names, or from the bar.
    fn clear_hang(&self, output: OutputId) -> Option<Hang> {
        (self.edge_hang(output)).or_else(|| self.bar_hang(output))
    }

    /// Where the column would hang on monitor `output` off the bar, from
    /// the side of the monitor `notifications.edge` names: from the
    /// frame's inside edge there, or the monitor's own without a frame, as
    /// [`frame::edges`] finds them for the cards. At that edge's start or
    /// end, along the top or the bottom, it lies in the corner, against the
    /// edge across, which may be the bar's. None for the bar's edge, and
    /// for the side the bar lies along, which is the bar's too.
    fn edge_hang(&self, output: OutputId) -> Option<Hang> {
        let c = self.column.as_ref().filter(|c| c.output == output)?;
        let m = self.monitors.get(&output)?;
        let settings = &m.config.notifications;
        let side = column::side(settings.edge)?;
        let (look, rest) = (c.look(), c.rest());
        let bar = (self.column_bar(output))
            .and_then(|surface| self.place(output, surface, (look.width(), rest.max(1.0))))
            .map(|place| place.docks[0].edge);
        if bar.is_some_and(|bar| bar.side == side) {
            return None;
        }
        let screen = &m.screen;
        let mut edges = frame::edges(
            m.size(),
            screen.frame.as_ref(),
            screen.corners.radius,
            &screen.panels,
        );
        let edge = edges.iter().copied().find(|e| e.side == side)?;
        edges.extend(bar);
        let corner = match settings.from {
            NotificationsFrom::Start => edge.across_end(0, &edges),
            NotificationsFrom::End => edge.across_end(1, &edges),
            NotificationsFrom::Bell | NotificationsFrom::Middle => None,
        };
        let middle = column::along(settings.from, None, edge.straight);
        Some(Hang::round(edge, middle, look, rest).fixed(corner, look))
    }

    /// Where the column would hang on monitor `output` from its bar with
    /// nothing in its way, as the bar is out or hidden now.
    fn bar_hang(&self, output: OutputId) -> Option<Hang> {
        let c = self.column.as_ref().filter(|c| c.output == output)?;
        let m = self.monitors.get(&output)?;
        let bell = self.widget_on(output, NAME);
        let surface = self.column_bar(output)?;
        let look = c.look();
        let rest = c.rest();
        let place = self.place(output, surface, (look.width(), rest.max(1.0)))?;
        let edge = place.docks[0].edge;
        let (x, y) = place.spec.parent_at;
        let bell = bell.map(|b| edge.local((x as f32 + b.middle.0, y as f32 + b.middle.1)).0);
        let middle = column::along(m.config.notifications.from, bell, edge.straight);
        let hidden = !self.bar_out(output);
        Some(Hang::round(edge, middle, look, rest).placed(look, hidden))
    }

    /// The bar the column hangs from on monitor `output`: the one that
    /// holds the bell, or else the monitor's first.
    fn column_bar(&self, output: OutputId) -> Option<SurfaceId> {
        let m = self.monitors.get(&output)?;
        let bell = self.widget_on(output, NAME);
        bell.map(|b| b.surface).or_else(|| {
            let pieces = m.screen.pieces(m.size());
            let i = pieces.iter().position(|p| matches!(p, Piece::Panel(_)))?;
            Some(SurfaceId(i))
        })
    }

    /// Whether the column draws the bar that is surface `surface` of
    /// monitor `output` in its place, as the bar's island, which the bar's
    /// own surface leaves to it.
    pub(super) fn column_carries(&self, output: OutputId, surface: SurfaceId) -> bool {
        self.column_carrying == Some((output, surface))
    }

    /// The column's surface or a bar's has shown a frame: once the column
    /// has shown the bar it is the island of, the bar's own surface lets it,
    /// and once that surface shows the bar again, the column, back in the
    /// bar, goes.
    pub(super) fn column_drew(&mut self, output: OutputId, surface: SurfaceId) {
        if (self.column_handing_back).is_some_and(|(bar, _)| bar == (output, surface)) {
            self.column_handing_back = None;
            self.redraw_column();
            return;
        }
        let on = On::Surface(output, surface);
        if self.on_column(on).is_none() || self.column_carrying.is_some() {
            return;
        }
        if !(self.column.as_ref()).is_some_and(|c| c.output == output && c.grows_bar()) {
            return;
        }
        if let Some(bar) = self.column_bar(output) {
            self.column_carrying = Some((output, bar));
            self.redraw_also(On::Surface(output, bar));
        }
    }

    /// The bar the column carries draws itself again, and the column waits
    /// for that frame before it goes, or [`HANDING_BACK`] at the latest, so
    /// that no frame shows neither.
    fn column_hands_back(&mut self, now: Instant) {
        if let Some(bar) = self.column_carrying.take() {
            self.column_handing_back = Some((bar, now + HANDING_BACK));
            self.redraw_also(On::Surface(bar.0, bar.1));
        }
    }

    /// The column, back in the bar, goes, unless it waits for the bar it
    /// carried to show itself again. Returns whether it went.
    fn column_goes(&mut self) -> bool {
        let now = Instant::now();
        self.column_hands_back(now);
        if (self.column_handing_back).is_some_and(|(_, until)| until > now) {
            return false;
        }
        self.column_handing_back = None;
        if let Some(c) = self.column.take() {
            c.ids().into_iter().for_each(server::shelve);
        }
        self.reshape = true;
        true
    }

    /// How far the column moves out of the way of the open panels that
    /// cover its place on monitor `output`, as [`Hang::below`] takes it.
    fn column_below(&self, output: OutputId) -> Option<f32> {
        let c = self.column.as_ref().filter(|c| c.output == output)?;
        let hang = self.clear_hang(output)?;
        let cards: Vec<_> = (self.every())
            .filter(|p| p.spec.parent.0 == output)
            .filter(|p| !p.closing() && !p.is_passive())
            .map(liquid::Card::outline)
            .collect();
        hang.out_of_way(c.look(), c.rest(), &cards)
    }

    /// The column moved out of the way of the open panels, or back where
    /// it was, as they open, close and move, with a new surface where it
    /// goes.
    fn column_aside(&mut self) {
        let Some(output) = self.column.as_ref().map(|c| c.output) else {
            return;
        };
        let below = self.column_below(output);
        let Some(c) = self.column.as_mut() else {
            return;
        };
        if c.below != below {
            c.below = below;
            self.reshape = true;
        }
    }

    pub(super) fn column_spec(&self, output: OutputId) -> SurfaceSpec {
        let column = (self.column.as_ref()).expect("the column is listed only while it shows");
        let hang = (self.column_hang(output)).expect("the column is listed only where it hangs");
        column::surface(column, &hang)
    }

    pub(super) fn redraw_column(&mut self) {
        let Some(output) = self.column.as_ref().map(|c| c.output) else {
            return;
        };
        let m = &self.monitors[&output];
        if let Some(i) = self
            .extras(m)
            .iter()
            .position(|&e| e == Extra::Notifications)
        {
            let si = SurfaceId(m.screen.pieces(m.size()).len() + i);
            self.redraw_also(On::Surface(output, si));
        }
    }

    /// Whether notification `n` is refused: a low one where
    /// `notifications.low` refuses those, by the settings of monitor
    /// `output`, or with no monitor to come out on, by
    /// [`Shell::last_low`].
    fn refused(&self, n: &Notification, output: Option<OutputId>) -> bool {
        let low = match output.and_then(|o| self.monitors.get(&o)) {
            Some(m) => m.config.notifications.low,
            None => self.last_low,
        };
        n.urgency == Urgency::Low && low == Rule::Never
    }

    /// Whether notification `n` is kept quiet, going to the history and
    /// the count alone, held back, by the settings of monitor `output`: a
    /// low one where `notifications.low` keeps those quiet, and any while
    /// Do not disturb holds or an app's fullscreen window covers the
    /// monitor, as `notifications.dnd` has them, which let a critical one
    /// through.
    fn kept_quiet(&self, n: &Notification, output: OutputId) -> bool {
        let Some(m) = self.monitors.get(&output) else {
            return false;
        };
        let s = &m.config.notifications;
        let fullscreen = s.dnd.fullscreen && self.app_fullscreen.contains(&output);
        let quiet = dnd(&Zoned::now()).is_some() || fullscreen;
        let through = s.dnd.critical && n.urgency == Urgency::Critical;
        (s.low == Rule::Quietly && n.urgency == Urgency::Low) || (quiet && !through)
    }

    /// The column takes its monitor's settings as soon as they change,
    /// rather than with the next notification.
    pub(super) fn relook_column(&mut self) {
        let Some(m) = (self.column.as_ref()).and_then(|c| self.monitors.get(&c.output)) else {
            return;
        };
        let look = Look::new(&m.config, &m.animation());
        self.fonts.choose(&m.config.font);
        if let Some(c) = &mut self.column {
            c.relook(look, &mut self.fonts);
        }
        self.column_resized();
    }

    /// Its surface changes with its depth at rest.
    fn column_resized(&mut self) {
        if self.column.as_mut().is_some_and(Column::resized) {
            self.reshape = true;
        }
    }

    /// After the server's nudge: the notifications that came out, changed
    /// or went.
    pub(super) fn notifications_changed(&mut self) {
        let now = Instant::now();
        for event in server::events() {
            match event {
                Event::Came { id, again } => {
                    let Some(n) = server::get(id) else {
                        continue;
                    };
                    let on = self.column.as_ref().map(|c| c.output);
                    let output = on.or_else(|| self.column_monitor());
                    // Closed as expired, since the spec's dismissed means
                    // dismissed by the user, who never saw it. The close
                    // goes out through the shell's thread and then the
                    // server's, so zbus's thread has almost always sent
                    // `Notify`'s reply, with the id the close names, by
                    // then.
                    if self.refused(&n, output) {
                        debug!(app = %n.app, id, "notification refused");
                        server::close(id, Reason::Expired);
                        continue;
                    }
                    let Some(output) = output else {
                        server::shelve(id);
                        continue;
                    };
                    let shown = self.column.as_ref().is_some_and(|c| c.has(id));
                    let panel = self.shows(Content::Widget(NAME));
                    let quiet = !shown && self.kept_quiet(&n, output);
                    // As it comes out, or into the bell's open panel, where
                    // it is seen as it comes; not as it changes in place,
                    // on the column or on the panel, which lists it already,
                    // nor where it would be held back.
                    if !shown && !(panel && again) && !quiet {
                        self.ring(&n, output, now);
                        self.pulse(super::pulse::Event::Notification);
                    }
                    // While the bell's panel shows, it lists any that come
                    // already, and they are seen there rather than held
                    // back.
                    if !shown && panel {
                        server::shelve(id);
                        continue;
                    }
                    if quiet {
                        server::hold(id);
                        continue;
                    }
                    let Some(m) = self.monitors.get(&output) else {
                        server::shelve(id);
                        continue;
                    };
                    if self.column.is_none() {
                        debug!(monitor = %hud::name(&m.output), "notifications shown");
                    }
                    let look = Look::new(&m.config, &m.animation());
                    self.fonts.choose(&m.config.font);
                    let column = self.column.get_or_insert_with(|| Column::new(output, look));
                    column.come(n, &mut self.fonts, now);
                }
                Event::Gone(id) => {
                    if let Some(c) = &mut self.column {
                        c.go(id);
                    }
                }
            }
        }
        self.column_resized();
        self.column_aside();
        self.redraw_column();
    }

    /// Notification `n`'s sound, by the settings of monitor `output`,
    /// unless one started less than [`SOUND_GAP`] before `now`.
    fn ring(&mut self, n: &Notification, output: OutputId, now: Instant) {
        if (self.last_sound).is_some_and(|at| now.saturating_duration_since(at) < SOUND_GAP) {
            return;
        }
        let Some(m) = self.monitors.get(&output) else {
            return;
        };
        let dirs = xdg::data_folders();
        let own = notes::sound::playable(&m.config.notifications.sound, &dirs);
        if notes::sound::play(&server::sounds(n, own), &n.app, &dirs) {
            self.last_sound = Some(now);
        }
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// sections whose time is up go, unless the pointer holds them, and
    /// they all go once the bell's panel shows, which lists them.
    pub(super) fn step_column(&mut self) {
        self.column_aside();
        let panel = self.shows(Content::Widget(NAME));
        let Some(c) = &mut self.column else {
            return;
        };
        let ended = if panel {
            c.go_all()
        } else {
            c.expire(Instant::now())
        };
        let gone = c.gone();
        for &id in &ended {
            server::shelve(id);
        }
        // A monitor whose bar went has nowhere to hang it from, nor a bar to
        // wait for.
        let output = c.output;
        let lost = self.column_hang(output).is_none();
        if lost {
            self.column_hands_back(Instant::now());
            self.column_handing_back = None;
        }
        if gone || lost {
            self.column_goes();
        } else if !ended.is_empty() {
            self.column_resized();
            self.redraw_column();
        }
    }

    /// When quiet hours next start or end, for the wake.
    pub(super) fn plan_quiet(&mut self) {
        let turn = notes::hours_turn_in(&Zoned::now());
        self.quiet_due = turn.map(|d| Instant::now() + d);
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): once
    /// quiet hours start or end, Do not disturb is read, which turns it,
    /// and the shell hears of that as of any other change of it.
    pub(super) fn step_quiet(&mut self) {
        if self.quiet_due.is_some_and(|due| due <= Instant::now()) {
            dnd(&Zoned::now());
            self.plan_quiet();
        }
    }

    pub(super) fn quiet_due(&self) -> Option<Instant> {
        self.quiet_due
    }

    /// When a section's time is next up.
    pub(super) fn column_due(&self) -> Option<Instant> {
        self.column.as_ref().and_then(Column::due)
    }

    /// While it waits for the bar to show itself again, too, so that it
    /// goes at [`HANDING_BACK`] at the latest.
    pub(super) fn column_moving(&self) -> bool {
        (self.column.as_ref()).is_some_and(|c| c.moving() || c.draining())
            || self.column_handing_back.is_some()
    }

    /// While only its time drains, the column takes fewer frames than a
    /// motion does.
    pub(super) fn column_fps(&self, fps: Option<f32>) -> Option<f32> {
        match &self.column {
            Some(c) if !c.moving() && c.draining() => {
                Some(fps.map_or(DRAIN_FPS, |f| f.min(DRAIN_FPS)))
            }
            _ => fps,
        }
    }

    /// Its frame, stepped to the frame's time first. Once the last section
    /// has gone back into the bar, and the bar back to its own length, its
    /// surface goes. Hung anywhere but as the bar's island, it gives the
    /// bar back to the bar's own surface at once.
    pub(super) fn draw_column(&mut self, out: OutputId, paint: &mut Paint) {
        let place = self.column_place(out);
        let Some(c) = self.column.as_mut().filter(|c| c.output == out) else {
            return;
        };
        let island = place.is_some_and(|h| h.island(c.look()).is_some());
        c.islands(island);
        if let Some(place) = place {
            c.lift_to(&place);
        }
        // Off the bar, it hangs as it does whether the bar is out or not.
        let hidden = !self.bar_out(out) && !place.is_some_and(|h| h.fixed);
        let Some(c) = self.column.as_mut() else {
            return;
        };
        c.bar_hidden(hidden);
        c.step(paint.time);
        if !island {
            self.column_hands_back(Instant::now());
        }
        if self.column.as_ref().is_some_and(Column::gone) && self.column_goes() {
            return;
        }
        self.column_resized();
        // On its first frame, before the bar's own surface has left the bar
        // to it, it shows what the bar holds too: covered by the bar it draws
        // alone, that would go for a frame and come back as it fades out.
        let grows = (self.column.as_ref()).is_some_and(|c| c.grows_bar());
        let first = (self.column_carrying.is_none() && island && grows)
            .then(|| self.column_bar(out).map(|bar| (out, bar)))
            .flatten();
        let Some(hang) = self.column_hang(out) else {
            return;
        };
        let Some(m) = self.monitors.get(&out) else {
            return;
        };
        self.fonts.choose(&m.config.font);
        // The colour of what it hangs from: the frame's, where the bar is a
        // part of the frame, or where it hangs from the frame itself.
        let bar = (m.screen.panels.first()).and_then(|p| p.frame.filter(|_| p.merges()));
        let frame = if hang.fixed { m.screen.frame } else { bar };
        let fill = frame.map_or(self.theme.surface, |f| self.theme.or_surface(f.color));
        let now = Zoned::now();
        let column = self.column.as_ref().expect("stepped above");
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(m.place(&column::surface(column, &hang))),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        column::draw(
            paint.scene,
            &mut pen,
            column,
            &hang,
            paint.size,
            fill,
            Instant::now(),
        );
        // What the bar it carries holds, on the bar it draws, where the
        // bar's own surface shows it, laid out at that surface's size, as
        // the popup draws it on a panel's island: the bar's first frame of
        // its own after the hand-back shows what the column's last did.
        // Handing the bar back, it still shows them until the bar's own
        // surface does: without them, its last frame would flash an empty
        // bar.
        let handing_back = self.column_handing_back.map(|(bar, _)| bar);
        let carried = (self.column_carrying.or(handing_back).or(first))
            .filter(|&(o, _)| o == out)
            .and_then(|(_, s)| m.panel(s));
        if let Some(panel) = carried {
            let hides = column.hides_bar();
            if hides < 1.0 {
                let [at, end] = m.shows(panel);
                let o = column::origin(column, &hang);
                let from = paint.scene.shapes.len();
                let shown = (end.x - at.x, end.y - at.y);
                let at = renderer::Point::new(at.x - o.x, at.y - o.y);
                panel.draw_contents(paint.scene, shown, at, &mut pen);
                paint.scene.fade(from, 1.0 - hides);
            }
        }
    }

    // ── Pointer ──────────────────────────────────────────────────────────────

    fn on_column(&self, on: On) -> Option<OutputId> {
        match (on, self.extra(on)) {
            (On::Surface(output, _), Some(Extra::Notifications)) => Some(output),
            _ => None,
        }
    }

    /// The pointer moved to `at` on `on`. Returns whether `on` is the
    /// column, which holds every section while the pointer is on it:
    /// reading one while the one above it ran out would move the column
    /// under the pointer.
    pub(super) fn column_moved(&mut self, on: On, at: (f32, f32)) -> bool {
        if self.on_column(on).is_none() {
            return false;
        }
        if let Some(c) = &mut self.column {
            c.hold(at, Instant::now());
        }
        self.redraw_column();
        true
    }

    /// The pointer left the column: each section's time goes on.
    pub(super) fn column_left(&mut self, on: On) -> bool {
        if self.on_column(on).is_none() {
            return false;
        }
        if let Some(c) = &mut self.column {
            c.release(Instant::now());
        }
        self.redraw_column();
        true
    }

    /// What a point on the column on monitor `output` is on.
    fn column_hit(&self, output: OutputId, at: (f32, f32)) -> Option<Hit> {
        let c = self.column.as_ref()?;
        let hang = self.column_hang(output)?;
        let spec = column::surface(c, &hang);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        column::hit(c, &hang, size, at)
    }

    /// A press on `on`: on the column's ×, it dismisses its notification;
    /// on an action, it invokes it; elsewhere on a section, it invokes the
    /// notification's own answer to a click, where it has one, and closes
    /// it; and on "+N more", it opens the bell's panel. As any other press
    /// on tonish's surfaces, it folds the loose card.
    pub(super) fn column_pressed(&mut self, on: On, at: (f32, f32), button: Button) -> bool {
        let Some(output) = self.on_column(on) else {
            return false;
        };
        if self.loose() {
            self.close();
        }
        if button != Button::Left {
            return true;
        }
        match self.column_hit(output, at) {
            Some(Hit::Close(id)) => server::close(id, Reason::Dismissed),
            Some(Hit::Action(id, i)) => {
                if let Some((key, _)) = server::get(id).and_then(|n| n.actions.get(i).cloned()) {
                    server::invoke(id, &key);
                }
            }
            Some(Hit::Section(id)) => match server::get(id) {
                Some(n) if n.default => server::invoke(id, "default"),
                Some(_) => server::close(id, Reason::Dismissed),
                None => {}
            },
            Some(Hit::More) => {
                self.widget_message(NAME, Action::Open);
            }
            None => {}
        }
        true
    }

    /// The wheel over `on`: over the column, it does nothing.
    pub(super) fn column_scrolled(&self, on: On) -> bool {
        self.on_column(on).is_some()
    }

    /// Whether a click at `at` on `on`, where it is the column, does
    /// something.
    pub(super) fn column_pressable(&self, on: On, at: (f32, f32)) -> bool {
        let Some(output) = self.on_column(on) else {
            return false;
        };
        self.column_hit(output, at).is_some()
    }

    // ── Messages ─────────────────────────────────────────────────────────────

    /// The answer to `tonish msg notifications`, with the bell on a bar or
    /// without.
    pub(super) fn notifications_message(&mut self, action: NotificationAction) -> String {
        let now = Zoned::now();
        let panel = |action| match action {
            NotificationAction::Open => Action::Open,
            NotificationAction::Close => Action::Close,
            _ => Action::Toggle,
        };
        let reply = match action {
            NotificationAction::Show => return notes::summary(&now),
            NotificationAction::Open | NotificationAction::Close | NotificationAction::Toggle => {
                return self.widget_message(NAME, panel(action));
            }
            NotificationAction::Clear => {
                server::clear(None);
                "ok"
            }
            NotificationAction::Dnd if dnd(&now).is_some() => {
                set_dnd(None);
                "off"
            }
            NotificationAction::Dnd => {
                set_dnd(Some(Quiet::Stopped.from(&now)));
                "on"
            }
            NotificationAction::DndOn => {
                set_dnd(Some(Quiet::Stopped.from(&now)));
                "ok"
            }
            NotificationAction::DndOff => {
                set_dnd(None);
                "ok"
            }
            NotificationAction::Test => return self.send_test(),
        };
        self.redraw_widget(NAME);
        reply.into()
    }

    /// Sends the test notification, and says what became of it. It is
    /// shown or held back at once rather than at the next nudge, so that
    /// the answer can say which.
    fn send_test(&mut self) -> String {
        let id = match server::test() {
            Ok(id) => id,
            Err(why) => return format!("error: {why}"),
        };
        self.notifications_changed();
        let held = server::get(id).is_some_and(|n| n.held);
        // The open panel lists it rather than the column showing it. Being
        // of normal urgency, it is held back by Do not disturb or else by a
        // fullscreen window, and by nothing else.
        match (held, dnd(&Zoned::now())) {
            (false, _) if self.shows(Content::Widget(NAME)) => "sent to the open panel",
            (false, _) => "sent",
            (true, Some(_)) => "sent, but Do not disturb keeps it quiet",
            (true, None) => "sent, but the fullscreen window keeps it quiet",
        }
        .into()
    }
}
