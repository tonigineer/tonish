//! The scale of a graph whose figure has no top of its own, as a share has
//! at 100 %: a round number over the highest of what the graph shows.

/// The top of a scale for readings the highest of which is `peak`: the next
/// of 1, 2 and 5 times a power of ten at or over it, so that the scale
/// changes at few peaks and its marks read at a glance. Never under
/// `least`, which is over 0: a figure at rest would have its noise fill the
/// graph.
pub(crate) fn ceiling(peak: f32, least: f32) -> f32 {
    let peak = peak.max(least);
    let power = 10f32.powi(peak.log10().floor() as i32);
    [1.0, 2.0, 5.0]
        .into_iter()
        .map(|round| round * power)
        .find(|&top| top >= peak)
        .unwrap_or(10.0 * power)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_is_the_next_round_number_over_the_peak() {
        for (peak, top) in [
            (0.03, 0.05),
            (0.6, 1.0),
            (1.0, 1.0),
            (1.01, 2.0),
            (2.25, 5.0),
            (5.1, 10.0),
            (60.0, 100.0),
            (144.0, 200.0),
            (1000.0, 1000.0),
            (3350.0, 5000.0),
        ] {
            let found = ceiling(peak, 0.01);
            assert!((found - top).abs() <= top * 1e-6, "{peak}: {found}");
        }
    }

    #[test]
    fn the_top_never_goes_under_its_least() {
        assert_eq!(ceiling(0.0, 50.0), 50.0);
        assert_eq!(ceiling(12.0, 50.0), 50.0);
        assert_eq!(ceiling(0.02, 1.0), 1.0);
        assert_eq!(ceiling(60.0, 50.0), 100.0, "over it, the peak's");
    }
}
