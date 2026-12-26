//! The bar hiding, folding into its edge until nothing of it shows: over a
//! tiled window that fills its monitor on Hyprland, as `bar.hide` asks, or
//! at `tonish msg bar hide`, and out over the window again for the pointer
//! on the edge it leaves, a press or a panel, as the sound's indicator
//! comes out of its edge.
//!
//! The room the bar keeps for windows follows whether it is to be out, not
//! how far it has come: it changes once as the bar sets out to hide and once
//! as it sets out to come back, for a peek too, so that the window makes
//! room for the bar while it is out. Every change of it has Hyprland lay
//! out every window on the monitor again, which a change with each frame of
//! the motion would have it do at every frame. Its surface keeps its own
//! depth while the bar folds, and becomes the hidden edge once the bar has,
//! so that the motion is drawn on a surface that stays as it is; it grows
//! back at once as the bar comes out.

use std::time::{Duration, Instant};

use engine::{On, OutputId, SurfaceId};
use tracing::debug;

use super::{Monitor, Shell, Spot};
use crate::config::{self, Animation};
use crate::hud;
use crate::ipc::BarAction;
use crate::motion::Spring;
use crate::panel::Thinning;

/// How long the pointer rests on the hidden edge before the bar comes out:
/// twice the sound edge's, since a maximised window's tabs and menus lie
/// just past the edge, and a pointer on its way there crosses it.
pub(super) const REST: Duration = Duration::from_millis(300);

/// How long the bar stays out over the window once nothing holds it out:
/// as long as the sound's indicator stays once the pointer has left it.
pub(super) const LINGER: Duration = Duration::from_millis(600);

/// How far short of its thickness the bar may still be drawn, in tonish's
/// pixels, for a panel waiting for it to open: a spring takes as long
/// again to settle the last pixel, which no one sees.
const NEARLY_OUT: f32 = 1.0;

/// What a message asked of the bar, which lasts until the setting's
/// answer changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Hide,
    Reveal,
}

/// A panel asked for on a bar not yet out, which opens once it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Waiting {
    name: &'static str,
    size: (f32, f32),
    at: Spot,
    /// Asked for from the command line, as [`Shell::from_line`] had it then.
    line: bool,
}

/// The bar's hiding on one monitor, from the first time it is asked to
/// hide until it is shown and at rest again.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hiding {
    /// `bar.hide` hides it over the window the monitor shows maximised.
    maximised: bool,
    /// The workspace the monitor showed as `maximised` was last judged.
    workspace: Option<i64>,
    /// Shown again after a switch of workspace, it stays hidden until
    /// then, while Hyprland slides the window it hid over out of view.
    pub(super) waiting: Option<Instant>,
    asked: Option<Asked>,
    /// Where the pointer is on the bar's surface, while it is, and since
    /// when it has been on the bar as it is drawn there, or since the bar
    /// set out to thin under it.
    pub(super) pointer: Option<(Instant, (f32, f32))>,
    /// It came out over the window for the pointer's rest, a press or a
    /// panel.
    brought: bool,
    /// Since when nothing has held it out, while it is brought out.
    pub(super) away: Option<Instant>,
    opening: Option<Waiting>,
    /// From 0, the bar's own thickness, to 1, the hidden depth.
    spring: Spring,
    /// The time of the frame it was last stepped to, while it moves.
    stepped: Option<Instant>,
}

impl Hiding {
    fn new() -> Self {
        Self {
            maximised: false,
            workspace: None,
            waiting: None,
            asked: None,
            pointer: None,
            brought: false,
            away: None,
            opening: None,
            spring: Spring::new(0.0),
            stepped: None,
        }
    }

    /// It is to hide whenever nothing brings it out.
    fn hides(&self) -> bool {
        self.maximised || self.asked == Some(Asked::Hide)
    }

    /// It is to be out, at its own thickness: shown, revealed or brought
    /// out.
    fn wants_out(&self) -> bool {
        (!self.hides() && self.waiting.is_none())
            || self.asked == Some(Asked::Reveal)
            || self.brought
    }

    /// Its spring toward where it is to be, on the monitor's popout or
    /// fold, or at once where it is `still`.
    fn aim(&mut self, anim: &Animation, still: bool) {
        let (target, motion) = match self.wants_out() {
            true => (0.0, anim.popout),
            false => (1.0, anim.fold),
        };
        if self.spring.target == target {
            return;
        }
        let stiffness = if still {
            f32::INFINITY
        } else {
            motion.stiffness
        };
        self.spring.aim(target, stiffness, motion.damping);
        // A pointer left on the bar as it sets out to hide, which may be
        // where the hidden edge will be, rests there from now: counted from
        // before, it would bring the bar straight back out.
        if let Some((since, _)) = &mut self.pointer
            && target == 1.0
        {
            *since = Instant::now();
        }
    }

    fn thinning(&self) -> Thinning {
        Thinning {
            // Out over the window, it keeps its room, and the window makes
            // room for it; `Desktop::maximised` judges against the room
            // with the bar shown, so the window still counts as maximised.
            room: self.hides() && !self.wants_out(),
            // Waiting for Hyprland's slide, it keeps its room, so its
            // surface grows back with it, and the windows' room is laid out
            // once, empty until the bar comes out.
            surface: self.hides() && self.spring.target == 1.0 && self.spring.value == 1.0,
            drawn: self.spring.value.clamp(0.0, 1.0),
        }
    }

    /// Steps it to `time`, the time of the frame it is drawn in.
    fn step(&mut self, time: Instant) {
        let dt = (self.stepped).map_or(1.0 / 60.0, |t| time.duration_since(t).as_secs_f32());
        self.spring.step(dt);
        // Hidden is where a fold ends, not a point it swings about: an
        // underdamped fold would pass it, then swing back and draw the bar
        // a fraction of a pixel deep, its shadow a thin bar along the edge,
        // for a third of a second. The popout keeps its bounce.
        if self.spring.target == 1.0 && self.spring.value >= 1.0 {
            (self.spring.value, self.spring.velocity) = (1.0, 0.0);
        }
        self.stepped = self.moving().then_some(time);
    }

    fn moving(&self) -> bool {
        !self.spring.settled()
    }

    /// Shown, and still, with nothing to wait for and the pointer off it:
    /// as if it had never hidden.
    fn idle(&self) -> bool {
        !self.hides()
            && self.asked.is_none()
            && self.opening.is_none()
            && self.pointer.is_none()
            && self.spring.target == 0.0
            && !self.moving()
    }

    /// As `tonish msg bar` prints it.
    fn state(&self) -> &'static str {
        match (self.hides(), self.wants_out()) {
            (_, false) => "hidden",
            (false, true) => "shown",
            (true, true) => "revealed",
        }
    }
}

impl Shell {
    /// The surface of monitor `output`'s bar.
    fn bar_surface(&self, output: OutputId) -> Option<SurfaceId> {
        let m = self.monitors.get(&output)?;
        m.screen.bar_surface(m.size())
    }

    /// Whether `on` is a bar's surface, and on which monitor.
    fn bar_on(&self, on: On) -> Option<OutputId> {
        let On::Surface(output, surface) = on else {
            return None;
        };
        (self.bar_surface(output) == Some(surface)).then_some(output)
    }

    /// Whether monitor `output`'s bar is out, or within a pixel of its
    /// thickness on its way out: the bar of a monitor that never hid is.
    pub(super) fn bar_out(&self, output: OutputId) -> bool {
        let Some(h) = self.hiding.get(&output) else {
            return true;
        };
        let Some(bar) = (self.monitors.get(&output)).and_then(|m| m.screen.bar()) else {
            return true;
        };
        let short = (bar.own_depth() - bar.hidden_depth()) * bar.thinning.drawn;
        h.spring.target == 0.0 && short <= NEARLY_OUT
    }

    /// Since when the pointer has rested on monitor `output`'s bar as it is
    /// drawn, while it does and the bar is to hide, which brings it out
    /// once it has for [`REST`].
    fn bar_rest(&self, output: OutputId) -> Option<Instant> {
        let h = self.hiding.get(&output).filter(|h| !h.wants_out())?;
        let (since, at) = h.pointer?;
        let bar = self.monitors.get(&output)?.screen.bar()?;
        bar.on_drawn(at).then_some(since)
    }

    /// Whether something holds monitor `output`'s bar out once it has come
    /// out over a window: a card hanging from it, a panel waiting for it,
    /// the pointer on it, or `tonish msg bar reveal`.
    fn bar_held(&self, output: OutputId) -> bool {
        let pointer = (self.hiding.get(&output))
            .is_some_and(|h| h.pointer.is_some() || h.asked == Some(Asked::Reveal));
        pointer || self.bar_hung(output)
    }

    /// Whether a card hangs from monitor `output`'s bar, or a panel waits
    /// for it, which a bar hiding would leave hanging from nothing.
    fn bar_hung(&self, output: OutputId) -> bool {
        let waiting = (self.hiding.get(&output)).is_some_and(|h| h.opening.is_some());
        let bar = self.bar_surface(output).map(|s| (output, s));
        waiting || (self.every()).any(|p| Some(p.spec.parent) == bar && !p.gone())
    }

    /// Writes what monitor `output`'s hiding asks into its bar's
    /// [`Thinning`], the one place it is written from: a change of the room
    /// or of the surface lays the surfaces out again, and the frame, which
    /// is shaped round the bar, draws again.
    pub(super) fn thin(&mut self, output: OutputId) {
        let thinning = (self.hiding.get(&output)).map_or_else(Thinning::default, Hiding::thinning);
        let Some(bar) = (self.monitors.get_mut(&output)).and_then(|m| m.screen.bar_mut()) else {
            return;
        };
        let before = std::mem::replace(&mut bar.thinning, thinning);
        if (before.room, before.surface) != (thinning.room, thinning.surface) {
            self.reshape = true;
            self.redraw_frame(output);
        }
        // Hidden all the way, its widgets show nothing, and the tick leaves
        // them out.
        if (before.drawn >= 1.0) != (thinning.drawn >= 1.0) {
            self.tick = None;
        }
        self.column_follows(output);
    }

    /// Monitor `output`'s bar sets out for where its hiding now asks, its
    /// room at once and its body on its spring, and draws again.
    fn rethin(&mut self, output: OutputId) {
        let Some(m) = self.monitors.get(&output) else {
            return;
        };
        // With a frame the bar's body is the frame's, drawn on other
        // surfaces than its own, which would have to move as one.
        let (anim, still) = (m.animation(), m.screen.frame.is_some());
        let Some(h) = self.hiding.get_mut(&output) else {
            return;
        };
        h.aim(&anim, still);
        // A widget's hover waits for the bar all the way out, and the
        // pointer has to come onto the widget again for it.
        if !h.wants_out() && self.resting.is_some_and(|r| r.at.output == output) {
            self.resting = None;
        }
        self.thin(output);
        if let Some(s) = self.bar_surface(output) {
            self.redraw_also(On::Surface(output, s));
        }
    }

    /// After Hyprland's desktop or the settings changed: the bar of a
    /// monitor whose `bar.hide` now answers otherwise hides or comes back,
    /// and what a message asked there ends. A card hanging from it holds it
    /// out over the window until it has folded.
    ///
    /// Under a fullscreen window, which covers the bar, the answer stays as
    /// it was. Changed there, the room would change as the window goes into
    /// fullscreen and back as it comes out, and Hyprland would lay the
    /// window out in the one room and then in the other as it comes back.
    pub(super) fn maximised_changed(&mut self) {
        let hides = |m: &Monitor| m.config.bar.hide == config::Hide::Maximised;
        let any = self.monitors.values().any(hides);
        crate::hyprland::follow_sizes(any);
        if self.hiding.is_empty() && !any {
            return;
        }
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        for output in ids {
            if self.fullscreen.contains(&output) {
                continue;
            }
            let m = &self.monitors[&output];
            // In logical pixels, as Hyprland keeps it.
            let room = m.screen.room().map(|r| r * m.config.scale);
            let name = m.output.name.as_deref();
            let answer = hides(m) && name.is_some_and(|n| crate::hyprland::maximised(n, room));
            let workspace = name.and_then(crate::hyprland::workspace_on);
            let judged = self.hiding.get_mut(&output).map(|h| {
                let switched = std::mem::replace(&mut h.workspace, workspace) != workspace;
                (h.maximised, switched)
            });
            let (was, switched) = judged.unwrap_or((false, false));
            if answer == was {
                continue;
            }
            // Coming out at once after a switch, the bar would be drawn over
            // the window Hyprland slides away, which it hid over, and its
            // widgets over the window as it goes.
            let waiting = (!answer && switched)
                .then(|| Some(crate::hyprland::changed_at()? + crate::hyprland::slide()))
                .flatten()
                .filter(|&until| until > Instant::now());
            let monitor = hud::name(&m.output);
            match (answer, waiting) {
                (true, _) => debug!(monitor = %monitor, why = "maximised", "bar hidden"),
                (false, None) => debug!(monitor = %monitor, "bar shown"),
                (false, Some(until)) => {
                    let after = until.saturating_duration_since(Instant::now());
                    debug!(monitor = %monitor, after_ms = after.as_millis(), "bar shown");
                }
            }
            // As a card hanging from the bar, the pointer on it, as after
            // a click on the workspace whose window is maximised, holds it
            // out until it leaves.
            let held = self.bar_held(output);
            let h = self.hiding.entry(output).or_insert_with(Hiding::new);
            h.maximised = answer;
            h.workspace = workspace;
            h.waiting = waiting;
            h.asked = None;
            h.brought = answer && held;
            self.rethin(output);
        }
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// pointer's rest on the hidden edge brings the bar out, and 600 ms
    /// after nothing holds it out any more, it hides again; once it is out, a
    /// panel waiting for it opens, and once it has hidden, its surface
    /// becomes the hidden edge.
    pub(super) fn step_hiding(&mut self) {
        let now = Instant::now();
        let mut ids: Vec<_> = self.hiding.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        for output in ids {
            let held = self.bar_held(output);
            let rested = self
                .bar_rest(output)
                .is_some_and(|since| since + REST <= now);
            let Some(h) = self.hiding.get_mut(&output) else {
                continue;
            };
            if rested {
                h.brought = true;
            }
            let slid = h.waiting.take_if(|until| *until <= now).is_some();
            let mut back = false;
            if h.brought && held {
                h.away = None;
            } else if h.brought && *h.away.get_or_insert(now) + LINGER <= now {
                (h.brought, h.away) = (false, None);
                back = true;
            }
            if rested || back || slid {
                self.rethin(output);
            }
            if self.bar_out(output)
                && let Some(w) = (self.hiding.get_mut(&output)).and_then(|h| h.opening.take())
            {
                self.from_line = w.line;
                self.open(w.name, w.size, w.at);
                self.from_line = false;
            }
            if self.hiding.get(&output).is_some_and(Hiding::idle) {
                self.hiding.remove(&output);
            }
        }
    }

    /// When the pointer's rest or the linger next ends.
    pub(super) fn hide_due(&self) -> Option<Instant> {
        (self.hiding.iter())
            .flat_map(|(&output, h)| {
                let rest = self.bar_rest(output).map(|since| since + REST);
                let linger = h.away.filter(|_| h.brought).map(|since| since + LINGER);
                [rest, linger, h.waiting]
            })
            .flatten()
            .min()
    }

    /// Whether the bar that is surface `surface` of monitor `output` moves,
    /// for its frames.
    pub(super) fn hide_moving(&self, output: OutputId, surface: SurfaceId) -> bool {
        self.bar_surface(output) == Some(surface)
            && self.hiding.get(&output).is_some_and(Hiding::moving)
    }

    /// Before the bar that is surface `surface` of monitor `output` is
    /// drawn: it steps to `time`, the time of its frame, as the sound's
    /// indicator does, so that every frame shows it where it is then.
    pub(super) fn step_bar(&mut self, output: OutputId, surface: SurfaceId, time: Instant) {
        if self.bar_surface(output) != Some(surface) {
            return;
        }
        if let Some(h) = self.hiding.get_mut(&output)
            && h.moving()
        {
            h.step(time);
            self.thin(output);
        }
    }

    /// A panel, widget `name`'s, `size` large, asked for from `at` on a
    /// bar not yet out: it waits for the bar, which comes out for it.
    /// Returns whether it waits.
    pub(super) fn wait_for_bar(&mut self, name: &'static str, size: (f32, f32), at: Spot) -> bool {
        if self.bar_surface(at.output) != Some(at.surface) || self.bar_out(at.output) {
            return false;
        }
        let Some(h) = self.hiding.get_mut(&at.output) else {
            return false;
        };
        let line = self.from_line;
        h.opening = Some(Waiting {
            name,
            size,
            at,
            line,
        });
        h.brought = true;
        self.rethin(at.output);
        true
    }

    /// Whether widget `name`'s panel waits for a bar to come out.
    pub(super) fn waits_for_bar(&self, name: &str) -> bool {
        (self.hiding.values()).any(|h| h.opening.is_some_and(|w| w.name == name))
    }

    /// Widget `name`'s panel waits for no bar any more: the bar it brought
    /// out thins again once the linger has passed, as after a card folds.
    pub(super) fn stop_waiting(&mut self, name: &str) {
        for h in self.hiding.values_mut() {
            h.opening.take_if(|w| w.name == name);
        }
    }

    // ── Pointer ──────────────────────────────────────────────────────────────

    /// The pointer moved to `at` on `on`. On a bar not yet out, where no
    /// widget shows, its rest starts on the hidden edge, and nothing else
    /// hears of it, which it returns. On the part of the bar's surface the
    /// bar has left as it hides or grows, it rests on nothing, as the surface
    /// takes the pointer all over.
    pub(super) fn bar_moved(&mut self, on: On, at: (f32, f32)) -> bool {
        let Some(output) = self.bar_on(on) else {
            return false;
        };
        let Some(bar) = (self.monitors.get(&output)).and_then(|m| m.screen.bar()) else {
            return false;
        };
        let on_it = bar.on_drawn(at);
        let out = self.bar_out(output);
        // Kept for a bar that has yet to hide too, so that a bar asked to
        // hide under the pointer, as after a click on a workspace whose
        // window fills the monitor, stays out until the pointer leaves.
        let h = self.hiding.entry(output).or_insert_with(Hiding::new);
        let since = match h.pointer {
            Some((since, was)) if on_it && bar.on_drawn(was) => since,
            _ => Instant::now(),
        };
        h.pointer = Some((since, at));
        !out
    }

    /// The pointer left `on`: off the bar, it holds it out no longer.
    pub(super) fn bar_left(&mut self, on: On) {
        if let Some(output) = self.bar_on(on)
            && let Some(h) = self.hiding.get_mut(&output)
        {
            h.pointer = None;
        }
    }

    /// A press at `at` on `on`: on a bar not yet out, it brings the bar
    /// out at once, as a plain ask, and reaches no widget, since none
    /// shows. Returns whether it was such a bar, which then takes the
    /// press. On the part of the surface the bar has left, the press is
    /// lost.
    pub(super) fn bar_pressed(&mut self, on: On, at: (f32, f32)) -> bool {
        let Some(output) = self.bar_on(on).filter(|&o| !self.bar_out(o)) else {
            return false;
        };
        let on_it = (self.monitors.get(&output))
            .and_then(|m| m.screen.bar())
            .is_some_and(|p| p.on_drawn(at));
        if on_it && let Some(h) = self.hiding.get_mut(&output) {
            h.brought = true;
            self.rethin(output);
        }
        if self.loose() {
            self.close();
        }
        true
    }

    /// Whether `on` is a bar not yet out, which takes no wheel.
    pub(super) fn bar_away(&self, on: On) -> bool {
        self.bar_on(on).is_some_and(|o| !self.bar_out(o))
    }

    // ── Message ──────────────────────────────────────────────────────────────

    /// The answer to `tonish msg bar`, on the focused monitor.
    pub(super) fn bar_message(&mut self, action: BarAction) -> String {
        let Some(output) = self.focused_monitor() else {
            return "error: there is no bar".into();
        };
        let state = self.hiding.get(&output).map_or("shown", Hiding::state);
        let reveal = match action {
            BarAction::Show => return state.into(),
            BarAction::Reveal if state == "shown" => return state.into(),
            BarAction::Reveal => true,
            BarAction::Hide => false,
            BarAction::Toggle => state == "hidden",
        };
        let hung = self.bar_hung(output);
        let h = self.hiding.entry(output).or_insert_with(Hiding::new);
        // Revealed over a maximised window, it stays out over it; hidden
        // by a message alone, it takes its room back.
        let asked = match reveal {
            true if h.maximised => Some(Asked::Reveal),
            true => None,
            false => Some(Asked::Hide),
        };
        h.asked = asked;
        h.brought = !reveal && hung;
        h.waiting = None;
        if let Some(m) = self.monitors.get(&output) {
            let monitor = hud::name(&m.output);
            match asked {
                Some(Asked::Hide) => debug!(monitor = %monitor, why = "asked", "bar hidden"),
                None => debug!(monitor = %monitor, "bar shown"),
                Some(Asked::Reveal) => {}
            }
        }
        self.rethin(output);
        let reply = if reveal { "revealed" } else { "hidden" };
        reply.into()
    }
}
