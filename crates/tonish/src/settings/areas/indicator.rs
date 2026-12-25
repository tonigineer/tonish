//! The Level Indicator area, which is no widget's: the box of levels that
//! comes out of the right edge as the volume or the brightness changes,
//! and the line it becomes over a fullscreen window.

use super::*;
use crate::config::{IndicatorPlace, LineEdge, SoundFullscreen, SoundLine};
use crate::icons::symbols::Symbol;

const PLACES: &[(&str, &str)] = &[("Top", "top"), ("Middle", "middle"), ("Bottom", "bottom")];

const FULLSCREEN: &[(&str, &str)] = &[
    ("Line", "line"),
    ("Indicator", "indicator"),
    ("Nothing", "nothing"),
];

const LINES: &[(&str, &str)] = &[("Glow", "glow"), ("Segments", "segments"), ("Sink", "sink")];

const EDGES: &[(&str, &str)] = &[("Bottom", "bottom"), ("Top", "top")];

/// Whether the line's rows apply: with the indicator on, and the line what
/// a fullscreen window shows.
fn line_shows(c: &Config) -> bool {
    c.sound.indicator && c.sound.fullscreen == SoundFullscreen::Line
}

pub(in crate::settings) const AREA: Area = Area {
    name: "Level Indicator",
    section: Section::Shell,
    symbol: Symbol::Gauge,
    parts: &[
        Part {
            name: "Indicator",
            widget: None,
            groups: &[
                Group {
                    title: "Preview",
                    rows: &[preview(
                        "sound.~indicator_preview",
                        Preview::Indicator,
                        |c| c.sound.indicator,
                    )],
                },
                Group {
                    title: "Behaviour",
                    rows: &[
                        // Shown whether it is on or not, so that the part
                        // always has a row and its tab never glides to
                        // nothing.
                        Row {
                            path: "sound.indicator",
                            about: "Shows the levels at the right edge when one changes.",
                            when: None,
                            set: |c, v| c.sound.indicator = *v == Value::Bool(true),
                            label: "Indicator",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.sound.indicator),
                        },
                        Row {
                            path: "sound.edge",
                            about: "Resting the pointer on the right edge brings it out.",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| c.sound.edge = *v == Value::Bool(true),
                            label: "Right Edge",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.sound.edge),
                        },
                        Row {
                            path: "sound.edge_delay",
                            about: "How long the pointer rests on the edge first.",
                            when: Some(|c| c.sound.indicator && c.sound.edge),
                            set: |c, v| c.sound.edge_delay = v.number(),
                            label: "Edge Delay",
                            control: slider(0.05, 2.0, 0.05, "s"),
                            get: |c| Value::Number(c.sound.edge_delay),
                        },
                        Row {
                            path: "sound.indicator_duration",
                            about: "Its line over a fullscreen window stays as long.",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| c.sound.indicator_duration = v.number(),
                            label: "Stays Out",
                            control: slider(0.5, 5.0, 0.1, "s"),
                            get: |c| Value::Number(c.sound.indicator_duration),
                        },
                        Row {
                            path: "sound.level_stiffness",
                            about: "And its line's.",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| c.sound.level_stiffness = v.number(),
                            label: "Level Speed",
                            control: slider(100.0, 800.0, 10.0, ""),
                            get: |c| Value::Number(c.sound.level_stiffness),
                        },
                    ],
                },
                Group {
                    title: "Shows",
                    rows: &[
                        Row {
                            path: "sound.indicator_output",
                            about: "The output's volume.",
                            when: None,
                            set: |c, v| c.sound.indicator_output = *v == Value::Bool(true),
                            label: "Output",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.sound.indicator_output),
                        },
                        Row {
                            path: "sound.indicator_input",
                            about: "The input's volume.",
                            when: None,
                            set: |c, v| c.sound.indicator_input = *v == Value::Bool(true),
                            label: "Input",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.sound.indicator_input),
                        },
                        Row {
                            path: "sound.indicator_brightness",
                            about: "The monitor's, where tonish can set it.",
                            when: None,
                            set: |c, v| c.sound.indicator_brightness = *v == Value::Bool(true),
                            label: "Brightness",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.sound.indicator_brightness),
                        },
                    ],
                },
                Group {
                    title: "Look",
                    rows: &[
                        Row {
                            path: "sound.indicator_place",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| {
                                c.sound.indicator_place = match v.text() {
                                    "top" => IndicatorPlace::Top,
                                    "bottom" => IndicatorPlace::Bottom,
                                    _ => IndicatorPlace::Middle,
                                }
                            },
                            label: "Place",
                            control: Control::Choice(PLACES),
                            get: |c| {
                                Value::Text(
                                    match c.sound.indicator_place {
                                        IndicatorPlace::Top => "top",
                                        IndicatorPlace::Middle => "middle",
                                        IndicatorPlace::Bottom => "bottom",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "sound.indicator_scale",
                            about: "Of all of it, its padding too.",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| c.sound.indicator_scale = v.number(),
                            label: "Scale",
                            control: slider(0.6, 2.0, 0.05, "×"),
                            get: |c| Value::Number(c.sound.indicator_scale),
                        },
                        Row {
                            path: "sound.indicator_padding",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| c.sound.indicator_padding = v.number(),
                            label: "Padding",
                            control: slider(0.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.sound.indicator_padding),
                        },
                    ],
                },
                Group {
                    title: "Colours",
                    rows: &[
                        Row {
                            path: "sound.output_color",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| {
                                c.sound.output_color =
                                    config::parse_paint(v.text()).unwrap_or(c.sound.output_color)
                            },
                            label: "Output",
                            control: Control::Paint("accent"),
                            get: |c| Value::Text(config::paint_text(c.sound.output_color)),
                        },
                        Row {
                            path: "sound.input_color",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| {
                                c.sound.input_color =
                                    config::parse_paint(v.text()).unwrap_or(c.sound.input_color)
                            },
                            label: "Input",
                            control: Control::Paint("second"),
                            get: |c| Value::Text(config::paint_text(c.sound.input_color)),
                        },
                        Row {
                            path: "sound.brightness_color",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| {
                                c.sound.brightness_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.brightness_color)
                            },
                            label: "Brightness",
                            control: Control::Paint("good"),
                            get: |c| Value::Text(config::paint_text(c.sound.brightness_color)),
                        },
                        Row {
                            path: "sound.amplified_color",
                            about: "",
                            when: Some(|c| c.sound.indicator),
                            set: |c, v| {
                                c.sound.amplified_color =
                                    config::parse_paint(v.text()).unwrap_or(c.sound.amplified_color)
                            },
                            label: "Past 100 %",
                            control: Control::Paint("alert"),
                            get: |c| Value::Text(config::paint_text(c.sound.amplified_color)),
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Fullscreen Line",
            widget: None,
            groups: &[
                Group {
                    title: "Shows",
                    rows: &[
                        // Shown whether the indicator is on or not, so that
                        // the part always has a row and its tab never
                        // glides to nothing.
                        Row {
                            path: "sound.fullscreen",
                            about: "What a change shows over a fullscreen window, with the indicator on. Only on Hyprland.",
                            when: None,
                            set: |c, v| {
                                c.sound.fullscreen = match v.text() {
                                    "indicator" => SoundFullscreen::Indicator,
                                    "nothing" => SoundFullscreen::Nothing,
                                    _ => SoundFullscreen::Line,
                                }
                            },
                            label: "Shows",
                            control: Control::Choice(FULLSCREEN),
                            get: |c| {
                                Value::Text(
                                    match c.sound.fullscreen {
                                        SoundFullscreen::Line => "line",
                                        SoundFullscreen::Indicator => "indicator",
                                        SoundFullscreen::Nothing => "nothing",
                                    }
                                    .into(),
                                )
                            },
                        },
                    ],
                },
                Group {
                    title: "Look",
                    rows: &[
                        Row {
                            path: "sound.line",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line = match v.text() {
                                    "segments" => SoundLine::Segments,
                                    "sink" => SoundLine::Sink,
                                    _ => SoundLine::Glow,
                                }
                            },
                            label: "Look",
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
                            path: "sound.line_thickness",
                            about: "Glow's halo and the mark at 100 % keep their sizes.",
                            when: Some(line_shows),
                            set: |c, v| c.sound.line_thickness = v.number(),
                            label: "Thickness",
                            control: slider(0.5, 3.0, 0.05, "×"),
                            get: |c| Value::Number(c.sound.line_thickness),
                        },
                        Row {
                            path: "sound.line_edge",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_edge = match v.text() {
                                    "top" => LineEdge::Top,
                                    _ => LineEdge::Bottom,
                                }
                            },
                            label: "Edge",
                            control: Control::Choice(EDGES),
                            get: |c| {
                                Value::Text(
                                    match c.sound.line_edge {
                                        LineEdge::Bottom => "bottom",
                                        LineEdge::Top => "top",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "sound.line_length",
                            about: "Of the monitor's width, in its middle.",
                            when: Some(line_shows),
                            set: |c, v| c.sound.line_length = v.number(),
                            label: "Length",
                            control: slider(20.0, 100.0, 5.0, "%"),
                            get: |c| Value::Number(c.sound.line_length),
                        },
                        Row {
                            path: "sound.line_track_opacity",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| c.sound.line_track_opacity = v.number(),
                            label: "Track Strength",
                            control: slider(0.0, 100.0, 5.0, "%"),
                            get: |c| Value::Number(c.sound.line_track_opacity),
                        },
                    ],
                },
                Group {
                    title: "Colours",
                    rows: &[
                        Row {
                            path: "sound.line_output_color",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_output_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.line_output_color)
                            },
                            label: "Output",
                            control: Control::Paint("accent"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_output_color)),
                        },
                        Row {
                            path: "sound.line_input_color",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_input_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.line_input_color)
                            },
                            label: "Input",
                            control: Control::Paint("second"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_input_color)),
                        },
                        Row {
                            path: "sound.line_brightness_color",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_brightness_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.line_brightness_color)
                            },
                            label: "Brightness",
                            control: Control::Paint("good"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_brightness_color)),
                        },
                        Row {
                            path: "sound.line_amplified_color",
                            about: "",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_amplified_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.line_amplified_color)
                            },
                            label: "Past 100 %",
                            control: Control::Paint("alert"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_amplified_color)),
                        },
                        Row {
                            path: "sound.line_track_color",
                            about: "Behind the level.",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_track_color = config::parse_paint(v.text())
                                    .unwrap_or(c.sound.line_track_color)
                            },
                            label: "Track",
                            control: Control::Paint("surface"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_track_color)),
                        },
                        Row {
                            path: "sound.line_mark_color",
                            about: "Shows where Loudest is above 100 %.",
                            when: Some(line_shows),
                            set: |c, v| {
                                c.sound.line_mark_color =
                                    config::parse_paint(v.text()).unwrap_or(c.sound.line_mark_color)
                            },
                            label: "Mark at 100 %",
                            control: Control::Paint("#ffffff"),
                            get: |c| Value::Text(config::paint_text(c.sound.line_mark_color)),
                        },
                    ],
                },
                Group {
                    title: "Preview",
                    rows: &[preview("sound.~line_preview", Preview::Line, line_shows)],
                },
            ],
        },
    ],
};
