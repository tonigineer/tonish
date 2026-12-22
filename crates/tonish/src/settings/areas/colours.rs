//! The App Colours area: which of the other apps tonish writes its colour
//! scheme into, a switch each.

use super::*;
use crate::icons::symbols::Symbol;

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
    name: "App Colours",
    symbol: Symbol::Droplet,
    parts: &[Part {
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
    }],
};
