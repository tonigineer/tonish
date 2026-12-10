//! How much an update changes a package, read from its old and its new
//! version, and where the new version starts to differ from the old.
//!
//! Arch's versions are `[epoch:]pkgver-pkgrel`. `man 5 PKGBUILD` has the
//! epoch a positive integer, 0 where it is left out, and forbids colons and
//! hyphens in the pkgver, so the epoch ends at the first colon and the
//! pkgrel starts after the last hyphen.

/// How much an update changes a package, the most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Level {
    Major,
    Minor,
    Patch,
    /// The same pkgver built again, with a new pkgrel.
    Rebuild,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Major, Level::Minor, Level::Patch, Level::Rebuild];
}

/// What splits a pkgver into its parts, as upstream versions number them.
const PARTS: [char; 4] = ['.', '+', '_', '~'];

/// The epoch and the pkgver of `version`.
fn split(version: &str) -> (&str, &str) {
    let (epoch, rest) = version.split_once(':').unwrap_or(("0", version));
    let pkgver = rest.rsplit_once('-').map_or(rest, |(pkgver, _)| pkgver);
    (epoch, pkgver)
}

/// `version` without its epoch and its pkgrel, as a hover writes it where
/// room is short.
pub(super) fn short(version: &str) -> &str {
    split(version).1
}

/// How much going from version `old` to `new` changes: a new epoch is
/// major whatever follows, and otherwise the first part of the pkgver that
/// differs decides.
pub(super) fn level(old: &str, new: &str) -> Level {
    let ((old_epoch, old), (new_epoch, new)) = (split(old), split(new));
    if old_epoch != new_epoch {
        return Level::Major;
    }
    if old == new {
        return Level::Rebuild;
    }
    // A VCS package's pkgver starts with how many commits it has, as in
    // r612.3f9e2a1, which grows with every commit, however small.
    let mut parts = new.split(PARTS);
    let first = parts.next().unwrap_or_default();
    let commits = first
        .strip_prefix('r')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if commits && parts.next().is_some() {
        return Level::Patch;
    }
    let same = (new.split(PARTS).zip(old.split(PARTS)))
        .take_while(|(a, b)| a == b)
        .count();
    match same {
        0 => Level::Major,
        1 => Level::Minor,
        _ => Level::Patch,
    }
}

/// The byte of `new` where its tail starts: the first of its parts, its
/// epoch and its pkgrel among them, that differs from `old`'s, from that
/// part's start to the end.
pub(super) fn tail(old: &str, new: &str) -> usize {
    // The first character that differs counts as its part's, so that where
    // it starts a part, as the second dot of 1.2.1 against 1.2, the tail is
    // the part it starts rather than the one before it.
    let mut olds = old.chars();
    let through = (new.char_indices())
        .find(|&(_, c)| olds.next() != Some(c))
        .map_or(new.len(), |(i, c)| i + c.len_utf8());
    // A part of a whole version starts after a part of its pkgver, its
    // epoch, or the hyphen before its pkgrel.
    let starts = |c: char| PARTS.contains(&c) || c == ':' || c == '-';
    new[..through].rfind(starts).map_or(0, |i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tail of going from `old` to `new`.
    fn tail_of<'a>(old: &str, new: &'a str) -> &'a str {
        &new[tail(old, new)..]
    }

    #[test]
    fn a_new_first_number_is_major() {
        assert_eq!(level("6.17.9.arch1-1", "7.0.arch1-1"), Level::Major);
        assert_eq!(level("1.9-1", "2-1"), Level::Major);
        assert_eq!(level("0.9.8-3", "1.0.0-1"), Level::Major);
    }

    #[test]
    fn a_new_epoch_is_major_whatever_follows() {
        assert_eq!(level("1:25.2.6-1", "2:25.2.6-1"), Level::Major);
        assert_eq!(level("1:25.2.6-1", "2:25.2.7-1"), Level::Major);
        // Without an epoch, it is 0.
        assert_eq!(level("25.2.6-1", "1:1.0-1"), Level::Major);
        assert_eq!(level("0:25.2.6-1", "25.2.7-1"), Level::Patch);
    }

    #[test]
    fn the_second_number_is_minor_and_a_later_one_a_patch() {
        assert_eq!(level("1.2.3-1", "1.3.0-1"), Level::Minor);
        assert_eq!(level("1:25.2.6-1", "1:25.3-1"), Level::Minor);
        assert_eq!(level("6.17.8.arch1-1", "6.17.9.arch1-1"), Level::Patch);
        assert_eq!(level("1.17.8b-1", "1.17.9b-1"), Level::Patch);
        assert_eq!(level("1.2-1", "1.2.1-1"), Level::Patch);
        assert_eq!(level("2.4+20240101-1", "2.4+20240301-1"), Level::Patch);
        assert_eq!(level("3.0_rc1-1", "3.0_rc2-1"), Level::Patch);
    }

    #[test]
    fn only_the_pkgrel_is_a_rebuild() {
        assert_eq!(level("1.2.3-1", "1.2.3-2"), Level::Rebuild);
        assert_eq!(level("1:25.2.6-1", "1:25.2.6-1.1"), Level::Rebuild);
        assert_eq!(level("1.2.3-1", "1.2.4-1"), Level::Patch);
    }

    #[test]
    fn a_vcs_version_is_a_patch() {
        assert_eq!(level("r612.3f9e2a1-1", "r615.ab12cd3-1"), Level::Patch);
        assert_eq!(level("r612.3f9e2a1-1", "r1000.ab12cd3-1"), Level::Patch);
        // A first part of r alone, or of r and more than digits, counts as
        // any other.
        assert_eq!(level("rc1.2-1", "rc2.2-1"), Level::Major);
    }

    #[test]
    fn the_tail_starts_at_the_first_changed_part() {
        assert_eq!(tail_of("6.17.8.arch1-1", "6.17.9.arch1-1"), "9.arch1-1");
        assert_eq!(tail_of("1:25.2.6-1", "1:25.2.7-1"), "7-1");
        assert_eq!(tail_of("1.17.8b-1", "1.17.9b-1"), "9b-1");
        assert_eq!(tail_of("1.2-1", "1.20-1"), "20-1");
        assert_eq!(tail_of("1.2-1", "1.2.1-1"), "1-1");
        assert_eq!(tail_of("1.2.1-1", "1.20-1"), "20-1");
        assert_eq!(tail_of("1:25.2.6-1", "2:25.2.6-1"), "2:25.2.6-1");
        assert_eq!(
            tail_of("r612.3f9e2a1-1", "r615.ab12cd3-1"),
            "r615.ab12cd3-1"
        );
    }

    #[test]
    fn the_tail_of_a_rebuild_is_its_pkgrel() {
        assert_eq!(tail_of("1.2.3-1", "1.2.3-2"), "2");
        assert_eq!(tail_of("1.2.3-9", "1.2.3-10"), "10");
        assert_eq!(tail_of("1.2.3-1", "1.2.3-10"), "10");
        assert_eq!(tail_of("1:25.2.6-1", "1:25.2.6-2"), "2");
    }
}
