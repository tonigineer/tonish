//! The countries joined through Proton, how often and how lately, kept in
//! the state folder, a line each, `CODE<TAB>times<TAB>last` with the last
//! in seconds since 1970: the VPN page's Recent group shows those used
//! most lately.
//!
//! A join counts once the VPN's reader sees the connection up on a server
//! of the country, not at the press, so that a join that fails counts
//! nothing. A reconnection NetworkManager makes by itself counts too, which
//! is rare enough to leave.

use std::sync::Mutex;

use tracing::{debug, warn};

use super::proton::{Country, Proton};
use crate::sync::lock;

const FILE: &str = "countries-used";
/// How many the Recent group shows at most.
const RECENT: usize = 3;
/// How long a join takes to count half as much toward a country's rank, so
/// that a country used often long ago gives way to one used lately.
const HALF_LIFE: f64 = 30.0 * 86400.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Used {
    pub code: String,
    pub times: u32,
    /// The last join, in seconds since 1970.
    pub last: i64,
}

/// Read from the file the first time the VPN page draws or a join counts.
static USED: Mutex<Option<Vec<Used>>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Vec<Used>) -> T) -> T {
    let mut used = lock(&USED);
    f(used.get_or_insert_with(|| parse(&crate::xdg::read_state(FILE))))
}

pub(super) fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// The lines `lines` of the file. A file broken by a hand loses the lines
/// it cannot read, not the rest.
pub(super) fn parse(lines: &[String]) -> Vec<Used> {
    (lines.iter())
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let code = parts.next()?.to_owned();
            let times = parts.next()?.parse().ok()?;
            let last = parts.next()?.parse().ok()?;
            (!code.is_empty()).then_some(Used { code, times, last })
        })
        .collect()
}

fn lines(used: &[Used]) -> Vec<String> {
    (used.iter())
        .map(|u| format!("{}\t{}\t{}", u.code, u.times, u.last))
        .collect()
}

/// Country `code` joined once more, at `now`.
pub(super) fn add(used: &mut Vec<Used>, code: &str, now: i64) {
    match used.iter_mut().find(|u| u.code == code) {
        Some(u) => {
            u.times += 1;
            u.last = now;
        }
        None => used.push(Used {
            code: code.to_owned(),
            times: 1,
            last: now,
        }),
    }
}

/// Counts a join of country `code`, and keeps it for the next run.
pub(super) fn count(code: &str) {
    debug!(country = %code, "country joined");
    let kept = with(|used| {
        add(used, code, now());
        lines(used)
    });
    if let Err(e) = crate::xdg::write_state(FILE, &kept) {
        warn!(file = FILE, "cannot keep the countries used: {e}");
    }
}

/// The codes in `used` by rank at `now`, highest first: each country's
/// joins, each counting half as much for every [`HALF_LIFE`] since the
/// last.
pub(super) fn ranked(used: &[Used], now: i64) -> Vec<&str> {
    let score = |u: &Used| {
        let since = (now - u.last).max(0) as f64;
        f64::from(u.times) * 0.5f64.powf(since / HALF_LIFE)
    };
    let mut by: Vec<&Used> = used.iter().collect();
    by.sort_by(|a, b| score(b).total_cmp(&score(a)));
    by.into_iter().map(|u| u.code.as_str()).collect()
}

/// The few countries ranked highest at `now` that Proton's list still has.
pub(super) fn recent(proton: &Proton, now: i64) -> Vec<&Country> {
    with(|used| {
        (ranked(used, now).into_iter())
            .filter_map(|code| proton.country(code))
            .take(RECENT)
            .collect()
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::proton;
    use super::*;

    const NOW: i64 = 1_764_000_000;
    const DAY: i64 = 86_400;

    /// Has the Recent group rank `used`, as if the file held it.
    pub(in super::super) fn kept(used: Vec<Used>) {
        *lock(&USED) = Some(used);
    }

    /// Country `code`, joined `times`, the last `days` before [`NOW`].
    pub(in super::super) fn used(code: &str, times: u32, days: i64) -> Used {
        Used {
            code: code.into(),
            times,
            last: NOW - days * DAY,
        }
    }

    #[test]
    fn a_country_used_lately_ranks_over_one_used_often_long_ago() {
        // Ten joins half a year ago count for 0.16, three a month ago 1.5,
        // two yesterday 1.95.
        let list = [used("NL", 10, 180), used("CH", 3, 30), used("DE", 2, 1)];
        assert_eq!(ranked(&list, NOW), ["DE", "CH", "NL"]);
        let alike = [used("AT", 2, 9), used("NL", 2, 2)];
        assert_eq!(ranked(&alike, NOW), ["NL", "AT"], "as often, the later");
    }

    #[test]
    fn only_three_show_and_only_those_proton_still_lists() {
        kept(vec![
            used("XX", 50, 0),
            used("AT", 4, 0),
            used("CH", 3, 0),
            used("DE", 2, 0),
            used("NL", 1, 0),
        ]);
        let p = proton::sample();
        let codes: Vec<&str> = (recent(&p, NOW).iter()).map(|c| c.code.as_str()).collect();
        assert_eq!(codes, ["AT", "CH", "DE"]);
    }

    #[test]
    fn the_file_reads_back_and_a_broken_line_is_skipped() {
        let mut list = vec![used("DE", 3, 1), used("NL", 1, 40)];
        assert_eq!(parse(&lines(&list)), list);
        add(&mut list, "DE", NOW);
        add(&mut list, "AT", NOW);
        assert_eq!(list[0], used("DE", 4, 0), "once more, and lately");
        assert_eq!(list[2], used("AT", 1, 0));
        let broken = [
            "DE\t3\t1764000000",
            "NL\tmany\t1",
            "a line",
            "\t1\t2",
            "CH\t1",
        ];
        let kept = parse(&broken.map(String::from));
        assert_eq!(kept, [used("DE", 3, 0)]);
    }
}
