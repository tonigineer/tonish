//! The sound's settings, which a click on it on the Bar page shows: how it
//! shows on the bar, then what its panel holds.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;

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
