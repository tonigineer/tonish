use super::presets::{self, Preset};
use crate::about;
use crate::changes::{Changes, Value};
use crate::config::{self, Config};
use crate::looks::Look;
use crate::panel::{Orientation, SHORTEST};

/// How a row sets its setting.
#[derive(Clone, Copy, Debug)]
pub(super) enum Control {
    Slider(Slider),
    Toggle,
    /// The labels, and the values they set.
    Choice(&'static [(&'static str, &'static str)]),
    /// Which look a kind of control has, picked from all of them.
    Picker(Kind),
    /// A colour from a few, each a swatch, by its name and how the settings
    /// write it.
    Colors(&'static [(&'static str, &'static str)]),
    /// Text typed into a field, which `check` says what it shows of, under
    /// the field, or what is wrong with, and a few `examples` of it, by
    /// name, for its animation.
    Text {
        examples: &'static [(&'static str, &'static str)],
        check: Check,
    },
    /// Every animation setting at once, a segment for each preset, as a
    /// choice is; none lit while the settings are none of them.
    Presets(&'static [Preset]),
    /// A font family, picked from every one fontconfig has.
    Font,
    /// The colour scheme, picked from every one there is.
    Scheme,
    /// A block of figures on how tonish runs, as they are now, which sets
    /// nothing.
    Board(Board),
    /// The widgets in part `usize` of the bar, left, center or right, each
    /// a chip that shows its settings at a click and, filling the monitor,
    /// can be dragged.
    Widgets(usize),
}

/// What a text field's text shows, or what is wrong with it.
pub(super) type Check = fn(&str) -> Result<String, String>;

impl Control {
    /// The texts a text field or the font's list is shown with in its
    /// animation, by name: a few of what it takes.
    pub(super) fn examples(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Control::Text { examples, .. } => examples,
            Control::Font => FAMILIES,
            _ => &[],
        }
    }

    /// What a choice, the colours or the presets offer, by the word or the
    /// name each shows as and the value it sets.
    pub(super) fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Control::Choice(options) | Control::Colors(options) => options.to_vec(),
            Control::Presets(presets) => presets.iter().map(|p| (p.name, p.name)).collect(),
            _ => Vec::new(),
        }
    }
}

/// The About page's blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Board {
    /// tonish's name in bold type, the version, the commit and the build.
    Build,
    /// Frames, frame time, CPU and how long tonish has run, with their
    /// last seconds as bars.
    Now,
    /// The memory in use, as a bar of its parts against the most so far.
    Memory,
}

impl Board {
    /// Its height at the panel's sizes `m`.
    pub(super) fn height(self, m: super::Metrics) -> f32 {
        let k = m.small() / 10.5;
        match self {
            Board::Build => 64.0 * k,
            Board::Now => (2.0 * 84.0 + 8.0 + 4.0) * k,
            Board::Memory => super::board::memory_height(k),
        }
    }
}

/// What a picker picks the look of: one kind of control, or the family,
/// all three at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Family,
    Slider,
    Toggle,
    Choice,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Family => "Family",
            Kind::Slider => "Slider",
            Kind::Toggle => "Toggle",
            Kind::Choice => "Choice",
        }
    }

    /// What picking `look` changes.
    pub(super) fn changes(self, look: Look) -> Vec<(&'static str, Value)> {
        let paths: &[&'static str] = match self {
            Kind::Family => &["controls.slider", "controls.toggle", "controls.choice"],
            Kind::Slider => &["controls.slider"],
            Kind::Toggle => &["controls.toggle"],
            Kind::Choice => &["controls.choice"],
        };
        (paths.iter())
            .map(|p| (*p, Value::Text(look.value().into())))
            .collect()
    }

    /// Its look now, which for the family is the one all three share.
    pub(super) fn look(self, config: &Config) -> Option<Look> {
        let k = config.controls;
        match self {
            Kind::Family => (k.slider == k.toggle && k.toggle == k.choice).then_some(k.slider),
            Kind::Slider => Some(k.slider),
            Kind::Toggle => Some(k.toggle),
            Kind::Choice => Some(k.choice),
        }
    }

    /// Its look as the settings write it, "mixed" for a family whose kinds
    /// differ.
    fn value(self, config: &Config) -> Value {
        Value::Text(self.look(config).map_or("mixed", Look::value).into())
    }

    /// For its row's animation, which shows the controls in other looks.
    fn set(self, config: &mut Config, v: &Value) {
        let Some(look) = look(v) else {
            return;
        };
        let k = &mut config.controls;
        match self {
            Kind::Family => (k.slider, k.toggle, k.choice) = (look, look, look),
            Kind::Slider => k.slider = look,
            Kind::Toggle => k.toggle = look,
            Kind::Choice => k.choice = look,
        }
    }
}

/// What a picker shows for a family whose kinds differ.
pub(super) const MIXED: &str = "Mixed";

#[derive(Clone, Copy, Debug)]
pub(super) struct Slider {
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) step: f32,
    pub(super) unit: &'static str,
    /// Shown for 0, where 0 means something of its own, as a bar's length
    /// of 0 spans the monitor.
    pub(super) zero: Option<&'static str>,
    /// From the shortest a bar gets to the monitor's length along the bar,
    /// whatever `min` and `max` say, which it then fills, as at 0, so that
    /// the slider never goes past what the monitor has, however it is
    /// turned, nor below what the layout makes of it.
    pub(super) fills: bool,
    /// For a radius, which corners it rounds, picked beside it.
    pub(super) corners: Option<Corners>,
}

impl Slider {
    /// The value at `x` along `track`, on a multiple of the step, or at an
    /// end, which need not be one, as a bar's shortest length is not.
    pub(super) fn at(&self, x: f32, (x0, x1): (f32, f32)) -> f32 {
        let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        let v = self.min + t * (self.max - self.min);
        let stepped = ((v / self.step).round() * self.step).clamp(self.min, self.max);
        [self.min, self.max].into_iter().fold(stepped, |best, end| {
            if (end - v).abs() < (best - v).abs() {
                end
            } else {
                best
            }
        })
    }

    /// What `v` from the settings comes to on the slider: a bar's length
    /// fills the monitor at 0, and is never shorter than the layout makes
    /// it.
    pub(super) fn value(&self, v: f32) -> f32 {
        match (self.fills, v) {
            (true, 0.0) => self.max,
            (true, _) => v.clamp(self.min, self.max),
            (false, _) => v,
        }
    }

    /// As the panel shows it beside the slider.
    pub(super) fn show(&self, v: f32) -> String {
        let v = self.value(v);
        if (v == 0.0 || (self.fills && v >= self.max))
            && let Some(zero) = self.zero
        {
            return zero.into();
        }
        // As many places as the step has, so that a step of 0.25 shows
        // 0.75 rather than rounding it to 0.8.
        let places = (0..3)
            .find(|&p| {
                let scaled = self.step * 10f32.powi(p);
                (scaled - scaled.round()).abs() < 1e-3
            })
            .unwrap_or(3) as usize;
        let n = format!("{v:.places$}");
        if self.unit.is_empty() {
            n
        } else {
            format!("{n} {}", self.unit)
        }
    }

    /// As it is on a monitor `screen` large, with the bar `along` it.
    pub(super) fn on(self, screen: (f32, f32), orientation: Orientation) -> Slider {
        if !self.fills {
            return self;
        }
        let along = orientation.along(screen);
        Slider {
            min: SHORTEST * along,
            max: along,
            ..self
        }
    }

    /// From 0 to 1 along it.
    pub(super) fn share(&self, v: f32) -> f32 {
        ((self.value(v) - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }
}

/// The four corners a radius slider rounds, top left first as CSS orders
/// them: their paths in the settings, which the panel sets together, and
/// their radii now. The slider's value goes to the round ones, and a corner
/// at 0 stays square.
#[derive(Clone, Copy, Debug)]
pub(super) struct Corners {
    pub(super) paths: [&'static str; 4],
    pub(super) get: fn(&Config) -> [f32; 4],
}

impl Corners {
    pub(super) fn changes(&self, radii: [f32; 4]) -> Vec<(&'static str, Value)> {
        (self.paths.iter().zip(radii))
            .map(|(path, r)| (*path, Value::Number(r)))
            .collect()
    }
}

/// `r` for the corners of `radii` that are round, or for all four where
/// none is, so that a slider moved from 0 rounds the whole bar.
pub(super) fn round_corners(radii: [f32; 4], r: f32) -> [f32; 4] {
    let any = radii.iter().any(|&q| q > 0.0);
    radii.map(|q| if !any || q > 0.0 { r } else { 0.0 })
}

/// What a square corner picked beside its slider gets while every corner
/// is square, and the slider at 0 has no radius to give it.
pub(super) const CORNER: f32 = 12.0;

/// One setting on the panel.
#[derive(Clone, Copy)]
pub(super) struct Row {
    /// In the settings, as in `changes.luau`.
    pub(super) path: &'static str,
    pub(super) label: &'static str,
    /// What it does, which the settings show beside its animation while
    /// they fill the monitor.
    pub(super) about: &'static str,
    pub(super) control: Control,
    pub(super) get: fn(&Config) -> Value,
    /// For its animation, which shows the settings with other values.
    pub(super) set: fn(&mut Config, &Value),
}

impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.path)
    }
}

impl Row {
    /// What it sets: its setting, or each setting its presets set.
    pub(super) fn paths(&self) -> Vec<&'static str> {
        match self.control {
            Control::Presets(_) => presets::paths(),
            _ => vec![self.path],
        }
    }

    /// Whether the panel set anything it sets, which its dot drops.
    pub(super) fn set_here(&self, changes: &Changes) -> bool {
        self.paths().iter().any(|p| changes.sets(p))
    }
}

pub(super) struct Group {
    pub(super) title: &'static str,
    pub(super) rows: &'static [Row],
}

pub(super) struct Tab {
    pub(super) name: &'static str,
    pub(super) groups: &'static [Group],
    /// The codes its text fields take, by what each is, which a column
    /// beside its rows lists with what each shows now: a click on one puts
    /// it in the field. None for most.
    pub(super) codes: &'static [(&'static str, &'static str)],
}

/// A page with a single tab shows no tabs.
pub(super) struct Page {
    pub(super) name: &'static str,
    pub(super) tabs: &'static [Tab],
}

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

const ORIENTATIONS: &[(&str, &str)] = &[("Horizontal", "horizontal"), ("Vertical", "vertical")];
const MODES: &[(&str, &str)] = &[("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];
/// What may show outside the monitor's round corners: the black of the
/// screen's edge, the bar's colour, which the frame has too, and a few more.
const CORNERS: &[(&str, &str)] = &[
    ("Black", "#000000"),
    ("Bar", "#111318"),
    ("Graphite", "#24262b"),
    ("Slate", "#3a3e48"),
    ("Sand", "#c9a96e"),
    ("White", "#ffffff"),
];
/// Families every fontconfig has a font for.
const FAMILIES: &[(&str, &str)] = &[
    ("Sans", "sans-serif"),
    ("Serif", "serif"),
    ("Mono", "monospace"),
];
/// What the presets' row is while the animation settings are none of them.
pub(super) const CUSTOM: &str = "Custom";

pub(super) fn largest(radii: [f32; 4]) -> f32 {
    radii.iter().fold(0.0f32, |m, &r| m.max(r))
}

pub(super) fn look(v: &Value) -> Option<Look> {
    Look::from_value(v.text())
}

/// The widgets there are that no part of the bar holds.
fn unused(c: &Config) -> Vec<String> {
    let on = c.widgets.parts();
    (crate::widgets::KINDS.map(|k| k.name).into_iter())
        .filter(|w| !on.iter().any(|part| part.iter().any(|n| n == w)))
        .map(String::from)
        .collect()
}

/// A row that is a block of figures on how tonish runs, drawn whole.
const fn board(path: &'static str, b: Board) -> Row {
    Row {
        path,
        label: "",
        about: "",
        control: Control::Board(b),
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

/// The About page, the last, which the sidebar shows at its foot.
pub(super) const ABOUT: usize = PAGES.len() - 1;

pub(super) const PAGES: &[Page] = &[
    Page {
        name: "Appearance",
        tabs: &[
            Tab {
                name: "General",
                codes: &[],
                groups: &[
                    Group {
                        title: "Colour Scheme",
                        rows: &[
                            Row {
                                path: "theme.mode",
                                about: "Light or dark, or Auto: as the desktop prefers, its color-scheme, which the settings portal tells apps, and following it when it changes.",
                                set: |c, v| {
                                    c.theme.mode = match v.text() {
                                        "light" => config::Mode::Light,
                                        "dark" => config::Mode::Dark,
                                        _ => config::Mode::Auto,
                                    }
                                },
                                label: "Mode",
                                control: Control::Choice(MODES),
                                get: |c| {
                                    Value::Text(
                                        match c.theme.mode {
                                            config::Mode::Auto => "auto",
                                            config::Mode::Light => "light",
                                            config::Mode::Dark => "dark",
                                        }
                                        .into(),
                                    )
                                },
                            },
                            Row {
                                path: "theme.scheme",
                                about: "The colours of the bar, the panels and the frame: tonish's own, one of Noctalia's built-in schemes, or a palette on this machine in Noctalia's format, from ~/.config/noctalia/palettes, where skwd-wall writes the wallpaper's, or Noctalia's community ones as downloaded. Each in its light or its dark, as Mode says.",
                                set: |c, v| c.theme.scheme = v.text().into(),
                                label: "Scheme",
                                control: Control::Scheme,
                                get: |c| Value::Text(c.theme.scheme.clone()),
                            },
                        ],
                    },
                    Group {
                        title: "Scale",
                        rows: &[Row {
                            path: "scale",
                            about: "How large tonish draws everything, on top of the monitor's own scale: the bar, the panels, the frame, their text and this panel too. 1.5 makes them half as large again. Every size in these settings is in tonish's pixels, which this sets.",
                            set: |c, v| c.scale = v.number(),
                            label: "Scale",
                            control: slider(0.5, 2.0, 0.05, "×"),
                            get: |c| Value::Number(c.scale),
                        }],
                    },
                    Group {
                        title: "Font",
                        rows: &[
                            Row {
                                path: "font.family",
                                about: "The family of the text on the bar and on every panel, picked from every family fontconfig has, or sans-serif, serif or monospace, which fontconfig picks a font for. The list shows a line in the family under the pointer; the wheel scrolls it.",
                                set: |c, v| c.font.family = v.text().into(),
                                label: "Font",
                                control: Control::Font,
                                get: |c| Value::Text(c.font.family.clone()),
                            },
                            Row {
                                path: "font.size",
                                about: "How large the text is, such as the clock's, in pixels. The clock's panel and its hover grow with it, and so does this panel, all of it.",
                                set: |c, v| c.font.size = v.number(),
                                label: "Size",
                                control: slider(8.0, 24.0, 1.0, "px"),
                                get: |c| Value::Number(c.font.size),
                            },
                            Row {
                                path: "font.weight",
                                about: "How heavy the text is, from 100, thin, to 900, black: 400 is regular and 700 bold. What describes a setting here is two steps lighter. A family without that weight shows the nearest it has.",
                                set: |c, v| {
                                    c.font.weight = v.number().round().clamp(1.0, 1000.0) as u16
                                },
                                label: "Base Weight",
                                control: slider(100.0, 900.0, 100.0, ""),
                                get: |c| Value::Number(f32::from(c.font.weight)),
                            },
                        ],
                    },
                ],
            },
            Tab {
                name: "Panels",
                codes: &[],
                groups: &[
                    Group {
                        title: "Shape",
                        rows: &[
                            Row {
                                path: "panel.radius",
                                about: "How round the corners of every panel that opens from the bar are, away from the bar, such as this one's and the clock's.",
                                set: |c, v| c.panel.radius = [v.number(); 4],
                                label: "Corner Radius",
                                control: slider(0.0, 40.0, 1.0, "px"),
                                get: |c| Value::Number(largest(c.panel.radius)),
                            },
                            Row {
                                path: "panel.inverse_radius",
                                about: "The radius of the concave curves where a panel flows out of the bar. No line runs between the two: the bar's line turns into the panel's. 0 meets the bar in a sharp corner.",
                                set: |c, v| c.panel.inverse_radius = v.number(),
                                label: "Inverse Radius",
                                control: slider(0.0, 40.0, 1.0, "px"),
                                get: |c| Value::Number(c.panel.inverse_radius),
                            },
                        ],
                    },
                    Group {
                        title: "Borders",
                        rows: &[Row {
                            path: "border",
                            about: "The width of the line round the bar, the frame and every panel, in pixels: one width for all of them, so that the bar's line runs on round the panels that open from it. 0 draws none.",
                            set: |c, v| c.border = v.number(),
                            label: "Width",
                            control: slider(0.0, 4.0, 0.5, "px"),
                            get: |c| Value::Number(c.border),
                        }],
                    },
                ],
            },
            Tab {
                name: "Frame",
                codes: &[],
                groups: &[
                    Group {
                        title: "Frame",
                        rows: &[
                            Row {
                                path: "frame.width",
                                about: "A frame this wide along every edge of the monitor, which windows keep inside. The bar takes its place along its edge, unless a gap keeps the bar off it. 0 leaves out the frame's sides, and only its curved corners show.",
                                set: |c, v| c.frame.width = v.number(),
                                label: "Width",
                                control: slider(0.0, 48.0, 1.0, "px"),
                                get: |c| Value::Number(c.frame.width),
                            },
                            Row {
                                path: "frame.inverse_radius",
                                about: "How round the frame's inside corners are: where two of its sides meet, and where it meets a bar that spans the monitor. Beside a bar with a gap, it is at most half the gap.",
                                set: |c, v| c.frame.inverse_radius = v.number(),
                                label: "Inverse Radius",
                                control: slider(0.0, 40.0, 1.0, "px"),
                                get: |c| Value::Number(c.frame.inverse_radius),
                            },
                        ],
                    },
                    Group {
                        title: "Screen Corners",
                        rows: &[
                            Row {
                                path: "corners.radius",
                                about: "Rounds the monitor's own corners over everything on it, the frame and the bar too, as on a screen whose glass is round there.",
                                set: |c, v| c.corners.radius = v.number(),
                                label: "Radius",
                                control: slider(0.0, 40.0, 1.0, "px"),
                                get: |c| Value::Number(c.corners.radius),
                            },
                            Row {
                                path: "corners.color",
                                about: "What shows outside the round corners: black, as the screen's edge is, or the bar's colour, so that the bar and the frame run on round them. config.luau takes any colour, with its opacity too.",
                                set: |c, v| {
                                    c.corners.color =
                                        config::parse_color(v.text()).unwrap_or(c.corners.color)
                                },
                                label: "Colour",
                                control: Control::Colors(CORNERS),
                                get: |c| Value::Text(config::color_text(c.corners.color)),
                            },
                        ],
                    },
                ],
            },
            Tab {
                name: "Animations",
                codes: &[],
                groups: &[
                    Group {
                        title: "Motion",
                        rows: &[
                            Row {
                                path: "animation",
                                about: "Sets every spring at once: how panels grow, fold, follow the pointer, break off the bar and dock, how much they wobble and how high the ripples rise. Snappy settles at once without bouncing, Calm moves softly, Default is as shipped, and Jelly bounces and wobbles. A change to any of them after leaves none lit.",
                                set: |c, v| {
                                    if let Some(p) = presets::named(v.text()) {
                                        presets::apply(&mut c.animation, p);
                                    }
                                },
                                label: "Preset",
                                control: Control::Presets(presets::PRESETS),
                                get: |c| {
                                    let p = presets::which(&c.animation);
                                    Value::Text(p.map_or(CUSTOM, |p| p.name).into())
                                },
                            },
                            Row {
                                path: "animation.max_fps",
                                about: "The most frames a second an animation draws, such as 60 to spare the GPU on a fast monitor. All draws every frame the monitor shows. The animation here runs eight times slower than life, so that every frame shows.",
                                set: |c, v| c.animation.max_fps = v.number(),
                                label: "Frames a Second",
                                control: Control::Slider(Slider {
                                    min: 0.0,
                                    max: 240.0,
                                    step: 10.0,
                                    unit: "fps",
                                    zero: Some("All"),
                                    fills: false,
                                    corners: None,
                                }),
                                get: |c| Value::Number(c.animation.max_fps),
                            },
                            Row {
                                path: "animation.wobble.amount",
                                about: "How much a panel squashes and stretches as it moves: it stretches along its way while it is fast, and wobbles back into shape once it stops. 0 keeps it rigid.",
                                set: |c, v| c.animation.wobble.amount = v.number(),
                                label: "Wobble",
                                control: slider(0.0, 2.0, 0.1, "×"),
                                get: |c| Value::Number(c.animation.wobble.amount),
                            },
                        ],
                    },
                    Group {
                        title: "Pulling Off",
                        rows: &[
                            Row {
                                path: "animation.detaching.distance",
                                about: "How far, in pixels, a panel pulled off the bar by its grip goes before the neck of goo between them breaks. Let go before that, it springs back to the bar; past it, it stays where it is let go.",
                                set: |c, v| c.animation.detaching.distance = v.number(),
                                label: "Distance",
                                control: slider(20.0, 300.0, 10.0, "px"),
                                get: |c| Value::Number(c.animation.detaching.distance),
                            },
                            Row {
                                path: "animation.detaching.pull",
                                about: "How much the bar holds a panel back while the neck holds: from 0, which lets it follow the pointer, to 0.9, which keeps it near the bar until the neck has all but broken.",
                                set: |c, v| c.animation.detaching.pull = v.number(),
                                label: "Hold",
                                control: slider(0.0, 0.9, 0.05, ""),
                                get: |c| Value::Number(c.animation.detaching.pull),
                            },
                            Row {
                                path: "animation.ripples.height",
                                about: "How high, in pixels, the waves rise that run along the bar's edge where a panel leaves it or joins it. 0 leaves the edge still.",
                                set: |c, v| c.animation.ripples.height = v.number(),
                                label: "Ripples",
                                control: slider(0.0, 20.0, 1.0, "px"),
                                get: |c| Value::Number(c.animation.ripples.height),
                            },
                        ],
                    },
                ],
            },
            Tab {
                name: "Controls",
                codes: &[],
                groups: &[Group {
                    title: "Controls",
                    rows: &[
                        Row {
                            path: "controls",
                            about: "How the controls on this panel look: its sliders, toggles and choices, all three in one of ten families. Each kind can have a family of its own, below.",
                            set: |c, v| Kind::Family.set(c, v),
                            label: "Family",
                            control: Control::Picker(Kind::Family),
                            get: |c| Kind::Family.value(c),
                        },
                        Row {
                            path: "controls.slider",
                            about: "How the sliders on this panel look.",
                            set: |c, v| Kind::Slider.set(c, v),
                            label: "Slider",
                            control: Control::Picker(Kind::Slider),
                            get: |c| Kind::Slider.value(c),
                        },
                        Row {
                            path: "controls.toggle",
                            about: "How the toggles on this panel look.",
                            set: |c, v| Kind::Toggle.set(c, v),
                            label: "Toggle",
                            control: Control::Picker(Kind::Toggle),
                            get: |c| Kind::Toggle.value(c),
                        },
                        Row {
                            path: "controls.choice",
                            about: "How the choices between a few options on this panel look.",
                            set: |c, v| Kind::Choice.set(c, v),
                            label: "Choice",
                            control: Control::Picker(Kind::Choice),
                            get: |c| Kind::Choice.value(c),
                        },
                    ],
                }],
            },
        ],
    },
    Page {
        name: "Bar",
        tabs: &[
            Tab {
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
                                control: slider(24.0, 80.0, 1.0, "px"),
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
                                about: "A rounded box round each widget on the bar, with a line round it.",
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
                                about: "The room between a widget and its capsule's ends, in pixels.",
                                set: |c, v| c.widgets.capsule.padding = v.number(),
                                label: "Padding",
                                control: slider(0.0, 16.0, 1.0, "px"),
                                get: |c| Value::Number(c.widgets.capsule.padding),
                            },
                        ],
                    },
                ],
            },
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
    },
    Page {
        name: "System",
        tabs: &[Tab {
            name: "System",
            codes: &[],
            groups: &[Group {
                title: "Figures",
                rows: &[Row {
                    path: "hud.show",
                    about: "The figures in the top left corner of every monitor: frames a second, how long a frame takes and where it is drawn, CPU and memory. tonish msg hud shows or hides them until the settings change.",
                    set: |c, v| c.hud.show = *v == Value::Bool(true),
                    label: "Show",
                    control: Control::Toggle,
                    get: |c| Value::Bool(c.hud.show),
                }],
            }],
        }],
    },
    Page {
        name: "About",
        tabs: &[Tab {
            name: "About",
            codes: &[],
            groups: &[
                Group {
                    title: "Build",
                    rows: &[board("about.build", Board::Build)],
                },
                Group {
                    title: "Now",
                    rows: &[board("about.now", Board::Now)],
                },
                Group {
                    title: "Memory",
                    rows: &[board("about.memory", Board::Memory)],
                },
                Group {
                    title: "Drawing",
                    rows: &[
                        Row {
                            path: "session.draw_always",
                            about: "Draws every surface again and again, as fast as tonish can, or as often as the frame limit lets it, to see how many frames a second it reaches. As --draw-always does, until tonish ends.",
                            set: |_, _| {},
                            label: "Draw Always",
                            control: Control::Toggle,
                            get: |_| Value::Bool(about::draw_always()),
                        },
                        Row {
                            path: "session.cpu_only",
                            about: "Draws every surface on the CPU and stops the GPU, which frees the memory its driver takes. Turned off, the GPU starts again. As --disable-gpu does, until tonish ends.",
                            set: |_, _| {},
                            label: "CPU Only",
                            control: Control::Toggle,
                            get: |_| Value::Bool(about::cpu_only()),
                        },
                        Row {
                            path: "animation.max_fps",
                            about: "The most frames a second any surface draws, the bars, the panels and their animations, drawing always too. All draws every frame the monitor shows, or as fast as tonish can while it draws always.",
                            set: |c, v| c.animation.max_fps = v.number(),
                            label: "Frame Limit",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 240.0,
                                step: 10.0,
                                unit: "fps",
                                zero: Some("All"),
                                fills: false,
                                corners: None,
                            }),
                            get: |c| Value::Number(c.animation.max_fps),
                        },
                    ],
                },
            ],
        }],
    },
];

/// Every row, on every page, and of every widget.
pub(super) fn rows() -> impl Iterator<Item = &'static Row> {
    (PAGES.iter())
        .flat_map(|p| p.tabs)
        .flat_map(|t| t.groups)
        .flat_map(|g| g.rows)
        .chain(super::widgets::all_rows())
}

/// The row of setting `path`, on any page.
pub(super) fn row_of(path: &str) -> Option<&'static Row> {
    rows().find(|r| r.path == path)
}
