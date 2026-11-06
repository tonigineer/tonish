//! The system widget's and the GPU widget's settings, which a click on
//! either on the Bar page shows: which figures the bar shows, and the
//! panel's graph, and for the GPU, which one.

use super::super::pages::{Control, Row, Slider};
use crate::changes::Value;

const fn slider(min: f32, max: f32, step: f32, unit: &'static str) -> Control {
    Control::Slider(Slider {
        min,
        max,
        step,
        unit,
        zero: None,
        fills: false,
        corners: None,
    })
}

pub(in crate::settings) const SYSTEM: &[Row] = &[
    Row {
        path: "system.cpu",
        about: "Whether the bar shows how much of the CPU is in use, all its cores together, as a number over a thin meter.",
        set: |c, v| c.system.cpu = *v == Value::Bool(true),
        label: "CPU",
        control: Control::Toggle,
        get: |c| Value::Bool(c.system.cpu),
    },
    Row {
        path: "system.memory",
        about: "Whether the bar shows how much of the memory is in use: what programs hold, not the cache the kernel gives back.",
        set: |c, v| c.system.memory = *v == Value::Bool(true),
        label: "Memory",
        control: Control::Toggle,
        get: |c| Value::Bool(c.system.memory),
    },
    Row {
        path: "system.graph",
        about: "How many readings the panel's graphs show, a column each.",
        set: |c, v| c.system.graph = v.number(),
        label: "Graph",
        control: slider(20.0, 300.0, 10.0, ""),
        get: |c| Value::Number(c.system.graph),
    },
    Row {
        path: "system.sample",
        about: "How many seconds pass between two readings. The figures change as often, and the graphs span as many times their readings.",
        set: |c, v| c.system.sample = v.number(),
        label: "Reading",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.system.sample),
    },
];

pub(in crate::settings) const GPU: &[Row] = &[
    Row {
        path: "gpu.usage",
        about: "Whether the bar shows how busy the GPU was over the last reading, as a number over a thin meter.",
        set: |c, v| c.gpu.usage = *v == Value::Bool(true),
        label: "Use",
        control: Control::Toggle,
        get: |c| Value::Bool(c.gpu.usage),
    },
    Row {
        path: "gpu.memory",
        about: "Whether the bar shows how much of the GPU's own memory is in use.",
        set: |c, v| c.gpu.memory = *v == Value::Bool(true),
        label: "Memory",
        control: Control::Toggle,
        get: |c| Value::Bool(c.gpu.memory),
    },
    Row {
        path: "gpu.graph",
        about: "How many readings the panel's graphs show, a column each.",
        set: |c, v| c.gpu.graph = v.number(),
        label: "Graph",
        control: slider(20.0, 300.0, 10.0, ""),
        get: |c| Value::Number(c.gpu.graph),
    },
    Row {
        path: "gpu.sample",
        about: "How many seconds pass between two readings of the GPU.",
        set: |c, v| c.gpu.sample = v.number(),
        label: "Reading",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.gpu.sample),
    },
    Row {
        path: "gpu.device",
        about: "Which GPU, by its place among them as their drivers count them, NVIDIA's first: 0 for the first.",
        set: |c, v| c.gpu.device = v.number(),
        label: "Device",
        control: slider(0.0, 7.0, 1.0, ""),
        get: |c| Value::Number(c.gpu.device),
    },
];
