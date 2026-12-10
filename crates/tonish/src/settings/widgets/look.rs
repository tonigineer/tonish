//! The Look group, every widget's second, the same rows for each and so
//! written once: its colour, its scale, its font, its icons and its
//! hover's form, each the shell's until it is set.

/// Widget `$w`'s Look group, `$w` its section, as a field of the settings
/// and as their path, by `$title` where its area names its groups after it,
/// and `without hover` for a widget that has none, whose form would set
/// nothing.
macro_rules! look_group {
    ($w:ident) => {
        look_group!($w, $crate::settings::areas::group::LOOK)
    };
    ($w:ident, without hover) => {
        look_group!(@rows $w, $crate::settings::areas::group::LOOK, [])
    };
    ($w:ident, $title:expr) => {
        look_group!(@rows $w, $title, [$crate::settings::areas::Row {
            path: concat!(stringify!($w), ".look.hover"),
            about: "",
            when: None,
            set: |c, v| {
                let all = $crate::config::HoverForm::ALL;
                c.$w.look.hover = all.into_iter().find(|f| f.value() == v.text());
            },
            label: "Hover",
            control: $crate::settings::areas::Control::Choice($crate::settings::areas::HOVER_FORMS),
            get: |c| {
                let form = c.$w.look.hover;
                let value = form.map_or($crate::config::SHELL, |f| f.value());
                $crate::changes::Value::Text(value.into())
            },
        }])
    };
    (@rows $w:ident, $title:expr, [$($hover:expr)?]) => {
        $crate::settings::areas::Group {
            title: $title,
            rows: &[
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.color"),
                    about: "Its icons and text on the bar, the accent on its panel.",
                    when: None,
                    set: |c, v| {
                        let look = &mut c.$w.look;
                        look.color = $crate::config::parse_paint(v.text()).unwrap_or(look.color);
                    },
                    label: "Colour",
                    control: $crate::settings::areas::Control::Paint("text"),
                    get: |c| {
                        $crate::changes::Value::Text($crate::config::paint_text(c.$w.look.color))
                    },
                },
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.scale"),
                    about: "On the bar, as far as it has room.",
                    when: None,
                    set: |c, v| c.$w.look.scale = v.number(),
                    label: "Scale",
                    control: $crate::settings::areas::slider(0.5, 2.0, 0.05, "×"),
                    get: |c| $crate::changes::Value::Number(c.$w.look.scale),
                },
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.font.family"),
                    about: "",
                    when: None,
                    set: |c, v| c.$w.look.font.family = v.text().into(),
                    label: "Font",
                    control: $crate::settings::areas::Control::Font,
                    get: |c| $crate::changes::Value::Text(c.$w.look.font.family.clone()),
                },
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.font.weight"),
                    about: "",
                    when: Some(|c| !c.$w.look.font.family.trim().is_empty()),
                    set: |c, v| c.$w.look.font.weight = v.number().round().clamp(0.0, 900.0) as u16,
                    label: "Weight",
                    control: $crate::settings::areas::Control::Slider(
                        $crate::settings::areas::Slider {
                            min: 100.0,
                            max: 900.0,
                            step: 100.0,
                            unit: "",
                            zero: Some($crate::settings::areas::SHELLS),
                            fills: false,
                            corners: None,
                            clock: false,
                        },
                    ),
                    get: |c| $crate::changes::Value::Number(f32::from(c.$w.look.font.weight)),
                },
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.icons.set"),
                    about: "",
                    when: None,
                    set: |c, v| {
                        let all = $crate::icons::sets::IconSet::ALL;
                        let set = all.into_iter().find(|s| s.value() == v.text());
                        c.$w.look.icons.set = set;
                    },
                    label: "Icons",
                    control: $crate::settings::areas::Control::Picker(
                        $crate::settings::areas::Kind::IconSet(concat!(
                            stringify!($w),
                            ".look.icons.set"
                        )),
                    ),
                    get: |c| {
                        let set = c.$w.look.icons.set;
                        let value = set.map_or($crate::config::SHELL, |s| s.value());
                        $crate::changes::Value::Text(value.into())
                    },
                },
                $crate::settings::areas::Row {
                    path: concat!(stringify!($w), ".look.icons.style"),
                    about: "",
                    when: Some(|c| {
                        let set = c.$w.look.icons.set.unwrap_or(c.icons.set);
                        set == $crate::icons::sets::IconSet::Tonish
                    }),
                    set: |c, v| {
                        let all = $crate::icons::symbols::IconStyle::ALL;
                        let style = all.into_iter().find(|s| s.value() == v.text());
                        c.$w.look.icons.style = style;
                    },
                    label: "Style",
                    control: $crate::settings::areas::Control::Picker(
                        $crate::settings::areas::Kind::Icons(concat!(
                            stringify!($w),
                            ".look.icons.style"
                        )),
                    ),
                    get: |c| {
                        let style = c.$w.look.icons.style;
                        let value = style.map_or($crate::config::SHELL, |s| s.value());
                        $crate::changes::Value::Text(value.into())
                    },
                },
                $($hover,)?
            ],
        }
    };
}

pub(in crate::settings) use look_group;
