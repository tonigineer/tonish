//! The Kraken's reports, apart from any device: its status, the curves its
//! pump and its fan follow, and its screen's brightness, orientation and
//! liquid mode, as liquidctl 1.16.0's `kraken3.py` writes and reads them.

use super::hid::{self, Hid, Report};
use crate::config::{LIQUID, NzxtCurves, NzxtSource};

/// How many duties a curve carries, one for each degree from 20 °C to the
/// critical 59 °C, liquidctl's `stdtemps`.
pub(super) const DUTIES: usize = 40;

/// What the Kraken reads, in its status report or the kernel's hwmon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Status {
    /// The liquid's temperature, in °C.
    pub liquid: f32,
    pub pump: Speed,
    pub fan: Speed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Speed {
    pub rpm: u32,
    /// In per cent, as the device reports it.
    pub duty: f32,
}

/// The status report, `0x75 0x01`, which the Kraken sends twice a second
/// while the kernel's driver asks it to, and once at `0x74 0x01`:
/// liquidctl's `KrakenZ3._get_status_directly`.
pub(super) fn status(r: &Report) -> Status {
    let rpm = |low: usize| u32::from(r[low + 1]) << 8 | u32::from(r[low]);
    Status {
        liquid: f32::from(r[15]) + f32::from(r[16]) / 10.0,
        pump: Speed {
            rpm: rpm(17),
            duty: f32::from(r[19]),
        },
        fan: Speed {
            rpm: rpm(23),
            duty: f32::from(r[25]),
        },
    }
}

/// Asks for the status over HID, where the kernel's driver isn't bound to
/// read it from hwmon.
pub(super) fn ask_status(hid: &mut impl Hid) -> std::io::Result<Status> {
    hid::ask(hid, &[0x74, 0x01]).map(|r| status(&r))
}

/// The report that has channel `channel` follow `duties`, one for each
/// degree from 20 °C up.
pub(super) fn curve(channel: [u8; 3], duties: &[u8; DUTIES]) -> Report {
    let mut bytes = vec![0x72];
    bytes.extend(channel);
    bytes.extend(duties);
    hid::report(&bytes)
}

/// The duties a curve of `points` gives from 20 °C to 59 °C, never under
/// `least`, as liquidctl's `normalize_profile` and `interpolate_profile`
/// work them out: the points sorted, the duties made to rise, and full
/// from 59 °C, which the Kraken holds anyway.
pub(super) fn duties(points: &[(f32, f32)], least: f32) -> [u8; DUTIES] {
    let normal = normalize(points);
    std::array::from_fn(|i| {
        let t = LIQUID.0 + i as f32;
        interpolate(&normal, t).clamp(least, 100.0) as u8
    })
}

/// A flat curve at `duty`, as for a CPU curve, which is still full from
/// 59 °C, so that the liquid is never left to overheat: liquidctl's
/// `_set_fixed_speed_directly` writes it so.
pub(super) fn flat(duty: f32, least: f32) -> [u8; DUTIES] {
    duties(&[(0.0, duty), (LIQUID.1 - 1.0, duty)], least)
}

/// The duties channel `curves` runs at now: its liquid curve's, or a flat
/// curve at what its CPU curve gives at `cpu`, the liquid curve's where the
/// CPU's temperature can't be read; and whether it follows the CPU. The
/// devices are written them, and the command line's rows say them, so
/// that both pick a channel's curve alike.
pub(super) fn running(curves: &NzxtCurves, least: f32, cpu: Option<f32>) -> ([u8; DUTIES], bool) {
    match (curves.source, cpu) {
        (NzxtSource::Cpu, Some(t)) => {
            let duty = interpolate(&curves.cpu, t);
            (flat(duty, least), true)
        }
        _ => (duties(&curves.liquid, least), false),
    }
}

/// `points` sorted by temperature, the highest duty kept of those at the
/// same one, with full at 59 °C, the duties rising and nothing past the
/// first full.
pub(crate) fn normalize(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut all: Vec<_> = points.to_vec();
    all.push((LIQUID.1, 100.0));
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut rising: Vec<(f32, f32)> = Vec::new();
    for (t, duty) in all {
        match rising.last() {
            Some(&(before, _)) if before == t => continue,
            Some(&(_, low)) => rising.push((t, duty.max(low))),
            None => rising.push((t, duty)),
        }
        if rising.last().is_some_and(|&(_, d)| d >= 100.0) {
            break;
        }
    }
    rising
}

/// The duty at `t` on the sorted `points`, as [`on_line`] has it, rounded
/// half to even where it falls between two points, as Python rounds: a
/// liquid curve's at each degree, and a CPU curve's at the CPU's
/// temperature.
pub(crate) fn interpolate(points: &[(f32, f32)], t: f32) -> f32 {
    let between = around(points, t).is_some_and(|(lower, upper)| lower.0 != upper.0);
    let duty = on_line(points, t);
    if between {
        duty.round_ties_even()
    } else {
        duty
    }
}

/// The duty at `t` on the straight lines between the sorted `points`, the
/// first's below them and the last's past them: the line the settings'
/// curve editor draws, which a duty it marks has to sit on, unrounded.
pub(crate) fn on_line(points: &[(f32, f32)], t: f32) -> f32 {
    match around(points, t) {
        None => 0.0,
        Some((lower, upper)) if lower.0 == upper.0 => lower.1,
        Some((lower, upper)) => {
            let along = (t - lower.0) / (upper.0 - lower.0);
            lower.1 + along * (upper.1 - lower.1)
        }
    }
}

/// The points of the sorted `points` either side of `t`: the first as both
/// below them, and the last past them, as liquidctl's
/// `interpolate_profile` takes them.
fn around(points: &[(f32, f32)], t: f32) -> Option<((f32, f32), (f32, f32))> {
    let (&first, &last) = (points.first()?, points.last()?);
    let lower = (points.iter())
        .rfind(|p| p.0 <= t)
        .copied()
        .unwrap_or(first);
    let upper = (points.iter()).find(|p| p.0 >= t).copied().unwrap_or(last);
    Some((lower, upper))
}

// ── The screen ───────────────────────────────────────────────────────────────

/// What the screen's info report, `0x31 0x01`, says: its brightness in per
/// cent, and its orientation in quarter turns.
pub(super) fn screen_info(hid: &mut impl Hid) -> std::io::Result<(u8, u8)> {
    let r = hid::ask(hid, &[0x30, 0x01])?;
    Ok((r[0x18], r[0x1a]))
}

/// The report that sets the screen's `brightness`, in per cent, and its
/// `orientation`, in quarter turns clockwise, both at once.
pub(super) fn screen(brightness: u8, orientation: u8) -> Report {
    hid::report(&[0x30, 0x02, 0x01, brightness, 0, 0, 0x01, orientation])
}

/// Has the screen show the liquid's temperature, bucket 0 in mode 2:
/// liquidctl's `_switch_bucket(0, 2)`. Whether the Kraken took it.
pub(super) fn show_liquid(hid: &mut impl Hid) -> std::io::Result<bool> {
    let r = hid::ask(hid, &[0x38, 0x01, 0x02, 0x00])?;
    Ok(r[14] == 0x01)
}

/// The firmware's version, from `0x11 0x01`.
pub(super) fn firmware(hid: &mut impl Hid) -> std::io::Result<[u8; 3]> {
    let r = hid::ask(hid, &[0x10, 0x01])?;
    Ok([r[0x11], r[0x12], r[0x13]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PUMP_LEAST;
    use crate::widgets::nzxt::made_up::{Device, STATUS};

    /// The shipped balanced pump's and fan's, a degree at a time, and a
    /// curve whose points come out of order and fall, as liquidctl 1.16.0's
    /// `normalize_profile` and `interpolate_profile` work them out: its
    /// output, pasted.
    #[test]
    fn a_curve_becomes_forty_duties_from_20_to_59_degrees() {
        let pump = [(20.0, 40.0), (35.0, 60.0), (45.0, 80.0), (55.0, 100.0)];
        let liquidctl = [
            40, 41, 43, 44, 45, 47, 48, 49, 51, 52, 53, 55, 56, 57, 59, 60, 62, 64, 66, 68, 70, 72,
            74, 76, 78, 80, 82, 84, 86, 88, 90, 92, 94, 96, 98, 100, 100, 100, 100, 100,
        ];
        assert_eq!(duties(&pump, PUMP_LEAST), liquidctl);
        let fan = [(20.0, 25.0), (35.0, 40.0), (45.0, 70.0), (55.0, 100.0)];
        let liquidctl = [
            25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 43, 46, 49, 52, 55, 58,
            61, 64, 67, 70, 73, 76, 79, 82, 85, 88, 91, 94, 97, 100, 100, 100, 100, 100,
        ];
        assert_eq!(duties(&fan, 0.0), liquidctl);
        let jumbled = [(25.0, 10.0), (40.0, 55.0), (38.0, 30.0)];
        let liquidctl = [
            10, 10, 10, 10, 10, 10, 12, 13, 15, 16, 18, 19, 21, 22, 24, 25, 27, 28, 30, 42, 55, 57,
            60, 62, 64, 67, 69, 72, 74, 76, 79, 81, 83, 86, 88, 91, 93, 95, 98, 100,
        ];
        assert_eq!(duties(&jumbled, 0.0), liquidctl);
    }

    /// As the Kraken holds it, whatever the curve asks; and a flat curve,
    /// as a CPU curve's duty is written, still runs full from 59 °C.
    #[test]
    fn the_pump_never_goes_under_20_percent() {
        let low = [(30.0, 10.0), (50.0, 15.0)];
        let liquidctl = [
            20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20,
            20, 20, 20, 20, 20, 20, 20, 20, 20, 24, 34, 43, 53, 62, 72, 81, 91, 100,
        ];
        assert_eq!(duties(&low, PUMP_LEAST), liquidctl);
        let flat = flat(5.0, PUMP_LEAST);
        assert!(flat[..DUTIES - 1].iter().all(|&d| d == 20), "{flat:?}");
        assert_eq!(flat[DUTIES - 1], 100);
        let fan = self::flat(57.0, 0.0);
        assert!(fan[..DUTIES - 1].iter().all(|&d| d == 57), "{fan:?}");
    }

    #[test]
    fn a_report_is_64_bytes_led_by_its_number() {
        let duties: [u8; DUTIES] = std::array::from_fn(|i| 30 + i as u8);
        let r = curve([2, 1, 1], &duties);
        assert_eq!(r.len(), 64);
        assert_eq!(r[..4], [0x72, 2, 1, 1]);
        assert_eq!(r[4..4 + DUTIES], duties);
        assert!(r[4 + DUTIES..].iter().all(|&b| b == 0));
    }

    /// On a point its duty, between two on the straight line, below the
    /// first its duty and past the last its: what the settings' editor
    /// draws. `interpolate` rounds it between two points, half to even, as
    /// Python's `round` does, and leaves it on them.
    #[test]
    fn the_line_runs_straight_between_the_points_and_flat_past_them() {
        let points = [(30.0, 40.0), (40.0, 45.0), (50.0, 100.0)];
        for (t, on, rounded) in [
            (40.0, 45.0, 45.0),
            (35.0, 42.5, 42.0),
            (31.0, 40.5, 40.0),
            (33.0, 41.5, 42.0),
            (45.0, 72.5, 72.0),
            (20.0, 40.0, 40.0),
            (80.0, 100.0, 100.0),
        ] {
            assert_eq!(on_line(&points, t), on, "{t}");
            assert_eq!(interpolate(&points, t), rounded, "{t}");
        }
        assert_eq!(on_line(&[], 40.0), 0.0);
    }

    #[test]
    fn the_status_report_reads_the_liquid_and_both_speeds() {
        let mut kraken = Device::kraken();
        assert_eq!(ask_status(&mut kraken).unwrap(), STATUS);
        assert_eq!(kraken.requests(), [[0x74, 0x01]]);
    }

    #[test]
    fn the_screen_s_brightness_and_orientation_are_read_from_its_reply() {
        let mut kraken = Device::kraken();
        kraken.chatter = 2;
        kraken.screen = (35, 3);
        assert_eq!(screen_info(&mut kraken).unwrap(), (35, 3));
        assert_eq!(kraken.requests(), [[0x30, 0x01]]);
    }

    #[test]
    fn brightness_and_orientation_go_in_one_report() {
        let r = screen(80, 1);
        assert_eq!(r[..8], [0x30, 0x02, 0x01, 80, 0, 0, 0x01, 1]);
        assert!(r[8..].iter().all(|&b| b == 0));
        let mut kraken = Device::kraken();
        kraken.write(&r).unwrap();
        assert_eq!(screen_info(&mut kraken).unwrap(), (80, 1));
    }

    #[test]
    fn the_liquid_is_bucket_0_in_mode_2() {
        let mut kraken = Device::kraken();
        assert!(show_liquid(&mut kraken).unwrap());
        assert_eq!(kraken.written[0][..4], [0x38, 0x01, 0x02, 0x00]);
    }
}
