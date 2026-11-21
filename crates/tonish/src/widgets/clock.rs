//! The clock: the time on the bar, in the settings' format, in its panel
//! the panel's lines, the first large, above the month, and in a small card
//! under it while the pointer rests on it, the hover's. Each is text with
//! times in braces, `{:%H:%M}`, as [`render`] reads it.

use std::time::Duration;

use jiff::fmt::strtime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Zoned};
use renderer::{Circle, Point, Scene};

use super::{Pen, Widget, sheet};
use crate::config;
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::Symbol;

/// The room on either side of its text on the bar.
const PAD: f32 = 6.0;

/// At [`fonts::SHIPPED`](crate::fonts::SHIPPED): the panel's size; the room at its sides, and where
/// the time starts, below the heading every panel has; the sizes of the
/// time, the date, the weekdays and the days; and the height of a week.
const PANEL: (f32, f32) = (280.0, 384.0);
const SIDE: f32 = 20.0;
const TOP: f32 = sheet::HEADER + 6.0;
const TIME: f32 = 40.0;
const DATE: f32 = 14.0;
const WEEKDAY: f32 = 11.0;
const DAY: f32 = 13.0;
const WEEK: f32 = 30.0;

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
    /// Whether its format shows seconds, so that it changes every second
    /// rather than every minute.
    seconds: bool,
}

impl Clock {
    /// Measures its text, `size` to the em, as [`Fonts::measure`] does.
    pub fn new(settings: &config::Clock, size: f32, fonts: &mut Fonts, fit: super::Fit) -> Self {
        let wide = wide();
        let sample = text(&settings.format, &wide);
        let width = fonts.measure(Family::Sans, &sample, size);
        let (k, length) = fit.text(width, size, PAD);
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
        }
    }

    /// How far across the bar its line of text reaches.
    pub(crate) fn across(&self) -> f32 {
        self.size * 1.3 * self.k
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }
}

/// `template` with each time in braces in it, `{:` and a strftime format
/// and `}`, as `now` is, and `{{` and `}}` for the braces themselves.
/// `None` for anything else in braces, or a brace left open.
pub fn render(template: &str, now: &Zoned) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let (brace, after) = (&rest[i..i + 1], &rest[i + 1..]);
        if let Some(after) = after.strip_prefix(brace) {
            out.push_str(brace);
            rest = after;
            continue;
        }
        let format = after.strip_prefix(':').filter(|_| brace == "{")?;
        let end = format.find('}')?;
        out.push_str(&strtime::format(&format[..end], now).ok()?);
        rest = &format[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// What is wrong with `template` as the clock's text on the bar or in its
/// panel, which a time in braces has to be in, if anything: a format
/// without one, such as the bare `%H:%M` of before, would show itself
/// rather than the time.
pub fn check(template: &str) -> Result<(), String> {
    if !template.contains("{:") {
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

impl Widget for Clock {
    fn name(&self) -> &'static str {
        "clock"
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let color = pen.theme.on_surface;
        pen.text(
            scene,
            &text(&self.format, pen.now),
            center,
            self.size * self.k,
            color,
        );
    }

    fn show(&self, now: &Zoned) -> String {
        text(&self.format, now)
    }

    /// Taller for every line of the panel past two, which it was made for.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let lines = self.panel.lines().count() as f32;
        let height = PANEL.1 + (lines - 2.0) * (DATE + 8.0);
        (self.grown(PANEL.0), self.grown(height))
    }

    fn hover(&self, now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::units::percent;
        (!self.hover.trim().is_empty()).then(|| {
            let zone = now.time_zone().iana_name().unwrap_or("local").to_owned();
            let secs = f32::from(now.hour()) * 3600.0
                + f32::from(now.minute()) * 60.0
                + f32::from(now.second());
            let week: f32 = now.strftime("%V").to_string().parse().unwrap_or(0.0);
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
                format!("Week {week:.0}"),
                of(year, "year"),
            )
        })
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, p1]: [Point; 2],
        fade: f32,
        _pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if fade <= 0.0 {
            return;
        }
        let (t, now) = (pen.theme, pen.now);
        let ink = |a: f32| t.on_surface.alpha(a * fade);
        let g = |v: f32| self.grown(v);
        let zone = now.time_zone().iana_name().unwrap_or_default().to_owned();
        let across = (p0.x + g(SIDE), p1.x - g(SIDE));
        let words = ("Clock", zone.as_str());
        let primary = t.primary;
        sheet::heading(
            scene,
            pen,
            p0,
            g,
            across,
            Symbol::Clock,
            words,
            primary,
            fade,
        );
        let (side, time_size, date, weekday, day_size, week) =
            (g(SIDE), g(TIME), g(DATE), g(WEEKDAY), g(DAY), g(WEEK));
        let middle = (p0.x + p1.x) / 2.0;
        let inside = p1.x - p0.x - 2.0 * side;
        // The panel's first line large, smaller for one too wide for that,
        // and the others under it.
        let text = text(&self.panel, now);
        let mut lines = text.lines();
        let time = lines.next().unwrap_or_default();
        let wide = pen
            .fonts
            .get(Family::Sans)
            .map_or(0.0, |f| f.width(time, time_size));
        let size = if wide > inside {
            time_size * inside / wide
        } else {
            time_size
        };
        let mut y = p0.y + g(TOP);
        pen.text(
            scene,
            time,
            Point::new(middle, y + time_size / 2.0),
            size,
            ink(1.0),
        );
        y += time_size + g(8.0);
        for line in lines {
            pen.text(
                scene,
                line,
                Point::new(middle, y + date / 2.0),
                date,
                ink(0.7),
            );
            y += date + g(8.0);
        }
        y += g(16.0);
        let column = inside / 7.0;
        let x = |i: usize| p0.x + side + (i as f32 + 0.5) * column;
        for (i, day) in WEEKDAYS.iter().enumerate() {
            let at = Point::new(x(i), y + weekday / 2.0);
            pen.text(scene, day, at, weekday, ink(0.45));
        }
        y += weekday + g(14.0);
        let date = now.date();
        let first = date.first_of_month().weekday().to_monday_zero_offset() as usize;
        let today = date.day() as usize;
        for day in 1..=date.days_in_month() as usize {
            let cell = first + day - 1;
            let at = Point::new(x(cell % 7), y + (cell / 7) as f32 * week + week / 2.0);
            let label = day.to_string();
            if day == today {
                scene.push(Circle {
                    center: at,
                    r: g(12.0),
                    color: t.primary.alpha(fade),
                });
                pen.text(scene, &label, at, day_size, t.surface.alpha(fade));
            } else {
                pen.text(scene, &label, at, day_size, ink(0.85));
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
            capsule: false,
            format: format.into(),
            panel: "{:%H:%M}\n{:%A}".into(),
            hover: String::new(),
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
