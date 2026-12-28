//! The pulse of the border's line: at a notification or a window that asks
//! for attention, every line takes the pulse's colour with a glow that
//! swells and fades, as `border_pulse` sets it. The shell keeps one pulse
//! for every monitor, as it keeps one crossing over between two schemes, and
//! each frame draws the line as far as the pulse is lit at that frame.

use std::time::{Duration, Instant};

use engine::{On, Redraw};

use super::{Extra, Piece, Shell};
use crate::config::Config;

/// The most frames a second a surface is drawn at for the pulse alone: a
/// glow that swells over a tenth of a second and fades over a second shows
/// no more of them.
pub(super) const FPS: f32 = 60.0;

/// The share of its duration the pulse takes to rise to whole, before it
/// fades.
const RISE: f32 = 0.1;

/// What starts the pulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Event {
    /// A notification that shows.
    Notification,
    /// A window that asks for attention.
    Urgent,
}

/// The pulse, while it is lit: since when, how far it was lit then, and
/// how long it lasts from then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pulse(Option<Lit>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lit {
    since: Instant,
    from: f32,
    duration: Duration,
}

impl Pulse {
    /// Lights it at `now` for `duration`, from as far as it is lit already:
    /// more that happens while it is lit keeps it lit, and never makes it
    /// flash again from dark.
    pub(super) fn start(&mut self, now: Instant, duration: Duration) {
        self.0 = Some(Lit {
            since: now,
            from: self.level(now),
            duration,
        });
    }

    /// How far it is lit at `now`, from 0 to 1: up to whole over the first
    /// tenth of its duration, from where it was, and easing out to nothing
    /// over the rest.
    pub(super) fn level(&self, now: Instant) -> f32 {
        let Some(lit) = self.0 else {
            return 0.0;
        };
        let gone = now.saturating_duration_since(lit.since).as_secs_f32();
        let t = gone / lit.duration.as_secs_f32().max(f32::EPSILON);
        if t >= 1.0 {
            0.0
        } else if t < RISE {
            lit.from + (1.0 - lit.from) * crate::motion::smoothstep(0.0, RISE, t)
        } else {
            let left = 1.0 - (t - RISE) / (1.0 - RISE);
            left * left
        }
    }

    /// As [`Pulse::level`], on a monitor with the settings `c`: nothing
    /// where neither switch is on, and without a line.
    pub(super) fn lit(&self, c: &Config, now: Instant) -> f32 {
        if c.border_pulse.on() && c.border > 0.0 {
            self.level(now)
        } else {
            0.0
        }
    }

    /// Whether it is lit, or has yet to be told that it is over.
    pub(super) fn going(&self) -> bool {
        self.0.is_some()
    }

    fn over(&self, now: Instant) -> bool {
        self.0
            .is_some_and(|lit| now.saturating_duration_since(lit.since) >= lit.duration)
    }
}

impl Shell {
    /// Lights the pulse for `event`, for as long as the longest of the
    /// monitors' pulses that it starts lasts. Nothing where no monitor's
    /// settings pulse at it.
    pub(super) fn pulse(&mut self, event: Event) {
        let duration = (self.monitors.values())
            .map(|m| (m.config.border, m.config.border_pulse))
            .filter(|(border, p)| {
                *border > 0.0
                    && match event {
                        Event::Notification => p.notification,
                        Event::Urgent => p.urgent,
                    }
            })
            .map(|(_, p)| p.duration)
            .fold(None, |most: Option<f32>, d| {
                Some(most.map_or(d, |m| m.max(d)))
            });
        let Some(duration) = duration else {
            return;
        };
        (self.pulse).start(Instant::now(), Duration::from_secs_f32(duration));
        self.redraw = Redraw::Everything;
    }

    /// The windows that ask for attention, as Hyprland's last change has
    /// them: one more than before lights the pulse.
    pub(super) fn urgent_changed(&mut self) {
        let urgent = crate::hyprland::urgent();
        if urgent > self.urgent {
            self.pulse(Event::Urgent);
        }
        self.urgent = urgent;
    }

    /// Steps the pulse, as [`Shell::step_theme`] steps a change of scheme:
    /// the frames in between come from [`App::animating`], and only its end
    /// asks for every surface, for the line as it was.
    ///
    /// [`App::animating`]: engine::App::animating
    pub(super) fn step_pulse(&mut self) {
        if self.pulse.over(Instant::now()) {
            self.pulse = Pulse::default();
            self.redraw = Redraw::Everything;
        }
    }

    /// Whether `on` is drawn again for the pulse: what has a line, on a
    /// monitor whose settings pulse, while the pulse is lit.
    pub(super) fn pulse_moves(&self, on: On) -> bool {
        if !self.pulse.going() {
            return false;
        }
        let (output, surface) = match on {
            On::Window => return false,
            On::Popup(output) => (output, None),
            On::Surface(output, surface) => (output, Some(surface)),
        };
        let Some(m) = self.monitors.get(&output) else {
            return false;
        };
        if !m.config.border_pulse.on() || m.config.border <= 0.0 {
            return false;
        }
        let Some(surface) = surface else {
            return true;
        };
        match m.screen.pieces(m.size()).get(surface.0) {
            Some(Piece::Tile(_) | Piece::Panel(_)) => true,
            Some(Piece::Room(..) | Piece::Corner(..)) => false,
            None => matches!(
                self.extra(on),
                Some(Extra::Tab | Extra::Indicator | Extra::Notifications)
            ),
        }
    }
}
