//! The logos of the apps that leave an icon in the tray, traced onto the
//! 24-unit grid in the same parts as tonish's own symbols, so that each is
//! drawn in every style and in the icons' colour as the rest of the bar's
//! icons are, rather than in the app's own colours and weight. No set draws
//! an app's logo, so each set has a drawing of these shapes in its manner
//! in `assets/icons/tonish/`, and Glyphs Poly's is in the app's colour.
//!
//! Each was traced from the app's own icon on the desktop it was made on:
//! the theme's (`/usr/share/icons/hicolor/*/apps/` for Nextcloud,
//! AusweisApp, Signal, Vesktop and Proton VPN, `status/blueman-tray.svg` for
//! Blueman), Spotify's `/opt/spotify/icons/spotify-linux-48.png`, Steam's
//! `steam_tray_mono.png`, and the pictures Nextcloud and AusweisApp send
//! the tray.

use super::symbols::{Outline, Part, cut, line, rect, shape};

/// An app's logo, which [`Symbol::Logo`](super::symbols::Symbol::Logo)
/// draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Logo {
    /// Three rings in a row, the middle one the largest.
    Nextcloud,
    /// A disc with its piston cut out: a wheel joined by a rod to a smaller
    /// one, and the rod out to the left.
    Steam,
    /// Two halves of a ring apart, the left one thicker.
    AusweisApp,
    /// A speech bubble with a V and a C cut out.
    Vesktop,
    /// A speech bubble in a ring of dashes.
    Signal,
    /// A disc with three waves cut out.
    Spotify,
    /// A triangle on its point, with its inner edge cut out.
    ProtonVpn,
    /// Bluetooth's rune cut out of an upright capsule.
    Blueman,
}

impl Logo {
    pub const ALL: [Logo; 8] = [
        Logo::Nextcloud,
        Logo::Steam,
        Logo::AusweisApp,
        Logo::Vesktop,
        Logo::Signal,
        Logo::Spotify,
        Logo::ProtonVpn,
        Logo::Blueman,
    ];

    pub(super) fn parts(self) -> Vec<Part> {
        match self {
            Logo::Nextcloud => vec![
                line("M15.5 12a3.5 3.5 0 1 1 -7 0a3.5 3.5 0 1 1 7 0Z"),
                line("M6.45 12a1.85 1.85 0 1 1 -3.7 0a1.85 1.85 0 1 1 3.7 0Z"),
                line("M21.25 12a1.85 1.85 0 1 1 -3.7 0a1.85 1.85 0 1 1 3.7 0Z"),
            ],
            Logo::Steam => vec![
                shape(Outline::Circle(12.0, 12.0, 9.25)),
                cut(Outline::Circle(15.25, 10.0, 2.5), false),
                cut(Outline::Circle(9.0, 15.75, 1.6), false),
                cut(Outline::Path("M13.41 11.69L10.18 14.67"), false),
                cut(Outline::Path("M7.53 15.13L2.9 13.15"), false),
            ],
            Logo::AusweisApp => vec![
                shape(Outline::Path(
                    "M11 3.06A9 9 0 0 0 11 20.94L11 17.31A5.4 5.4 0 0 1 11 6.69Z",
                )),
                shape(Outline::Path(
                    "M13 3.06A9 9 0 0 1 13 20.94L13 18.93A7 7 0 0 0 13 5.07Z",
                )),
            ],
            Logo::Vesktop => vec![
                shape(Outline::Path(
                    "M12.5 2.75A8.75 8.75 0 1 1 7.1 18.4L3.5 20.75L4.4 16.3A8.75 8.75 0 0 1 12.5 2.75Z",
                )),
                cut(Outline::Path("M6.9 6.6L9.6 14.4L12.3 6.6"), false),
                cut(Outline::Path("M18.1 12.6A3.2 3.2 0 1 0 18.1 17.1"), false),
            ],
            // The ring's dashes are arcs of their own rather than a dashed
            // stroke, which a part has no way to say: eleven on a circle of
            // 8.75, each 62 % of its step and in its middle, in eleven
            // steps from 162° on round through the top to 108°, with y
            // down; then the corner the bubble's tail points to, at the
            // bottom left, where the ring opens.
            Logo::Signal => vec![
                shape(Outline::Path("M6.6 15.1A6.25 6.25 0 1 1 9.4 17.7L6 18.4Z")),
                line(
                    "M3.46 13.93A8.75 8.75 0 0 1 3.28 11.31M3.55 9.72A8.75 8.75 0 0 1 4.61 7.32M5.59 6.04A8.75 8.75 0 0 1 7.65 4.41M9.11 3.74A8.75 8.75 0 0 1 11.69 3.26M13.3 3.35A8.75 8.75 0 0 1 15.81 4.12M17.19 4.96A8.75 8.75 0 0 1 19.04 6.81M19.88 8.19A8.75 8.75 0 0 1 20.65 10.7M20.74 12.31A8.75 8.75 0 0 1 20.26 14.89M19.59 16.35A8.75 8.75 0 0 1 17.96 18.41M16.68 19.39A8.75 8.75 0 0 1 14.28 20.45M12.69 20.72A8.75 8.75 0 0 1 10.07 20.54M3.55 16.45L3.3 19.7M4.6 20.65L7.75 20.25",
                ),
            ],
            Logo::Spotify => vec![
                shape(Outline::Circle(12.0, 12.0, 9.25)),
                cut(
                    Outline::Path(
                        "M6.5 9.4C9.9 8.2 14.3 8.4 17.6 10.3M7.1 12.7C9.9 11.8 13.5 12 16.4 13.6M7.7 15.8C10 15.2 12.8 15.3 15.1 16.5",
                    ),
                    false,
                ),
            ],
            Logo::ProtonVpn => vec![
                shape(Outline::Path(
                    "M4.36 6.53Q3.3 4.6 5.47 4.95L18.53 7.05Q20.7 7.4 19.36 9.14L12.8 17.66Q11.46 19.4 10.4 17.47Z",
                )),
                cut(Outline::Path("M6.2 6.15L15.75 8.9L10.1 16.4"), false),
            ],
            Logo::Blueman => vec![
                shape(rect(5.5, 2.75, 13.0, 18.5, 6.5)),
                cut(
                    Outline::Path("M8.6 9.1L15.25 14.75 12 17.7V6.3L15.25 9.25 8.6 14.9"),
                    false,
                ),
            ],
        }
    }
}
