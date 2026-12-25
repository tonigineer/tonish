//! The clock: the time on the bar, in the settings' format, its first line
//! large and the others small under it, or, on a bar down a side, every
//! line one size, the first in the accent; in its panel the panel's lines, the
//! first two as the band's first figure, above a month with its holidays,
//! which arrows go through; and in a small card under it while the pointer
//! rests on it, the hover's. Each is text with times in braces, `{:%H:%M}`,
//! or `{accent:%a}` for one in the accent, as [`render`] reads it.

pub mod holidays;

use std::cell::Cell;
use std::time::Duration;

use jiff::civil::Date;
use jiff::fmt::strtime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Zoned};
use renderer::{Circle, Point, Scene};

use super::hover::{Mark, Tone};
use super::sheet::{self, BAND, Sheet};
use super::{Card, Line, Pen, Pressed, Widget};
use crate::config;
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::Symbol;
use crate::panel::Orientation;
use holidays::Holidays;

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
/// Every line's size on a bar down a side, where it has more than one, as
/// a share of the bar's text size: lines of two digits, such as the hours
/// over the minutes, are too short to rank by size, and at this share two
/// digits stay inside a bar 40 across.
const EVEN: f32 = 10.0 / 12.0;
/// What marks a time in braces as one in the accent, before its colon.
const ACCENT: &str = "accent";

/// At [`fonts::SHIPPED`](crate::fonts::SHIPPED): the panel's width, as the
/// other panels with a band have it; a line of the panel's past the two the
/// band shows, its size and the room it takes, and the room under the last
/// of them; the weekdays' size and the room under them; a day's size; the
/// height a month's weeks share, however many it has, so that the panel is
/// one height all year and has no room left over under a short month; and
/// the room under the last week.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const LINE: (f32, f32) = (sheet::ROW, 20.0);
const LINES_FOOT: f32 = 10.0;
const WEEKDAY: f32 = 11.0;
const WEEKDAYS_FOOT: f32 = 14.0;
const DAY: f32 = 13.0;
const WEEKS: f32 = 150.0;
const FOOT: f32 = 12.0;
/// The row above the month with its name and the arrows: the name's size
/// and the row's height; and the room an arrow is pressed in, across, and
/// its symbol's side.
const TITLE: (f32, f32) = (12.5, 34.0);
const ARROW: (f32, f32) = (26.0, 14.0);
/// How far apart the two chevrons of a year's arrow are, as a share of
/// their side.
const DOUBLE: f32 = 0.2;

/// Weeks start on Monday, as ISO 8601 has them.
pub(crate) const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    format: String,
    panel: String,
    hover: String,
    /// Of its bar, which decides how several lines show.
    orientation: Orientation,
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
    holidays: Holidays,
    /// The month the panel shows, as months after the one it is now, on which
    /// it opens again.
    away: Cell<i32>,
}

/// What a press on the panel's month is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// An arrow, which goes this many months.
    Arrow(i32),
    /// The month's name, which goes back to the one it is now.
    Title,
    /// A day of the month shown.
    Day(i8),
}

/// The arrows from the left: a year back, a month back, a month on and a
/// year on.
const ARROWS: [i32; 4] = [-12, -1, 1, 12];

/// Where the month's parts are on the panel, in logical pixels.
struct Month {
    /// Where the row with the month's name starts down, and its middle.
    top: f32,
    title: f32,
    /// The arrows' middles across, in the order of [`ARROWS`], and half the
    /// room each is pressed in.
    arrows: [f32; 4],
    reach: f32,
    left: f32,
    column: f32,
    /// Where the weekdays start down, where the weeks do, and how high one
    /// is.
    weekdays: f32,
    weeks: f32,
    week: f32,
}

impl Clock {
    /// Measures its text, `size` to the em, as [`Fonts::measure`] does.
    pub fn new(settings: &config::Clock, size: f32, fonts: &mut Fonts, fit: super::Fit) -> Self {
        let wide = wide();
        let sample = text(&settings.format, &wide);
        let lines = lines(&settings.format, &wide);
        let width = (lines.iter().enumerate())
            .map(|(i, line)| {
                let size = size * share(i, lines.len(), fit.orientation);
                (line.iter())
                    .map(|(t, _)| fonts.measure(Family::Sans, t, size))
                    .sum::<f32>()
            })
            .fold(0.0, f32::max);
        let high = high(lines.len(), fit.orientation);
        let (k, length) = fit.block(width, size * high, PAD);
        let later = wide
            .checked_add(SignedDuration::from_secs(1))
            .unwrap_or_else(|_| wide.clone());
        Self {
            seconds: text(&settings.format, &later) != sample,
            format: settings.format.clone(),
            panel: settings.panel.clone(),
            hover: settings.hover.clone(),
            orientation: fit.orientation,
            length,
            size,
            k,
            high,
            holidays: Holidays::parse(&settings.holidays).unwrap_or_default(),
            away: Cell::new(0),
        }
    }

    /// The first day of the month the panel shows.
    fn shown(&self, now: &Zoned) -> Date {
        month_after(now, self.away.get()).unwrap_or_else(|| now.date().first_of_month())
    }

    /// Goes `months` from the month the panel shows, or nowhere past the
    /// years jiff has dates in.
    fn go(&self, months: i32, now: &Zoned) {
        let away = self.away.get() + months;
        if month_after(now, away).is_some() {
            self.away.set(away);
        }
    }

    /// Where the parts of the month whose first day is `first` are, on a
    /// panel whose top-left corner is `p0`.
    fn month(&self, p0: Point, first: Date) -> Month {
        let g = |v: f32| self.grown(v);
        let (left, right) = (p0.x + g(sheet::INSET), p0.x + g(WIDTH - sheet::INSET));
        let top = p0.y + g(month_top(self.panel.lines().count()));
        let weekdays = top + g(TITLE.1);
        let weeks = weekdays + g(WEEKDAY + WEEKDAYS_FOOT);
        let room = g(ARROW.0);
        Month {
            top,
            title: top + g(TITLE.1) / 2.0,
            arrows: [
                left + room / 2.0,
                left + room * 1.5,
                right - room * 1.5,
                right - room / 2.0,
            ],
            reach: room / 2.0,
            left,
            column: (right - left) / 7.0,
            weekdays,
            weeks,
            week: g(WEEKS) / f32::from(weeks_of(first)),
        }
    }

    /// What `at` is on, on a panel whose top-left corner is `p0`, showing
    /// the month whose first day is `first`.
    fn hit(&self, at: Point, p0: Point, first: Date) -> Option<Hit> {
        let m = self.month(p0, first);
        if (at.y - m.title).abs() < m.reach {
            if let Some(i) = (m.arrows.iter()).position(|x| (at.x - x).abs() < m.reach) {
                return Some(Hit::Arrow(ARROWS[i]));
            }
            let (from, to) = (m.arrows[1] + m.reach, m.arrows[2] - m.reach);
            return (from..to).contains(&at.x).then_some(Hit::Title);
        }
        let (column, row) = ((at.x - m.left) / m.column, (at.y - m.weeks) / m.week);
        if !(0.0..7.0).contains(&column) || !(0.0..f32::from(weeks_of(first))).contains(&row) {
            return None;
        }
        let lead = first.weekday().to_monday_zero_offset();
        let day = row as i8 * 7 + column as i8 - lead + 1;
        (1..=first.days_in_month())
            .contains(&day)
            .then_some(Hit::Day(day))
    }

    /// What its hover's text, `clock.hover`, says at `now`; none while it
    /// is blank, which shows no hover.
    fn hover_text(&self, now: &Zoned) -> Option<String> {
        (!self.hover.trim().is_empty()).then(|| text(&self.hover, now))
    }

    /// The first of the holidays it marks after `today`, this year's or
    /// else the next year's, with its name.
    fn next_holiday(&self, today: Date) -> Option<(Date, &'static str)> {
        let year = |y: i16| self.holidays.of(y).into_iter();
        // No year after the last jiff has dates in, whose days would panic.
        let next = (today.year() < Date::MAX.year()).then(|| today.year() + 1);
        let next = next.into_iter().flat_map(year);
        (year(today.year()).chain(next)).find(|(day, _)| *day > today)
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

/// The size of line `i` of `n` on a bar of `orientation`, as a share of its
/// text size: the whole of it for a single line, as the clock has always
/// had, and for several, the first large and the others small along the
/// top or the bottom, and all alike down a side.
fn share(i: usize, n: usize, orientation: Orientation) -> f32 {
    match (i, n, orientation) {
        (_, 0 | 1, _) => 1.0,
        (_, _, Orientation::Vertical) => EVEN,
        (0, _, Orientation::Horizontal) => FIRST,
        (_, _, Orientation::Horizontal) => REST,
    }
}

/// How high `n` lines are together on a bar of `orientation`, to the em of
/// its text size.
fn high(n: usize, orientation: Orientation) -> f32 {
    if n < 2 {
        return super::LINE;
    }
    let (first, rest) = (share(0, n, orientation), share(1, n, orientation));
    CAPS * first + (n - 1) as f32 * (APART + CAPS) * rest + DESCENT * rest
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

/// How long from `today` until `day`, in days: "tomorrow", "in 16 days".
fn until(today: Date, day: Date) -> String {
    match today.until(day).map_or(0, |span| span.get_days()) {
        1 => "tomorrow".into(),
        days => format!("in {days} days"),
    }
}

/// The first day of the month `months` after the one `now` is in, in the
/// years jiff has dates in, -9999 to 9999.
fn month_after(now: &Zoned, months: i32) -> Option<Date> {
    let first = now.date().first_of_month();
    first.checked_add(Span::new().months(months)).ok()
}

/// How many weeks the month whose first day is `first` has a part in.
pub(crate) fn weeks_of(first: Date) -> i8 {
    (first.weekday().to_monday_zero_offset() + first.days_in_month() + 6) / 7
}

/// Down the panel at the shipped size, where the month starts, with the
/// row of its name: under the band, and under the panel's `lines` past
/// the two the band shows.
fn month_top(lines: usize) -> f32 {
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

    /// A single line about `center`; more lines stacked round it, each at
    /// its end, so that they end where the bar's other widgets end, the
    /// first large and the others small and faint under it. On a bar down
    /// a side, where nothing ends beside them, they are centred across the
    /// bar instead, and the first is told from the others by the accent
    /// rather than by its size. A time in the accent is in the scheme's
    /// accent on any line.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let lines = lines(&self.format, pen.now);
        let n = lines.len();
        let (on, accent) = (pen.theme.on_surface, pen.theme.primary);
        let sizes: Vec<f32> = (0..n)
            .map(|i| self.size * self.k * share(i, n, self.orientation))
            .collect();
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
            let (x, ink) = match (self.orientation, i) {
                (Orientation::Horizontal, 0) => (right - widths[i], on),
                (Orientation::Horizontal, _) => (right - widths[i], on.faded(REST_INK)),
                (Orientation::Vertical, 0) => (center.x - widths[i] / 2.0, accent),
                (Orientation::Vertical, _) => (center.x - widths[i] / 2.0, on),
            };
            draw_line(scene, pen, line, (x, at), size, (ink, accent));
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
        let top = month_top(self.panel.lines().count());
        let height = top + TITLE.1 + WEEKDAY + WEEKDAYS_FOOT + WEEKS + FOOT;
        (self.grown(WIDTH), self.grown(height))
    }

    /// The day `clock.hover` writes, and its week; none while it is blank.
    fn hover_line(&self, now: &Zoned) -> Option<Line> {
        let day = self.hover_text(now)?;
        let week = week(now).to_string();
        Some(
            Line::new()
                .figure(Mark::Symbol(Symbol::Calendar), Tone::Accent, "", day)
                .figure(None, Tone::Second, "Week", week),
        )
    }

    /// Under the day `clock.hover` writes, its week, the next holiday where
    /// it marks some, and the time zone.
    fn hover_card(&self, now: &Zoned) -> Option<Card> {
        let day = self.hover_text(now)?;
        let mut card = Card::new(day).row(
            Mark::Symbol(Symbol::Calendar),
            Tone::Second,
            "Week",
            week(now).to_string(),
        );
        if let Some((date, name)) = self.next_holiday(now.date()) {
            let next = format!("{name}, {}", until(now.date(), date));
            card = card.row(Mark::Dot, Tone::Accent, "Next holiday", next);
        }
        let zone = now.time_zone().iana_name().unwrap_or("local").to_owned();
        Some(card.row(Mark::Symbol(Symbol::Clock), Tone::Accent, "Time zone", zone))
    }

    /// The month as its panel shows it, today circled and its holidays
    /// marked, and the next holiday under it.
    fn hover_pictures(&self, now: &Zoned) -> Option<Card> {
        self.hover_text(now)?;
        let today = now.date();
        let first = today.first_of_month();
        let marked = (self.holidays.of(first.year()).into_iter())
            .filter(|(day, _)| day.month() == first.month())
            .map(|(day, _)| day.day())
            .collect();
        let title = strtime::format("%B %Y", first).unwrap_or_default();
        let card = Card::new(title).aside(format!("week {}", week(now))).month(
            first,
            Some(today.day()),
            marked,
            Tone::Accent,
        );
        Some(match self.next_holiday(today) {
            Some((date, name)) => card.row(Mark::Dot, Tone::Accent, name, until(today, date)),
            None => card,
        })
    }

    /// The band, with the time and the week, then the panel's lines past
    /// the two the band shows, and the month shown across the panel, under
    /// its name and arrows, with its holidays.
    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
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
        let first = self.shown(now);
        let m = self.month(s.p0, first);
        let hit = pointer.and_then(|at| self.hit(at, s.p0, first));
        let side = s.g(ARROW.1);
        for (i, (&x, months)) in m.arrows.iter().zip(ARROWS).enumerate() {
            let ink = s.ink(if hit == Some(Hit::Arrow(months)) {
                0.95
            } else {
                0.5
            });
            let symbol = if i < 2 {
                Symbol::ChevronLeft
            } else {
                Symbol::ChevronRight
            };
            let apart: &[f32] = if months.abs() == 12 {
                &[-DOUBLE, DOUBLE]
            } else {
                &[0.0]
            };
            for d in apart {
                let at = Point::new(x + d * side, m.title);
                s.pen.icon(s.scene, symbol, at, side, ink);
            }
        }
        let (weekday, day_size) = (s.g(WEEKDAY), s.g(DAY));
        let x = |i: i8| m.left + (f32::from(i) + 0.5) * m.column;
        for (i, day) in (0..).zip(WEEKDAYS) {
            let (at, ink) = (Point::new(x(i), m.weekdays + weekday / 2.0), s.ink(0.45));
            s.pen.text(s.scene, day, at, weekday, ink);
        }
        let lead = first.weekday().to_monday_zero_offset();
        let today = (first == now.date().first_of_month()).then(|| now.date().day());
        let holidays: Vec<(i8, &str)> = (self.holidays.of(first.year()).into_iter())
            .filter(|(day, _)| day.month() == first.month())
            .map(|(day, name)| (day.day(), name))
            .collect();
        let holiday = |day: i8| holidays.iter().find(|(d, _)| *d == day).map(|(_, n)| *n);
        for day in 1..=first.days_in_month() {
            let cell = lead + day - 1;
            let y = m.weeks + f32::from(cell / 7) * m.week + m.week / 2.0;
            let at = Point::new(x(cell % 7), y);
            let label = day.to_string();
            let named = holiday(day).is_some();
            let ink = if Some(day) == today {
                s.scene.push(Circle {
                    center: at,
                    r: s.g(12.0),
                    color: t.primary.alpha(fade),
                });
                t.surface.alpha(fade)
            } else if named {
                if hit == Some(Hit::Day(day)) {
                    s.scene.push(Circle {
                        center: at,
                        r: s.g(12.0),
                        color: s.ink(0.08),
                    });
                }
                s.faded(t.primary)
            } else {
                s.ink(0.85)
            };
            s.pen.text(s.scene, &label, at, day_size, ink);
            // In the figure's ink, since it lies on today's circle where the
            // holiday is today.
            if named {
                s.scene.push(Circle {
                    center: Point::new(at.x, at.y + s.g(9.0)),
                    r: s.g(1.5),
                    color: ink,
                });
            }
        }
        // The holiday under the pointer is named in the month's place. The
        // month itself is lit only away from the one it is now, where a press
        // on it does something.
        let named = match hit {
            Some(Hit::Day(day)) => holiday(day),
            _ => None,
        };
        let lit = named.is_some() || (hit == Some(Hit::Title) && self.away.get() != 0);
        let month = || strtime::format("%B %Y", first).unwrap_or_default();
        let name = named.map_or_else(month, str::to_owned);
        let ink = if lit { s.faded(t.primary) } else { s.ink(0.9) };
        let at = Point::new((left + right) / 2.0, m.title);
        // A long holiday's name in a wide font would reach over the arrows.
        let size = s.g(TITLE.0);
        let room = m.arrows[2] - m.arrows[1] - 2.0 * m.reach;
        let size = size * (room / s.pen.width(&name, size)).min(1.0);
        s.pen.text(s.scene, &name, at, size, ink);
    }

    /// The arrows go through the months and the years, and the month's
    /// name, away from the one it is now, back to it.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let now = Zoned::now();
        match self.hit(at, p0, self.shown(&now)) {
            Some(Hit::Arrow(months)) => self.go(months, &now),
            Some(Hit::Title) if self.away.get() != 0 => self.away.set(0),
            _ => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        match self.hit(at, p0, self.shown(&Zoned::now())) {
            Some(Hit::Arrow(_)) => true,
            Some(Hit::Title) => self.away.get() != 0,
            _ => false,
        }
    }

    /// For the arrows lit and the holiday's name under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        self.away.set(0);
    }

    /// Over the month, a month a notch, as the sound's and the brightness's
    /// steps are, since Hyprland's `input:scroll_factor` makes one notch
    /// several steps.
    fn scroll_panel(&self, at: Point, [p0, _]: [Point; 2], steps: f32) -> bool {
        if at.y < self.month(p0, self.shown(&Zoned::now())).top {
            return false;
        }
        self.go(steps.signum() as i32, &Zoned::now());
        true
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
    use crate::testing::{with_pen, written_in};

    fn settings(format: &str) -> config::Clock {
        config::Clock {
            format: format.into(),
            panel: "{:%H:%M}\n{:%A}".into(),
            hover: String::new(),
            holidays: String::new(),
            ..config::Config::default().clock
        }
    }

    fn clock(format: &str) -> Clock {
        let fit = super::super::Fit::new(Orientation::Horizontal, 100.0);
        let fonts = &mut Fonts::default();
        Clock::new(&settings(format), crate::fonts::SHIPPED, fonts, fit)
    }

    /// The clock showing `format` on a bar of `orientation` 100 across,
    /// which scales nothing the tests write, measured in the fonts the
    /// tests' pen draws in.
    fn clock_on(format: &str, orientation: Orientation) -> Clock {
        let fit = super::super::Fit::new(orientation, 100.0);
        let settings = settings(format);
        with_pen(|pen| Clock::new(&settings, crate::fonts::SHIPPED, pen.fonts, fit))
    }

    /// Where the tests draw the clock on its bar.
    const CENTER: Point = Point { x: 50.0, y: 200.0 };

    fn on_bar(c: &Clock) -> Scene {
        with_pen(|pen| {
            let mut scene = Scene::new();
            c.draw(&mut scene, CENTER, pen);
            scene
        })
    }

    /// The one place `text` is written in `scene` at `size`, and its
    /// colour there.
    fn line(scene: &Scene, text: &str, size: f32) -> ([Point; 2], renderer::Rgba) {
        let places = written_in(scene, Family::Sans, text, size).expect("a font");
        let [at] = places[..] else {
            panic!("{text} at {size}: {places:?}");
        };
        let shape = scene.shapes.iter().find(|s| s.bounds() == at);
        (at, shape.expect("its shape").color())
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

    /// In none of its forms while `clock.hover` is blank.
    #[test]
    fn the_hover_shows_only_when_it_says_something() {
        let now = at(9, 5, 30, 0);
        let blank = clock("{:%H:%M}");
        assert!(blank.hover_line(&now).is_none());
        assert!(blank.hover_card(&now).is_none());
        assert!(blank.hover_pictures(&now).is_none());
        let mut with = clock("{:%H:%M}");
        with.hover = "{:%A}".into();
        let line = with.hover_line(&now).unwrap();
        assert_eq!(line.figures(), [("", "Monday"), ("Week", "45")]);
    }

    /// A clock that marks Brandenburg's holidays, its hover the weekday.
    fn in_brandenburg() -> Clock {
        let mut c = clock("{:%H:%M}");
        c.hover = "{:%A}".into();
        c.holidays = Holidays::parse("de-bb").unwrap();
        c
    }

    /// After today and not on it, this year's or else the next year's,
    /// and none where it marks no holidays, nor past the last year jiff
    /// has dates in.
    #[test]
    fn the_next_holiday_is_the_first_after_today_or_next_year_s() {
        let c = in_brandenburg();
        let next = |y, m, d| c.next_holiday(jiff::civil::date(y, m, d));
        let christmas = jiff::civil::date(2026, 12, 25);
        assert_eq!(next(2026, 11, 2), Some((christmas, "1. Weihnachtstag")));
        assert_eq!(next(2026, 12, 25).map(|(d, _)| d.day()), Some(26));
        let new_year = jiff::civil::date(2027, 1, 1);
        assert_eq!(next(2026, 12, 27), Some((new_year, "Neujahr")));
        assert_eq!(next(9999, 12, 27), None);
        assert_eq!(clock("{:%H:%M}").next_holiday(christmas), None);
        assert_eq!(until(christmas, new_year), "in 7 days");
        assert_eq!(until(christmas, christmas.tomorrow().unwrap()), "tomorrow");
    }

    /// Under the day `clock.hover` writes, its week, the next holiday by
    /// its name and the days to it, and the time zone; without holidays,
    /// the week and the zone.
    #[test]
    fn the_clock_s_card_names_the_week_and_the_next_holiday() {
        let now = at(18, 0, 0, 0);
        let card = in_brandenburg().hover_card(&now).unwrap();
        assert_eq!(card.heading(), ("Monday", ""));
        let rows = [
            ("Week", "45"),
            ("Next holiday", "1. Weihnachtstag, in 53 days"),
            ("Time zone", "UTC"),
        ];
        assert_eq!(card.rows(), rows);
        let mut plain = clock("{:%H:%M}");
        plain.hover = "{:%A}".into();
        let card = plain.hover_card(&now).unwrap();
        assert_eq!(card.rows(), [rows[0], rows[2]]);
    }

    /// Titled by the month and its year, with the week aside: the month,
    /// today in it and its holidays marked, then the next holiday.
    #[test]
    fn the_clock_s_pictures_show_the_month_with_today_and_its_holidays() {
        let now = jiff::civil::date(2026, 12, 10)
            .at(9, 0, 0, 0)
            .to_zoned(TimeZone::UTC)
            .unwrap();
        let card = in_brandenburg().hover_pictures(&now).unwrap();
        assert_eq!(card.heading(), ("December 2026", "week 50"));
        assert_eq!(card.kinds(), ["month", "row"]);
        let first = jiff::civil::date(2026, 12, 1);
        assert_eq!(card.month_shown(), Some((first, Some(10), &[25, 26][..])));
        assert_eq!(card.rows(), [("1. Weihnachtstag", "in 15 days")]);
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
        // The lines of text under the band, above the month, by their
        // middles and their widths, and those of the lines past the second.
        let lines = |c: &Clock| {
            let (w, h) = c.panel_size();
            let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
            crate::testing::with_pen(|pen| {
                let mut scene = Scene::new();
                c.draw_panel(&mut scene, rect, 1.0, None, pen);
                let month = c.grown(month_top(c.panel.lines().count()));
                let drawn: Vec<(f32, f32)> = (scene.shapes.iter())
                    .filter(|s| s.coverage().is_some())
                    .map(|s| s.bounds())
                    .map(|[a, b]| ((a.y + b.y) / 2.0, b.x - a.x))
                    .filter(|&(y, _)| y > c.grown(BAND) && y < month)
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

    /// The clock's panel, from the corner the pointer is measured from.
    fn panel(c: &Clock) -> [Point; 2] {
        let (w, h) = c.panel_size();
        [Point::new(0.0, 0.0), Point::new(w, h)]
    }

    fn month(year: i16, month: i8) -> Date {
        jiff::civil::date(year, month, 1)
    }

    #[test]
    fn the_arrows_go_a_month_or_a_year_and_the_month_s_name_back_to_today() {
        let (c, now) = (clock("{:%H:%M}"), at(9, 5, 30, 0));
        let rect = panel(&c);
        let m = c.month(rect[0], month(2026, 11));
        let press = |x, button| c.press_panel(Point::new(x, m.title), rect, button);
        let left = engine::Button::Left;
        let name = (m.arrows[1] + m.arrows[2]) / 2.0;
        let to = [
            month(2025, 11),
            month(2026, 10),
            month(2026, 12),
            month(2027, 11),
        ];
        for (arrow, to) in m.arrows.into_iter().zip(to) {
            assert!(!c.pressable(Point::new(name, m.title), rect));
            assert_eq!(press(name, left), Pressed::Nothing);
            assert!(c.pressable(Point::new(arrow, m.title), rect));
            assert_eq!(press(arrow, engine::Button::Right), Pressed::Nothing);
            assert_eq!(c.shown(&now), month(2026, 11));
            assert_eq!(press(arrow, left), Pressed::Redraw);
            assert_eq!(c.shown(&now), to);
            assert!(c.pressable(Point::new(name, m.title), rect));
            assert_eq!(press(name, left), Pressed::Redraw);
            assert_eq!(c.shown(&now), month(2026, 11));
        }
    }

    #[test]
    fn a_notch_of_the_wheel_over_the_month_goes_one_month_however_far_it_scrolls() {
        let (c, now) = (clock("{:%H:%M}"), at(9, 5, 30, 0));
        let rect = panel(&c);
        let over = Point::new(100.0, c.month(rect[0], month(2026, 11)).weeks);
        assert!(c.scroll_panel(over, rect, 3.0));
        assert_eq!(c.shown(&now), month(2026, 12));
        assert!(c.scroll_panel(over, rect, 0.25));
        assert_eq!(c.shown(&now), month(2027, 1));
        assert!(c.scroll_panel(over, rect, -5.0));
        assert_eq!(c.shown(&now), month(2026, 12));
        let band = Point::new(100.0, 20.0);
        assert!(!c.scroll_panel(band, rect, 1.0));
        assert_eq!(c.shown(&now), month(2026, 12));
    }

    #[test]
    fn closed_the_panel_goes_back_to_today_s_month() {
        let (c, now) = (clock("{:%H:%M}"), at(9, 5, 30, 0));
        c.go(-12, &now);
        c.panel_closed();
        assert_eq!(c.shown(&now), month(2026, 11));
    }

    /// And draws the last months there are, with their holidays.
    #[test]
    fn the_month_stops_at_either_end_of_the_years_jiff_has_dates_in() {
        let mut c = clock("{:%H:%M}");
        c.holidays = Holidays::parse("de-bb").unwrap();
        let now = Zoned::now();
        for (step, end) in [(1, month(9999, 12)), (-1, month(-9999, 1))] {
            for _ in 0..20_000 {
                c.go(12 * step, &now);
            }
            for _ in 0..12 {
                c.go(step, &now);
            }
            assert_eq!(c.shown(&now), end);
            assert!(!drawn(&c, None).shapes.is_empty());
        }
    }

    /// The clock's panel, with the pointer at `pointer`.
    fn drawn(c: &Clock, pointer: Option<Point>) -> Scene {
        let mut scene = Scene::new();
        crate::testing::with_pen(|pen| c.draw_panel(&mut scene, panel(c), 1.0, pointer, pen));
        scene
    }

    /// A clock that marks the holidays of `code`, its panel on the month
    /// that starts on `first`.
    fn showing(code: &str, first: Date) -> Clock {
        let mut c = clock("{:%H:%M}");
        c.holidays = Holidays::parse(code).unwrap();
        let now = Zoned::now().date().first_of_month();
        let away = now.until((jiff::Unit::Month, first)).unwrap();
        c.away.set(away.get_months());
        c
    }

    /// October 2017 has two of Germany's holidays, the 3rd and the 31st, and
    /// never today.
    fn in_october_2017() -> Clock {
        showing("de", month(2017, 10))
    }

    /// Where `date` is on the panel of `c`, which shows its month.
    fn place(c: &Clock, date: Date) -> Point {
        let first = date.first_of_month();
        let m = c.month(panel(c)[0], first);
        let cell = first.weekday().to_monday_zero_offset() + date.day() - 1;
        Point::new(
            m.left + (f32::from(cell % 7) + 0.5) * m.column,
            m.weeks + (f32::from(cell / 7) + 0.5) * m.week,
        )
    }

    fn october(c: &Clock, day: i8) -> Point {
        place(c, jiff::civil::date(2017, 10, day))
    }

    #[test]
    fn holidays_are_in_the_accent_with_a_dot_under_them() {
        let c = in_october_2017();
        let (scene, accent) = (drawn(&c, None), crate::theme::Theme::builtin().primary);
        let in_accent = |at: Point, size: f32| {
            (scene.shapes.iter()).any(|s| {
                let [a, b] = s.bounds();
                let off = ((a.x + b.x) / 2.0 - at.x).hypot((a.y + b.y) / 2.0 - at.y);
                s.color() == accent && off < 2.0 && b.x - a.x < size
            })
        };
        for day in 1..=31 {
            let at = october(&c, day);
            let marked = [3, 31].contains(&day);
            assert_eq!(in_accent(at, 20.0), marked, "{day}");
            let dot = Point::new(at.x, at.y + 9.0);
            assert_eq!(in_accent(dot, 4.0), marked, "{day}");
        }
        let without = clock("{:%H:%M}");
        without.away.set(c.away.get());
        assert!(drawn(&without, None).shapes.len() < scene.shapes.len());
    }

    #[test]
    fn the_holiday_under_the_pointer_is_named_in_the_month_s_place() {
        let c = in_october_2017();
        let title = c.month(panel(&c)[0], month(2017, 10)).title;
        let names = [
            "October 2017",
            "Reformationstag",
            "Tag der Deutschen Einheit",
        ];
        let shown = |day| {
            let scene = drawn(&c, Some(october(&c, day)));
            names.map(|name| {
                let at = crate::testing::written_in(&scene, Family::Sans, name, TITLE.0).unwrap();
                let there = |[a, b]: &[Point; 2]| a.y < title && title < b.y;
                assert!(at.iter().all(there), "{name}: {at:?}");
                at.len()
            })
        };
        assert_eq!(shown(31), [0, 1, 0]);
        assert_eq!(shown(3), [0, 0, 1]);
        assert_eq!(shown(4), [1, 0, 0]);
    }

    /// Berlin's on 17 June 2028 has the longest name of them all.
    #[test]
    fn a_long_holiday_s_name_stays_between_the_arrows() {
        let c = showing("de-be", month(2028, 6));
        let m = c.month(panel(&c)[0], month(2028, 6));
        let pointer = place(&c, jiff::civil::date(2028, 6, 17));
        crate::testing::with_pen(|pen| {
            pen.fonts.choose(&config::Font {
                family: "monospace".into(),
                size: crate::fonts::SHIPPED,
                weight: 400,
            });
            let mut scene = Scene::new();
            c.draw_panel(&mut scene, panel(&c), 1.0, Some(pointer), pen);
            let name: Vec<[Point; 2]> = (scene.shapes.iter())
                .filter(|s| s.coverage().is_some() && s.color() == pen.theme.primary)
                .map(|s| s.bounds())
                .filter(|[a, b]| a.y < m.title && m.title < b.y)
                .collect();
            assert_eq!(name.len(), 1, "{name:?}");
            let [a, b] = name[0];
            assert!(a.x >= m.arrows[1] + m.reach - 1.0, "{a:?}");
            assert!(b.x <= m.arrows[2] - m.reach + 1.0, "{b:?}");
        });
    }

    #[test]
    fn the_weeks_fill_the_panel_however_many_the_month_has() {
        for (first, weeks) in [
            (month(2027, 2), 4.0),
            (month(2026, 12), 5.0),
            (month(2026, 11), 6.0),
        ] {
            let c = showing("", first);
            let [p0, p1] = panel(&c);
            let m = c.month(p0, first);
            let end = m.weeks + weeks * m.week;
            assert!((p1.y - c.grown(FOOT) - end).abs() < 0.01, "{first}: {end}");
            let last = first.last_of_month();
            let hit = c.hit(place(&c, last), p0, first);
            assert_eq!(hit, Some(Hit::Day(last.day())));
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

    // ── Several lines ────────────────────────────────────────────────────────

    /// Each about the bar's middle across, however long, and under the one
    /// before.
    #[test]
    fn down_a_side_the_clock_s_lines_are_one_size_and_centred() {
        let c = clock_on("09\n41\nMonday", Orientation::Vertical);
        let scene = on_bar(&c);
        let size = c.size * c.k * EVEN;
        let mut above = f32::MIN;
        for text in ["09", "41", "Monday"] {
            let ([a, b], _) = line(&scene, text, size);
            let middle = (a.x + b.x) / 2.0;
            assert!((middle - CENTER.x).abs() < 1.5, "{text}: {middle}");
            assert!(a.y > above, "{text}: {} under {above}", a.y);
            above = a.y;
        }
    }

    /// The others unfaded, as they are as large as the first; and a time in
    /// the accent keeps it on a later line.
    #[test]
    fn down_a_side_the_first_line_is_in_the_accent_and_the_others_in_the_text_s_colour() {
        let (on, accent) = with_pen(|pen| (pen.theme.on_surface, pen.theme.primary));
        assert_ne!(on, accent);
        let c = clock_on("09\n41\nMonday", Orientation::Vertical);
        let scene = on_bar(&c);
        let size = c.size * c.k * EVEN;
        assert_eq!(line(&scene, "09", size).1, accent);
        for text in ["41", "Monday"] {
            assert_eq!(line(&scene, text, size).1, on, "{text}");
        }
        // strftime copies what is no conversion as it stands.
        let lit = clock_on("09\n{accent:pm}", Orientation::Vertical);
        assert_eq!(line(&on_bar(&lit), "pm", size).1, accent);
    }

    /// The capitals of each line, the gaps between them and the last's
    /// descent, all at the one share, and a line and its gap more for a
    /// third.
    #[test]
    fn down_a_side_the_clock_is_as_long_as_its_even_lines() {
        let two = clock_on("09\n41", Orientation::Vertical);
        let high = EVEN * (CAPS + APART + CAPS + DESCENT);
        let want = (two.size * high + 2.0 * PAD) * two.k;
        assert!((two.length() - want).abs() < 1e-3, "{}", two.length());
        let scene = on_bar(&two);
        let half = two.length() / 2.0;
        for text in ["09", "41"] {
            let ([a, b], _) = line(&scene, text, two.size * two.k * EVEN);
            assert!(a.y >= CENTER.y - half && b.y <= CENTER.y + half, "{text}");
        }
        let three = clock_on("09\n41\n07", Orientation::Vertical);
        let more = three.size * EVEN * (APART + CAPS) * three.k;
        let grown = three.length() - two.length();
        assert!((grown - more).abs() < 1e-3, "{grown} for {more}");
    }

    /// The first large in the text's colour, the other small and faint, both
    /// ending at one place rather than centred.
    #[test]
    fn along_the_top_several_lines_keep_their_sizes_and_end_together() {
        let on = with_pen(|pen| pen.theme.on_surface);
        let c = clock_on("09:41\nMo", Orientation::Horizontal);
        let scene = on_bar(&c);
        let ([_, first], ink) = line(&scene, "09:41", c.size * c.k * FIRST);
        assert_eq!(ink, on);
        let ([_, rest], faint) = line(&scene, "Mo", c.size * c.k * REST);
        assert_eq!(faint, on.faded(REST_INK));
        assert!((first.x - rest.x).abs() < 1.5, "{} and {}", first.x, rest.x);
    }

    /// At the whole of the text's size, in its colour, about the bar's
    /// middle.
    #[test]
    fn down_a_side_a_single_line_is_as_along_the_top() {
        let shapes = |orientation| {
            let c = clock_on("09:41", orientation);
            let scene = on_bar(&c);
            let shapes = scene.shapes.iter().map(|s| (s.bounds(), s.color()));
            (c.size * c.k, shapes.collect::<Vec<_>>())
        };
        let (size, along) = shapes(Orientation::Horizontal);
        assert!(!along.is_empty());
        assert_eq!(shapes(Orientation::Vertical), (size, along));
        let c = clock_on("09:41", Orientation::Vertical);
        let on = with_pen(|pen| pen.theme.on_surface);
        assert_eq!(line(&on_bar(&c), "09:41", c.size).1, on);
    }
}
