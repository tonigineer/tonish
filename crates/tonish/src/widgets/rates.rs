//! How a rate's column fills, for the traffic's upload and download and the
//! disks' reads and writes: on a square root scale, both halves of a pair
//! on one.
//!
//! A square root rather than a log: on a log scale 200 KB/s of upload stood
//! two thirds as high as the 12 MB/s download it came with, and the two
//! looked alike. Linear made it a sliver no one could tell from an idle
//! line. The square root keeps a trickle in sight and still tells it from a
//! flood.

/// The least a shown column fills, so that a trickle above the floor still
/// shows.
const MIN_FILL: f32 = 0.15;

/// How full a column is for `value`, by the square root of its share of
/// `full`; none below `floor`.
pub(crate) fn level(value: f32, full: f32, floor: f32) -> f32 {
    if value < floor.max(1.0) {
        return 0.0;
    }
    let t = (value / full.max(1.0)).sqrt().min(1.0);
    MIN_FILL + (1.0 - MIN_FILL) * t
}

/// The value a column `l` full stands for, as [`level`] fills it.
pub(crate) fn value_at(l: f32, full: f32) -> f32 {
    let t = ((l - MIN_FILL) / (1.0 - MIN_FILL)).clamp(0.0, 1.0);
    full.max(1.0) * t * t
}

/// The highest of `readings`, each of the pair apart.
pub(crate) fn highest(readings: &[Option<(f32, f32)>]) -> (f32, f32) {
    (readings.iter().flatten()).fold((0.0, 0.0), |p, s| (p.0.max(s.0), p.1.max(s.1)))
}

/// What fills a column of `readings`, either half's alike: the busiest of
/// them either way, so that the two halves compare, and the scale follows
/// what happens now rather than the busiest reading since tonish started;
/// and never less than `least`, so that an idle line's or an idle drive's
/// chatter doesn't fill it as a busy one would.
pub(crate) fn full(readings: &[Option<(f32, f32)>], least: f32) -> f32 {
    let (a, b) = highest(readings);
    a.max(b).max(least)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_fills_by_the_square_root_of_its_share_of_the_full_scale() {
        assert_eq!(level(100.0, 1e6, 512.0), 0.0, "below the floor");
        assert!(level(512.0, 1e6, 512.0) >= MIN_FILL, "a trickle shows");
        assert_eq!(level(1e6, 1e6, 512.0), 1.0);
        assert_eq!(level(4096.0, 512.0, 512.0), 1.0, "past a low peak");
        let quarter = level(0.25e6, 1e6, 512.0);
        let half_way = MIN_FILL + (1.0 - MIN_FILL) / 2.0;
        assert!((quarter - half_way).abs() < 1e-4, "{quarter}");
    }

    #[test]
    fn the_full_scale_is_the_busiest_reading_either_way_and_never_below_the_least() {
        let readings = [Some((3.0e6, 1.0e6)), None, Some((2.0e6, 5.0e6))];
        assert_eq!(highest(&readings), (3.0e6, 5.0e6));
        assert_eq!(full(&readings, 1e6), 5.0e6);
        assert_eq!(full(&[Some((1e3, 2e3))], 1e6), 1e6, "an idle line");
        assert_eq!(full(&[], 125_000.0), 125_000.0);
    }

    #[test]
    fn the_value_at_a_level_is_what_fills_it() {
        for v in [600.0, 5_000.0, 80_000.0, 999_000.0] {
            let back = value_at(level(v, 1e6, 512.0), 1e6);
            assert!((back / v - 1.0).abs() < 1e-3, "{v} {back}");
        }
    }
}
