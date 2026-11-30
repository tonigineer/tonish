//! The machine's boots, as the journal lists them, for the statistics the
//! OS panel's uptime shows under the pointer: how long the machine was up
//! each of the last two weeks' days, and its longest uptime.
//!
//! journalctl takes seconds to list them from a cold cache, so a thread of
//! its own asks it, at most every [`FRESH`], while the statistics show, and
//! the panel draws them once it has answered.

use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::{Timestamp, ToSpan, Zoned};
use tracing::{debug, warn};

use crate::children;
use crate::sync::{self, lock};

/// How long a list of boots serves before it is asked for again: a boot
/// more shows only after a restart, and the current one's end is now.
const FRESH: Duration = Duration::from_secs(600);
/// The days the statistics cover, today the last.
pub(super) const DAYS: usize = 14;

/// Each boot's first and last entry, in microseconds since the epoch,
/// oldest first.
type Spans = Vec<(i64, i64)>;

#[derive(Default)]
struct Kept {
    /// `None` while the journal has not answered, or could not.
    spans: Option<Spans>,
    asked: Option<Instant>,
    failed: bool,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept {
    spans: None,
    asked: None,
    failed: false,
});

/// What is known of the boots now: the boots, or that the journal could
/// not list them, or nothing yet. Asks the journal again where what is
/// kept is older than [`FRESH`].
pub(super) fn boots() -> Result<Option<Spans>, ()> {
    let mut kept = lock(&KEPT);
    if kept.asked.is_none_or(|t| t.elapsed() > FRESH) {
        kept.asked = Some(Instant::now());
        sync::spawn("boots", "the uptime's statistics", || {
            let spans = read();
            let mut kept = lock(&KEPT);
            kept.failed = spans.is_none();
            if spans.is_some() {
                kept.spans = spans;
            }
        });
    }
    match (&kept.spans, kept.failed) {
        (Some(spans), _) => Ok(Some(spans.clone())),
        (None, true) => Err(()),
        (None, false) => Ok(None),
    }
}

/// Keeps `spans` as if the journal had just answered with them, or had
/// failed for none, so that a test draws the statistics without asking it.
#[cfg(test)]
pub(super) fn answered(spans: Option<Spans>) {
    let mut kept = lock(&KEPT);
    kept.asked = Some(Instant::now());
    kept.failed = spans.is_none();
    kept.spans = spans;
}

fn read() -> Option<Spans> {
    let out = children::output(Command::new("journalctl").args([
        "--list-boots",
        "--output=json",
        "--no-pager",
        "--quiet",
    ]));
    let out = match out {
        Ok(out) if out.status.success() => out,
        Ok(out) => {
            let error = String::from_utf8_lossy(&out.stderr);
            warn!(error = %error.trim(), "the journal lists no boots");
            return None;
        }
        Err(e) => {
            warn!("the uptime has no statistics without journalctl: {e}");
            return None;
        }
    };
    let spans = parse(&String::from_utf8_lossy(&out.stdout));
    debug!(boots = spans.as_ref().map_or(0, Vec::len), "boots listed");
    spans
}

/// The boots in journalctl's JSON list, oldest first.
pub(super) fn parse(json: &str) -> Option<Spans> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    let mut spans: Spans = (list.iter())
        .filter_map(|b| Some((b["first_entry"].as_i64()?, b["last_entry"].as_i64()?)))
        .collect();
    spans.sort_unstable();
    Some(spans)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stats {
    /// Hours up on each of the last [`DAYS`] days, today the last, by the
    /// letter of its weekday, and its date, such as "Tue 4 Nov".
    pub days: Vec<(char, f32, String)>,
    /// The share of those days the machine was up, from 0 to 1.
    pub up: f32,
    /// How long a boot of those lasted on average, in seconds.
    pub average: u64,
    /// The longest boot in the journal, in seconds, and the day it started.
    pub longest: (u64, String),
    /// The day the journal's first boot started, and how many it lists.
    pub since: (String, usize),
}

/// The statistics of `spans` at `now`, the last of them the current boot,
/// which lasts until now.
pub(super) fn stats(spans: &[(i64, i64)], now: &Zoned) -> Option<Stats> {
    let us = |z: &Zoned| z.timestamp().as_microsecond();
    let end = us(now);
    let mut spans = spans.to_vec();
    if let Some(last) = spans.last_mut() {
        last.1 = last.1.max(end);
    }
    let first = spans.first()?.0;
    let today = now.start_of_day().ok()?;
    let starts: Vec<Zoned> = (0..DAYS as i64)
        .rev()
        .map(|back| today.checked_sub(back.days()))
        .collect::<Result<_, _>>()
        .ok()?;
    let overlap = |a: i64, b: i64| -> i64 {
        (spans.iter())
            .map(|&(s, e)| (e.min(b) - s.max(a)).max(0))
            .sum()
    };
    let days = (starts.iter().enumerate())
        .map(|(i, start)| {
            let a = us(start);
            let b = starts.get(i + 1).map_or(end, us);
            let letter = format!("{:?}", start.weekday())
                .chars()
                .next()
                .unwrap_or(' ');
            let date = start.strftime("%a %-d %b").to_string();
            (letter, (overlap(a, b) as f64 / 3.6e9) as f32, date)
        })
        .collect();
    let window = us(&starts[0]);
    let recent: Vec<_> = spans.iter().filter(|(s, _)| *s >= window).collect();
    let secs = |(s, e): (i64, i64)| ((e - s).max(0) / 1_000_000) as u64;
    let average = match recent.len() {
        0 => 0,
        n => recent.iter().map(|&&span| secs(span)).sum::<u64>() / n as u64,
    };
    let &longest = spans.iter().max_by_key(|&&span| secs(span))?;
    let day = |us: i64| {
        Timestamp::from_microsecond(us).map_or_else(
            |_| String::new(),
            |t| {
                t.to_zoned(now.time_zone().clone())
                    .strftime("%-d %b")
                    .to_string()
            },
        )
    };
    Some(Stats {
        days,
        up: overlap(window, end) as f32 / (end - window).max(1) as f32,
        average,
        longest: (secs(longest), day(longest.0)),
        since: (day(first), spans.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journalctl_s_list_reads_as_boots_oldest_first() {
        let json = r#"[{"index":-1,"boot_id":"b","first_entry":300,"last_entry":400},
            {"index":0,"boot_id":"c","first_entry":500,"last_entry":900},
            {"index":-2,"boot_id":"a","first_entry":100,"last_entry":200}]"#;
        assert_eq!(parse(json), Some(vec![(100, 200), (300, 400), (500, 900)]));
        assert_eq!(parse("No journal files were found."), None);
    }

    #[test]
    fn the_statistics_count_the_hours_up_each_day_and_the_longest_boot() {
        let now: Zoned = "2026-11-07T18:00:00+00:00[UTC]".parse().unwrap();
        let at = |s: &str| {
            let z: Zoned = format!("{s}+00:00[UTC]").parse().unwrap();
            z.timestamp().as_microsecond()
        };
        let spans = [
            // Long before the two weeks: the longest, three days.
            (at("2026-09-01T08:00:00"), at("2026-09-04T08:00:00")),
            // Yesterday from 20:00 into today's 02:00.
            (at("2026-11-06T20:00:00"), at("2026-11-07T02:00:00")),
            // Today from 10:00, the current boot, which lasts until now
            // though the journal's last entry is earlier.
            (at("2026-11-07T10:00:00"), at("2026-11-07T11:00:00")),
        ];
        let s = stats(&spans, &now).unwrap();
        assert_eq!(s.days.len(), DAYS);
        let hours: Vec<f32> = s.days.iter().map(|d| d.1).collect();
        assert_eq!(hours[DAYS - 2], 4.0, "yesterday's last four hours");
        assert_eq!(
            hours[DAYS - 1],
            2.0 + 8.0,
            "today's first two, and since ten"
        );
        assert!(hours[..DAYS - 2].iter().all(|h| *h == 0.0));
        assert_eq!(s.days[DAYS - 1].0, 'S', "a Saturday");
        assert_eq!(s.days[DAYS - 1].2, "Sat 7 Nov");
        assert_eq!(s.days[0].2, "Sun 25 Oct");
        assert_eq!(s.average, (6 + 8) * 3600 / 2);
        assert_eq!(s.longest, (3 * 86400, "1 Sep".into()));
        assert_eq!(s.since, ("1 Sep".into(), 3));
        // 14 hours up in 13 days and 18 hours.
        let window = (13.0 * 24.0 + 18.0) * 3600.0;
        assert!((s.up - 14.0 * 3600.0 / window).abs() < 1e-4, "{}", s.up);
        assert_eq!(stats(&[], &now), None);
    }
}
