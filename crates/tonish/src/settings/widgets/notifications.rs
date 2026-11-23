//! The notifications' settings, which a click on the bell on the Bar page
//! shows: how it shows on the bar, then how the notifications come out.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("notifications.~bar", "Bar"),
    Row {
        path: "notifications.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.notifications.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.notifications.capsule),
    },
    rule("notifications.~notifications", "Notifications"),
    Row {
        path: "notifications.serve",
        about: "tonish shows the notifications apps send, under the bell, or from the bar's middle where no bar holds it. While another program, such as mako or swaync, shows them, tonish waits for it to stop. Off, tonish leaves them to other programs.",
        set: |c, v| c.notifications.serve = *v == Value::Bool(true),
        label: "Show Notifications",
        control: Control::Toggle,
        get: |c| Value::Bool(c.notifications.serve),
    },
    Row {
        path: "notifications.timeout",
        about: "How long a notification shows where its app leaves that to tonish. A critical one stays until you close it, and the pointer on them holds them all.",
        set: |c, v| c.notifications.timeout = v.number(),
        label: "Shows For",
        control: slider(1000.0, 30000.0, 500.0, "ms"),
        get: |c| Value::Number(c.notifications.timeout),
    },
    Row {
        path: "notifications.shown",
        about: "How many show at once. Past them, \"+N more\" under them opens the bell's panel.",
        set: |c, v| c.notifications.shown = v.number(),
        label: "At Once",
        control: slider(1.0, 5.0, 1.0, ""),
        get: |c| Value::Number(c.notifications.shown),
    },
    Row {
        path: "notifications.history",
        about: "How many the bell's panel keeps, the newest. tonish keeps them in memory alone, and they go when it ends.",
        set: |c, v| c.notifications.history = v.number(),
        label: "Kept",
        control: slider(0.0, 200.0, 5.0, ""),
        get: |c| Value::Number(c.notifications.history),
    },
];
