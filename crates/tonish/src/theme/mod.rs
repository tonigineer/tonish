pub(crate) mod apps;
pub mod overrides;
pub mod roles;
pub mod schemes;
pub mod skwd_wall;

use std::time::Duration;

use renderer::Rgba;

/// How long one scheme takes to cross over into another, as in pleama, and
/// a colour on the bar into the next as what it shows changes.
pub(crate) const FADE: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub primary: Rgba,
    pub surface: Rgba,
    /// A background a step from `surface` toward the text, Noctalia's
    /// mSurfaceVariant.
    pub raised: Rgba,
    /// Noctalia's mShadow, which many of its palettes set to the surface
    /// itself rather than to something darker.
    pub shadow: Rgba,
    pub on_surface: Rgba,
    pub outline: Rgba,
    /// A second accent, which sets a mode apart, such as the launcher's
    /// command line.
    pub secondary: Rgba,
    /// A warning's colour, amber in most schemes, which the launcher's run
    /// mode takes.
    pub alert: Rgba,
    /// A good and a bad mark's colours, green and red in most schemes,
    /// which the traffic's ping takes, with `alert` between them.
    pub good: Rgba,
    pub bad: Rgba,
    /// Whether it is a scheme's light side. The scheme picker draws every
    /// scheme on the same side.
    pub light: bool,
}

/// A frame or a screen's corners in this colour take the scheme's surface
/// instead, so that they stay one with the bar whatever the scheme. It
/// needn't be any scheme's surface, tonish's own included, but it must stay
/// the frame colour that `config.rs` and `default-config.luau` ship and
/// the settings offer as Bar, since the users' settings files hold it.
const BAR: Rgba = Rgba {
    r: 0x11,
    g: 0x13,
    b: 0x18,
    a: 255,
};

impl Theme {
    /// A colour a setting names: one of the scheme's by its role, "accent",
    /// "second", "alert", "good", "bad", or a background's, "surface",
    /// "raised", "shadow" or "outline", which follows the scheme, or its
    /// own, #rrggbb.
    pub fn role(&self, text: &str) -> Option<Rgba> {
        use crate::config::Role;
        // Not the text's, which each caller gives in a way of its own, as
        // `icons::symbols::ink` gives it a little faint.
        match Role::named(text).filter(|&r| r != Role::Text) {
            Some(role) => Some(role.of(self)),
            None => crate::config::parse_color(text),
        }
    }

    pub fn builtin() -> Self {
        schemes::tonish().dark.theme.clone()
    }

    /// `color` from the settings, the scheme's surface where it is the
    /// shipped colour of the frame.
    pub fn or_surface(&self, color: Rgba) -> Rgba {
        if color == BAR { self.surface } else { color }
    }

    /// Every colour at opacity `a`, in place of its own.
    pub fn faded(&self, a: f32) -> Self {
        Self {
            primary: self.primary.alpha(a),
            surface: self.surface.alpha(a),
            raised: self.raised.alpha(a),
            shadow: self.shadow.alpha(a),
            on_surface: self.on_surface.alpha(a),
            outline: self.outline.alpha(a),
            secondary: self.secondary.alpha(a),
            alert: self.alert.alpha(a),
            good: self.good.alpha(a),
            bad: self.bad.alpha(a),
            light: self.light,
        }
    }

    /// `t` of the way from `self` to `to`, as one scheme crosses over into
    /// another.
    pub fn toward(&self, to: &Theme, t: f32) -> Self {
        let m = |a: Rgba, b: Rgba| a.mix(b, t);
        Self {
            primary: m(self.primary, to.primary),
            surface: m(self.surface, to.surface),
            raised: m(self.raised, to.raised),
            shadow: m(self.shadow, to.shadow),
            on_surface: m(self.on_surface, to.on_surface),
            outline: m(self.outline, to.outline),
            secondary: m(self.secondary, to.secondary),
            alert: m(self.alert, to.alert),
            good: m(self.good, to.good),
            bad: m(self.bad, to.bad),
            light: if t < 0.5 { self.light } else { to.light },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_over_starts_at_one_theme_and_ends_at_the_other() {
        let tonish = schemes::named(schemes::TONISH);
        let (dark, light) = (tonish.dark.theme, tonish.light.theme);
        assert_eq!(dark.toward(&light, 0.0), dark);
        assert_eq!(dark.toward(&light, 1.0), light);
        let half = dark.toward(&light, 0.5);
        assert!(half.surface.r > dark.surface.r && half.surface.r < light.surface.r);
    }

    #[test]
    fn a_role_names_one_of_the_scheme_s_colours_and_a_hex_one_of_its_own() {
        let t = Theme::builtin();
        assert_eq!(t.role("accent"), Some(t.primary));
        assert_eq!(t.role("second"), Some(t.secondary));
        assert_eq!(t.role("alert"), Some(t.alert));
        assert_eq!(t.role("surface"), Some(t.surface));
        assert_eq!(t.role("raised"), Some(t.raised));
        assert_eq!(t.role("shadow"), Some(t.shadow));
        assert_eq!(t.role("outline"), Some(t.outline));
        assert_eq!(t.role("#ff0000"), Some(Rgba::from_hex(0xff0000, 1.0)));
        assert_eq!(t.role("lilac"), None);
    }

    #[test]
    fn the_shipped_frame_colour_takes_the_scheme_s_surface() {
        let light = schemes::named(schemes::TONISH).light.theme;
        assert_eq!(light.or_surface(BAR), light.surface);
        let red = Rgba::from_hex(0xff0000, 1.0);
        assert_eq!(light.or_surface(red), red);
    }
}
