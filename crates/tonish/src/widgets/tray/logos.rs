//! Which logo the tray draws for an app, by the title its item gives, and
//! the state of its sync that the logo wears as a badge, by the icon its
//! item names.

use super::sni::Look;
use crate::icons::logos::Logo;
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

/// The state the app of `logo` names by its icon: Nextcloud's alone, by
/// the icon's name, or its file's where the app brings a folder of its
/// own icons. No other app's names are known, and a name that isn't one
/// of Nextcloud's leaves the logo plain.
pub(super) fn sync(logo: Logo, look: &Look) -> Option<Sync> {
    let (Logo::Nextcloud, Look::Named(name)) = (logo, look) else {
        return None;
    };
    let file = name.rsplit('/').next().unwrap_or(name);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    (NEXTCLOUD.iter()).find_map(|&(end, state)| stem.ends_with(end).then_some(state))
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
    use crate::icons::pixels::{Format, Pixels};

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
    fn a_name_it_does_not_know_pixels_and_another_app_have_no_state() {
        for name in ["", "nextcloud", "state-info", "state-ok-dark"] {
            assert_eq!(sync(Logo::Nextcloud, &named(name)), None, "{name}");
        }
        let pixels = Pixels::new((1, 1), 4, Format::Argb, vec![255; 4]).unwrap();
        assert_eq!(sync(Logo::Nextcloud, &Look::Pixels(pixels)), None);
        assert_eq!(sync(Logo::Nextcloud, &Look::Nothing), None);
        assert_eq!(sync(Logo::Steam, &named("state-ok")), None);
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
