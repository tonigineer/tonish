//! Presets for the animation settings, each a way for every motion to feel,
//! which the window sets all at once. A preset writes each of its values to
//! `changes.luau`, rather than being a setting of its own that the springs
//! fall back to: `config.luau` sets every spring, as the shipped file does,
//! and would hide it.

use crate::changes::Value;
use crate::config::{Animation, Attaching, Detaching, Motion, Ripples, Wobble};

/// A preset's `max_fps` is never used: how many frames a monitor can take is
/// not a matter of feel, so a preset leaves the user's as it is.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub animation: Animation,
}

const fn spring(stiffness: f32, damping: f32) -> Motion {
    Motion { stiffness, damping }
}

/// From the least motion to the most, with the shipped settings among them,
/// so that the way back to those is a press too.
pub(super) const PRESETS: &[Preset] = &[
    Preset {
        name: "Snappy",
        animation: Animation {
            max_fps: 0.0,
            popout: spring(560.0, 1.0),
            fold: spring(640.0, 1.0),
            drag: spring(720.0, 1.0),
            detaching: Detaching {
                distance: 100.0,
                pull: 0.2,
                thickness: 0.8,
                kick: 0.0,
            },
            attaching: Attaching {
                stiffness: 560.0,
                damping: 1.0,
                kick: 0.0,
            },
            wobble: Wobble {
                amount: 0.0,
                stiffness: 400.0,
                damping: 0.6,
            },
            ripples: Ripples {
                height: 0.0,
                duration: 0.8,
                stiffness: 500.0,
                damping: 0.5,
            },
            pace: 1.0,
        },
    },
    Preset {
        name: "Calm",
        animation: Animation {
            max_fps: 0.0,
            popout: spring(180.0, 0.85),
            fold: spring(300.0, 1.0),
            drag: spring(300.0, 0.9),
            detaching: Detaching {
                distance: 160.0,
                pull: 0.5,
                thickness: 1.2,
                kick: 120.0,
            },
            attaching: Attaching {
                stiffness: 220.0,
                damping: 0.8,
                kick: 100.0,
            },
            wobble: Wobble {
                amount: 0.4,
                stiffness: 160.0,
                damping: 0.5,
            },
            ripples: Ripples {
                height: 4.0,
                duration: 1.2,
                stiffness: 300.0,
                damping: 0.4,
            },
            pace: 1.0,
        },
    },
    Preset {
        name: "Default",
        animation: Animation {
            max_fps: 0.0,
            popout: spring(170.0, 0.69),
            fold: spring(170.0, 0.69),
            drag: spring(300.0, 0.58),
            detaching: Detaching {
                distance: 50.0,
                pull: 0.0,
                thickness: 1.0,
                kick: 280.0,
            },
            attaching: Attaching {
                stiffness: 300.0,
                damping: 0.58,
                kick: 200.0,
            },
            wobble: Wobble {
                amount: 1.0,
                stiffness: 420.0,
                damping: 0.32,
            },
            ripples: Ripples {
                height: 17.0,
                duration: 1.1,
                stiffness: 420.0,
                damping: 0.32,
            },
            pace: 1.0,
        },
    },
    Preset {
        name: "Jelly",
        animation: Animation {
            max_fps: 0.0,
            popout: spring(220.0, 0.32),
            fold: spring(360.0, 0.55),
            drag: spring(320.0, 0.35),
            detaching: Detaching {
                distance: 220.0,
                pull: 0.6,
                thickness: 1.5,
                kick: 420.0,
            },
            attaching: Attaching {
                stiffness: 260.0,
                damping: 0.25,
                kick: 360.0,
            },
            wobble: Wobble {
                amount: 1.8,
                stiffness: 180.0,
                damping: 0.12,
            },
            ripples: Ripples {
                height: 20.0,
                duration: 2.5,
                stiffness: 350.0,
                damping: 0.15,
            },
            pace: 1.0,
        },
    },
];

/// What the window writes for `a`, as `changes.luau` names each setting.
pub(super) fn changes(a: &Animation) -> Vec<(&'static str, Value)> {
    let n = Value::Number;
    vec![
        ("animation.popout.stiffness", n(a.popout.stiffness)),
        ("animation.popout.damping", n(a.popout.damping)),
        ("animation.fold.stiffness", n(a.fold.stiffness)),
        ("animation.fold.damping", n(a.fold.damping)),
        ("animation.drag.stiffness", n(a.drag.stiffness)),
        ("animation.drag.damping", n(a.drag.damping)),
        ("animation.detaching.distance", n(a.detaching.distance)),
        ("animation.detaching.pull", n(a.detaching.pull)),
        ("animation.detaching.thickness", n(a.detaching.thickness)),
        ("animation.detaching.kick", n(a.detaching.kick)),
        ("animation.attaching.stiffness", n(a.attaching.stiffness)),
        ("animation.attaching.damping", n(a.attaching.damping)),
        ("animation.attaching.kick", n(a.attaching.kick)),
        ("animation.wobble.amount", n(a.wobble.amount)),
        ("animation.wobble.stiffness", n(a.wobble.stiffness)),
        ("animation.wobble.damping", n(a.wobble.damping)),
        ("animation.ripples.height", n(a.ripples.height)),
        ("animation.ripples.duration", n(a.ripples.duration)),
        ("animation.ripples.stiffness", n(a.ripples.stiffness)),
        ("animation.ripples.damping", n(a.ripples.damping)),
    ]
}

/// Every setting a preset sets, which the arrow before the presets drops.
pub(super) fn paths() -> Vec<&'static str> {
    changes(&PRESETS[0].animation)
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

/// The preset `a` is, if it is one. Within a little, since a value read
/// back from Luau went through a double on its way.
pub(super) fn which(a: &Animation) -> Option<&'static Preset> {
    let near = |x: &Value, y: &Value| match (x, y) {
        (Value::Number(x), Value::Number(y)) => (x - y).abs() <= 1e-4 * x.abs().max(1.0),
        _ => x == y,
    };
    let mine = changes(a);
    PRESETS.iter().find(|p| {
        (changes(&p.animation).iter())
            .zip(&mine)
            .all(|((_, x), (_, y))| near(x, y))
    })
}

pub(super) fn named(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

/// `a` as preset `p` has it, but for its frames a second.
pub(super) fn apply(a: &mut Animation, p: &Preset) {
    *a = Animation {
        max_fps: a.max_fps,
        ..p.animation
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Changes;
    use crate::config::{self, Config};

    #[test]
    fn the_default_preset_is_the_shipped_settings() {
        let shipped = Config::default().animation;
        assert_eq!(which(&shipped).map(|p| p.name), Some("Default"));
    }

    #[test]
    fn each_preset_written_to_changes_reads_back_as_itself_keeping_the_frames() {
        for p in PRESETS {
            let mut written = Changes::default();
            written.set("animation.max_fps", Value::Number(60.0));
            for (path, value) in changes(&p.animation) {
                written.set(path, value);
            }
            let read = config::evaluate(
                "return {}",
                "=config.luau",
                &config::stand_in(),
                crate::profiles::DEFAULT,
                Some(&written.luau()),
            )
            .unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!(which(&read.animation).map(|q| q.name), Some(p.name));
            let mut applied = read.animation;
            apply(&mut applied, &PRESETS[0]);
            assert_eq!(applied.max_fps, 60.0, "{}", p.name);
        }
    }

    #[test]
    fn no_two_presets_are_the_same() {
        let all: Vec<_> = PRESETS.iter().map(|p| changes(&p.animation)).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
