//! How much each app is used, which puts the apps started most and most
//! lately first among those that match alike, kept in the XDG state folder,
//! which the launcher reads as it first opens and writes at a start.

use std::collections::HashMap;

use tracing::warn;

/// The file the uses are kept in.
const FILE: &str = "apps";
/// The most apps kept, the most used: a few hundred lines are read in no
/// time, and an app used less than the 500th has long stopped counting.
const KEPT: usize = 500;
/// How long a use takes to count half as much, in seconds: 30 days, so
/// that an app used daily last year gives way to one used this week.
const HALF: f64 = 30.0 * 86400.0;

/// An app's use: how much it counted at `at`, in seconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Use {
    count: f64,
    at: i64,
}

impl Use {
    /// How much it counts at `now`.
    fn at(self, now: i64) -> f64 {
        let back = (now - self.at).max(0) as f64;
        self.count * 0.5f64.powf(back / HALF)
    }
}

/// Each app's use, by its desktop file's id.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Used(HashMap<String, Use>);

impl Used {
    pub(super) fn read() -> Self {
        Self::from_lines(&crate::xdg::read_state(FILE))
    }

    /// A line each, `seconds<TAB>count<TAB>id`. A file broken by a hand
    /// loses the lines it cannot read, not the rest.
    fn from_lines(lines: &[String]) -> Self {
        let read = (lines.iter()).filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let at = parts.next()?.parse().ok()?;
            let count: f64 = parts.next()?.parse().ok()?;
            let id = parts.next()?.to_owned();
            (!id.is_empty() && count.is_finite()).then_some((id, Use { count, at }))
        });
        Self(read.collect())
    }

    fn lines(&self) -> Vec<String> {
        (self.0.iter())
            .map(|(id, u)| format!("{}\t{}\t{id}", u.at, u.count))
            .collect()
    }

    /// App `id` started at `now`: 1 more than it counts then, and the least
    /// used past the most kept dropped.
    pub(super) fn start(&mut self, id: &str, now: i64) {
        let count = self.0.get(id).map_or(0.0, |u| u.at(now)) + 1.0;
        self.0.insert(id.to_owned(), Use { count, at: now });
        if self.0.len() > KEPT {
            let mut all: Vec<(String, f64)> = (self.0.iter())
                .map(|(id, u)| (id.clone(), u.at(now)))
                .collect();
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (id, _) in &all[KEPT..] {
                self.0.remove(id);
            }
        }
    }

    /// How much each app counts at `now`, by its id.
    pub(super) fn counts(&self, now: i64) -> HashMap<String, f32> {
        (self.0.iter())
            .map(|(id, u)| (id.clone(), u.at(now) as f32))
            .collect()
    }

    /// Kept for the next time the launcher opens, on a thread of its own,
    /// since nothing waits for it, and the app it was started for should
    /// show without the disk in its way.
    pub(super) fn write(&self) {
        let lines = self.lines();
        let spawned = std::thread::Builder::new()
            .name("launcher-uses".into())
            .spawn(move || {
                if let Err(e) = crate::xdg::write_state(FILE, &lines) {
                    warn!("cannot keep the apps' use: {e}");
                }
            });
        if let Err(e) = spawned {
            warn!("cannot keep the apps' use: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86400;

    #[test]
    fn a_start_counts_and_an_old_one_counts_less() {
        let mut used = Used::default();
        used.start("firefox", 0);
        used.start("firefox", 0);
        used.start("files", 30 * DAY);
        let counts = used.counts(30 * DAY);
        assert_eq!(counts["firefox"], 1.0, "two starts, halved in 30 days");
        assert_eq!(counts["files"], 1.0);
        // A start adds to what is left of the ones before.
        used.start("firefox", 30 * DAY);
        assert_eq!(used.counts(30 * DAY)["firefox"], 2.0);
        assert_eq!(used.counts(60 * DAY)["files"], 0.5);
    }

    #[test]
    fn only_the_most_used_are_kept() {
        let mut used = Used::default();
        for i in 0..KEPT {
            used.start(&format!("app{i}"), 0);
            used.start(&format!("app{i}"), 0);
        }
        used.start("once", 0);
        assert_eq!(used.0.len(), KEPT);
        assert!(!used.0.contains_key("once"));
        // Used lately, it counts for more than the rest, used long ago.
        used.start("lately", 60 * DAY);
        assert_eq!(used.0.len(), KEPT);
        assert!(used.0.contains_key("lately"));
    }

    /// As the file keeps them, a line it cannot read lost and not the rest.
    #[test]
    fn the_uses_are_read_back_as_they_were_written() {
        let mut used = Used::default();
        used.start("org.gnome.Nautilus", 1000);
        used.start("firefox", 0);
        used.start("firefox", 30 * DAY);
        let mut lines = used.lines();
        lines.push("broken".into());
        lines.push("10\tNaN\tnan".into());
        assert_eq!(Used::from_lines(&lines), used);
    }
}
