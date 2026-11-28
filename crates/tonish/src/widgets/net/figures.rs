//! How the widget's figures read: a ping's quality, and the least its
//! columns are full at on the rate scale it shares with the disks
//! (`widgets/rates.rs`).

/// A column is never full below 1 Mbit/s, in bytes a second, so that an
/// idle line's few KB/s of chatter don't fill the bar as a busy one would.
pub(super) const MIN_FULL: f32 = 125_000.0;
/// A ping answered this fast is as good as it gets, and this slow as bad.
const GOOD_MS: f32 = 5.0;
const BAD_MS: f32 = 200.0;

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
    fn a_quicker_ping_is_better_down_to_five_milliseconds() {
        assert_eq!(quality(1.0), 1.0);
        assert_eq!(quality(GOOD_MS), 1.0);
        assert_eq!(quality(BAD_MS), 0.0);
        assert_eq!(quality(900.0), 0.0);
        assert!(quality(20.0) > quality(50.0));
    }
}
