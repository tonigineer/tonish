pub mod schemes;

use renderer::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub primary: Rgba,
    pub surface: Rgba,
    pub on_surface: Rgba,
    pub outline: Rgba,
    /// A second accent, which sets a mode apart, such as the launcher's
    /// command line.
    pub secondary: Rgba,
    /// A warning's colour, amber in most schemes, which the launcher's run
    /// mode takes.
    pub alert: Rgba,
    /// Whether it is a scheme's light side. The scheme picker draws every
    /// scheme on the same side.
    pub light: bool,
}

/// A frame or a screen's corners in this colour take the scheme's surface
/// instead, so that they stay one with the bar whatever the scheme. It must
/// stay the frame colour that `config.rs` and `default-config.luau` ship
/// and the settings offer as Bar, which is the built-in scheme's surface.
const BAR: Rgba = Rgba {
    r: 0x11,
    g: 0x13,
    b: 0x18,
    a: 255,
};

impl Theme {
    pub fn builtin() -> Self {
        schemes::tonish_dark()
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
            on_surface: self.on_surface.alpha(a),
            outline: self.outline.alpha(a),
            secondary: self.secondary.alpha(a),
            alert: self.alert.alpha(a),
            light: self.light,
        }
    }

    /// `t` of the way from `self` to `to`, as one scheme crosses over into
    /// another.
    pub fn toward(&self, to: &Theme, t: f32) -> Self {
        let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        let m = |a: Rgba, b: Rgba| Rgba {
            r: c(a.r, b.r),
            g: c(a.g, b.g),
            b: c(a.b, b.b),
            a: c(a.a, b.a),
        };
        Self {
            primary: m(self.primary, to.primary),
            surface: m(self.surface, to.surface),
            on_surface: m(self.on_surface, to.on_surface),
            outline: m(self.outline, to.outline),
            secondary: m(self.secondary, to.secondary),
            alert: m(self.alert, to.alert),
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
    fn the_shipped_frame_colour_takes_the_scheme_s_surface() {
        let light = schemes::named(schemes::TONISH).light.theme;
        assert_eq!(light.or_surface(BAR), light.surface);
        let red = Rgba::from_hex(0xff0000, 1.0);
        assert_eq!(light.or_surface(red), red);
    }
}
