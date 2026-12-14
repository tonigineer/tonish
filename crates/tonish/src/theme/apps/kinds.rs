//! The kinds of theme tonish writes for the editors that take a theme for
//! each side, Zed and Code, and their names: each kind in dark and light,
//! which the user names in the editor's settings, and which the editor
//! follows with the desktop's light or dark.

/// A kind of theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    /// The template's own colours.
    Normal,
    /// For a compositor that blurs what is behind a window: its parts in
    /// one tint, and the popups nearly solid, to stay readable. Zed's
    /// alone: Code's main window is always opaque, so that a transparent
    /// theme of Code's could be no clearer than its Modern, one colour
    /// without lines.
    Transparent,
    /// Every part of the window in the editor's own background, with no
    /// lines between the parts, a faint tint of the text for what is
    /// hovered, and the popups in their own colours, to stand out. Zed's is
    /// made from its plain theme, and Code's adapted from Code's own Dark
    /// Modern and Light Modern.
    Modern,
}

impl Kind {
    /// The theme's name in the light side where `light`, else in the dark,
    /// as the editor's settings name it, such as "tonish Modern Light".
    pub(super) fn name(self, light: bool) -> String {
        let side = if light { "Light" } else { "Dark" };
        match self {
            Self::Normal => format!("tonish {side}"),
            Self::Transparent => format!("tonish Transparent {side}"),
            Self::Modern => format!("tonish Modern {side}"),
        }
    }
}
