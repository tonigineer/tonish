//! The system widget's, the GPU widget's and the disks widget's settings,
//! which a click on one on the Bar page shows: which figures the bar shows
//! and how, the panel's graph, and for the GPU, which one.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;
use crate::config::{Label, Meter};

const LABELS: &[(&str, &str)] = &[("Icon", "icon"), ("Text", "text"), ("None", "none")];
const METERS: &[(&str, &str)] = &[
    ("Beside", "beside"),
    ("Under", "under"),
    ("Upright", "upright"),
    ("None", "none"),
];

fn label(v: &Value) -> Label {
    match v.text() {
        "text" => Label::Text,
        "none" => Label::None,
        _ => Label::Icon,
    }
}

fn label_value(l: Label) -> Value {
    Value::Text(
        match l {
            Label::Icon => "icon",
            Label::Text => "text",
            Label::None => "none",
        }
        .into(),
    )
}

fn meter(v: &Value) -> Meter {
    match v.text() {
        "under" => Meter::Under,
        "upright" => Meter::Upright,
        "none" => Meter::None,
        _ => Meter::Beside,
    }
}

fn meter_value(m: Meter) -> Value {
    Value::Text(
        match m {
            Meter::Beside => "beside",
            Meter::Under => "under",
            Meter::Upright => "upright",
            Meter::None => "none",
        }
        .into(),
    )
}

/// The widget's rows, in the sections every widget's page has: on the bar,
/// its capsule, `$first`, then how the bar shows its figures, the same for
/// every one and so written once; then the panel's `$panel`, and the
/// readings' `$readings`. `$w` is its section, as a field of the settings
/// and as their path.
macro_rules! rows {
    ($w:ident, [$($first:expr),* $(,)?], [$($panel:expr),* $(,)?], [$($readings:expr),* $(,)?]) => {
        &[
            rule(concat!(stringify!($w), ".~bar"), "Bar"),
            Row {
                path: concat!(stringify!($w), ".capsule"),
                about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
                set: |c, v| c.$w.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.$w.capsule),
            },
            $($first,)*
            Row {
                path: concat!(stringify!($w), ".label"),
                about: "What names each figure on the bar: a small picture of what it measures, its name in short, or nothing.",
                set: |c, v| c.$w.label = label(v),
                label: "Label",
                control: Control::Choice(LABELS),
                get: |c| label_value(c.$w.label),
            },
            Row {
                path: concat!(stringify!($w), ".meter"),
                about: "Where each figure's meter is: beside its label, under its number, upright after it, or nowhere. The Meters settings on the Bar page's Appearance say how it looks.",
                set: |c, v| c.$w.meter = meter(v),
                label: "Meter",
                control: Control::Choice(METERS),
                get: |c| meter_value(c.$w.meter),
            },
            Row {
                path: concat!(stringify!($w), ".meter_length"),
                about: "How long a meter beside its label is, at the shipped text size; it grows with the text.",
                set: |c, v| c.$w.meter_length = v.number(),
                label: "Meter Length",
                control: slider(12.0, 80.0, 1.0, "px"),
                get: |c| Value::Number(c.$w.meter_length),
            },
            Row {
                path: concat!(stringify!($w), ".values"),
                about: "Whether the bar shows each figure's number, as 42%.",
                set: |c, v| c.$w.values = *v == Value::Bool(true),
                label: "Values",
                control: Control::Toggle,
                get: |c| Value::Bool(c.$w.values),
            },
            Row {
                path: concat!(stringify!($w), ".alert"),
                about: "From what share a figure's picture, meter and number show in the scheme's alert colour, on the bar and on the panel.",
                set: |c, v| c.$w.alert = v.number(),
                label: "Alert",
                control: slider(50.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.$w.alert),
            },
            rule(concat!(stringify!($w), ".~panel"), "Panel"),
            $($panel,)*
            rule(concat!(stringify!($w), ".~readings"), "Readings"),
            $($readings,)*
        ]
    };
}

pub(in crate::settings) const SYSTEM: &[Row] = rows!(
    system,
    [
        Row {
            path: "system.cpu",
            about: "Whether the bar shows how much of the CPU is in use, all its cores together.",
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
    ],
    [Row {
        path: "system.duration",
        about: "How many seconds the panel's graph spans as it opens, from 20 seconds to an hour; Shift and the wheel over it zoom it from there. Where there are more readings than the graph has room for, a column shows the highest of several.",
        set: |c, v| c.system.duration = v.number(),
        label: "Duration",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.system.duration),
    },],
    [Row {
        path: "system.sample",
        about: "How many seconds pass between two readings. The figures change as often, and the graphs show as many readings as fit in their duration.",
        set: |c, v| c.system.sample = v.number(),
        label: "Reading",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.system.sample),
    },]
);

pub(in crate::settings) const GPU: &[Row] = rows!(
    gpu,
    [
        Row {
            path: "gpu.usage",
            about: "Whether the bar shows how busy the GPU was over the last reading.",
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
    ],
    [Row {
        path: "gpu.duration",
        about: "How many seconds the panel's graph spans as it opens, from 20 seconds to an hour; Shift and the wheel over it zoom it from there. Where there are more readings than the graph has room for, a column shows the highest of several.",
        set: |c, v| c.gpu.duration = v.number(),
        label: "Duration",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.gpu.duration),
    },],
    [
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
    ]
);

pub(in crate::settings) const DISKS: &[Row] = rows!(
    disks,
    [
        Row {
            path: "disks.space",
            about: "Whether the bar shows how full the fullest filesystem on a drive is: its space used, of used and available, as df counts it.",
            set: |c, v| c.disks.space = *v == Value::Bool(true),
            label: "Space",
            control: Control::Toggle,
            get: |c| Value::Bool(c.disks.space),
        },
        Row {
            path: "disks.activity",
            about: "Whether the bar shows how busy the busiest drive was over the last reading.",
            set: |c, v| c.disks.activity = *v == Value::Bool(true),
            label: "Activity",
            control: Control::Toggle,
            get: |c| Value::Bool(c.disks.activity),
        },
    ],
    [Row {
        path: "disks.duration",
        about: "How many seconds the panel's graph of the drives' reads and writes spans as it opens, from 20 seconds to an hour; Shift and the wheel over it zoom it from there. Where there are more readings than the graph has room for, a column shows the highest of several.",
        set: |c, v| c.disks.duration = v.number(),
        label: "Duration",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.disks.duration),
    },],
    [Row {
        path: "disks.sample",
        about: "How many seconds pass between two readings of the disks. The temperatures are read only while the panel shows.",
        set: |c, v| c.disks.sample = v.number(),
        label: "Reading",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.disks.sample),
    },]
);
