//! What pacman upgraded: the packages each day of the last [`DAYS`], and
//! the runs that upgraded them, from its log, which every way of updating
//! writes to, pacman's own, an AUR helper's and the panel's.

use jiff::civil::Date;
use jiff::{Span, Timestamp};

const LOG: &str = "/var/log/pacman.log";
/// How many days the panel's strip shows, the newest today.
pub(super) const DAYS: usize = 90;
/// The longest pause between two upgrades of one run, in seconds. A run is
/// told by its upgrades rather than by the commands pacman logs, whose
/// words differ from one helper to the next, and an AUR helper upgrades
/// the repositories' packages in one transaction, then builds each of the
/// AUR's before a transaction of its own.
const PAUSE: i64 = 30 * 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct History {
    /// Oldest first, the last today: each day, the packages upgraded on
    /// it, and the runs that started on it.
    pub days: Vec<(Date, u32, u32)>,
}

impl History {
    pub fn packages(&self) -> u32 {
        self.days.iter().map(|d| d.1).sum()
    }

    pub fn runs(&self) -> u32 {
        self.days.iter().map(|d| d.2).sum()
    }
}

/// The history up to `today` from pacman's log; none where there is no log
/// to read, as on a system without pacman.
pub(super) fn read(today: Date) -> Option<History> {
    let bytes = std::fs::read(LOG).ok()?;
    Some(parse(&String::from_utf8_lossy(&bytes), today))
}

/// The history up to `today` from the log's `text`, each upgrade counted
/// on the day its line says, as the clock showed it then.
pub(super) fn parse(text: &str, today: Date) -> History {
    let first = today
        .checked_sub(Span::new().days(DAYS as i64 - 1))
        .unwrap_or(today);
    let mut days: Vec<(Date, u32, u32)> = (0..DAYS as i64)
        .filter_map(|k| first.checked_add(Span::new().days(k)).ok())
        .map(|d| (d, 0, 0))
        .collect();
    let mut last: Option<Timestamp> = None;
    for line in text.lines() {
        // Such as "[2026-11-24T21:22:58+0100] [ALPM] upgraded mesa (1 -> 2)".
        let Some((stamp, _)) =
            (line.strip_prefix('[')).and_then(|rest| rest.split_once("] [ALPM] upgraded "))
        else {
            continue;
        };
        let Ok(at) = Timestamp::strptime("%Y-%m-%dT%H:%M:%S%z", stamp) else {
            continue;
        };
        let Some(Ok(date)) = stamp.get(..10).map(str::parse::<Date>) else {
            continue;
        };
        let new_run = last.is_none_or(|l| at.as_second() - l.as_second() > PAUSE);
        last = Some(at);
        let Ok(k) = first.until(date).map(|s| s.get_days()) else {
            continue;
        };
        if let Some(day) = usize::try_from(k).ok().and_then(|k| days.get_mut(k)) {
            day.1 += 1;
            day.2 += u32::from(new_run);
        }
    }
    History { days }
}

/// A made-up history for the settings' preview, as [`sample`] there.
///
/// [`sample`]: super::check::sample
pub(super) fn sample(today: Date) -> History {
    let mut h = parse("", today);
    for (k, day) in h.days.iter_mut().enumerate() {
        let n = ((k * 37 + 11) % 23) as u32;
        if n > 4 {
            day.1 = n * 3;
            day.2 = 1 + n / 9;
        }
    }
    h
}
