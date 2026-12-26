//! Figures as tonish writes them, the same on the bar, on every panel and
//! in messages: rates and amounts of bytes, shares, and times.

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

/// As a panel shows a rate or an amount, with `suffix`: "2.4 MB/s".
pub(crate) fn human(bytes: f32, suffix: &str) -> String {
    let s = short(bytes);
    let (number, unit) = s.split_at(s.len() - 1);
    let unit = if unit == "B" { "" } else { unit };
    format!("{number} {unit}{suffix}")
}

/// Memory and storage, from bytes, in binary units: "10.8 GiB", "1.8 TiB",
/// or "512 MiB" below one GiB.
pub(crate) fn binary(bytes: u64) -> String {
    let (value, unit) = scaled(bytes, bytes);
    match unit {
        "MiB" => format!("{value:.0} MiB"),
        _ if value >= 100.0 => format!("{value:.0} {unit}"),
        _ => format!("{value:.1} {unit}"),
    }
}

/// A part of a whole, both in the whole's unit, so that the two compare at
/// a glance: "1.0 / 8.0 GiB", "384 / 512 MiB", "1.1 / 1.3 TiB".
pub(crate) fn binary_of(part: u64, whole: u64) -> String {
    let ((p, _), (w, unit)) = (scaled(part, whole), scaled(whole, whole));
    match unit {
        "MiB" => format!("{p:.0} / {w:.0} MiB"),
        _ if w >= 100.0 => format!("{p:.0} / {w:.0} {unit}"),
        _ => format!("{p:.1} / {w:.1} {unit}"),
    }
}

/// `bytes` in the unit `whole` is written in: TiB or GiB from one of it on,
/// and MiB below.
fn scaled(bytes: u64, whole: u64) -> (f64, &'static str) {
    let (shift, unit) = match whole {
        w if w >= 1 << 40 => (40, "TiB"),
        w if w >= 1 << 30 => (30, "GiB"),
        _ => (20, "MiB"),
    };
    (bytes as f64 / (1u64 << shift) as f64, unit)
}

/// Memory, from the KiB /proc counts in: "1.5 MiB", for the small parts a
/// program holds.
pub(crate) fn mib(kib: u64) -> String {
    format!("{:.1} MiB", kib as f64 / 1024.0)
}

/// A share from 0 to 1, as a whole percent: "7%".
pub(crate) fn percent(share: f32) -> String {
    format!("{:.0}%", (share * 100.0).clamp(0.0, 100.0))
}

/// A volume, 1 at full, as a whole percent, past 100 where the sound
/// server amplifies it: "120%".
pub(crate) fn volume(share: f32) -> String {
    format!("{:.0}%", (share * 100.0).max(0.0))
}

/// A ping's time: a tenth of a millisecond below ten.
pub(crate) fn millis(ms: f32) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// A radio's signal, in dBm: "-56 dBm".
pub(crate) fn dbm(dbm: i32) -> String {
    format!("{dbm} dBm")
}

/// A wired link's speed, from Mb/s: "100 Mb/s", "1 Gb/s", "2.5 Gb/s".
pub(crate) fn speed(mbps: u32) -> String {
    match mbps {
        0..1000 => format!("{mbps} Mb/s"),
        _ if mbps.is_multiple_of(1000) => format!("{} Gb/s", mbps / 1000),
        _ => format!("{:.1} Gb/s", mbps as f32 / 1000.0),
    }
}

/// A duration in its two largest units, each a number and the unit that
/// stands against it. As text it is one figure, "2h 7min"; kept in its
/// pieces, it is drawn with its units fainter and smaller than its
/// numbers, as [`Pen::write_span`](crate::widgets::Pen::write_span) does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    first: (u64, &'static str),
    second: Option<(u64, &'static str)>,
}

impl Span {
    /// How long `secs` is: "42s", "3min 5s", "2h 7min", "3d 4h".
    pub(crate) fn of(secs: u64) -> Self {
        let (d, h, m, s) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
        let (first, second) = match (d, h, m) {
            (0, 0, 0) => ((s, "s"), None),
            (0, 0, m) => ((m, "min"), Some((s, "s"))),
            (0, h, m) => ((h, "h"), Some((m, "min"))),
            (d, h, _) => ((d, "d"), Some((h, "h"))),
        };
        Self { first, second }
    }

    /// How long `secs` is, rounded up to the minute: "1min", "47min",
    /// "1h", "2h 7min", "3d 4h". Rounded up, what is left of a span never
    /// reads 0 before it ends.
    pub(crate) fn minutes(secs: u64) -> Self {
        let m = secs.div_ceil(60);
        let (first, second) = match (m / 1440, m / 60 % 24, m % 60) {
            (0, 0, m) => ((m, "min"), None),
            (0, h, 0) => ((h, "h"), None),
            (0, h, m) => ((h, "h"), Some((m, "min"))),
            (d, h, _) => ((d, "d"), Some((h, "h"))),
        };
        Self { first, second }
    }

    /// Its numbers and their units, the larger first.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = (u64, &'static str)> {
        std::iter::once(self.first).chain(self.second)
    }
}

impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (number, unit) = self.first;
        write!(f, "{number}{unit}")?;
        match self.second {
            Some((number, unit)) => write!(f, " {number}{unit}"),
            None => Ok(()),
        }
    }
}

/// [`Span::of`] as text, for a sentence or a message.
pub(crate) fn duration(secs: u64) -> String {
    Span::of(secs).to_string()
}

/// A time into a video or its length, as players write it: "1:42",
/// "12:05", "1:02:05".
pub(crate) fn playtime(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match h {
        0 => format!("{m}:{s:02}"),
        h => format!("{h}:{m:02}:{s:02}"),
    }
}

/// How fast a video plays, as a factor of its own speed, to the hundredth
/// at most, as players write it: "1.5×", "0.25×", "2×".
pub(crate) fn play_speed(factor: f64) -> String {
    let text = format!("{factor:.2}");
    format!("{}×", text.trim_end_matches('0').trim_end_matches('.'))
}

/// [`Span::minutes`] as text, for a sentence or a message.
pub(crate) fn minutes(secs: u64) -> String {
    Span::minutes(secs).to_string()
}

/// How long ago something was, `secs` before now, in its largest unit:
/// "now" within a minute, then "2 min", "3 h", "4 d".
pub(crate) fn ago(secs: u64) -> String {
    match secs {
        0..60 => "now".into(),
        60..3600 => format!("{} min", secs / 60),
        3600..86400 => format!("{} h", secs / 3600),
        _ => format!("{} d", secs / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_written_in_its_whole_s_unit() {
        assert_eq!(binary_of(1 << 30, 8 << 30), "1.0 / 8.0 GiB");
        assert_eq!(binary_of(512 << 20, 24 << 30), "0.5 / 24.0 GiB");
        assert_eq!(binary_of(40 << 30, 128 << 30), "40 / 128 GiB");
        assert_eq!(binary_of(384 << 20, 512 << 20), "384 / 512 MiB");
    }

    #[test]
    fn rates_read_in_four_characters_on_the_bar_and_in_words_on_a_panel() {
        assert_eq!(short(0.0), "0B");
        assert_eq!(short(512.0), "512B");
        assert_eq!(short(1000.0), "1.0K");
        assert_eq!(short(2.4 * 1024.0 * 1024.0), "2.4M");
        assert_eq!(short(500.0 * 1024.0), "500K");
        assert_eq!(human(512.0, "B/s"), "512 B/s");
        assert_eq!(human(2.4 * 1024.0 * 1024.0, "B/s"), "2.4 MB/s");
        assert_eq!(human(14.6e9, "B"), "14 GB");
    }

    #[test]
    fn memory_reads_in_gib_or_below_one_in_mib() {
        assert_eq!(binary(11_596_411_699), "10.8 GiB");
        assert_eq!(binary(512 << 20), "512 MiB");
        assert_eq!(binary(250 << 30), "250 GiB");
        assert_eq!(mib(1536), "1.5 MiB");
    }

    /// As a drive's size, which its model gives in decimal units, "2TB".
    #[test]
    fn storage_reads_in_tib_from_one_tib_on() {
        assert_eq!(binary(2_000_398_934_016), "1.8 TiB");
        assert_eq!(binary(1 << 40), "1.0 TiB");
        assert_eq!(binary((1 << 40) - (1 << 30)), "1023 GiB");
        assert_eq!(
            binary_of(1_200_000_000_000, 2_000_398_934_016),
            "1.1 / 1.8 TiB"
        );
        assert_eq!(binary_of(500 << 30, 2 << 40), "0.5 / 2.0 TiB");
    }

    /// Past full where the sound server amplifies, as no other share goes.
    #[test]
    fn a_volume_reads_past_100() {
        assert_eq!(volume(0.62), "62%");
        assert_eq!(volume(1.5), "150%");
        assert_eq!(volume(-0.1), "0%");
    }

    /// As the network's panel shows a wired link's, in the band and on its
    /// device's row alike.
    #[test]
    fn a_link_s_speed_reads_in_gb_s_from_one_gb_s_on() {
        assert_eq!(speed(100), "100 Mb/s");
        assert_eq!(speed(1000), "1 Gb/s");
        assert_eq!(speed(2500), "2.5 Gb/s");
        assert_eq!(speed(10_000), "10 Gb/s");
    }

    #[test]
    fn shares_and_times_read_as_whole_units() {
        assert_eq!(percent(0.071), "7%");
        assert_eq!(percent(1.7), "100%");
        assert_eq!(millis(4.25), "4.2 ms");
        assert_eq!(millis(33.4), "33 ms");
    }

    /// One figure: no space before a unit, and one between the two pieces.
    #[test]
    fn a_duration_stands_each_unit_against_its_number() {
        assert_eq!(duration(0), "0s");
        assert_eq!(duration(42), "42s");
        assert_eq!(duration(3 * 60 + 5), "3min 5s");
        assert_eq!(duration(2 * 3600 + 7 * 60 + 9), "2h 7min");
        assert_eq!(duration(3 * 86400 + 4 * 3600 + 59), "3d 4h");
        assert_eq!(Span::of(3600).to_string(), "1h 0min");
        assert_eq!(minutes(2 * 3600 + 7 * 60), "2h 7min");
    }

    /// What is smaller than the second is left out, not rounded into it.
    #[test]
    fn a_span_is_its_two_largest_units() {
        let pieces = |span: Span| span.pieces().collect::<Vec<_>>();
        assert_eq!(pieces(Span::of(59)), [(59, "s")]);
        assert_eq!(pieces(Span::of(60)), [(1, "min"), (0, "s")]);
        assert_eq!(pieces(Span::of(3599)), [(59, "min"), (59, "s")]);
        assert_eq!(
            pieces(Span::of(2 * 3600 + 59 * 60 + 59)),
            [(2, "h"), (59, "min")]
        );
        assert_eq!(
            pieces(Span::of(86400 + 23 * 3600 + 3599)),
            [(1, "d"), (23, "h")]
        );
        assert_eq!(
            pieces(Span::minutes(3 * 86400 + 4 * 3600 + 5 * 60)),
            [(3, "d"), (4, "h")]
        );
    }

    /// A whole hour has no minutes to name, and the last second of a span
    /// still reads a minute.
    #[test]
    fn minutes_round_up_and_never_read_zero() {
        assert_eq!(minutes(1), "1min");
        assert_eq!(minutes(60), "1min");
        assert_eq!(minutes(61), "2min");
        assert_eq!(minutes(46 * 60 + 1), "47min");
        assert_eq!(minutes(59 * 60 + 1), "1h");
        assert_eq!(minutes(3600), "1h");
        assert_eq!(minutes(2 * 3600 + 6 * 60 + 1), "2h 7min");
        assert_eq!(minutes(3 * 86400 + 4 * 3600), "3d 4h");
    }

    /// As players write it, the hours only once there are any.
    #[test]
    fn a_time_into_a_video_reads_in_minutes_and_seconds() {
        assert_eq!(playtime(0), "0:00");
        assert_eq!(playtime(102), "1:42");
        assert_eq!(playtime(12 * 60 + 5), "12:05");
        assert_eq!(playtime(3600 + 2 * 60 + 5), "1:02:05");
        assert_eq!(playtime(25 * 3600), "25:00:00");
    }

    /// In its largest unit alone, as a notification's age has room for.
    #[test]
    fn how_long_ago_reads_in_its_largest_unit() {
        assert_eq!(ago(59), "now");
        assert_eq!(ago(60), "1 min");
        assert_eq!(ago(3599), "59 min");
        assert_eq!(ago(2 * 3600 + 59 * 60), "2 h");
        assert_eq!(ago(3 * 86400 + 23 * 3600), "3 d");
    }
}
