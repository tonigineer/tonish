//! Which logo the tray draws for an app, by the title its item gives.

use crate::icons::logos::Logo;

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
