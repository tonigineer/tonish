//! The Bar page: the bar's layout and shape, the widgets' capsules, and
//! each of the bar's parts with its widgets.

use super::*;

const ORIENTATIONS: &[(&str, &str)] = &[("Horizontal", "horizontal"), ("Vertical", "vertical")];

/// A radius's slider, in whole pixels.
const SLIDER_PX: Slider = Slider {
    min: 0.0,
    max: 40.0,
    step: 1.0,
    unit: "px",
    zero: None,
    fills: false,
    corners: None,
};

/// The widgets there are that no part of the bar holds.
fn unused(c: &Config) -> Vec<String> {
    let on = c.widgets.parts();
    (crate::widgets::KINDS.map(|k| k.name).into_iter())
        .filter(|w| !on.iter().any(|part| part.iter().any(|n| n == w)))
        .map(String::from)
        .collect()
}

const APPEARANCE: Tab = Tab {
    name: "Appearance",
    codes: &[],
    groups: &[
        Group {
            title: "Layout",
            rows: &[
                Row {
                    path: "bar.orientation",
                    about: "Horizontal puts the bar along the top of every monitor, vertical down its left side. Panels open out of the bar's far side, and windows keep clear of it.",
                    set: |c, v| {
                        c.bar.orientation = if v.text() == "vertical" {
                            Orientation::Vertical
                        } else {
                            Orientation::Horizontal
                        }
                    },
                    label: "Orientation",
                    control: Control::Choice(ORIENTATIONS),
                    get: |c| {
                        Value::Text(
                            match c.bar.orientation {
                                Orientation::Horizontal => "horizontal",
                                Orientation::Vertical => "vertical",
                            }
                            .into(),
                        )
                    },
                },
                Row {
                    path: "bar.thickness",
                    about: "How deep the bar is from its edge, in pixels. Windows keep clear of it and of its gap, and the logo and the clock sit in its middle.",
                    set: |c, v| c.bar.thickness = v.number(),
                    label: "Thickness",
                    control: slider(10.0, 40.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.thickness),
                },
                Row {
                    path: "bar.length",
                    about: "How long the bar is along its edge. Full spans the monitor; a shorter bar sits in the middle of its edge, and is never shorter than a twentieth of the monitor. A panel longer than the bar hangs from its middle, and the bar stretches to it while it is open.",
                    set: |c, v| c.bar.length = v.number(),
                    label: "Length",
                    control: Control::Slider(Slider {
                        min: 0.0,
                        max: 0.0,
                        step: 10.0,
                        unit: "px",
                        zero: Some("Full"),
                        fills: true,
                        corners: None,
                    }),
                    get: |c| Value::Number(c.bar.length),
                },
                Row {
                    path: "bar.gap",
                    about: "How far the bar keeps from its edge, in pixels. With a gap, the bar floats inside the frame, if there is one, rounded at all four corners, and its inverse radius does nothing.",
                    set: |c, v| c.bar.gap = v.number(),
                    label: "Gap",
                    control: slider(0.0, 32.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.gap),
                },
            ],
        },
        Group {
            title: "Shape",
            rows: &[
                Row {
                    path: "bar.radius",
                    about: "How round the bar's corners are, up to half its thickness, and which of them: a click on a corner of the small bar before the slider rounds it or squares it, and the slider sets the radius of the round ones. In config.luau each corner can have a radius of its own.",
                    set: |c, v| c.bar.radius = round_corners(c.bar.radius, v.number()),
                    label: "Corners",
                    control: Control::Slider(Slider {
                        corners: Some(Corners {
                            paths: [
                                "bar.radius.top_left",
                                "bar.radius.top_right",
                                "bar.radius.bottom_right",
                                "bar.radius.bottom_left",
                            ],
                            get: |c| c.bar.radius,
                        }),
                        ..SLIDER_PX
                    }),
                    get: |c| Value::Number(largest(c.bar.radius)),
                },
                Row {
                    path: "bar.inverse_radius",
                    about: "For a bar shorter than the monitor and without a gap: the radius of the concave curves where its ends flow out into its edge, or into the frame, so that the bar reads as part of what it hangs from. 0 rounds those corners like the others.",
                    set: |c, v| c.bar.inverse_radius = v.number(),
                    label: "Inverse Radius",
                    control: slider(0.0, 40.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.inverse_radius),
                },
            ],
        },
        Group {
            title: "Capsules",
            rows: &[
                Row {
                    path: "widgets.capsule.show",
                    about: "A rounded box round every widget on the bar, with a line round it. A widget's own Capsule setting gives one to it alone.",
                    set: |c, v| c.widgets.capsule.show = *v == Value::Bool(true),
                    label: "Capsules",
                    control: Control::Toggle,
                    get: |c| Value::Bool(c.widgets.capsule.show),
                },
                Row {
                    path: "widgets.capsule.border",
                    about: "How wide the line round each capsule is, in pixels. 0 leaves it out.",
                    set: |c, v| c.widgets.capsule.border = v.number(),
                    label: "Border",
                    control: slider(0.0, 4.0, 0.5, "px"),
                    get: |c| Value::Number(c.widgets.capsule.border),
                },
                Row {
                    path: "widgets.capsule.radius",
                    about: "How round a capsule's corners are, in pixels: as round as it is high at most.",
                    set: |c, v| c.widgets.capsule.radius = v.number(),
                    label: "Radius",
                    control: slider(0.0, 20.0, 1.0, "px"),
                    get: |c| Value::Number(c.widgets.capsule.radius),
                },
                Row {
                    path: "widgets.capsule.padding",
                    about: "The room between a widget and its capsule on every side, in pixels, as far as the bar's thickness leaves room.",
                    set: |c, v| c.widgets.capsule.padding = v.number(),
                    label: "Padding",
                    control: slider(0.0, 16.0, 1.0, "px"),
                    get: |c| Value::Number(c.widgets.capsule.padding),
                },
            ],
        },
    ],
};

pub(in crate::settings) const PAGE: Page = Page {
    name: "Bar",
    tabs: &[
        APPEARANCE,
        Tab {
            name: "Left",
            codes: &[],
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.left",
                    about: "The widgets at the bar's start, its top on a bar down a side, in order. A click on one shows its settings below it; filling the monitor, drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.left = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(0),
                    get: |c| Value::List(c.widgets.left.clone()),
                }],
            }],
        },
        Tab {
            name: "Center",
            codes: &[],
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.center",
                    about: "The widgets round the bar's middle, in order. A click on one shows its settings below it; filling the monitor, drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.center = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(1),
                    get: |c| Value::List(c.widgets.center.clone()),
                }],
            }],
        },
        Tab {
            name: "Right",
            codes: &[],
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.right",
                    about: "The widgets toward the bar's end, its bottom on a bar down a side, in order. A click on one shows its settings below it; filling the monitor, drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.right = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(2),
                    get: |c| Value::List(c.widgets.right.clone()),
                }],
            }],
        },
        Tab {
            name: "Unused",
            codes: &[],
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets",
                    about: "The widgets on no part of the bar. Filling the monitor, drag one into a part to put it on the bar, or one from a part here to take it off.",
                    set: |_, _| {},
                    label: "",
                    control: Control::Widgets(3),
                    get: |c| Value::List(unused(c)),
                }],
            }],
        },
    ],
};

/// The page as a panel: the widgets are placed and set filling the
/// monitor, which a press on their section's tab or heading turns to.
pub(in crate::settings) const PANEL: Page = Page {
    name: "Bar",
    tabs: &[
        APPEARANCE,
        Tab {
            name: "Widgets",
            codes: &[],
            groups: &[],
        },
    ],
};

/// The page as it is filling the monitor: the bar's three parts side by
/// side as one bar, with the widgets on none in a tray above it, where a
/// widget is dragged from part to part, and the settings of the one
/// clicked below them.
pub(in crate::settings) const FULL: Page = Page {
    name: "Bar",
    tabs: &[
        APPEARANCE,
        Tab {
            name: "Widgets",
            codes: &[],
            groups: &[Group {
                title: "On the bar",
                rows: &[Row {
                    path: "widgets",
                    about: "Drag a widget along the bar, from one part to another, or up into the tray beside this to take it off; one from the tray onto the bar puts it on. A click on one shows its settings below.",
                    set: |_, _| {},
                    label: "",
                    control: Control::Strip,
                    get: |c| Value::List(unused(c)),
                }],
            }],
        },
    ],
};
