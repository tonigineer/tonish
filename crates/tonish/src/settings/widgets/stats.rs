//! The system widget's, the GPU widget's and the disks widget's parts of
//! the System area: which figures the bar shows and how, the panel's
//! graph, and how often each reads, and for the GPU, which one.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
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

/// The widget's groups, as every widget's part has them: on the bar, its
/// part of the bar, its capsule, `$first`, then how the bar shows its
/// figures, the same for every one and so written once; then the panel's
/// `$panel`, and the readings' `$readings`. `$w` is its section, as a field
/// of the settings and as their path.
macro_rules! groups {
    ($w:ident, [$($first:expr),* $(,)?], [$($panel:expr),* $(,)?], [$($readings:expr),* $(,)?]) => {
        &[Group { title: group::ON_THE_BAR, rows: &[
            place(concat!(stringify!($w), ".~place"), stringify!($w)),
            Row {
                path: concat!(stringify!($w), ".capsule"),
                about: "",
                when: None,
                set: |c, v| c.$w.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.$w.capsule),
            },
            $($first,)*
            Row {
                path: concat!(stringify!($w), ".label"),
                about: "",
                when: None,
                set: |c, v| c.$w.label = label(v),
                label: "Label",
                control: Control::Choice(LABELS),
                get: |c| label_value(c.$w.label),
            },
            Row {
                path: concat!(stringify!($w), ".meter"),
                about: "",
                when: None,
                set: |c, v| c.$w.meter = meter(v),
                label: "Meter",
                control: Control::Choice(METERS),
                get: |c| meter_value(c.$w.meter),
            },
            Row {
                path: concat!(stringify!($w), ".meter_length"),
                about: "",
                when: Some(|c| c.$w.meter == Meter::Beside),
                set: |c, v| c.$w.meter_length = v.number(),
                label: "Meter Length",
                control: slider(12.0, 80.0, 1.0, "px"),
                get: |c| Value::Number(c.$w.meter_length),
            },
            Row {
                path: concat!(stringify!($w), ".values"),
                about: "",
                when: None,
                set: |c, v| c.$w.values = *v == Value::Bool(true),
                label: "Figures",
                control: Control::Toggle,
                get: |c| Value::Bool(c.$w.values),
            },
            Row {
                path: concat!(stringify!($w), ".alert"),
                about: "From this share, a figure shows in the alert colour.",
                when: None,
                set: |c, v| c.$w.alert = v.number(),
                label: "Alert",
                control: slider(50.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.$w.alert),
            },
            ] },
            look_group!($w),
            Group { title: group::PANEL, rows: &[$($panel,)*] },
            Group { title: group::READINGS, rows: &[$($readings,)*] },
        ]
    };
}

pub(in crate::settings) const SYSTEM: &[Group] = groups!(
    system,
    [
        Row {
            path: "system.cpu",
            about: "",
            when: None,
            set: |c, v| c.system.cpu = *v == Value::Bool(true),
            label: "CPU",
            control: Control::Toggle,
            get: |c| Value::Bool(c.system.cpu),
        },
        Row {
            path: "system.memory",
            about: "",
            when: None,
            set: |c, v| c.system.memory = *v == Value::Bool(true),
            label: "Memory",
            control: Control::Toggle,
            get: |c| Value::Bool(c.system.memory),
        },
    ],
    [Row {
        path: "system.duration",
        about: "",
        when: None,
        set: |c, v| c.system.duration = v.number(),
        label: "Graph Span",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.system.duration),
    },],
    [Row {
        path: "system.sample",
        about: "",
        when: None,
        set: |c, v| c.system.sample = v.number(),
        label: "Read Every",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.system.sample),
    },]
);

pub(in crate::settings) const GPU: &[Group] = groups!(
    gpu,
    [
        Row {
            path: "gpu.usage",
            about: "",
            when: None,
            set: |c, v| c.gpu.usage = *v == Value::Bool(true),
            label: "Use",
            control: Control::Toggle,
            get: |c| Value::Bool(c.gpu.usage),
        },
        Row {
            path: "gpu.memory",
            about: "",
            when: None,
            set: |c, v| c.gpu.memory = *v == Value::Bool(true),
            label: "Memory",
            control: Control::Toggle,
            get: |c| Value::Bool(c.gpu.memory),
        },
    ],
    [Row {
        path: "gpu.duration",
        about: "",
        when: None,
        set: |c, v| c.gpu.duration = v.number(),
        label: "Graph Span",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.gpu.duration),
    },],
    [
        Row {
            path: "gpu.sample",
            about: "",
            when: None,
            set: |c, v| c.gpu.sample = v.number(),
            label: "Read Every",
            control: slider(0.5, 5.0, 0.5, "s"),
            get: |c| Value::Number(c.gpu.sample),
        },
        Row {
            path: "gpu.device",
            about: "By its place among the GPUs, 0 for the first.",
            when: None,
            set: |c, v| c.gpu.device = v.number(),
            label: "Device",
            control: slider(0.0, 7.0, 1.0, ""),
            get: |c| Value::Number(c.gpu.device),
        },
    ]
);

pub(in crate::settings) const DISKS: &[Group] = groups!(
    disks,
    [
        Row {
            path: "disks.space",
            about: "",
            when: None,
            set: |c, v| c.disks.space = *v == Value::Bool(true),
            label: "Space",
            control: Control::Toggle,
            get: |c| Value::Bool(c.disks.space),
        },
        Row {
            path: "disks.activity",
            about: "",
            when: None,
            set: |c, v| c.disks.activity = *v == Value::Bool(true),
            label: "Activity",
            control: Control::Toggle,
            get: |c| Value::Bool(c.disks.activity),
        },
    ],
    [Row {
        path: "disks.duration",
        about: "",
        when: None,
        set: |c, v| c.disks.duration = v.number(),
        label: "Graph Span",
        control: slider(20.0, 3600.0, 10.0, "s"),
        get: |c| Value::Number(c.disks.duration),
    },],
    [Row {
        path: "disks.sample",
        about: "",
        when: None,
        set: |c, v| c.disks.sample = v.number(),
        label: "Read Every",
        control: slider(0.5, 5.0, 0.5, "s"),
        get: |c| Value::Number(c.disks.sample),
    },]
);
