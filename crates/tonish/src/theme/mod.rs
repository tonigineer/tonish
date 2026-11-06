use renderer::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub primary: Rgba,
    pub surface: Rgba,
    pub on_surface: Rgba,
    pub outline: Rgba,
}

impl Theme {
    pub fn builtin() -> Self {
        Self {
            primary: Rgba::from_hex(0xc9a96e, 1.0),
            surface: Rgba::from_hex(0x111318, 1.0),
            on_surface: Rgba::from_hex(0xe8e3d8, 1.0),
            outline: Rgba::from_hex(0x3a3e48, 1.0),
        }
    }

    /// Every colour at opacity `a`, for what is drawn with the theme as it
    /// fades in or out.
    pub fn faded(&self, a: f32) -> Self {
        Self {
            primary: self.primary.alpha(a),
            surface: self.surface.alpha(a),
            on_surface: self.on_surface.alpha(a),
            outline: self.outline.alpha(a),
        }
    }
}
