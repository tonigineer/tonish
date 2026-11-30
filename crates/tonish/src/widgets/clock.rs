//! The clock: the time on the bar, in the settings' format, its first line
//! large and the others small under it; in its panel the panel's lines, the
//! first two as the band's first figure, above the month; and in a small
//! card under it while the pointer rests on it, the hover's. Each is text
//! with times in braces, `{:%H:%M}`, or `{accent:%a}` for one in the
//! accent, as [`render`] reads it.

use std::time::Duration;

use jiff::fmt::strtime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Zoned};
use renderer::{Circle, Point, Scene};

use super::sheet::{self, BAND, Sheet};
use super::{Pen, Widget};
use crate::config;
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::Symbol;

/// The room on either side of its text on the bar.
const PAD: f32 = 6.0;
/// Its lines on the bar, where it has more than one: the first's size and
/// the others', as shares of the bar's text size; how high capitals are,
/// as a share of their size; the room above a line under another, from the
/// other's capitals' foot, as a share of its own size; the room under the
/// last for what reaches below its capitals; and how strong the text of the
/// lines under the first is.
const FIRST: f32 = 11.0 / 12.0;
const REST: f32 = 7.0 / 12.0;
const CAPS: f32 = 0.72;
const APART: f32 = 0.45;
const DESCENT: f32 = 0.22;
const REST_INK: f32 = 0.62;
/// What marks a time in braces as one in the accent, before its colon.
const ACCENT: &str = "accent";

/// At [`fonts::SHIPPED`](crate::fonts::SHIPPED): the panel's width, as the
/// other panels with a band have it; a line of the panel's past the two the
/// band shows, its size and the room it takes, and the room under the last
/// of them; the weekdays' size and the room under them; a day's size, and
/// a week's height, six of which the month always keeps room for, so that
/// the panel is one height all year; and the room under the last week.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const LINE: (f32, f32) = (sheet::ROW, 20.0);
const LINES_FOOT: f32 = 10.0;
const WEEKDAY: f32 = 11.0;
const WEEKDAYS_FOOT: f32 = 14.0;
const DAY: f32 = 13.0;
const WEEK: f32 = 30.0;
const WEEKS: f32 = 6.0;
const FOOT: f32 = 16.0;

/// Weeks start on Monday, as ISO 8601 has them.
const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    format: String,
    panel: String,
    hover: String,
    length: f32,
    /// Its text on the bar, to the em, before it is scaled by `k` to fit
    /// the bar.
    size: f32,
    k: f32,
    /// How high its lines are together, to the em of `size`.
    high: f32,
    /// Whether its format shows seconds, so that it changes every second
    /// rather than every minute.
    seconds: bool,
}

impl Clock {
    /// Measures its text, `size` to the em, as [`Fonts::measure`] does.
    pub fn new(settings: &config::Clock, size: f32, fonts: &mut Fonts, fit: super::Fit) -> Self {
        let wide = wide();
        let sample = text(&settings.format, &wide);
        let lines = lines(&settings.format, &wide);
        let width = (lines.iter().enumerate())
            .map(|(i, line)| {
                let size = size * share(i, lines.len());
                (line.iter())
                    .map(|(t, _)| fonts.measure(Family::Sans, t, size))
                    .sum::<f32>()
            })
            .fold(0.0, f32::max);
        let high = high(lines.len());
        let (k, length) = fit.block(width, size * high, PAD);
        let later = wide
            .checked_add(SignedDuration::from_secs(1))
            .unwrap_or_else(|_| wide.clone());
        Self {
            seconds: text(&settings.format, &later) != sample,
            format: settings.format.clone(),
            panel: settings.panel.clone(),
            hover: settings.hover.clone(),
            length,
            size,
            k,
            high,
        }
    }

    /// How far across the bar its lines of text reach.
    pub(crate) fn across(&self) -> f32 {
        self.size * self.high * self.k
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }
}

/// `template` with each time in braces in it, `{:` and a strftime format
/// and `}`, or `{accent:` and one, as `now` is, and `{{` and `}}` for the
/// braces themselves. `None` for anything else in braces, or a brace left
/// open.
pub fn render(template: &str, now: &Zoned) -> Option<String> {
    Some(pieces(template, now)?.into_iter().map(|(t, _)| t).collect())
}

/// As [`render`], in pieces, each with whether it is in the accent, as a
/// time in braces after `accent` is; a piece runs on until that changes.
fn pieces(template: &str, now: &Zoned) -> Option<Vec<(String, bool)>> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut push = |text: &str, accent: bool| match out.last_mut() {
        _ if text.is_empty() => {}
        Some((last, was)) if *was == accent => last.push_str(text),
        _ => out.push((text.to_owned(), accent)),
    };
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        push(&rest[..i], false);
        let (brace, after) = (&rest[i..i + 1], &rest[i + 1..]);
        if let Some(after) = after.strip_prefix(brace) {
            push(brace, false);
            rest = after;
            continue;
        }
        let after = (brace == "{").then_some(after)?;
        let (accent, after) = match after.strip_prefix(ACCENT) {
            Some(after) => (true, after),
            None => (false, after),
        };
        let format = after.strip_prefix(':')?;
        let end = format.find('}')?;
        push(&strtime::format(&format[..end], now).ok()?, accent);
        rest = &format[end + 1..];
    }
    push(rest, false);
    Some(out)
}

/// The template applied to `now`, line by line, each in its pieces as
/// [`pieces`] has them: the template itself, as [`text`] shows it, where
/// it shows no time.
fn lines(template: &str, now: &Zoned) -> Vec<Vec<(String, bool)>> {
    let pieces = pieces(template, now).unwrap_or_else(|| vec![(template.to_owned(), false)]);
    let mut lines = vec![Vec::new()];
    for (text, accent) in pieces {
        for (i, part) in text.split('\n').enumerate() {
            if i > 0 {
                lines.push(Vec::new());
            }
            if !part.is_empty() {
                lines
                    .last_mut()
                    .expect("never empty")
                    .push((part.to_owned(), accent));
            }
        }
    }
    lines
}

/// The size of line `i` of `n` on the bar, as a share of its text size: the
/// whole of it for a single line, as the clock has always had.
fn share(i: usize, n: usize) -> f32 {
    match (i, n) {
        (_, 0 | 1) => 1.0,
        (0, _) => FIRST,
        _ => REST,
    }
}

/// How high `n` lines are on the bar together, to the em of its text size.
fn high(n: usize) -> f32 {
    if n < 2 {
        return super::LINE;
    }
    CAPS * FIRST + (n - 1) as f32 * (APART + CAPS) * REST + DESCENT * REST
}

/// What is wrong with `template` as the clock's text on the bar or in its
/// panel, which a time in braces has to be in, if anything: a format
/// without one, such as the bare `%H:%M` of before, would show itself
/// rather than the time.
pub fn check(template: &str) -> Result<(), String> {
    if !template.contains("{:") && !template.contains("{accent:") {
        return Err("shows no time: put it in braces, as {:%H:%M}".into());
    }
    check_hover(template)
}

/// As [`check`], for the hover, which may be blank, for none.
pub fn check_hover(template: &str) -> Result<(), String> {
    if template.trim().is_empty() || render(template, &Zoned::now()).is_some() {
        Ok(())
    } else {
        Err("is not text with times in braces, as {:%H:%M}".into())
    }
}

/// What `template` shows now, as [`check`] passes it, a line break as a
/// dot between its lines, or what is wrong with it.
pub fn shows(template: &str) -> Result<String, String> {
    check(template)?;
    Ok(text(template, &Zoned::now()).replace('\n', "  ·  "))
}

/// As [`shows`], for the hover, as [`check_hover`] passes it.
pub fn shows_hover(template: &str) -> Result<String, String> {
    check_hover(template)?;
    if template.trim().is_empty() {
        return Ok("nothing".into());
    }
    Ok(text(template, &Zoned::now()))
}

/// A time whose names and figures are about as wide as any: the last
/// minute of a long month on a long weekday, so that the bar keeps room for
/// every time the format shows. A fixed date in UTC, which always exists.
fn wide() -> Zoned {
    jiff::civil::date(2026, 9, 30)
        .at(23, 58, 58, 0)
        .to_zoned(TimeZone::UTC)
        .expect("a date in UTC has no gap or overlap")
}

/// The template applied to `now`. The settings check it when they are
/// read, so a failure here means a time it cannot show, which shows the
/// template itself rather than nothing.
fn text(template: &str, now: &Zoned) -> String {
    render(template, now).unwrap_or_else(|| template.to_owned())
}

/// The ISO week `now` is in, which starts on Monday, as the month does.
fn week(now: &Zoned) -> i8 {
    now.date().iso_week_date().week()
}

/// The panel's band's figures, each with what says more under it: the
/// time, `panel`'s first line applied to `now`, over its second, and the
/// ISO week, over the day of the year.
fn figures(panel: &str, now: &Zoned) -> [(String, String); 2] {
    let text = text(panel, now);
    let mut lines = text.lines();
    let time = lines.next().unwrap_or_default().to_owned();
    let date = lines.next().unwrap_or_default().to_owned();
    let day = format!("day {} of {}", now.day_of_year(), now.days_in_year());
    [(time, date), (week(now).to_string(), day)]
}

/// Down the panel at the shipped size, where the weekdays start: under the
/// band, and under the panel's `lines` past the two the band shows.
fn weekdays_top(lines: usize) -> f32 {
    match lines.saturating_sub(2) {
        0 => BAND,
        past => BAND + past as f32 * LINE.1 + LINES_FOOT,
    }
}

/// The pieces of a line from `x` along, its middle at `y`, in `ink`, those
/// in the accent in `accent`.
fn draw_line(
    scene: &mut Scene,
    pen: &mut Pen,
    line: &[(String, bool)],
    (mut x, y): (f32, f32),
    size: f32,
    (ink, accent): (renderer::Rgba, renderer::Rgba),
) {
    for (text, lit) in line {
        let color = if *lit { accent } else { ink };
        pen.write(
            scene,
            text,
            Point::new(x, y),
            super::Align::Start,
            size,
            color,
        );
        x += pen.width(text, size);
    }
}

impl Widget for Clock {
    fn name(&self) -> &'static str {
        "clock"
    }

    fn length(&self) -> f32 {
        self.length
    }

    /// A single line about `center`, as it always was; more lines stacked
    /// round it, each at its end, so that they end where the bar's other
    /// widgets end, the first large and the others small and faint under
    /// it. A time in the accent is in the scheme's accent on any line.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let lines = lines(&self.format, pen.now);
        let n = lines.len();
        let (on, accent) = (pen.theme.on_surface, pen.theme.primary);
        let sizes: Vec<f32> = (0..n).map(|i| self.size * self.k * share(i, n)).collect();
        let widths: Vec<f32> = (lines.iter().zip(&sizes))
            .map(|(line, &size)| line.iter().map(|(t, _)| pen.width(t, size)).sum())
            .collect();
        if n < 2 {
            let x = center.x - widths[0] / 2.0;
            draw_line(scene, pen, &lines[0], (x, center.y), sizes[0], (on, accent));
            return;
        }
        // The capitals of all of them centred across the bar.
        let gap = |i: usize| if i == 0 { 0.0 } else { APART * sizes[i] };
        let height: f32 = (0..n).map(|i| gap(i) + CAPS * sizes[i]).sum();
        let mut y = center.y - height / 2.0;
        let right = center.x + widths.iter().fold(0.0f32, |a, &b| a.max(b)) / 2.0;
        for (i, line) in lines.iter().enumerate() {
            let size = sizes[i];
            y += gap(i);
            let middle = y + CAPS * size / 2.0;
            let at = middle - (pen.capitals(middle, size) - middle);
            let ink = if i == 0 { on } else { on.faded(REST_INK) };
            draw_line(
                scene,
                pen,
                line,
                (right - widths[i], at),
                size,
                (ink, accent),
            );
            y += CAPS * size;
        }
    }

    /// Its lines on one, as a message prints it.
    fn show(&self, now: &Zoned) -> String {
        text(&self.format, now).replace('\n', " ")
    }

    /// Where the other panels with a band have it, grown as the panel is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.grown(x), self.grown(y))
    }

    /// Taller for every line of the panel past the two the band shows.
    fn panel_size(&self) -> (f32, f32) {
        let top = weekdays_top(self.panel.lines().count());
        let height = top + WEEKDAY + WEEKDAYS_FOOT + WEEKS * WEEK + FOOT;
        (self.grown(WIDTH), self.grown(height))
    }

    fn hover(&self, now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::units::percent;
        (!self.hover.trim().is_empty()).then(|| {
            let zone = now.time_zone().iana_name().unwrap_or("local").to_owned();
            let secs = f32::from(now.hour()) * 3600.0
                + f32::from(now.minute()) * 60.0
                + f32::from(now.second());
            let week = week(now);
            let year = f32::from(now.day_of_year()) / f32::from(now.days_in_year());
            let of = |share: f32, whole: &str| format!("{} of the {whole}", percent(share));
            super::Hover::lead(
                Mark::Symbol(Symbol::Calendar),
                Tone::Accent,
                "",
                text(&self.hover, now),
            )
            .fact(
                Mark::Symbol(Symbol::Clock),
                Tone::Accent,
                zone,
                of(secs / 86400.0, "day"),
            )
            .fact(
                Mark::Symbol(Symbol::Calendar),
                Tone::Second,
                format!("Week {week}"),
                of(year, "year"),
            )
        })
    }

    /// The band, with the time and the week, then the panel's lines past
    /// the two the band shows, and the month across the panel.
    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        _pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if fade <= 0.0 {
            return;
        }
        let (t, now) = (pen.theme, pen.now);
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let zone = now.time_zone().iana_name().map(str::to_owned);
        let [(time, date), (week, day)] = figures(&self.panel, now);
        let pair = [
            ("Time", time.as_str(), date.as_str(), t.primary),
            ("Week", week.as_str(), day.as_str(), t.secondary),
        ];
        let title = (Symbol::Clock, "Clock", zone.as_deref());
        let big = s.g(sheet::PAIR_BIG);
        s.band(title, &pair, Family::Sans.into(), big);

        let (left, right) = (s.left(), s.right());
        let text = text(&self.panel, now);
        let size = s.g(LINE.0);
        for (k, line) in text.lines().skip(2).enumerate() {
            let y = BAND + k as f32 * LINE.1 + LINE.1 / 2.0;
            let (at, ink) = (s.at((left + right) / 2.0, y), s.ink(0.7));
            s.pen.text(s.scene, line, at, size, ink);
        }
        let mut y = s.p0.y + s.g(weekdays_top(self.panel.lines().count()));
        let (weekday, day_size, week) = (s.g(WEEKDAY), s.g(DAY), s.g(WEEK));
        let column = (right - left) / 7.0;
        let x = |i: usize| left + (i as f32 + 0.5) * column;
        for (i, day) in WEEKDAYS.iter().enumerate() {
            let (at, ink) = (Point::new(x(i), y + weekday / 2.0), s.ink(0.45));
            s.pen.text(s.scene, day, at, weekday, ink);
        }
        y += weekday + s.g(WEEKDAYS_FOOT);
        let date = now.date();
        let first = date.first_of_month().weekday().to_monday_zero_offset() as usize;
        let today = date.day() as usize;
        for day in 1..=date.days_in_month() as usize {
            let cell = first + day - 1;
            let at = Point::new(x(cell % 7), y + (cell / 7) as f32 * week + week / 2.0);
            let label = day.to_string();
            if day == today {
                s.scene.push(Circle {
                    center: at,
                    r: s.g(12.0),
                    color: t.primary.alpha(fade),
                });
                s.pen
                    .text(s.scene, &label, at, day_size, t.surface.alpha(fade));
            } else {
                let ink = s.ink(0.85);
                s.pen.text(s.scene, &label, at, day_size, ink);
            }
        }
    }

    fn next_change(&self, now: &Zoned) -> Option<Duration> {
        let into = Duration::from_nanos(now.subsec_nanosecond().max(0) as u64);
        let step = if self.seconds {
            1
        } else {
            60 - now.second().clamp(0, 59) as u64
        };
        Some(Duration::from_secs(step).saturating_sub(into))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(format: &str) -> Clock {
        let settings = config::Clock {
            format: format.into(),
            panel: "{:%H:%M}\n{:%A}".into(),
            hover: String::new(),
            ..config::Config::default().clock
        };
        let fit = super::super::Fit::new(crate::panel::Orientation::Horizontal, 100.0);
        Clock::new(&settings, crate::fonts::SHIPPED, &mut Fonts::default(), fit)
    }

    fn at(h: i8, m: i8, s: i8, ns: i32) -> Zoned {
        jiff::civil::date(2026, 11, 2)
            .at(h, m, s, ns)
            .to_zoned(TimeZone::UTC)
            .unwrap()
    }

    #[test]
    fn it_shows_the_time_in_its_format() {
        assert_eq!(clock("{:%H:%M}").show(&at(9, 5, 30, 0)), "09:05");
        assert_eq!(clock("{:%-I:%M %p}").show(&at(21, 5, 30, 0)), "9:05 PM");
        assert_eq!(
            clock("{:%H:%M %a, %d. %b}").show(&at(9, 5, 30, 0)),
            "09:05 Mon, 02. Nov"
        );
    }

    #[test]
    fn times_go_in_braces_and_braces_are_doubled() {
        let now = at(9, 5, 30, 0);
        assert_eq!(
            render("Week {:%V}, {:%A}", &now).unwrap(),
            "Week 45, Monday"
        );
        assert_eq!(render("{{{:%H}}}", &now).unwrap(), "{09}");
        assert_eq!(render("no time", &now).unwrap(), "no time");
        for broken in ["{:%H", "{%H}", "{}", "}", "{:%H:%}"] {
            assert_eq!(render(broken, &now), None, "{broken}");
        }
    }

    #[test]
    fn a_field_s_text_shows_as_the_clock_shows_it_or_what_is_wrong() {
        assert!(shows("{:%H}").unwrap().chars().all(|c| c.is_ascii_digit()));
        assert!(shows("{:%H}\n{:%H}").unwrap().contains("  ·  "));
        assert!(shows("%H:%M").unwrap_err().contains("braces"));
        assert_eq!(shows_hover("").unwrap(), "nothing");
        assert!(shows_hover("{:%H").is_err());
    }

    #[test]
    fn the_hover_shows_only_when_it_says_something() {
        let now = at(9, 5, 30, 0);
        assert!(clock("{:%H:%M}").hover(&now).is_none());
        let mut with = clock("{:%H:%M}");
        with.hover = "{:%A}".into();
        let h = with.hover(&now).unwrap();
        assert_eq!(h.figures()[0], ("", "Monday"));
    }

    /// Leading with its `hover`, then its zone, with how much of the day
    /// has gone, and its week, with how much of the year: the 2nd of
    /// November is its 306th day of 365.
    #[test]
    fn the_hover_tells_the_zone_and_the_week_with_their_shares() {
        let mut c = clock("{:%H:%M}");
        c.hover = "{:%A}".into();
        let h = c.hover(&at(18, 0, 0, 0)).unwrap();
        assert_eq!(
            h.figures(),
            [
                ("", "Monday"),
                ("UTC", "75% of the day"),
                ("Week 45", "84% of the year")
            ]
        );
    }

    fn figure(figure: &str, under: &str) -> (String, String) {
        (figure.to_owned(), under.to_owned())
    }

    /// The time as `panel`'s first line says it, over its second; and the
    /// week, as ISO 8601 numbers it, as the month starts its weeks.
    #[test]
    fn the_clock_s_band_shows_the_time_and_the_iso_week() {
        let monday = at(9, 5, 30, 0);
        let [time, week] = figures("{:%H:%M}\n{:%A}", &monday);
        assert_eq!(time, figure("09:05", "Monday"));
        assert_eq!(week.0, "45");
        let [time, _] = figures("{:%-I:%M %p}", &monday);
        assert_eq!(time, figure("9:05 AM", ""), "a line alone");
    }

    /// At the turn of the year too, where the ISO week is the last one's:
    /// the 1st of January 2027 is a Friday, in 2026's 53rd week.
    #[test]
    fn the_week_figure_says_the_day_of_the_year_under_it() {
        let day = |y, m, d| {
            let now = jiff::civil::date(y, m, d).at(12, 0, 0, 0);
            let [_, week] = figures("{:%H:%M}", &now.to_zoned(TimeZone::UTC).unwrap());
            week
        };
        assert_eq!(day(2026, 11, 2), figure("45", "day 306 of 365"));
        assert_eq!(day(2026, 12, 31), figure("53", "day 365 of 365"));
        assert_eq!(day(2027, 1, 1), figure("53", "day 1 of 365"));
        assert_eq!(day(2028, 12, 31), figure("52", "day 366 of 366"));
    }

    /// Small, over the month, which starts under the last of them; the
    /// panel is taller by them alone.
    #[test]
    fn the_panel_s_lines_after_the_second_stay_under_the_band() {
        let mut two = clock("{:%H:%M}");
        two.panel = "{:%H:%M}\n{:%A}".into();
        let mut four = two.clone();
        four.panel = "{:%H:%M}\n{:%A}\nlate\nand later still".into();
        let (w, h) = two.panel_size();
        assert_eq!(four.panel_size(), (w, h + 2.0 * LINE.1 + LINES_FOOT));
        // The lines of text under the band, above the weekdays, by their
        // middles and their widths, and those of the lines past the second.
        let lines = |c: &Clock| {
            let (w, h) = c.panel_size();
            let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
            crate::testing::with_pen(|pen| {
                let mut scene = Scene::new();
                c.draw_panel(&mut scene, rect, 1.0, None, pen);
                let weekdays = c.grown(weekdays_top(c.panel.lines().count()));
                let drawn: Vec<(f32, f32)> = (scene.shapes.iter())
                    .filter(|s| s.coverage().is_some())
                    .map(|s| s.bounds())
                    .map(|[a, b]| ((a.y + b.y) / 2.0, b.x - a.x))
                    .filter(|&(y, _)| y > c.grown(BAND) && y < weekdays)
                    .collect();
                let size = c.grown(LINE.0);
                let past: Vec<f32> = (c.panel.lines().skip(2))
                    .map(|line| pen.width(line, size).ceil())
                    .collect();
                (drawn, past)
            })
        };
        assert_eq!(lines(&two).0, []);
        let (under, past) = lines(&four);
        assert_eq!(under.len(), 2, "{under:?}");
        for (k, (y, w)) in under.into_iter().enumerate() {
            let line = BAND + k as f32 * LINE.1 + LINE.1 / 2.0;
            assert!((y - line).abs() < 2.0, "{k}: {y} for {line}");
            assert!((w - past[k]).abs() < 0.5, "{k}: {w} wide for {}", past[k]);
        }
    }

    #[test]
    fn it_changes_at_the_turn_of_each_minute_or_second() {
        let half = 500_000_000;
        assert_eq!(
            clock("{:%H:%M}").next_change(&at(9, 5, 30, half)),
            Some(Duration::from_millis(29_500))
        );
        assert_eq!(
            clock("{:%H:%M}").next_change(&at(9, 5, 0, 0)),
            Some(Duration::from_secs(60))
        );
        assert_eq!(
            clock("{:%H:%M:%S}").next_change(&at(9, 5, 30, half)),
            Some(Duration::from_millis(500))
        );
    }

    #[test]
    fn its_length_has_room_for_every_time_its_format_shows() {
        let short = clock("{:%H:%M}").length();
        let long = clock("{:%A %H:%M}").length();
        assert!(short > 2.0 * PAD && long > short, "{short} {long}");
    }
}
