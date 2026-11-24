//! The sound's settings, which a click on it on the Bar page shows: how it
//! shows on the bar, then what its panel holds.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;
use crate::config::{self, SoundLine};

const LINES: &[(&str, &str)] = &[("Glow", "glow"), ("Segments", "segments"), ("Sink", "sink")];

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("sound.~bar", "Bar"),
    Row {
        path: "sound.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.sound.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.capsule),
    },
    Row {
        path: "sound.percent",
        about: "The volume as a figure after the speaker on the bar. Without it, the speaker alone shows, with fewer waves the quieter it is.",
        set: |c, v| c.sound.percent = *v == Value::Bool(true),
        label: "Volume Figure",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.percent),
    },
    rule("sound.~panel", "Panel"),
    Row {
        path: "sound.apps",
        about: "Each playing app's volume on the panel, with its icon, which a click mutes.",
        set: |c, v| c.sound.apps = *v == Value::Bool(true),
        label: "Apps",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.apps),
    },
    Row {
        path: "sound.input",
        about: "The input's volume on the panel, and the inputs to choose from, such as a headset's microphone.",
        set: |c, v| c.sound.input = *v == Value::Bool(true),
        label: "Input",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.input),
    },
    rule("sound.~indicator", "Indicator"),
    Row {
        path: "sound.indicator",
        about: "When the volume or the mute of the output or the input changes, from the keys, the wheel or another app, both levels come out of the focused monitor's right edge for a moment. Over a fullscreen window, on Hyprland, a line along the bottom edge shows the level that changed.",
        set: |c, v| c.sound.indicator = *v == Value::Bool(true),
        label: "Indicator",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.indicator),
    },
    Row {
        path: "sound.edge",
        about: "Resting the pointer on the monitor's right edge brings the indicator out, for as long as the pointer stays on it, with the wheel and a click on its icons to turn and mute the levels. Only with the Indicator on.",
        set: |c, v| c.sound.edge = *v == Value::Bool(true),
        label: "Right Edge",
        control: Control::Toggle,
        get: |c| Value::Bool(c.sound.edge),
    },
    Row {
        path: "sound.indicator_padding",
        about: "The room round the indicator's levels, and between the two. The indicator is as deep as its levels and this room need, from the next time it comes out.",
        set: |c, v| c.sound.indicator_padding = v.number(),
        label: "Padding",
        control: slider(0.0, 24.0, 1.0, "px"),
        get: |c| Value::Number(c.sound.indicator_padding),
    },
    Row {
        path: "sound.line",
        about: "How the line along the bottom edge looks, which shows the level that changed over a fullscreen window: Glow, thin under a soft halo of its colour that flares while the level moves; Segments, one for each wheel's step, lit from the left as it comes; or Sink, thick, sliding up out of the edge and sinking to half its height when muted. From the next time it comes out.",
        set: |c, v| {
            c.sound.line = match v.text() {
                "segments" => SoundLine::Segments,
                "sink" => SoundLine::Sink,
                _ => SoundLine::Glow,
            }
        },
        label: "Line",
        control: Control::Choice(LINES),
        get: |c| {
            Value::Text(
                match c.sound.line {
                    SoundLine::Glow => "glow",
                    SoundLine::Segments => "segments",
                    SoundLine::Sink => "sink",
                }
                .into(),
            )
        },
    },
    Row {
        path: "sound.level_stiffness",
        about: "How fast the indicator's levels move to a change, faster to the right, from the level before it, whether it comes from a key, the wheel or another app. A key held down moves them in one motion, and at any speed they never overshoot the level.",
        set: |c, v| c.sound.level_stiffness = v.number(),
        label: "Level Speed",
        control: slider(100.0, 800.0, 10.0, ""),
        get: |c| Value::Number(c.sound.level_stiffness),
    },
    Row {
        path: "sound.amplified_color",
        about: "The colour of a level past 100 %, on the indicator's meters and on its line, where the sound server amplifies what plays and may distort it: the scheme's alert colour first, which a click goes back to, then a button that opens colours to pick its own from.",
        set: |c, v| {
            c.sound.amplified_color =
                config::parse_paint(v.text()).unwrap_or(c.sound.amplified_color)
        },
        label: "Past 100 %",
        control: Control::Paint("alert"),
        get: |c| Value::Text(config::paint_text(c.sound.amplified_color)),
    },
    rule("sound.~clicks", "Clicks and Wheel"),
    Row {
        path: "sound.step",
        about: "How far a notch of the wheel over the speaker on the bar turns the volume.",
        set: |c, v| c.sound.step = v.number(),
        label: "Wheel Step",
        control: slider(1.0, 25.0, 1.0, "%"),
        get: |c| Value::Number(c.sound.step),
    },
    Row {
        path: "sound.most",
        about: "The most the sliders and the wheel turn a volume to. Past 100 %, the sound server amplifies what plays, for a quiet device, and may distort it.",
        set: |c, v| c.sound.most = v.number(),
        label: "Loudest",
        control: slider(100.0, 150.0, 5.0, "%"),
        get: |c| Value::Number(c.sound.most),
    },
];
