//! The settings of how everything looks: the theme, the bar, the panels,
//! the frame and the monitor's corners, the font, the settings' window and
//! its controls, the icons and the figures in the corner.

use std::collections::BTreeMap;

use renderer::{Point, Rgba};
use serde::Deserialize;

use crate::icons::sets::IconSet;
use crate::icons::symbols::IconStyle;
use crate::looks::Look;
use crate::panel::Orientation;

use super::*;

/// The colours: a scheme by its name, in its light or its dark, and the
/// user's own, which the settings' window offers beside the scheme's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeSetting {
    pub scheme: String,
    pub mode: Mode,
    #[serde(deserialize_with = "palette")]
    pub palette: Palette,
    /// The picture the settings' pictures of the desktop show, or blank for
    /// the one the wallpaper program that runs shows.
    pub wallpaper: String,
    pub apps: AppColours,
    pub overrides: Overrides,
}

/// The user's own colours, which colour nothing themselves: the sheet of
/// colours in the settings' window offers them, and keeps them here.
#[derive(Clone, Debug, PartialEq)]
pub enum Palette {
    /// One list, as tonish kept it up to 0.17: the colours of whichever
    /// scheme is set, so that a file from then still offers them. The
    /// window writes them as that scheme's own once it changes them.
    Every(Vec<Rgba>),
    /// Each scheme's, by the name `theme.scheme` has for it.
    Each(BTreeMap<String, Vec<Rgba>>),
}

impl Palette {
    /// The colours `scheme` has.
    pub fn of(&self, scheme: &str) -> &[Rgba] {
        match self {
            Palette::Every(colours) => colours,
            Palette::Each(named) => named.get(scheme).map_or(&[], Vec::as_slice),
        }
    }
}

/// The user's own colours over every scheme's, a set for each side, since
/// a surface meant for a dark side would lie under a light side's dark
/// text. [`theme::overrides`](crate::theme::overrides) applies them.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    pub dark: SideOverrides,
    pub light: SideOverrides,
}

impl Overrides {
    pub fn side(&self, light: bool) -> &SideOverrides {
        if light { &self.light } else { &self.dark }
    }
}

/// One side's override of each of the scheme's colours, by the words of
/// [`Role`]: "scheme" keeps the scheme's own, and a role's word takes the
/// scheme's own colour of that role, never another override.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideOverrides {
    #[serde(deserialize_with = "paint")]
    pub accent: Paint,
    #[serde(deserialize_with = "paint")]
    pub second: Paint,
    #[serde(deserialize_with = "paint")]
    pub alert: Paint,
    #[serde(deserialize_with = "paint")]
    pub good: Paint,
    #[serde(deserialize_with = "paint")]
    pub bad: Paint,
    #[serde(deserialize_with = "paint")]
    pub text: Paint,
    #[serde(deserialize_with = "paint")]
    pub surface: Paint,
    #[serde(deserialize_with = "paint")]
    pub raised: Paint,
    #[serde(deserialize_with = "paint")]
    pub shadow: Paint,
    #[serde(deserialize_with = "paint")]
    pub outline: Paint,
}

impl SideOverrides {
    pub fn get(&self, role: Role) -> Paint {
        match role {
            Role::Accent => self.accent,
            Role::Second => self.second,
            Role::Alert => self.alert,
            Role::Good => self.good,
            Role::Bad => self.bad,
            Role::Text => self.text,
            Role::Surface => self.surface,
            Role::Raised => self.raised,
            Role::Shadow => self.shadow,
            Role::Outline => self.outline,
        }
    }
}

/// Which of the other apps tonish writes the scheme's colours into, and
/// keeps in step with it. Switched off, an app loses the files and the
/// line tonish gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppColours {
    pub gtk: bool,
    pub qt: bool,
    pub hyprland: bool,
    pub kitty: bool,
    pub btop: bool,
    pub cava: bool,
    pub yazi: bool,
    pub neovim: bool,
    pub lazygit: bool,
    pub vesktop: bool,
    pub zed: bool,
    pub code: bool,
    pub zen: bool,
    pub spicetify: bool,
    pub libreoffice: bool,
    pub luciole: bool,
}

/// Light or dark, or as the desktop prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Light,
    Dark,
}

/// How the controls in the settings' window look, each in one of the
/// families.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    pub slider: Look,
    pub toggle: Look,
    pub choice: Look,
}

/// How the settings' window opens.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsSettings {
    pub window: SettingsWindow,
}

/// How the settings' window asks to be shown: maximized, which a compositor
/// that has no such thing, as sway, shows as a normal window; filling the
/// monitor, on Hyprland on a special workspace of their own, where Escape
/// closes them; or as a window the compositor tiles or floats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsWindow {
    #[default]
    Maximized,
    Fullscreen,
    Normal,
}

/// Who draws tonish's icons and in which style, and the box, the colour and
/// the badges of those on the bar.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    pub set: IconSet,
    pub style: IconStyle,
    /// The box's side, in tonish's pixels, from 0 to 48; 0 for the font
    /// size.
    #[serde(deserialize_with = "icon_size")]
    pub size: f32,
    /// "text" or "dimmed", the text's colour at two strengths, one of the
    /// scheme's colours by its role, or one of its own.
    #[serde(deserialize_with = "icon_color")]
    pub color: String,
    pub badge_corner: BadgeCorner,
    pub badge_style: BadgeStyle,
    /// How round a badge's corners are, as a share of half its height, from
    /// 0, square, to 1, round: a share rather than pixels, so that a badge
    /// keeps its shape as `badge_size` and the bar change its size.
    #[serde(deserialize_with = "badge_roundness")]
    pub badge_roundness: f32,
    /// The line round an outlined badge, in tonish's pixels at the icons'
    /// size, from 0.5 to 3.
    #[serde(deserialize_with = "badge_outline")]
    pub badge_outline: f32,
    /// A badge on an icon's corner across, as a share of the icon's box,
    /// from 0.3 to 0.7.
    #[serde(deserialize_with = "badge_size")]
    pub badge_size: f32,
    /// The ring of the bar's colour round each badge, in tonish's pixels at
    /// the icons' size, from 0 to 3; 0 leaves it out.
    #[serde(deserialize_with = "badge_border")]
    pub badge_border: f32,
    /// How far past its corner a badge sits, across and down, in tonish's
    /// pixels at the icons' size, from −3 to 6; below 0, onto the icon.
    #[serde(deserialize_with = "badge_offset")]
    pub badge_offset: f32,
    pub badge_colors: BadgeColors,
}

/// The corner of its icon that every badge sits on, the first of several
/// on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// How a badge shows its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BadgeStyle {
    /// A disc in the colour, what it holds cut out of it.
    Filled,
    /// A line in the colour round the bar's, what it holds in the colour.
    Outlined,
    /// What it holds alone, in the colour, as large as the disc.
    Symbol,
}

/// Each badge's colour by what it means, "scheme" taking the scheme's colour
/// of that meaning, as `widgets::icon_badge::color` has it. The shipped
/// file gives them tonish's own colours rather than "scheme": on a scheme
/// whose colours lie near one another, the scheme's would make every badge
/// alike.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BadgeColors {
    #[serde(deserialize_with = "paint")]
    pub vpn: Paint,
    #[serde(deserialize_with = "paint")]
    pub tailnet: Paint,
    #[serde(deserialize_with = "paint")]
    pub device: Paint,
    #[serde(deserialize_with = "paint")]
    pub news: Paint,
    #[serde(deserialize_with = "paint")]
    pub unseen: Paint,
    #[serde(deserialize_with = "paint")]
    pub power_under: Paint,
    #[serde(deserialize_with = "paint")]
    pub power_over: Paint,
    #[serde(deserialize_with = "paint")]
    pub awake: Paint,
    #[serde(deserialize_with = "paint")]
    pub battery_charging: Paint,
    #[serde(deserialize_with = "paint")]
    pub battery_low: Paint,
    #[serde(deserialize_with = "paint")]
    pub battery_full: Paint,
    #[serde(deserialize_with = "paint")]
    pub battery_held: Paint,
    #[serde(deserialize_with = "paint")]
    pub synced: Paint,
    #[serde(deserialize_with = "paint")]
    pub syncing: Paint,
    /// A sync that is paused or offline.
    #[serde(deserialize_with = "paint")]
    pub sync_held: Paint,
    #[serde(deserialize_with = "paint")]
    pub sync_warning: Paint,
    #[serde(deserialize_with = "paint")]
    pub sync_error: Paint,
}

fn icon_color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    color_word(String::deserialize(d)?, &ICON_COLORS)
}

/// The text on the bar and on every panel, in a family and a weight as
/// fontconfig picks a file for them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    #[serde(deserialize_with = "family")]
    pub family: String,
    /// The bar's text, in logical pixels to the em, which the clock's panel
    /// and its hover grow with.
    #[serde(deserialize_with = "font_size")]
    pub size: f32,
    /// As CSS numbers weights, 400 regular and 700 bold.
    #[serde(deserialize_with = "weight")]
    pub weight: u16,
}

/// The shadow under the bar, every panel, every badge and the menus over a
/// panel, one for all of them, as one light would cast them, so that a
/// panel's matches the bar it opens from. Its lengths are in tonish's
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    /// The opacity of its black at its darkest, from 0 to 1.
    #[serde(deserialize_with = "shadow_strength")]
    pub strength: f32,
    /// How wide its edge fades, centred on the edge of what casts it.
    #[serde(deserialize_with = "shadow_softness")]
    pub softness: f32,
    /// The way it falls, in degrees from straight down: 90 to the right
    /// and -90 to the left.
    #[serde(deserialize_with = "shadow_direction")]
    pub direction: f32,
    /// How far it falls that way.
    #[serde(deserialize_with = "shadow_distance")]
    pub distance: f32,
}

impl Shadow {
    /// Whether it shows at all: a strength below half a step of a colour's
    /// opacity draws nothing.
    pub fn casts(&self) -> bool {
        self.color().a > 0
    }

    /// How far it falls from what casts it, with y down the monitor.
    pub fn offset(&self) -> Point {
        let (sin, cos) = self.direction.to_radians().sin_cos();
        Point::new(sin * self.distance, cos * self.distance)
    }

    pub fn color(&self) -> Rgba {
        Rgba::from_hex(0x000000, self.strength)
    }

    /// As strong as `share` of it, from 0 to 1, for what casts a fainter
    /// one, as a hover does at [`hover.shadow`](HoverLook::shadow), or one
    /// that fades with what casts it.
    pub fn faded(&self, share: f32) -> Shadow {
        Shadow {
            strength: self.strength * share.clamp(0.0, 1.0),
            ..*self
        }
    }

    /// How far past a box it shows on the side whose outward normal is
    /// `side`, in whole pixels: half its softness, and as far as it falls
    /// that way.
    pub fn reach(&self, side: Point) -> u32 {
        if !self.casts() {
            return 0;
        }
        let o = self.offset();
        let toward = (o.x * side.x + o.y * side.y).max(0.0);
        (self.softness / 2.0 + toward).ceil() as u32
    }

    /// How far it falls past a surface's box on each side, in the
    /// protocol's order, as [`SurfaceSpec::shade`](engine::SurfaceSpec::shade)
    /// takes it, for a surface anchored to `anchor` with `margin`. Toward an
    /// edge it is anchored to, no further than its margin there, which the
    /// band would take below 0: a surface against its edge gets none there.
    /// Anchored to neither end of an axis, the larger of the two on both,
    /// so that the compositor still centres its box.
    pub fn band(
        &self,
        anchor: engine::Anchor,
        margin: (i32, i32, i32, i32),
    ) -> (u32, u32, u32, u32) {
        band(|side| self.reach(side), anchor, margin)
    }
}

/// How far a surface anchored to `anchor` with `margin` draws past its box
/// on each side, in the protocol's order, for what reaches `reach` past it
/// on the side with that outward normal, as [`Shadow::band`] has it.
pub fn band(
    reach: impl Fn(Point) -> u32,
    anchor: engine::Anchor,
    margin: (i32, i32, i32, i32),
) -> (u32, u32, u32, u32) {
    let reach = |x: f32, y: f32| reach(Point::new(x, y));
    let axis = |(start, end): (engine::Anchor, engine::Anchor),
                (r0, r1): (u32, u32),
                (m0, m1): (i32, i32)| {
        let near = |r: u32, m: i32| r.min(m.max(0) as u32);
        match (anchor.contains(start), anchor.contains(end)) {
            (false, false) => (r0.max(r1), r0.max(r1)),
            (a, b) => (
                if a { near(r0, m0) } else { r0 },
                if b { near(r1, m1) } else { r1 },
            ),
        }
    };
    let (t, b, l, r) = (
        engine::Anchor::TOP,
        engine::Anchor::BOTTOM,
        engine::Anchor::LEFT,
        engine::Anchor::RIGHT,
    );
    let (top, bottom) = axis(
        (t, b),
        (reach(0.0, -1.0), reach(0.0, 1.0)),
        (margin.0, margin.2),
    );
    let (left, right) = axis(
        (l, r),
        (reach(-1.0, 0.0), reach(1.0, 0.0)),
        (margin.3, margin.1),
    );
    (top, right, bottom, left)
}

/// The glow round the line that [`Config::border`](super::Config::border)
/// draws: a band of colour that fades out from the line over what lies
/// beside it, on every line alike, so that a panel's glow runs on from the
/// bar's.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorderGlow {
    /// How far out from the line it fades to nothing, in tonish's pixels. 0
    /// draws none.
    #[serde(deserialize_with = "glow_width")]
    pub width: f32,
    /// Its opacity at the line, where it is strongest, from 0 to 1.
    #[serde(deserialize_with = "glow_strength")]
    pub strength: f32,
    /// `Paint::Scheme` is the line's own colour, its gradient included.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
}

impl BorderGlow {
    /// Whether it shows at all: without a width, or at a strength below
    /// half a step of a colour's opacity, it draws nothing.
    pub fn shows(&self) -> bool {
        self.width > 0.0 && Rgba::from_hex(0, self.strength).a > 0
    }

    /// How far past the line it shows, in whole pixels, which a surface
    /// has to have room for.
    pub fn reach(&self) -> u32 {
        if self.shows() {
            self.width.ceil() as u32
        } else {
            0
        }
    }
}

/// The second colour of the line that [`Config::border`](super::Config::border)
/// draws, which then runs from [`Config::border_color`](super::Config::border_color)
/// to it across the monitor, so that every surface's part of the line
/// agrees with its neighbours'.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorderGradient {
    pub on: bool,
    /// `Paint::Scheme` is the scheme's accent.
    #[serde(deserialize_with = "paint")]
    pub to: Paint,
    /// The way it runs, in degrees, as [`Shadow::direction`] counts them: 0
    /// down the monitor and 90 to the right.
    #[serde(deserialize_with = "gradient_angle")]
    pub angle: f32,
}

/// The pulse of the line that [`Config::border`](super::Config::border)
/// draws: at what its switches name, every line takes its colour, with a
/// glow that swells and fades, so that something that happened shows on
/// whatever the eyes are on.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorderPulse {
    /// At a notification that shows, which do-not-disturb holds none back
    /// of.
    pub notification: bool,
    /// At a window that asks for attention, which only Hyprland tells of.
    pub urgent: bool,
    /// `Paint::Scheme` is the scheme's alert.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    /// From its start until the line is as it was, in seconds.
    #[serde(deserialize_with = "pulse_duration")]
    pub duration: f32,
    /// How far out from the line its glow fades to nothing at its widest,
    /// in tonish's pixels. 0 colours the line alone.
    #[serde(deserialize_with = "pulse_width")]
    pub width: f32,
}

impl BorderPulse {
    /// Whether anything starts it.
    pub fn on(&self) -> bool {
        self.notification || self.urgent
    }

    /// How far past the line its glow shows at its widest, in whole pixels,
    /// which a surface has to have room for, as [`BorderGlow::reach`] is.
    pub fn reach(&self) -> u32 {
        if self.on() {
            self.width.ceil() as u32
        } else {
            0
        }
    }
}

/// The lights that run round the line that
/// [`Config::border`](super::Config::border) draws: streaks with fading
/// tails, at an even speed along the monitor's outline.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorderLight {
    /// How many run, evenly apart, a whole number. 0 draws none.
    #[serde(deserialize_with = "light_count")]
    pub count: f32,
    /// `Paint::Scheme` is the scheme's text.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    /// From a light's head to where its tail has faded to nothing, in
    /// tonish's pixels.
    #[serde(deserialize_with = "light_length")]
    pub length: f32,
    /// In tonish's pixels a second.
    #[serde(deserialize_with = "light_speed")]
    pub speed: f32,
    /// The way they run round the monitor.
    pub clockwise: bool,
    /// In tonish's pixels. 0 is the line's own width.
    #[serde(deserialize_with = "light_width")]
    pub width: f32,
    /// How far out from a light its glow fades to nothing, in tonish's
    /// pixels. 0 draws none.
    #[serde(deserialize_with = "light_glow")]
    pub glow: f32,
    /// The most frames a second a surface is drawn at for a light alone.
    #[serde(deserialize_with = "light_fps")]
    pub fps: f32,
    /// Whether they run on battery too, where they stand still otherwise.
    pub on_battery: bool,
}

impl BorderLight {
    /// How many run.
    pub fn lights(&self) -> usize {
        self.count.round() as usize
    }

    /// How wide a light is on a line `border` wide.
    pub fn stroke(&self, border: f32) -> f32 {
        if self.width > 0.0 { self.width } else { border }
    }

    /// How far past a line `border` wide a light and its glow show, in
    /// whole pixels, which a surface has to have room for, as
    /// [`BorderGlow::reach`] is: a light wider than the line is so by half
    /// on either side of it.
    pub fn reach(&self, border: f32) -> u32 {
        if self.lights() == 0 {
            return 0;
        }
        let over = (self.stroke(border) - border).max(0.0) / 2.0;
        (over + self.glow).ceil() as u32
    }
}

/// The monitor's own corners, rounded over everything on it, as on a
/// screen whose glass is round there.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corners {
    /// Logical pixels; 0 leaves them square.
    #[serde(deserialize_with = "corner_radius")]
    pub radius: f32,
    #[serde(deserialize_with = "color")]
    pub color: Rgba,
    /// On the overlay layer, over a fullscreen window, rather than the top
    /// layer, under it.
    pub over_fullscreen: bool,
}

/// Logical pixels. Both at 0 leave the frame out, whatever its colour.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    #[serde(deserialize_with = "frame_width")]
    pub width: f32,
    /// Of its inside corners, and where it meets a bar that spans the
    /// monitor. A shorter bar curves into the frame with its own
    /// [`Bar::inverse_radius`].
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
    #[serde(deserialize_with = "color")]
    pub color: Rgba,
}

impl Frame {
    pub fn shown(&self) -> bool {
        self.width > 0.0 || self.inverse_radius > 0.0
    }
}

/// Hyprland's window looks, which tonish sets while `apply` is on
/// (`windows.rs`). Its sizes are in Hyprland's own logical pixels,
/// which tonish's `scale` leaves as they are.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HyprlandSettings {
    pub apply: bool,
    #[serde(deserialize_with = "window_border")]
    pub border_size: f32,
    /// Of the windows' corners, where no frame sets it.
    #[serde(deserialize_with = "window_rounding")]
    pub rounding: f32,
    /// Between the windows.
    #[serde(deserialize_with = "gaps_in")]
    pub gaps_in: f32,
    /// Between the windows and the monitor's edges, or what keeps room
    /// along them.
    #[serde(deserialize_with = "gaps_out")]
    pub gaps_out: f32,
    /// The scheme's accent where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub active_border: Paint,
    /// The scheme's surface where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub inactive_border: Paint,
    /// With a frame, the windows' corners run parallel to its inside ones,
    /// whatever `rounding` says.
    pub follow_frame: bool,
}

/// The figures in the top left corner. `tonish msg hud` overrides `show`
/// until a save changes it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hud {
    pub show: bool,
}

/// What a widget shows while the pointer rests on it, on a badge hanging
/// from the bar. Its sizes are in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoverLook {
    /// In seconds, how long the pointer rests before it shows.
    #[serde(deserialize_with = "hover_delay")]
    pub delay: f32,
    /// The form of every widget's hover, but for a widget whose look sets
    /// its own, as [`Config::hover_form`] has it.
    #[serde(deserialize_with = "hover_form")]
    pub form: HoverForm,
    pub style: HoverStyle,
    /// Its text, as a share of the bar's.
    #[serde(deserialize_with = "hover_size")]
    pub size: f32,
    /// Of the badge's far corners, cut to half its depth.
    #[serde(deserialize_with = "hover_radius")]
    pub radius: f32,
    /// Of the concave corners where the badge meets the bar, cut to its
    /// depth; 0 meets the bar square.
    #[serde(deserialize_with = "hover_inverse_radius")]
    pub inverse_radius: f32,
    /// The width of the line round an outlined badge, 0 for none.
    #[serde(deserialize_with = "hover_border")]
    pub border: f32,
    /// How strong its shadow is, as a share of [`Shadow::strength`], in
    /// every style, from 0, none, to 1.
    #[serde(deserialize_with = "hover_shadow")]
    pub shadow: f32,
    /// Its values in the scheme's colours, or all in its text's.
    pub colors: bool,
}

/// The form a hover takes, which every widget gives all three of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HoverForm {
    /// One line, every figure by its name.
    Line,
    /// A heading that names the thing, and a few rows of a label and a
    /// value.
    Card,
    /// The card, with pictures where they say more than a number.
    Pictures,
}

impl HoverForm {
    pub const ALL: [HoverForm; 3] = [HoverForm::Line, HoverForm::Card, HoverForm::Pictures];

    /// As the settings write it, under the constant `HoverForm.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            HoverForm::Line => "line",
            HoverForm::Card => "card",
            HoverForm::Pictures => "pictures",
        }
    }
}

/// How a hover's badge looks, and how it comes out of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HoverStyle {
    /// In the bar's colour, swelling out of it as a panel does.
    Drop,
    /// In the bar's colour, sliding out from behind its edge, with a line
    /// in the lead figure's colour along its far side.
    Underlined,
    /// Sliding out from behind the bar's edge, with a line round it.
    Outlined,
}

fn hover_delay<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    seconds("hover.delay", f32::deserialize(d)?)
}

fn hover_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("size", 0.6, 1.5, f32::deserialize(d)?)
}

fn hover_radius<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("radius", 0.0, 24.0, f32::deserialize(d)?)
}

fn hover_inverse_radius<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("inverse_radius", 0.0, 24.0, f32::deserialize(d)?)
}

fn hover_border<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 3.0, f32::deserialize(d)?)
}

fn hover_shadow<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("shadow", 0.0, 1.0, f32::deserialize(d)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    #[serde(deserialize_with = "orientation")]
    pub orientation: Orientation,
    #[serde(deserialize_with = "thickness")]
    pub thickness: f32,
    /// 0 spans the monitor. Shorter than [`SHORTEST`](crate::panel::SHORTEST)
    /// of the monitor's length along the bar, the bar is that long, which
    /// depends on the monitor, so the layout sees to it.
    #[serde(deserialize_with = "length")]
    pub length: f32,
    #[serde(deserialize_with = "gap")]
    pub gap: f32,
    /// Top left, top right, bottom right, bottom left, as CSS and
    /// [`RoundedRect`](renderer::RoundedRect) order them.
    #[serde(deserialize_with = "radius")]
    pub radius: [f32; 4],
    /// 0 leaves out the concave corners.
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
    pub hide: Hide,
}

/// When the bar hides by itself, folding into its edge and keeping no room
/// for windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hide {
    /// It stays as it is, until `tonish msg bar hide` asks.
    #[default]
    Never,
    /// While its monitor shows a tiled window that fills it on Hyprland,
    /// as [`Desktop::maximised`](crate::hyprland::Desktop::maximised)
    /// tells it.
    Maximised,
}

/// Where a widget's panel opens: at its widget on the bar, or docked to an
/// edge of the monitor, the frame's inside edge on that side or the
/// monitor's own without a frame, as a panel pulled there docks. A side the
/// bar lies along is the bar's, where a panel opens at its widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    /// At its widget on a bar along the top or the bottom, and for a bar
    /// down a side, at the top edge's end away from the bar, whatever
    /// [`Panels::along`] says.
    #[default]
    Auto,
    Widget,
    Top,
    Right,
    Bottom,
    Left,
}

/// Where along the edge [`Opens`] names a panel opens. At the start or the
/// end it sits in the corner there, against the edge across too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Along {
    Start,
    Middle,
    #[default]
    End,
}

/// What every panel that opens from the bar has in common. A panel always
/// touches the edge it hangs from, so it has no gap.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panels {
    /// In the order of [`Bar::radius`].
    #[serde(deserialize_with = "radius")]
    pub radius: [f32; 4],
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
    /// How long a panel stays where it opened once the pointer has gone
    /// from it, and from the bar where it hangs from the bar, in seconds; 0
    /// keeps it until a click elsewhere.
    #[serde(deserialize_with = "close_after")]
    pub close_after: f32,
    pub opens: Opens,
    /// Where the panel of a widget no bar of the monitor holds opens, as a
    /// message opens it; [`Opens::Auto`] is where [`Panels::opens`] has it.
    pub unheld: Opens,
    /// Only for an edge [`Panels::opens`] or [`Panels::unheld`] names.
    pub along: Along,
}

fn close_after<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    seconds("panel.close_after", f32::deserialize(d)?)
}
