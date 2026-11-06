//! How the widget's figures fill and read: a rate's column on a log scale,
//! since traffic spans from bytes to megabytes a second, a ping's quality,
//! and the rates and amounts in words.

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
}
