//! Germany's public holidays, those of the whole country and those of each
//! state, as the clock's month marks them, by their German names.
//!
//! They are those the states' Feiertagsgesetze name, and the Day of German
//! Unity, as the laws have stood since 1995, when every state but Saxony gave
//! up the Buß- und Bettag; earlier years are marked by the same laws. Only
//! holidays of a whole state count. Those of parts of one, such as Corpus
//! Christi in parts of Saxony and Thuringia, the Assumption in most of
//! Bavaria's municipalities or the Peace Festival in Augsburg, are left out,
//! since a state is as fine as the setting goes.

use jiff::civil::{Date, Weekday, date};

/// A state, by the code ISO 3166-2:DE gives it after `DE-`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Bw,
    By,
    Be,
    Bb,
    Hb,
    Hh,
    He,
    Mv,
    Ni,
    Nw,
    Rp,
    Sl,
    Sn,
    St,
    Sh,
    Th,
}

use State::*;

const STATES: [(State, &str, &str); 16] = [
    (Bw, "bw", "Baden-Württemberg"),
    (By, "by", "Bayern"),
    (Be, "be", "Berlin"),
    (Bb, "bb", "Brandenburg"),
    (Hb, "hb", "Bremen"),
    (Hh, "hh", "Hamburg"),
    (He, "he", "Hessen"),
    (Mv, "mv", "Mecklenburg-Vorpommern"),
    (Ni, "ni", "Niedersachsen"),
    (Nw, "nw", "Nordrhein-Westfalen"),
    (Rp, "rp", "Rheinland-Pfalz"),
    (Sl, "sl", "Saarland"),
    (Sn, "sn", "Sachsen"),
    (St, "st", "Sachsen-Anhalt"),
    (Sh, "sh", "Schleswig-Holstein"),
    (Th, "th", "Thüringen"),
];

/// Whose holidays the month marks: none, Germany's, or Germany's with one
/// state's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holidays {
    #[default]
    None,
    Germany(Option<State>),
}

impl Holidays {
    /// As the setting writes it: `""`, `"de"`, or `"de-"` and a state's
    /// code, such as `"de-by"`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let wrong = || {
            let codes: Vec<&str> = STATES.iter().map(|(_, code, _)| *code).collect();
            format!(
                "is neither \"\" nor \"de\", nor \"de-\" and a state's code: {}",
                codes.join(", ")
            )
        };
        match text {
            "" => Ok(Self::None),
            "de" => Ok(Self::Germany(None)),
            _ => {
                let code = text.strip_prefix("de-").ok_or_else(wrong)?;
                let (state, ..) = (STATES.iter())
                    .find(|(_, c, _)| *c == code)
                    .ok_or_else(wrong)?;
                Ok(Self::Germany(Some(*state)))
            }
        }
    }

    /// The year's holidays, in the order they come.
    pub fn of(self, year: i16) -> Vec<(Date, &'static str)> {
        let Self::Germany(state) = self else {
            return Vec::new();
        };
        let in_ = |states: &[State]| state.is_some_and(|s| states.contains(&s));
        let since = |first: i16, states: &[State]| year >= first && in_(states);
        let easter = easter(year);
        let after = |days: i64| easter.saturating_add(jiff::Span::new().days(days));
        let on = |month: i8, day: i8| date(year, month, day);
        let mut days = vec![(on(1, 1), "Neujahr")];
        let mut add = |when: bool, day: Date, name: &'static str| {
            if when {
                days.push((day, name));
            }
        };
        add(in_(&[Bw, By, St]), on(1, 6), "Heilige Drei Könige");
        add(since(2019, &[Be]), on(3, 8), "Internationaler Frauentag");
        add(since(2023, &[Mv]), on(3, 8), "Internationaler Frauentag");
        add(true, after(-2), "Karfreitag");
        // Hesse's and Berlin's laws make every Sunday a holiday, and name
        // neither this one nor Whit Sunday.
        add(in_(&[Bb]), easter, "Ostersonntag");
        add(true, after(1), "Ostermontag");
        add(true, on(5, 1), "Tag der Arbeit");
        // The 75th and the 80th years since the war's end in Europe, each a
        // holiday once.
        add(
            in_(&[Be]) && [2020, 2025].contains(&year),
            on(5, 8),
            "Tag der Befreiung",
        );
        add(true, after(39), "Christi Himmelfahrt");
        add(in_(&[Bb]), after(49), "Pfingstsonntag");
        add(true, after(50), "Pfingstmontag");
        // The 75th year since the uprising in East Germany, by the same law as
        // the war's end in 2025.
        add(
            in_(&[Be]) && year == 2028,
            on(6, 17),
            "Jahrestag des Aufstandes vom 17. Juni 1953",
        );
        add(in_(&[Bw, By, He, Nw, Rp, Sl]), after(60), "Fronleichnam");
        add(in_(&[Sl]), on(8, 15), "Mariä Himmelfahrt");
        add(since(2019, &[Th]), on(9, 20), "Weltkindertag");
        add(year >= 1990, on(10, 3), "Tag der Deutschen Einheit");
        // The 500th year since the theses, a holiday everywhere once.
        let reformation =
            year == 2017 || in_(&[Bb, Mv, Sn, St, Th]) || since(2018, &[Hb, Hh, Ni, Sh]);
        add(reformation, on(10, 31), "Reformationstag");
        add(in_(&[Bw, By, Nw, Rp, Sl]), on(11, 1), "Allerheiligen");
        add(in_(&[Sn]), repentance(year), "Buß- und Bettag");
        add(true, on(12, 25), "1. Weihnachtstag");
        add(true, on(12, 26), "2. Weihnachtstag");
        days.sort_by_key(|(day, _)| *day);
        days
    }

    /// What the setting marks, as the settings show it under the field.
    pub fn shows(text: &str) -> Result<String, String> {
        Ok(match Self::parse(text)? {
            Self::None => "None".into(),
            Self::Germany(None) => "Germany's".into(),
            Self::Germany(Some(state)) => {
                let (.., name) = (STATES.iter())
                    .find(|(s, ..)| *s == state)
                    .expect("STATES names every state");
                format!("Germany's and {name}'s")
            }
        })
    }
}

/// Easter Sunday in the Gregorian calendar, by the anonymous algorithm
/// (Meeus, *Astronomical Algorithms*, chapter 8). It rounds down rather than
/// towards zero, since the month goes back to years before the first, where
/// the plain algorithm gives days no month has.
fn easter(year: i16) -> Date {
    let y = i32::from(year);
    let (a, b, c) = (y.rem_euclid(19), y.div_euclid(100), y.rem_euclid(100));
    let (d, e) = (b.div_euclid(4), b.rem_euclid(4));
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    date(year, (n / 31) as i8, (n % 31 + 1) as i8)
}

/// The Day of Repentance and Prayer: the last Wednesday before the 23rd of
/// November.
fn repentance(year: i16) -> Date {
    let before = date(year, 11, 22);
    let back = (before.weekday().to_monday_zero_offset()
        - Weekday::Wednesday.to_monday_zero_offset())
    .rem_euclid(7);
    before.saturating_sub(jiff::Span::new().days(i64::from(back)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DEFAULT, TYPES};

    fn of(setting: &str, year: i16) -> Vec<(Date, &'static str)> {
        Holidays::parse(setting).unwrap().of(year)
    }

    /// The days `setting` marks in `year`, as months and days.
    fn days(setting: &str, year: i16) -> Vec<(i8, i8)> {
        let days = of(setting, year).into_iter();
        days.map(|(day, _)| (day.month(), day.day())).collect()
    }

    /// In 2026, when Easter is the 5th of April: Germany's nine, and what the
    /// Feiertagsgesetz of each state names besides them.
    #[test]
    fn every_state_has_germany_s_holidays_and_those_its_law_names() {
        let germany = [
            (1, 1),
            (4, 3),
            (4, 6),
            (5, 1),
            (5, 14),
            (5, 25),
            (10, 3),
            (12, 25),
            (12, 26),
        ];
        assert_eq!(days("de", 2026), germany);
        let (epiphany, women) = ((1, 6), (3, 8));
        let (corpus_christi, assumption, children) = ((6, 4), (8, 15), (9, 20));
        let (reformation, all_saints, repentance) = ((10, 31), (11, 1), (11, 18));
        let own: [(&str, &[(i8, i8)]); 16] = [
            ("bw", &[epiphany, corpus_christi, all_saints]),
            ("by", &[epiphany, corpus_christi, all_saints]),
            ("be", &[women]),
            ("bb", &[(4, 5), (5, 24), reformation]),
            ("hb", &[reformation]),
            ("hh", &[reformation]),
            ("he", &[corpus_christi]),
            ("mv", &[women, reformation]),
            ("ni", &[reformation]),
            ("nw", &[corpus_christi, all_saints]),
            ("rp", &[corpus_christi, all_saints]),
            ("sl", &[corpus_christi, assumption, all_saints]),
            ("sn", &[reformation, repentance]),
            ("st", &[epiphany, reformation]),
            ("sh", &[reformation]),
            ("th", &[children, reformation]),
        ];
        assert_eq!(own.map(|(code, _)| code), STATES.map(|(_, code, _)| code));
        for (code, own) in own {
            let mut want = [&germany[..], own].concat();
            want.sort_unstable();
            assert_eq!(days(&format!("de-{code}"), 2026), want, "{code}");
        }
    }

    #[test]
    fn a_holiday_is_marked_only_in_the_years_its_law_gives_it() {
        let has = |setting: &str, year, day| days(setting, year).contains(&day);
        for (_, code, _) in STATES {
            let state = format!("de-{code}");
            assert!(has(&state, 2017, (10, 31)), "{code}");
        }
        assert!(has("de", 2017, (10, 31)) && !has("de", 2018, (10, 31)));
        assert!(!has("de-ni", 2016, (10, 31)) && has("de-ni", 2018, (10, 31)));
        let in_berlin = |day| (2015..=2035).filter(move |&y| has("de-be", y, day));
        assert!(in_berlin((5, 8)).eq([2020, 2025]));
        assert!(in_berlin((6, 17)).eq([2028]));
        assert!(in_berlin((3, 8)).eq(2019..=2035));
        assert!(!has("de-mv", 2022, (3, 8)) && has("de-mv", 2023, (3, 8)));
        assert!(!has("de-th", 2018, (9, 20)) && has("de-th", 2019, (9, 20)));
        assert!(!has("de", 1989, (10, 3)) && has("de", 1990, (10, 3)));
    }

    /// The month goes through them all.
    #[test]
    fn every_year_jiff_has_dates_in_has_its_easter_and_its_holidays() {
        for year in Date::MIN.year()..=Date::MAX.year() {
            let easter = easter(year);
            assert_eq!(easter.weekday(), Weekday::Sunday, "{year}");
            let (first, last) = (date(year, 3, 22), date(year, 4, 25));
            assert!((first..=last).contains(&easter), "{easter}");
            let saxony = of("de-sn", year);
            assert!(saxony.is_sorted_by_key(|(day, _)| *day), "{saxony:?}");
            let (repentance, _) = (saxony.iter().find(|(_, n)| n.starts_with("Buß"))).unwrap();
            assert_eq!(repentance.weekday(), Weekday::Wednesday, "{year}");
        }
        let known = [(1818, 3, 22), (2024, 3, 31), (2025, 4, 20), (2038, 4, 25)];
        for (year, month, day) in known {
            assert_eq!(easter(year), date(year, month, day));
        }
    }

    #[test]
    fn the_setting_is_blank_or_germany_or_one_of_its_states() {
        assert_eq!(of("", 2026), []);
        assert_eq!(Holidays::shows("").unwrap(), "None");
        assert_eq!(Holidays::shows("de").unwrap(), "Germany's");
        assert_eq!(Holidays::shows("de-sn").unwrap(), "Germany's and Sachsen's");
        for wrong in ["fr", "de-", "de-xx", "DE", "sn", "de-sn "] {
            let err = Holidays::shows(wrong).unwrap_err();
            assert!(err.contains("a state's code: bw, by, "), "{wrong}: {err}");
        }
    }

    #[test]
    fn the_types_and_the_shipped_file_name_every_state() {
        for (_, code, _) in STATES {
            let setting = format!("\"de-{code}\"");
            assert!(TYPES.contains(&setting), "{code}");
            assert!(DEFAULT.contains(&setting), "{code}");
        }
        assert_eq!(TYPES.matches("\"de-").count(), STATES.len());
    }
}
