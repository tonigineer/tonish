//! The Colours area: the colour scheme with what each side overrides of
//! it, and which of the other apps tonish writes the scheme into, a switch
//! each.

use super::*;
use crate::icons::symbols::Symbol;

const MODES: &[(&str, &str)] = &[("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

/// Side `$s`'s override of each of the scheme's colours, as rows, the light
/// side's where `$light`, and the line under them that adds one.
macro_rules! overrides {
    ($s:ident, $light:expr) => {
        overrides!(@rows $s, $light,
            accent Accent "Accent" "",
            second Second "Second" "",
            alert Alert "Alert" "",
            good Good "Good" "",
            bad Bad "Bad" "",
            text Text "Text" "",
            surface Surface "Surface" "The background of the bar, the frame and every panel.",
            raised Raised "Raised" "",
            shadow Shadow "Shadow" "",
            outline Outline "Outline" ""
        )
    };
    (@rows $s:ident, $light:expr, $($field:ident $role:ident $label:literal $about:literal),*) => {
        &[$(Row {
            path: concat!("theme.overrides.", stringify!($s), ".", stringify!($field)),
            about: $about,
            when: None,
            set: |c, v| {
                let side = &mut c.theme.overrides.$s;
                side.$field = config::parse_paint(v.text()).unwrap_or(side.$field);
            },
            label: $label,
            control: Control::Override {
                light: $light,
                role: config::Role::$role,
            },
            get: |c| Value::Text(config::paint_text(c.theme.overrides.$s.$field)),
        }),*, Row {
            path: concat!("theme.overrides.", stringify!($s), ".~add"),
            about: "",
            when: None,
            set: |_, _| {},
            label: "",
            control: Control::AddOverride { light: $light },
            get: |_| Value::Text(String::new()),
        }]
    };
}

/// Whether the layout leaves out `row`, one of the overrides' rows, with
/// `config`: the other side's while the mode shows one; an override that
/// follows the scheme, unless its sheet of colours is open, `painting`,
/// since Add override has just added it; and Add override once its side
/// overrides every colour. Auto shows both sides, since the side the
/// desktop prefers isn't in the settings the rows are laid out by.
pub(in crate::settings) fn override_left_out(
    row: &Row,
    config: &Config,
    painting: Option<&str>,
) -> bool {
    let set = |light: bool, role: config::Role| {
        config.theme.overrides.side(light).get(role) != config::Paint::Scheme
    };
    let (light, shows) = match row.control {
        Control::Override { light, role } => {
            (light, set(light, role) || painting == Some(row.path))
        }
        Control::AddOverride { light } => {
            (light, config::Role::ALL.iter().any(|&r| !set(light, r)))
        }
        _ => return false,
    };
    let other_side = match config.theme.mode {
        config::Mode::Auto => false,
        config::Mode::Light => !light,
        config::Mode::Dark => light,
    };
    other_side || !shows
}

/// A switch for one of the other apps, which says what tonish writes, the
/// line it gives the app's own config once, and when the app takes it.
macro_rules! app {
    ($field:ident, $label:expr, $about:expr) => {
        Row {
            path: concat!("theme.apps.", stringify!($field)),
            about: $about,
            when: None,
            set: |c, v| c.theme.apps.$field = *v == Value::Bool(true),
            label: $label,
            control: Control::Toggle,
            get: |c| Value::Bool(c.theme.apps.$field),
        }
    };
}

pub(in crate::settings) const AREA: Area = Area {
    name: "Colours",
    section: Section::Look,
    symbol: Symbol::Droplet,
    parts: &[
        Part {
            name: "Scheme",
            widget: None,
            groups: &[
                Group {
                    title: "Colours",
                    rows: &[
                        Row {
                            path: "theme.mode",
                            about: "",
                            when: None,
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
                            about: "",
                            when: None,
                            set: |c, v| c.theme.scheme = v.text().into(),
                            label: "Scheme",
                            control: Control::Scheme,
                            get: |c| Value::Text(c.theme.scheme.clone()),
                        },
                        Row {
                            path: "theme.wallpaper",
                            about: "In the pictures of the desktop here, a JPEG or a PNG. Blank for your wallpaper program's.",
                            when: None,
                            set: |c, v| c.theme.wallpaper = v.text().into(),
                            label: "Wallpaper",
                            control: Control::Path(
                                crate::wallpaper::shows,
                                crate::chooser::Choose::Picture,
                            ),
                            get: |c| Value::Text(c.theme.wallpaper.clone()),
                        },
                    ],
                },
                Group {
                    title: "Dark Overrides",
                    rows: overrides!(dark, false),
                },
                Group {
                    title: "Light Overrides",
                    rows: overrides!(light, true),
                },
            ],
        },
        Part {
            name: "App Colours",
            widget: None,
            groups: &[
                Group {
                    title: "Desktop",
                    rows: &[
                        app!(
                            gtk,
                            "GTK",
                            "Writes tonish.css, which gtk.css imports once, and sets the desktop's light or dark preference."
                        ),
                        app!(
                            qt,
                            "Qt",
                            "Writes colors/tonish.conf, which qt5ct and qt6ct pick once. Qt apps take it as they start."
                        ),
                        app!(
                            hyprland,
                            "Hyprland",
                            "Writes hypr/tonish.lua, or tonish.conf for a classic config, takes it in once, and reloads Hyprland."
                        ),
                    ],
                },
                Group {
                    title: "Terminal",
                    rows: &[
                        app!(
                            kitty,
                            "kitty",
                            "Writes themes/tonish.conf, with tonish's font if monospaced, which kitty.conf includes once."
                        ),
                        app!(
                            btop,
                            "btop",
                            "Writes themes/tonish.theme, which btop.conf picks once. A running btop changes at once."
                        ),
                        app!(
                            cava,
                            "cava",
                            "Writes themes/tonish, which cava's config picks once. A running cava changes at once."
                        ),
                        app!(
                            yazi,
                            "yazi",
                            "Writes the flavour tonish.yazi, which theme.toml picks once. A running yazi changes at once."
                        ),
                        app!(
                            neovim,
                            "Neovim",
                            "Writes colors/tonish.lua; pick it with :colorscheme. Neovims showing it change at once."
                        ),
                        app!(
                            lazygit,
                            "lazygit",
                            "Writes its theme into config.yml, keeping the rest. lazygit takes it as it starts."
                        ),
                    ],
                },
                Group {
                    title: "Programs",
                    rows: &[
                        app!(
                            vesktop,
                            "Vesktop",
                            "Writes themes/tonish.theme.css, with tonish's font, and enables it while Vesktop is closed."
                        ),
                        app!(
                            zed,
                            "Zed",
                            "Writes tonish, Transparent and Modern, dark and light; name them in Zed's settings."
                        ),
                        app!(
                            code,
                            "Code",
                            "Installs tonish and Modern, dark and light; name them in Code's settings."
                        ),
                        app!(
                            zen,
                            "Zen",
                            "Writes each profile's stylesheets. Light and dark switch at once, a new scheme at Zen's start."
                        ),
                        app!(
                            spicetify,
                            "Spicetify",
                            "Writes the scheme tonish into the theme's color.ini; its extension shows a change at once."
                        ),
                        app!(
                            libreoffice,
                            "LibreOffice",
                            "Writes its window colours as the scheme tonish, while closed. LibreOffice takes it as it starts."
                        ),
                        app!(
                            luciole,
                            "Luciole",
                            "Writes colors.toml, over one of yours. A running Luciole changes at once."
                        ),
                    ],
                },
            ],
        },
    ],
};
