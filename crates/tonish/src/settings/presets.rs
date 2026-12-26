//! Presets for the animation settings, each a way for every motion to feel,
//! which the window sets all at once. A preset writes each of its values to
//! `changes.luau`, rather than being a setting of its own that the springs
//! fall back to: `config.luau` sets every spring, as the shipped file does,
//! and would hide it. The liquid and the panel it pulls at have presets of
//! their own as well, each of which leaves what the other sets alone, so
//! that any panel goes with any liquid.

use crate::changes::Value;
use crate::config::{Animation, Attaching, Detaching, Liquid, Motion, PanelShape, Ripples, Wobble};

/// A preset's `max_fps` is never used: how many frames a monitor can take is
/// not a matter of feel, so a preset leaves the user's as it is. Nor is its
/// panel's shape, which goes with any of them.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub animation: Animation,
}

/// Presets a row of buttons picks from, and the settings they set.
#[derive(Clone, Copy, Debug)]
pub struct Presets {
    pub all: &'static [Preset],
    /// Whether the animation shows every one at once, side by side, rather
    /// than the one under the pointer beside the settings as they are.
    pub at_once: bool,
    changes: fn(&Animation) -> Vec<(&'static str, Value)>,
    put: fn(&mut Animation, &Animation),
}

pub(super) const MOTIONS: Presets = Presets {
    all: PRESETS,
    at_once: true,
    changes,
    put: |a, p| {
        let shape = a.wobble.shape;
        *a = Animation {
            max_fps: a.max_fps,
            ..*p
        };
        a.wobble.shape = shape;
    },
};

pub(super) const LIQUIDS: Presets = Presets {
    all: LIQUID_PRESETS,
    at_once: false,
    changes: |a| {
        (changes(a).into_iter())
            .filter(|(path, _)| OF_THE_LIQUID.contains(path))
            .collect()
    },
    put: |a, p| {
        a.liquid = p.liquid;
        a.detaching.thickness = p.detaching.thickness;
        a.detaching.kick = p.detaching.kick;
        a.ripples.height = p.ripples.height;
        a.ripples.duration = p.ripples.duration;
        a.ripples.reach = p.ripples.reach;
    },
};

pub(super) const PANELS: Presets = Presets {
    all: PANEL_PRESETS,
    at_once: false,
    changes: |a| {
        (changes(a).into_iter())
            .filter(|(path, _)| path.starts_with("animation.wobble."))
            .collect()
    },
    put: |a, p| {
        a.wobble = Wobble {
            shape: a.wobble.shape,
            ..p.wobble
        }
    },
};

/// What a liquid's preset sets: the liquid, and the bar's edge.
const OF_THE_LIQUID: &[&str] = &[
    "animation.liquid.viscosity",
    "animation.liquid.spread",
    "animation.liquid.roundness",
    "animation.detaching.thickness",
    "animation.detaching.kick",
    "animation.ripples.height",
    "animation.ripples.duration",
    "animation.ripples.reach",
];

impl Presets {
    /// What the window writes for the preset named `name`.
    pub(super) fn changes(self, name: &str) -> Vec<(&'static str, Value)> {
        (self.named(name)).map_or_else(Vec::new, |p| (self.changes)(&p.animation))
    }

    /// Every setting a preset sets, which the arrow before them drops.
    pub(super) fn paths(self) -> Vec<&'static str> {
        (self.changes)(&self.all[0].animation)
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    /// The preset `a` is, if it is one. Within a little, since a value read
    /// back from Luau went through a double on its way.
    pub(super) fn which(self, a: &Animation) -> Option<&'static Preset> {
        let near = |x: &Value, y: &Value| match (x, y) {
            (Value::Number(x), Value::Number(y)) => (x - y).abs() <= 1e-4 * x.abs().max(1.0),
            _ => x == y,
        };
        let mine = (self.changes)(a);
        self.all.iter().find(|p| {
            ((self.changes)(&p.animation).iter())
                .zip(&mine)
                .all(|((_, x), (_, y))| near(x, y))
        })
    }

    fn named(self, name: &str) -> Option<&'static Preset> {
        self.all.iter().find(|p| p.name == name)
    }

    /// `a` as the preset named `name` has it, where there is one.
    pub(super) fn apply(self, a: &mut Animation, name: &str) {
        if let Some(p) = self.named(name) {
            (self.put)(a, &p.animation);
        }
    }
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
            liquid: Liquid {
                viscosity: 0.6,
                spread: 1.0,
                roundness: 1.0,
            },
            wobble: Wobble {
                amount: 0.0,
                deform: 0.0,
                shape: PanelShape::Drop,
                stiffness: 400.0,
                damping: 0.6,
            },
            ripples: Ripples {
                height: 0.0,
                duration: 0.8,
                reach: 102.0,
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
            liquid: Liquid {
                viscosity: 1.0,
                spread: 1.0,
                roundness: 1.0,
            },
            wobble: Wobble {
                amount: 0.4,
                deform: 1.0,
                shape: PanelShape::Drop,
                stiffness: 160.0,
                damping: 0.5,
            },
            ripples: Ripples {
                height: 4.0,
                duration: 1.2,
                reach: 102.0,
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
            liquid: Liquid {
                viscosity: 1.0,
                spread: 1.0,
                roundness: 1.0,
            },
            wobble: Wobble {
                amount: 1.0,
                deform: 1.0,
                shape: PanelShape::Drop,
                stiffness: 420.0,
                damping: 0.32,
            },
            ripples: Ripples {
                height: 17.0,
                duration: 1.1,
                reach: 102.0,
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
            liquid: Liquid {
                viscosity: 1.6,
                spread: 1.3,
                roundness: 1.2,
            },
            wobble: Wobble {
                amount: 1.8,
                deform: 1.8,
                shape: PanelShape::Drop,
                stiffness: 180.0,
                damping: 0.12,
            },
            ripples: Ripples {
                height: 20.0,
                duration: 2.5,
                reach: 140.0,
                stiffness: 350.0,
                damping: 0.15,
            },
            pace: 1.0,
        },
    },
];

/// A liquid, with the springs as shipped, which its preset doesn't set.
const fn liquid(
    name: &'static str,
    liquid: Liquid,
    (thickness, kick): (f32, f32),
    (height, duration, reach): (f32, f32, f32),
) -> Preset {
    let shipped = PRESETS[2].animation;
    Preset {
        name,
        animation: Animation {
            liquid,
            detaching: Detaching {
                thickness,
                kick,
                ..shipped.detaching
            },
            ripples: Ripples {
                height,
                duration,
                reach,
                ..shipped.ripples
            },
            ..shipped
        },
    }
}

const fn flows(viscosity: f32, spread: f32, roundness: f32) -> Liquid {
    Liquid {
        viscosity,
        spread,
        roundness,
    }
}

/// From the thinnest liquid to the thickest. Default and Calm are the
/// liquids of the presets of those names, so that either can be had back
/// on its own.
const LIQUID_PRESETS: &[Preset] = &[
    liquid(
        "Water",
        flows(0.4, 1.3, 0.7),
        (0.8, 320.0),
        (12.0, 1.8, 180.0),
    ),
    liquid(
        "Mercury",
        flows(0.7, 0.5, 2.0),
        (1.4, 200.0),
        (6.0, 0.8, 60.0),
    ),
    liquid(
        "Default",
        flows(1.0, 1.0, 1.0),
        (1.0, 280.0),
        (17.0, 1.1, 102.0),
    ),
    liquid(
        "Calm",
        flows(1.0, 1.0, 1.0),
        (1.2, 120.0),
        (4.0, 1.2, 102.0),
    ),
    liquid("Oil", flows(2.0, 1.2, 1.3), (1.6, 80.0), (2.0, 1.4, 120.0)),
    liquid("Honey", flows(3.5, 1.5, 0.7), (2.2, 0.0), (0.0, 1.0, 80.0)),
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
        ("animation.liquid.viscosity", n(a.liquid.viscosity)),
        ("animation.liquid.spread", n(a.liquid.spread)),
        ("animation.liquid.roundness", n(a.liquid.roundness)),
        ("animation.wobble.amount", n(a.wobble.amount)),
        ("animation.wobble.deform", n(a.wobble.deform)),
        ("animation.wobble.stiffness", n(a.wobble.stiffness)),
        ("animation.wobble.damping", n(a.wobble.damping)),
        ("animation.ripples.height", n(a.ripples.height)),
        ("animation.ripples.duration", n(a.ripples.duration)),
        ("animation.ripples.reach", n(a.ripples.reach)),
        ("animation.ripples.stiffness", n(a.ripples.stiffness)),
        ("animation.ripples.damping", n(a.ripples.damping)),
    ]
}

/// How a panel behaves, with everything else as shipped, which its preset
/// doesn't set.
const fn panel(name: &'static str, amount: f32, deform: f32, spring: Motion) -> Preset {
    Preset {
        name,
        animation: Animation {
            wobble: Wobble {
                amount,
                deform,
                shape: PanelShape::Drop,
                stiffness: spring.stiffness,
                damping: spring.damping,
            },
            ..PRESETS[2].animation
        },
    }
}

/// From the stiffest panel to the softest. Stiff and Jelly are the panels of
/// Snappy and Jelly, and Calm and Default those of the presets of those
/// names.
const PANEL_PRESETS: &[Preset] = &[
    panel("Stiff", 0.0, 0.0, spring(400.0, 0.6)),
    panel("Putty", 0.3, 1.6, spring(100.0, 1.0)),
    panel("Calm", 0.4, 1.0, spring(160.0, 0.5)),
    panel("Default", 1.0, 1.0, spring(420.0, 0.32)),
    panel("Rubber", 1.3, 1.3, spring(600.0, 0.14)),
    panel("Jelly", 1.8, 1.8, spring(180.0, 0.12)),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Changes;
    use crate::config::{self, Config};

    #[test]
    fn the_default_preset_is_the_shipped_settings() {
        let shipped = Config::default().animation;
        for presets in [MOTIONS, LIQUIDS, PANELS] {
            assert_eq!(presets.which(&shipped).map(|p| p.name), Some("Default"));
        }
    }

    #[test]
    fn each_preset_written_to_changes_reads_back_as_itself_keeping_the_frames() {
        for presets in [MOTIONS, LIQUIDS, PANELS] {
            for p in presets.all {
                let mut written = Changes::default();
                written.set("animation.max_fps", Value::Number(60.0));
                for (path, value) in presets.changes(p.name) {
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
                assert_eq!(presets.which(&read.animation).map(|q| q.name), Some(p.name));
                let mut applied = read.animation;
                presets.apply(&mut applied, presets.all[0].name);
                assert_eq!(applied.max_fps, 60.0, "{}", p.name);
            }
        }
    }

    #[test]
    fn no_two_presets_are_the_same() {
        for presets in [MOTIONS, LIQUIDS, PANELS] {
            let all: Vec<_> = presets
                .all
                .iter()
                .map(|p| presets.changes(p.name))
                .collect();
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn no_preset_changes_the_panel_s_shape() {
        for presets in [MOTIONS, LIQUIDS, PANELS] {
            assert!(!presets.paths().contains(&"animation.wobble.shape"));
            for p in presets.all {
                let mut a = Config::default().animation;
                a.wobble.shape = PanelShape::Bell;
                presets.apply(&mut a, p.name);
                assert_eq!(a.wobble.shape, PanelShape::Bell, "{}", p.name);
                assert_eq!(presets.which(&a).map(|q| q.name), Some(p.name));
            }
        }
    }

    /// A liquid and a panel each set all of their own and nothing of the
    /// other's, so that any two go together.
    #[test]
    fn any_panel_goes_with_any_liquid() {
        let (liquid, panel) = (LIQUIDS.paths(), PANELS.paths());
        assert_eq!((liquid.len(), panel.len()), (OF_THE_LIQUID.len(), 4));
        let jelly = PRESETS[3].animation;
        for l in LIQUIDS.all {
            for p in PANELS.all {
                let mut a = jelly;
                LIQUIDS.apply(&mut a, l.name);
                PANELS.apply(&mut a, p.name);
                assert_eq!(LIQUIDS.which(&a).map(|q| q.name), Some(l.name));
                assert_eq!(PANELS.which(&a).map(|q| q.name), Some(p.name));
                for ((path, was), (_, is)) in changes(&jelly).into_iter().zip(changes(&a)) {
                    let set = liquid.contains(&path) || panel.contains(&path);
                    assert!(set || was == is, "{path}");
                }
            }
        }
    }

    /// The presets of one name have one liquid and one panel, so that the
    /// Springs part's shows as the Liquid part's too.
    #[test]
    fn a_motion_shows_as_its_liquid_and_its_panel_too() {
        let names = |motion: &str| {
            let a = MOTIONS.named(motion).unwrap().animation;
            [LIQUIDS, PANELS].map(|presets| presets.which(&a).map(|p| p.name))
        };
        assert_eq!(names("Calm"), [Some("Calm"), Some("Calm")]);
        assert_eq!(names("Default"), [Some("Default"), Some("Default")]);
        assert_eq!(names("Snappy")[1], Some("Stiff"));
        assert_eq!(names("Jelly")[1], Some("Jelly"));
    }
}
