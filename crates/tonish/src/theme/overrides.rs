//! The user's own colours over every scheme's, `theme.overrides`: each
//! side's set over that side of the scheme, before the shell takes its
//! colours from it and the other apps grow theirs.
//!
//! An override changes its own colour and nothing else: a surface over a
//! scheme's leaves its raised surface as the palette made it, since
//! making it again would tie the overrides to what the palette's file
//! leaves out, which the user can't see.

use renderer::Rgba;

use super::schemes::{BACKGROUND, FOREGROUND, Palette, Scheme};
use crate::config::{Overrides, Paint, Role, SideOverrides};

/// `scheme` with each side's overrides over that side.
pub fn apply(mut scheme: Scheme, overrides: &Overrides) -> Scheme {
    scheme.dark = side(scheme.dark, &overrides.dark);
    scheme.light = side(scheme.light, &overrides.light);
    scheme
}

/// `own` with `set` over it. Every colour is read from `own`, so that no
/// override reads another: `accent = "second", second = "accent"` swaps the
/// two.
fn side(own: Palette, set: &SideOverrides) -> Palette {
    let mut over = own.clone();
    for role in Role::ALL {
        let paint = set.get(role);
        if paint != Paint::Scheme {
            put(
                &mut over,
                role,
                paint.resolve(&own.theme, role.of(&own.theme)),
            );
        }
    }
    over
}

/// `role`'s colour in `p` set to `c`: in its theme, in the key the other
/// apps' colours grow from, as [`Keys::of`](super::schemes::Keys::of)
/// maps the theme onto the keys, in the picker's marks, and for the text
/// and the surface in the terminal's, which would otherwise keep a
/// palette's own terminal colours under them.
fn put(p: &mut Palette, role: Role, c: Rgba) {
    let (t, k) = (&mut p.theme, &mut p.keys);
    match role {
        Role::Accent => (t.primary, k.primary) = (c, c),
        Role::Second => (t.secondary, k.tertiary) = (c, c),
        Role::Alert => (t.alert, k.secondary, p.marks[1]) = (c, c, c),
        Role::Good => (t.good, p.marks[0]) = (c, c),
        Role::Bad => (t.bad, k.error, p.marks[2]) = (c, c, c),
        Role::Text => {
            (t.on_surface, k.on_surface) = (c, c);
            p.terminal.direct[FOREGROUND] = Some(c);
        }
        Role::Surface => {
            (t.surface, k.surface) = (c, c);
            p.terminal.direct[BACKGROUND] = Some(c);
        }
        Role::Raised => (t.raised, k.surface_container) = (c, c),
        Role::Shadow => (t.shadow, k.shadow) = (c, c),
        Role::Outline => (t.outline, k.outline_variant) = (c, c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::roles::{expand, faint_terminal};
    use crate::theme::schemes::{Keys, read_in};

    /// A side's set with `set`'s overrides, and the scheme's own colour
    /// for every other.
    fn side_with(set: &[(Role, Paint)]) -> SideOverrides {
        let paint = |role| {
            (set.iter())
                .find(|(r, _)| *r == role)
                .map_or(Paint::Scheme, |p| p.1)
        };
        SideOverrides {
            accent: paint(Role::Accent),
            second: paint(Role::Second),
            alert: paint(Role::Alert),
            good: paint(Role::Good),
            bad: paint(Role::Bad),
            text: paint(Role::Text),
            surface: paint(Role::Surface),
            raised: paint(Role::Raised),
            shadow: paint(Role::Shadow),
            outline: paint(Role::Outline),
        }
    }

    fn overrides(dark: &[(Role, Paint)], light: &[(Role, Paint)]) -> Overrides {
        Overrides {
            dark: side_with(dark),
            light: side_with(light),
        }
    }

    /// tonish's own scheme, whose `secondary` key is a colour of its own
    /// rather than its alert, which [`Keys::of`] would make it, and whose
    /// terminal has colours of its own.
    fn tonish() -> Scheme {
        read_in(&[], None).swap_remove(0)
    }

    /// The keys that [`Keys::of`] takes from the theme as they are, each of
    /// which an override of its colour sets.
    fn copied(k: &Keys) -> [Rgba; 9] {
        [
            k.primary,
            k.secondary,
            k.tertiary,
            k.error,
            k.surface,
            k.on_surface,
            k.surface_container,
            k.outline_variant,
            k.shadow,
        ]
    }

    /// The keys [`Keys::of`] makes from the theme's colours.
    fn made(k: &Keys) -> [Rgba; 7] {
        [
            k.on_primary,
            k.on_secondary,
            k.on_tertiary,
            k.on_error,
            k.on_surface_variant,
            k.hover,
            k.on_hover,
        ]
    }

    /// Each colour on each side, overridden alone: the colour takes the
    /// override, and so do the key the apps grow it from, its mark and its
    /// terminal colour, while the side's other colours, the keys made from
    /// them, and the other side stay the scheme's.
    #[test]
    fn an_override_replaces_its_colour_on_its_side_alone() {
        let own = tonish();
        let c = Rgba::from_hex(0x123456, 1.0);
        for light in [false, true] {
            for role in Role::ALL {
                let set = [(role, Paint::Own(c))];
                let o = if light {
                    overrides(&[], &set)
                } else {
                    overrides(&set, &[])
                };
                let over = apply(own.clone(), &o);
                let (was, side) = (own.side(light), over.side(light));
                let t = &side.theme;
                for other in Role::ALL {
                    let want = if other == role {
                        c
                    } else {
                        other.of(&was.theme)
                    };
                    assert_eq!(other.of(t), want, "{role:?} {light}: {other:?}");
                }
                assert_eq!(t.light, light);
                let (before, after) = (copied(&Keys::of(&was.theme)), copied(&Keys::of(t)));
                let mut keys = copied(&was.keys);
                for (i, key) in keys.iter_mut().enumerate() {
                    if before[i] != after[i] {
                        *key = c;
                    }
                }
                assert_eq!(copied(&side.keys), keys, "{role:?} {light}");
                assert_eq!(made(&side.keys), made(&was.keys), "{role:?} {light}");
                assert_eq!(side.marks, [t.good, t.alert, t.bad], "{role:?} {light}");
                let mut terminal = was.terminal.clone();
                if role == Role::Text {
                    terminal.direct[FOREGROUND] = Some(c);
                }
                if role == Role::Surface {
                    terminal.direct[BACKGROUND] = Some(c);
                }
                assert_eq!(side.terminal, terminal, "{role:?} {light}");
                assert_eq!(over.side(!light), own.side(!light), "{role:?} {light}");
            }
        }
    }

    #[test]
    fn every_override_at_scheme_gives_the_scheme_back() {
        let none = overrides(&[], &[]);
        for scheme in read_in(&[], None) {
            assert_eq!(apply(scheme.clone(), &none), scheme, "{}", scheme.name);
        }
    }

    /// Accent and second swapped, and the outline set to the accent, which
    /// is the scheme's accent rather than the second that overrides it.
    #[test]
    fn an_override_to_a_role_takes_the_scheme_s_own_colour_of_it() {
        let own = tonish();
        let set = [
            (Role::Accent, Paint::Role(Role::Second)),
            (Role::Second, Paint::Role(Role::Accent)),
            (Role::Outline, Paint::Role(Role::Accent)),
        ];
        let over = apply(own.clone(), &overrides(&set, &set));
        for light in [false, true] {
            let (was, t) = (&own.side(light).theme, &over.side(light).theme);
            assert_eq!(t.primary, was.secondary, "{light}");
            assert_eq!(t.secondary, was.primary, "{light}");
            assert_eq!(t.outline, was.primary, "{light}");
            assert_ne!(was.primary, was.secondary);
        }
    }

    /// The apps' background and the terminal's are the surface's override,
    /// and their text the text's, even over a palette whose terminal has a
    /// background and a text of its own.
    #[test]
    fn a_background_override_is_the_apps_background_and_the_terminal_s() {
        let mut own = tonish();
        own.light = faint_terminal();
        let (surface, text) = (Rgba::from_hex(0x000000, 1.0), Rgba::from_hex(0xffffff, 1.0));
        assert!(own.light.terminal.direct[BACKGROUND].is_some_and(|b| b != surface));
        assert!(own.light.terminal.direct[FOREGROUND].is_some_and(|f| f != text));
        let set = [
            (Role::Surface, Paint::Own(surface)),
            (Role::Text, Paint::Own(text)),
        ];
        let roles = expand(&apply(own, &overrides(&[], &set)).light, false);
        for name in ["background", "surface", "terminal_background"] {
            assert_eq!(roles.get(name), Some(surface), "{name}");
        }
        for name in ["on_background", "on_surface", "terminal_foreground"] {
            assert_eq!(roles.get(name), Some(text), "{name}");
        }
    }
}
