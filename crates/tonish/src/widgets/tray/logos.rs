//! Which logo the tray draws for an app, by the title its item gives, and
//! the state of its sync that the logo wears as a badge, by the icon its
//! item names or the picture it sends.

use super::sni::Look;
use crate::icons::logos::Logo;
use crate::icons::pixels::Pixels;
use crate::icons::symbols::Symbol;
use crate::widgets::icon_badge::{Inside, Kind};

/// The apps by their titles in lower case. An app none of them names gets
/// its first letter on a tile. A title the app doesn't give leaves its line
/// unused: those of Vesktop, Signal, Spotify, Proton VPN and Blueman were
/// guessed while none of them ran.
const APPS: &[(&str, Logo)] = &[
    ("nextcloud", Logo::Nextcloud),
    ("steam", Logo::Steam),
    ("ausweisapp", Logo::AusweisApp),
    ("vesktop", Logo::Vesktop),
    ("signal", Logo::Signal),
    ("spotify", Logo::Spotify),
    ("proton vpn", Logo::ProtonVpn),
    ("blueman", Logo::Blueman),
];

/// The logo of the app titled `title`, whatever its case.
pub(super) fn logo(title: &str) -> Option<Logo> {
    let title = title.to_lowercase();
    (APPS.iter()).find_map(|&(name, logo)| (name == title).then_some(logo))
}

/// What an app that syncs files says of its sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sync {
    Synced,
    Syncing,
    Paused,
    Offline,
    Warning,
    Error,
}

/// The ends of the icons' names by which Nextcloud's client tells its
/// states, from the strings in the library of nextcloud-client 35.0.5.
/// Only "state-ok" was seen on the bus, as the whole name; matching the
/// end allows for a prefix.
const NEXTCLOUD: &[(&str, Sync)] = &[
    ("state-ok", Sync::Synced),
    ("state-sync", Sync::Syncing),
    ("state-pause", Sync::Paused),
    ("state-offline", Sync::Offline),
    ("state-warning", Sync::Warning),
    ("state-error", Sync::Error),
];

/// The pictures by which Nextcloud's client tells its states where Qt's
/// icon theme has none of the names, as it then sends its own drawing
/// without one (`Theme::themeIcon` in its `theme.cpp`). Each is the state,
/// then the alpha and the brightness of the picture's sixteen cells, as
/// `cells` reads them. They were measured from `theme/*/nextcloud/state-*.svg`
/// of nextcloud-client 35.0.5.
const PICTURES: &[(Sync, u128, u128)] = &[
    // In colour.
    (
        Sync::Synced,
        0x50e9e950e9ffe0c9e9dfcfcf50c8cfc8,
        0x2976712586a4846186924d5f255a6a5b,
    ),
    (
        Sync::Syncing,
        0x50e9e952e9ffffe9e9ffffe950e9e951,
        0x2a7e7a2676adba6871bba76425716d22,
    ),
    (
        Sync::Paused,
        0x50e9e950e9ffe0c9e9dfcfcf50c8cfc8,
        0x2e87872e95b4977a98a38c8c2e748c88,
    ),
    (
        Sync::Offline,
        0x50e9e950e9ffffe8e9ffffe850e8e850,
        0x2e87872e95b4b49598baba982e87872e,
    ),
    (
        Sync::Warning,
        0x0026260000aaaa0034fefe34639d9d63,
        0x00111100005d5d00188a8a182d4e4e2d,
    ),
    (
        Sync::Error,
        0x50e9e952e9ffffe9e9ffffe950e9e951,
        0x1640401640a1a14040a1a14016404016,
    ),
    // In white, for a dark bar, with its monochrome icons on.
    (
        Sync::Synced,
        0x000d0d008b7f7e8a4254555a00005462,
        0x000d0d008b7f7e8a4254555a00005462,
    ),
    (
        Sync::Syncing,
        0x00000000656e6e63687276720000164c,
        0x00000000656e6e63687276720000164c,
    ),
    (
        Sync::Paused,
        0x0006060046403f45212a3b4d000040af,
        0x0006060046403f45212a3b4d000040af,
    ),
    (
        Sync::Offline,
        0x00000000323737323439393500000000,
        0x00000000323737323439393500000000,
    ),
    (
        Sync::Warning,
        0x00000000656e6e6368728c6f00009272,
        0x00000000656e6e6368728c6f00009272,
    ),
    (
        Sync::Error,
        0x00000000656e6e6368727e7a00003190,
        0x00000000656e6e6368727e7a00003190,
    ),
    // In black, for a light bar.
    (
        Sync::Synced,
        0x000d0d008b7f7e8a4254555a00005462,
        0x00000000000000000000000000000000,
    ),
    (
        Sync::Syncing,
        0x0014350d25578329288257250d351400,
        0x00000000000000000000000000000000,
    ),
    (
        Sync::Paused,
        0x0006060046403f45212a3b4d000040af,
        0x00000000000000000000000000000000,
    ),
    (
        Sync::Offline,
        0x00000000323737323439393500000000,
        0x00000000000000000000000000000000,
    ),
    (
        Sync::Warning,
        0x002d2d0001898a01534647536b65656b,
        0x00000000000000000000000000000000,
    ),
    (
        Sync::Error,
        0x00020200027b7a02027a790200020200,
        0x00000000000000000000000000000000,
    ),
];

/// How far a picture may be from a row of `PICTURES`, as the sum of the
/// differences of its 32 bytes: 3 each on average. At 16, 32 and 64 pixels
/// the client's pictures are at most 1.7 from their own row, and no two
/// states' rows are nearer than 6.9.
const NEAR: u32 = 3 * 32;

/// The state the app of `logo` tells by its icon: Nextcloud's alone, by
/// the icon's name, or its file's where the app brings a folder of its
/// own icons, or by the picture it sends without a name. No other app's
/// are known, and an icon that isn't one of Nextcloud's leaves the logo
/// plain.
pub(super) fn sync(logo: Logo, look: &Look) -> Option<Sync> {
    match (logo, look) {
        (Logo::Nextcloud, Look::Named(name)) => named(name),
        (Logo::Nextcloud, Look::Pixels(picture)) => pictured(picture),
        _ => None,
    }
}

fn named(name: &str) -> Option<Sync> {
    let file = name.rsplit('/').next().unwrap_or(name);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    (NEXTCLOUD.iter()).find_map(|&(end, state)| stem.ends_with(end).then_some(state))
}

fn pictured(picture: &Pixels) -> Option<Sync> {
    let (alpha, light) = cells(picture);
    (PICTURES.iter())
        .map(|&(state, a, l)| (state, apart(alpha, a) + apart(light, l)))
        .min_by_key(|&(_, apart)| apart)
        .and_then(|(state, apart)| (apart < NEAR).then_some(state))
}

/// The alpha and the brightness, as far as it is opaque, of `picture`
/// averaged to 4 × 4, which hides the size it was sent at: a byte a cell,
/// from the top left.
fn cells(picture: &Pixels) -> (u128, u128) {
    let small = picture.scaled(4);
    (small.rgba().as_chunks().0.iter()).fold((0, 0), |(alpha, light), &[r, g, b, a]| {
        let l = (0.3 * f32::from(r) + 0.59 * f32::from(g) + 0.11 * f32::from(b)) * f32::from(a);
        (
            alpha << 8 | u128::from(a),
            light << 8 | (l / 255.0).round() as u128,
        )
    })
}

/// The sum of the differences between the bytes of `a` and `b`.
fn apart(a: u128, b: u128) -> u32 {
    (a.to_be_bytes().into_iter().zip(b.to_be_bytes()))
        .map(|(a, b)| u32::from(a.abs_diff(b)))
        .sum()
}

impl Sync {
    /// The badge that shows it: what it means, which gives its colour,
    /// and what it holds. Paused and offline share a meaning, not
    /// syncing with nothing wrong, and differ by what they hold.
    pub(super) fn badge(self) -> (Kind, Inside) {
        match self {
            Sync::Synced => (Kind::Synced, Inside::Symbol(Symbol::Check)),
            Sync::Syncing => (Kind::Syncing, Inside::Symbol(Symbol::Refresh)),
            Sync::Paused => (Kind::SyncHeld, Inside::Symbol(Symbol::Pause)),
            Sync::Offline => (Kind::SyncHeld, Inside::Symbol(Symbol::Offline)),
            Sync::Warning => (Kind::SyncWarning, Inside::Bang),
            Sync::Error => (Kind::SyncError, Inside::Symbol(Symbol::Close)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::badge;
    use crate::icons::pixels::Format;

    const NAMES: [(&str, Sync); 6] = [
        ("state-ok", Sync::Synced),
        ("state-sync", Sync::Syncing),
        ("state-pause", Sync::Paused),
        ("state-offline", Sync::Offline),
        ("state-warning", Sync::Warning),
        ("state-error", Sync::Error),
    ];

    fn named(name: &str) -> Look {
        Look::Named(name.into())
    }

    /// A picture `side` square of four by four cells, each in one grey, whose
    /// alpha and brightness are the bytes of `alpha` and `light`.
    fn picture(side: usize, alpha: u128, light: u128) -> Look {
        let (alpha, light) = (alpha.to_be_bytes(), light.to_be_bytes());
        let argb = (0..side * side).flat_map(|i| {
            let cell = i / side * 4 / side * 4 + i % side * 4 / side;
            let (a, l) = (alpha[cell], u32::from(light[cell]));
            let grey = (l * 255).checked_div(a.into()).unwrap_or(0).min(255) as u8;
            [a, grey, grey, grey]
        });
        let pixels = Pixels::new((side, side), side * 4, Format::Argb, argb.collect());
        Look::Pixels(pixels.unwrap())
    }

    #[test]
    fn each_of_nextclouds_six_names_is_its_state() {
        for (name, state) in NAMES {
            assert_eq!(sync(Logo::Nextcloud, &named(name)), Some(state), "{name}");
        }
    }

    #[test]
    fn a_name_in_a_folder_of_the_apps_own_icons_is_read_by_its_file() {
        for (path, state) in [
            ("/x/state-sync.svg", Some(Sync::Syncing)),
            ("/x.y/state-error.png", Some(Sync::Error)),
            ("/state-sync/nextcloud.svg", None),
        ] {
            assert_eq!(sync(Logo::Nextcloud, &named(path)), state, "{path}");
        }
    }

    #[test]
    fn a_name_it_does_not_know_and_another_app_have_no_state() {
        for name in ["", "nextcloud", "state-info", "state-ok-dark"] {
            assert_eq!(sync(Logo::Nextcloud, &named(name)), None, "{name}");
        }
        assert_eq!(sync(Logo::Nextcloud, &Look::Nothing), None);
        assert_eq!(sync(Logo::Steam, &named("state-ok")), None);
    }

    #[test]
    fn each_of_nextclouds_pictures_is_its_state() {
        for &(state, alpha, light) in PICTURES {
            for side in [4, 32] {
                let look = picture(side, alpha, light);
                let found = sync(Logo::Nextcloud, &look);
                assert_eq!(found, Some(state), "{alpha:032x} at {side}");
            }
        }
        for (_, state) in NAMES {
            let rows = PICTURES.iter().filter(|row| row.0 == state).count();
            assert_eq!(rows, 3, "{state:?} in colour, in white and in black");
        }
    }

    /// As another size, or another version of Qt, draws it.
    #[test]
    fn a_picture_a_little_off_is_still_its_state() {
        for &(state, alpha, light) in PICTURES {
            for by in [-2, 2] {
                let off = |bytes: u128| {
                    u128::from_be_bytes(bytes.to_be_bytes().map(|b| b.saturating_add_signed(by)))
                };
                let look = picture(32, off(alpha), off(light));
                let found = sync(Logo::Nextcloud, &look);
                assert_eq!(found, Some(state), "{alpha:032x} by {by}");
            }
        }
    }

    /// Twice as far apart as a picture may be from its row, so that none is
    /// near two states.
    #[test]
    fn no_two_states_pictures_are_near_enough_to_mix_up() {
        for (i, &(state, alpha, light)) in PICTURES.iter().enumerate() {
            for &(other, a, l) in PICTURES[..i].iter().filter(|row| row.0 != state) {
                let apart = apart(alpha, a) + apart(light, l);
                assert!(apart >= 2 * NEAR, "{state:?} and {other:?}: {apart}");
            }
        }
    }

    #[test]
    fn a_picture_it_does_not_know_has_no_state() {
        let (_, alpha, light) = PICTURES[0];
        for (what, look) in [
            ("white all over", picture(32, u128::MAX, u128::MAX)),
            ("black all over", picture(32, u128::MAX, 0)),
            ("empty", picture(32, 0, 0)),
            ("a state's shape in white", picture(32, alpha, alpha)),
            (
                "a state's turned half round",
                picture(32, alpha.swap_bytes(), light.swap_bytes()),
            ),
        ] {
            assert_eq!(sync(Logo::Nextcloud, &look), None, "{what}");
        }
        let synced = picture(32, alpha, light);
        assert_eq!(sync(Logo::Steam, &synced), None, "another app's");
    }

    /// By a glyph of tonish's own each, so that none falls back on the
    /// set's symbol, which smudges in a badge.
    #[test]
    fn each_state_is_told_apart_by_what_its_badge_holds() {
        let held = NAMES.map(|(name, state)| match state.badge().1 {
            Inside::Symbol(symbol) => badge::glyph(symbol).expect(name),
            Inside::Bang => badge::BANG,
            _ => panic!("{name}: neither a symbol nor the bang"),
        });
        for (i, glyph) in held.iter().enumerate() {
            assert!(!held[..i].contains(glyph), "{}: as another's", NAMES[i].0);
        }
        assert_eq!(Sync::Paused.badge().0, Sync::Offline.badge().0);
    }
}
