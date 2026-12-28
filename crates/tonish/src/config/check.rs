//! The checks a setting's value goes through as it is read, which make a
//! wrong one an error that names it.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use renderer::Rgba;
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::panel::Orientation;
use crate::theme::Theme;
use crate::widgets::clock;

use super::*;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Radius {
    Every(f32),
    Each(HashMap<String, f32>),
}

/// In the order of [`Bar::radius`].
pub(super) const CORNERS: [&str; 4] = ["top_left", "top_right", "bottom_right", "bottom_left"];

/// Sizes are cut to whole pixels, so a thickness under 1 would ask for size 0
/// along an axis the bar is not anchored on both sides of. That is a
/// layer-shell protocol error that gets tonish disconnected.
pub(super) fn thickness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let t = f32::deserialize(d)?;
    if t >= 1.0 {
        Ok(t)
    } else {
        Err(D::Error::custom(format!(
            "thickness {t} is less than 1 pixel"
        )))
    }
}

/// Between 0 and 1 the bar would get size 0 along its length, the same
/// protocol error as a thickness under 1.
pub(super) fn length<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let l = f32::deserialize(d)?;
    if l == 0.0 || l >= 1.0 {
        Ok(l)
    } else {
        Err(D::Error::custom(format!(
            "length {l} is neither 0 nor at least 1 pixel"
        )))
    }
}

/// One number for every corner, or a table of corners by name, so that
/// nobody has to remember an order. A corner the table leaves out is square
/// rather than the default, so that `{ bottom_left = 14, bottom_right = 14 }`
/// rounds those two alone. serde's own error for an untagged enum names
/// neither form, so this one does.
pub(super) fn radius<'de, D: Deserializer<'de>>(d: D) -> Result<[f32; 4], D::Error> {
    let corners = match Radius::deserialize(d).map_err(|_| {
        D::Error::custom(
            "radius takes one number for every corner, or a table of them, such as \
             { top_left = 12, top_right = 12 }",
        )
    })? {
        Radius::Every(r) => [r; 4],
        Radius::Each(mut named) => {
            let corners = CORNERS.map(|c| named.remove(c).unwrap_or(0.0));
            if let Some(other) = named.keys().min() {
                return Err(D::Error::custom(format!(
                    "radius has no corner `{other}`, only `top_left`, `top_right`, \
                     `bottom_right` and `bottom_left`"
                )));
            }
            corners
        }
    };
    for r in corners {
        not_negative::<D::Error>("radius", r)?;
    }
    Ok(corners)
}

/// serde's own error names the strings, which the shipped file doesn't use.
pub(super) fn orientation<'de, D: Deserializer<'de>>(d: D) -> Result<Orientation, D::Error> {
    Orientation::deserialize(d).map_err(|_| {
        let known: Vec<_> = ORIENTATION
            .iter()
            .map(|(c, _)| format!("Orientation.{c}"))
            .collect();
        D::Error::custom(format!("orientation takes {}", known.join(" or ")))
    })
}

/// As for `orientation`; and `HoverForm.Shell`, which a widget's look takes
/// for this one, is none of them here, where there is no other to follow.
pub(super) fn hover_form<'de, D: Deserializer<'de>>(d: D) -> Result<HoverForm, D::Error> {
    HoverForm::deserialize(d).map_err(|_| {
        let known: Vec<_> = (HOVER_FORM.iter())
            .map(|(c, _)| format!("HoverForm.{c}"))
            .collect();
        let (last, rest) = known.split_last().expect("there are forms");
        D::Error::custom(format!("form takes {} or {last}", rest.join(", ")))
    })
}

/// As for `orientation`.
pub(super) fn panel_shape<'de, D: Deserializer<'de>>(d: D) -> Result<PanelShape, D::Error> {
    PanelShape::deserialize(d).map_err(|_| {
        let known: Vec<_> = (PANEL_SHAPE.iter())
            .map(|(c, _)| format!("PanelShape.{c}"))
            .collect();
        let (last, rest) = known.split_last().expect("there are shapes");
        D::Error::custom(format!("shape takes {} or {last}", rest.join(", ")))
    })
}

/// The settings that are one number, each with the check that its error
/// names it by, as the script spells it, which is not always the field's
/// name.
macro_rules! numbers {
    ($($(#[$doc:meta])* fn $name:ident = $check:ident($($arg:expr),+);)*) => {$(
        $(#[$doc])*
        pub(super) fn $name<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
            $check($($arg,)+ f32::deserialize(d)?)
        }
    )*};
}

numbers! {
    fn border = not_negative("border");
    fn gap = not_negative("gap");
    fn inverse_radius = not_negative("inverse_radius");
    fn corner_radius = not_negative("radius");
    fn frame_width = not_negative("width");
    /// Hyprland's window looks, within what its own settings are of use
    /// at.
    fn window_border = within("border_size", 0.0, 10.0);
    fn window_rounding = within("rounding", 0.0, 40.0);
    fn gaps_in = within("gaps_in", 0.0, 40.0);
    fn gaps_out = within("gaps_out", 0.0, 60.0);
    fn font_size = at_least("size", 1.0);
    fn max_fps = not_negative("max_fps");
    /// 0 would never move, and leave a panel that never opens or closes.
    fn stiffness = at_least("stiffness", 1.0);
    /// 0 would never come to rest, and draw for good.
    fn damping = at_least("damping", 0.05);
    /// The liquid starts to narrow 14 pixels out, where the card leaves its
    /// edge, and a distance not well past that would leave it no way to
    /// narrow over before it parts.
    fn distance = at_least("distance", 20.0);
    fn thickness_share = not_negative("thickness");
    fn kick = not_negative("kick");
    fn amount = not_negative("amount");
    fn deform = within("deform", 0.0, 2.0);
    /// 0 would divide by it, and past 4 the drops still hang there when the
    /// next pull begins.
    fn viscosity = within("viscosity", 0.2, 4.0);
    fn spread = within("spread", 0.0, 2.0);
    /// Below, the drops end in a spike, and above, they are a swell too wide
    /// to have come from the bridge.
    fn roundness = within("roundness", 0.4, 2.0);
    fn height = not_negative("height");
    fn duration = not_negative("duration");
    fn reach = not_negative("reach");
    fn icon_size = within("size", 0.0, 48.0);
    fn badge_size = within("badge_size", 0.3, 0.7);
    fn badge_border = within("badge_border", 0.0, 3.0);
    fn badge_roundness = within("badge_roundness", 0.0, 1.0);
    /// Below half a pixel, no pixel of the line is more than half covered,
    /// and it is too faint to read as one.
    fn badge_outline = within("badge_outline", 0.5, 3.0);
    fn badge_offset = within("badge_offset", -3.0, 6.0);
    fn shadow_strength = within("strength", 0.0, 1.0);
    fn shadow_softness = within("softness", 0.0, 32.0);
    fn shadow_direction = within("direction", -180.0, 180.0);
    fn shadow_distance = within("distance", 0.0, 16.0);
    fn glow_width = within("width", 0.0, 32.0);
    fn glow_strength = within("strength", 0.0, 1.0);
    fn gradient_angle = within("angle", -180.0, 180.0);
    /// Shorter, and the line would flash rather than swell and fade.
    fn pulse_duration = within("duration", 0.2, 5.0);
    fn pulse_width = within("width", 0.0, 32.0);
    fn light_length = within("length", 20.0, 600.0);
    fn light_speed = within("speed", 50.0, 3000.0);
    fn light_width = within("width", 0.0, 8.0);
    fn light_glow = within("glow", 0.0, 32.0);
    fn light_fps = within("fps", 10.0, 160.0);
}

/// Lights are whole, and more than four leave no stretch of the line
/// without one.
pub(super) fn light_count<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let count = within("count", 0.0, 4.0, f32::deserialize(d)?)?;
    if count.fract() == 0.0 {
        Ok(count)
    } else {
        Err(D::Error::custom(format!(
            "count {count} is not a whole number"
        )))
    }
}

/// At 1 the bar would hold the card where it hangs, and it could never be
/// pulled off.
pub(super) fn pull<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("pull", 0.0, 0.9, f32::deserialize(d)?)
}

/// Below a half, the text of the settings' window gets too small to read,
/// and at 3 the least that window lays out for, 420 by 360, is already
/// 1260 by 1080 pixels, as high as a 1920 by 1080 monitor.
pub(super) fn scale<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("scale", 0.5, 3.0, f32::deserialize(d)?)
}

/// One that shows the time now, which a format jiff cannot read doesn't.
pub(super) fn time_format<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    format_checked(d, clock::check)
}

pub(super) fn hover_format<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    format_checked(d, clock::check_hover)
}

pub(super) fn holidays<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let text = String::deserialize(d)?;
    match clock::holidays::Holidays::parse(&text) {
        Ok(_) => Ok(text),
        Err(e) => Err(D::Error::custom(format!("holidays {text:?} {e}"))),
    }
}

pub(super) fn format_checked<'de, D: Deserializer<'de>>(
    d: D,
    check: fn(&str) -> Result<(), String>,
) -> Result<String, D::Error> {
    let format = String::deserialize(d)?;
    match check(&format) {
        Ok(()) => Ok(format),
        Err(e) => Err(D::Error::custom(format!("format {format:?} {e}"))),
    }
}

/// `#rrggbb`, or `#rrggbbaa` with its opacity, as CSS writes them.
pub(super) fn color<'de, D: Deserializer<'de>>(d: D) -> Result<Rgba, D::Error> {
    parsed_color(&String::deserialize(d)?)
}

/// Each of `texts` as [`color`] reads one, for a list whose length its
/// setting has checked.
pub(super) fn colors<E: Error>(texts: &[String]) -> Result<Vec<Rgba>, E> {
    texts.iter().map(|text| parsed_color(text)).collect()
}

fn parsed_color<E: Error>(text: &str) -> Result<Rgba, E> {
    parse_color(text)
        .ok_or_else(|| E::custom(format!("color {text:?} is neither #rrggbb nor #rrggbbaa")))
}

/// The most colours of their own the settings keep for a scheme, one line
/// of the sheet of colours in the settings' window, which a longer list
/// would make taller than a column.
pub const PALETTE: usize = 12;

/// What `theme.palette` takes, for the error of a value that is neither.
const PALETTES: &str = "a list of colours for each scheme by its name, such as \
                        { Nord = { \"#d9665a\" } }, or one list of colours";

/// Reads [`Palette`] by the table's own kind rather than as an untagged
/// enum, which is handed a scheme's empty table as a table of names, not
/// as a list, and so would refuse the scheme whose last colour the window
/// took out.
struct Palettes;

impl Palettes {
    /// At most [`PALETTE`], each as [`color`] reads one.
    fn list<E: Error>(texts: Vec<String>) -> Result<Vec<Rgba>, E> {
        if texts.len() > PALETTE {
            return Err(E::custom(format!(
                "palette has {} colours, more than {PALETTE}",
                texts.len()
            )));
        }
        colors(&texts)
    }

    fn neither<E: Error>(_: E) -> E {
        E::custom(format!("palette takes {PALETTES}"))
    }
}

impl<'de> Visitor<'de> for Palettes {
    type Value = Palette;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(PALETTES)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Palette, A::Error> {
        let mut texts = Vec::new();
        while let Some(text) = seq.next_element().map_err(Self::neither)? {
            texts.push(text);
        }
        Ok(Palette::Every(Self::list(texts)?))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Palette, A::Error> {
        let mut named = BTreeMap::new();
        while let Some((scheme, texts)) = map.next_entry().map_err(Self::neither)? {
            named.insert(scheme, Self::list(texts)?);
        }
        Ok(Palette::Each(named))
    }
}

/// A list for each scheme by its name, or one list, each of at most
/// [`PALETTE`] colours as [`color`] reads one.
pub(super) fn palette<'de, D: Deserializer<'de>>(d: D) -> Result<Palette, D::Error> {
    d.deserialize_any(Palettes)
}

/// The words `icons.color` takes besides a colour of its own, which
/// [`crate::icons::symbols::ink`] reads, and so does every setting that
/// takes `icons.color`'s colours.
pub(super) const ICON_COLORS: [&str; 5] = ["text", "dimmed", "accent", "second", "alert"];

/// `text` where it is one of `words` or a colour of its own, as #rrggbb.
pub(super) fn color_word<E: Error>(text: String, words: &[&str]) -> Result<String, E> {
    if words.contains(&text.as_str()) || parse_color(&text).is_some() {
        return Ok(text);
    }
    Err(no_color(&text, words))
}

/// The error for `text`, which is none of `words` and no colour of its
/// own.
fn no_color<E: Error>(text: &str, words: &[&str]) -> E {
    let quoted: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
    let (last, rest) = quoted.split_last().expect("a colour names a word");
    E::custom(format!(
        "color {text:?} is none of {} and {last}, nor #rrggbb",
        rest.join(", ")
    ))
}

/// A colour setting that may follow the scheme, as the traffic's and the
/// updates' colours are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Paint {
    /// The colour the setting's place takes from the scheme, such as the
    /// accent for upload.
    #[default]
    Scheme,
    /// One of the scheme's colours by its role, whatever the place, which
    /// follows the scheme as it changes, as a hex copied from it wouldn't.
    Role(Role),
    Own(Rgba),
}

/// The scheme's colours a [`Paint`] can name, by the words the settings
/// write: [`Theme::role`]'s, and the text's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Accent,
    Second,
    Alert,
    Good,
    Bad,
    Text,
    Surface,
    Raised,
    Shadow,
    Outline,
}

impl Role {
    pub const ALL: [Role; 10] = [
        Role::Accent,
        Role::Second,
        Role::Alert,
        Role::Good,
        Role::Bad,
        Role::Text,
        Role::Surface,
        Role::Raised,
        Role::Shadow,
        Role::Outline,
    ];

    /// The role `word` names, as the settings write it.
    pub fn named(word: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Role::Accent => "accent",
            Role::Second => "second",
            Role::Alert => "alert",
            Role::Good => "good",
            Role::Bad => "bad",
            Role::Text => "text",
            Role::Surface => "surface",
            Role::Raised => "raised",
            Role::Shadow => "shadow",
            Role::Outline => "outline",
        }
    }

    pub fn of(self, theme: &Theme) -> Rgba {
        match self {
            Role::Accent => theme.primary,
            Role::Second => theme.secondary,
            Role::Alert => theme.alert,
            Role::Good => theme.good,
            Role::Bad => theme.bad,
            Role::Text => theme.on_surface,
            Role::Surface => theme.surface,
            Role::Raised => theme.raised,
            Role::Shadow => theme.shadow,
            Role::Outline => theme.outline,
        }
    }
}

impl Paint {
    /// Its colour in `theme`, where the setting's place takes `scheme`
    /// from it.
    pub fn resolve(self, theme: &Theme, scheme: Rgba) -> Rgba {
        match self {
            Paint::Scheme => scheme,
            Paint::Role(role) => role.of(theme),
            Paint::Own(c) => c,
        }
    }
}

/// "scheme", a [`Role`]'s word, or a colour of its own.
pub(super) fn paint<'de, D: Deserializer<'de>>(d: D) -> Result<Paint, D::Error> {
    let text = String::deserialize(d)?;
    parse_paint(&text).ok_or_else(|| {
        let words: Vec<&str> = (["scheme"].into_iter())
            .chain(Role::ALL.map(Role::word))
            .collect();
        no_color(&text, &words)
    })
}

/// As the settings read a [`Paint`], for the settings' window, which sets
/// one.
pub fn parse_paint(text: &str) -> Option<Paint> {
    if text == "scheme" {
        return Some(Paint::Scheme);
    }
    match Role::named(text) {
        Some(role) => Some(Paint::Role(role)),
        None => parse_color(text).map(Paint::Own),
    }
}

/// A [`Paint`] as the settings write it.
pub fn paint_text(p: Paint) -> String {
    match p {
        Paint::Scheme => "scheme".into(),
        Paint::Role(role) => role.word().into(),
        Paint::Own(c) => color_text(c),
    }
}

/// As the settings read a colour, for the settings' window, which sets
/// one.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let hex = text.strip_prefix('#')?;
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Rgba::from_hex(value, 1.0)),
        8 => Some(Rgba::from_hex(value >> 8, (value & 0xff) as f32 / 255.0)),
        _ => None,
    }
}

/// `c` as the settings write it, the opacity only where it is not whole.
pub fn color_text(c: Rgba) -> String {
    let rgb = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    if c.a == 255 {
        rgb
    } else {
        format!("{rgb}{:02x}", c.a)
    }
}

pub(super) fn at_least<E: Error>(name: &str, least: f32, value: f32) -> Result<f32, E> {
    if value >= least {
        Ok(value)
    } else {
        Err(E::custom(format!("{name} {value} is less than {least}")))
    }
}

/// fontconfig would take an empty name for its default font, which hides a
/// family that was meant but left out.
pub(super) fn family<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let family = String::deserialize(d)?;
    if family.trim().is_empty() {
        Err(D::Error::custom("family is empty"))
    } else {
        Ok(family)
    }
}

/// CSS's range, which fontconfig maps onto its own scale.
pub(super) fn weight<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let w = f32::deserialize(d)?;
    if (1.0..=1000.0).contains(&w) {
        Ok(w.round() as u16)
    } else {
        Err(D::Error::custom(format!("weight {w} is outside 1 to 1000")))
    }
}

pub(super) fn within<E: Error>(name: &str, least: f32, most: f32, value: f32) -> Result<f32, E> {
    if (least..=most).contains(&value) {
        Ok(value)
    } else {
        Err(E::custom(format!(
            "{name} {value} is outside {least} to {most}"
        )))
    }
}

/// A time that an older tonish took in milliseconds and this one takes in
/// seconds, by its path, with the range it keeps to in seconds. No time in
/// milliseconds that was of any use lies within its range in seconds, so a
/// value past the range is taken for one from then: the settings name it
/// as that, and [`Changes`](crate::changes::Changes) reads what the
/// settings' window wrote in seconds.
pub struct Seconds {
    pub path: &'static str,
    pub least: f32,
    pub most: f32,
}

pub const SECONDS: &[Seconds] = &[
    Seconds {
        path: "panel.close_after",
        least: 0.0,
        most: 10.0,
    },
    Seconds {
        path: "hover.delay",
        least: 0.0,
        most: 3.0,
    },
    Seconds {
        path: "notifications.timeout",
        least: 1.0,
        most: 30.0,
    },
];

/// The time at `path`, one of [`SECONDS`], within its range.
pub(super) fn seconds<E: Error>(path: &str, value: f32) -> Result<f32, E> {
    let s = (SECONDS.iter().find(|s| s.path == path))
        .expect("only the times in SECONDS are checked as seconds");
    let name = path.rsplit('.').next().unwrap_or(path);
    if value > s.most {
        return Err(E::custom(format!(
            "{name} {value} is outside {} to {}: it is in seconds now, not in milliseconds",
            s.least, s.most
        )));
    }
    within(name, s.least, s.most, value)
}

/// A time of day, as "HH:MM" on the 24-hour clock.
pub(super) fn time_of_day<'de, D: Deserializer<'de>>(d: D) -> Result<jiff::civil::Time, D::Error> {
    let text = String::deserialize(d)?;
    parse_time(&text).ok_or_else(|| {
        D::Error::custom(format!(
            "\"{text}\" is no time of day: use \"HH:MM\" from \"00:00\" to \"23:59\", such as \"08:00\""
        ))
    })
}

/// `text` as "HH:MM", or "H:MM" for an hour before ten.
pub(crate) fn parse_time(text: &str) -> Option<jiff::civil::Time> {
    let (h, m) = text.split_once(':')?;
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !(1..=2).contains(&h.len()) || m.len() != 2 || !digits(h) || !digits(m) {
        return None;
    }
    jiff::civil::Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()
}

/// Time of day `t` as the settings write it.
pub(crate) fn time_text(t: jiff::civil::Time) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub(super) fn not_negative<E: Error>(name: &str, value: f32) -> Result<f32, E> {
    if value >= 0.0 {
        Ok(value)
    } else {
        Err(E::custom(format!("{name} {value} is negative")))
    }
}
