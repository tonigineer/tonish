//! How the widget's figures fill and read: a rate's column on a log scale,
//! since traffic spans from bytes to megabytes a second, a ping's quality,
//! and the rates and amounts in words.

use renderer::Rgba;

/// The least a shown column fills, so that a trickle above the floor still
/// shows.
const MIN_FILL: f32 = 0.15;
/// A ping answered this fast is as good as it gets, and this slow as bad.
const GOOD_MS: f32 = 5.0;
const BAD_MS: f32 = 200.0;

/// How full a column is for `value`, on a log scale from `floor` to the
/// peak `full`; none below the floor.
pub(super) fn level(value: f32, full: f32, floor: f32) -> f32 {
    let floor = floor.max(1.0);
    if value < floor {
        return 0.0;
    }
    if full <= floor {
        return 1.0;
    }
    let t = ((value / floor).ln() / (full / floor).ln()).clamp(0.0, 1.0);
    MIN_FILL + (1.0 - MIN_FILL) * t
}

/// The value a column `l` full stands for, as [`level`] fills it.
pub(super) fn value_at(l: f32, full: f32, floor: f32) -> f32 {
    let floor = floor.max(1.0);
    let t = ((l - MIN_FILL) / (1.0 - MIN_FILL)).clamp(0.0, 1.0);
    floor * (full / floor).powf(t)
}

/// 1 for a ping answered at `GOOD_MS` or faster, 0 at `BAD_MS` or slower,
/// on a log scale, which tells 5 from 20 ms as well as 50 from 200.
pub(super) fn quality(ms: f32) -> f32 {
    let t = (ms.max(GOOD_MS) / GOOD_MS).ln() / (BAD_MS / GOOD_MS).ln();
    (1.0 - t).clamp(0.0, 1.0)
}

/// Between `a` and `b`, opaque.
pub(super) fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgba::from_rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}

/// `color` at `f` of its own opacity, which a setting's colour may have.
pub(super) fn faded(color: Rgba, f: f32) -> Rgba {
    color.alpha(color.a as f32 / 255.0 * f)
}

/// As the bar shows a rate, in four characters at most: "2.4M", "512B".
pub(crate) fn short(bytes: f32) -> String {
    const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];
    let (mut value, mut unit) = (bytes.max(0.0), 0);
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit > 0 && value < 9.95 {
        format!("{value:.1}{}", UNITS[unit])
    } else {
        format!("{:.0}{}", value, UNITS[unit])
    }
}

/// As the panel shows a rate or an amount, with `suffix`: "2.4 MB/s".
pub(crate) fn human(bytes: f32, suffix: &str) -> String {
    let s = short(bytes);
    let (number, unit) = s.split_at(s.len() - 1);
    let unit = if unit == "B" { "" } else { unit };
    format!("{number} {unit}{suffix}")
}

/// A ping's time: a tenth of a millisecond below ten.
pub(super) fn millis(ms: f32) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_fills_on_a_log_scale_from_the_floor_to_the_peak() {
        assert_eq!(level(100.0, 1e6, 512.0), 0.0, "below the floor");
        assert_eq!(level(512.0, 1e6, 512.0), MIN_FILL);
        assert_eq!(level(1e6, 1e6, 512.0), 1.0);
        assert_eq!(level(4096.0, 512.0, 512.0), 1.0, "past a low peak");
        let half = level((512.0f32 * 1e6).sqrt(), 1e6, 512.0);
        assert!((half - (MIN_FILL + 1.0) / 2.0).abs() < 1e-4, "{half}");
    }

    #[test]
    fn the_value_at_a_level_is_what_fills_it() {
        for v in [600.0, 5_000.0, 80_000.0, 999_000.0] {
            let back = value_at(level(v, 1e6, 512.0), 1e6, 512.0);
            assert!((back / v - 1.0).abs() < 1e-3, "{v} {back}");
        }
    }

    #[test]
    fn a_quicker_ping_is_better_down_to_five_milliseconds() {
        assert_eq!(quality(1.0), 1.0);
        assert_eq!(quality(GOOD_MS), 1.0);
        assert_eq!(quality(BAD_MS), 0.0);
        assert_eq!(quality(900.0), 0.0);
        assert!(quality(20.0) > quality(50.0));
    }

    #[test]
    fn rates_read_in_four_characters_on_the_bar_and_in_words_on_the_panel() {
        assert_eq!(short(0.0), "0B");
        assert_eq!(short(512.0), "512B");
        assert_eq!(short(1000.0), "1.0K");
        assert_eq!(short(2.4 * 1024.0 * 1024.0), "2.4M");
        assert_eq!(short(500.0 * 1024.0), "500K");
        assert_eq!(human(512.0, "B/s"), "512 B/s");
        assert_eq!(human(2.4 * 1024.0 * 1024.0, "B/s"), "2.4 MB/s");
        assert_eq!(human(14.6e9, "B"), "14 GB");
        assert_eq!(millis(4.25), "4.2 ms");
        assert_eq!(millis(33.4), "33 ms");
    }

    #[test]
    fn a_setting_s_colour_keeps_its_own_opacity_as_it_fades() {
        let c = Rgba::from_hex(0x7fa7d9, 0.5);
        assert_eq!(faded(c, 0.5).a, Rgba::from_hex(0, 0.25).a);
        assert_eq!(mix(c, Rgba::from_hex(0xffffff, 1.0), 1.0).r, 255);
    }
}
