//! Notifications: on the bar, a bell with how many you haven't seen, or a
//! moon while Do not disturb is on; its hover says how many are new, and
//! its panel lists the last of them by app, with Clear and Do not disturb.
//!
//! The notifications themselves come out of the bar under the bell as one
//! column, on a surface of the shell's own rather than as cards on the
//! popup: they must never fold an open panel nor take its grab, and they
//! take clicks of their own, which the popup's one active card can't
//! promise. `server.rs` serves them, and `column.rs` lays the column out.

pub(crate) mod column;
mod panel;
pub(crate) mod server;
mod time_left;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use jiff::civil::Time;
use jiff::{SignedDuration, Zoned};
use renderer::{Bitmap, Circle, Point, Rgba, RoundedRect, Scene};

use super::icon_badge::{self, Inside};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::icons::symbols::{Symbol, Symbols};
use crate::icons::{self, Icon};
use crate::sync::lock;
use server::Serving;
pub(crate) use server::{changed, follow};

pub const NAME: &str = "notifications";

/// Along the bar at the shipped size: the room at either end.
const ROOM: f32 = 6.0;

/// How strong the faint track is under a notification's progress, on the
/// column and on the bell's panel, and under its time left, so that the
/// three look alike.
const TRACK: f32 = 0.12;

// ── Do not disturb ───────────────────────────────────────────────────────────

/// Do not disturb, while it holds: until when, `None` meaning until it is
/// stopped, and how long it was asked for. Kept in memory only, as the
/// notifications are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dnd {
    pub until: Option<Zoned>,
    pub quiet: Quiet,
}

impl Dnd {
    /// An hour later than it would have ended. It never ends sooner for
    /// it, and until it is stopped, it has no end to move.
    pub(crate) fn extend(&mut self) {
        let later =
            (self.until.as_ref()).and_then(|u| u.checked_add(SignedDuration::from_hours(1)).ok());
        if later.is_some() {
            self.until = later;
        }
    }
}

/// How long Do not disturb holds, as its panel offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quiet {
    Hour,
    /// Until the next time of day `notifications.dnd.morning` names.
    Morning(Time),
    Stopped,
}

impl Quiet {
    /// What the panel offers, its morning at `morning`.
    pub(crate) fn offered(morning: Time) -> [Quiet; 3] {
        [Quiet::Hour, Quiet::Morning(morning), Quiet::Stopped]
    }

    /// As its button on the panel says it, short enough for a third of the
    /// tile.
    fn label(self) -> String {
        match self {
            Quiet::Hour => "For 1 hour".into(),
            Quiet::Morning(at) => format!("Until {}", config::time_text(at)),
            Quiet::Stopped => "Until I stop".into(),
        }
    }

    /// Do not disturb from `now` for as long as this says.
    pub(crate) fn from(self, now: &Zoned) -> Dnd {
        let until = match self {
            Quiet::Hour => now.checked_add(SignedDuration::from_hours(1)).ok(),
            Quiet::Morning(at) => morning(now, at),
            Quiet::Stopped => None,
        };
        Dnd { until, quiet: self }
    }
}

/// The next `at` after `now`: this morning's, before it, which is what
/// "tomorrow" means to someone up past midnight.
fn morning(now: &Zoned, at: Time) -> Option<Zoned> {
    let today = now.with().time(at).build().ok()?;
    if today > *now {
        Some(today)
    } else {
        today.tomorrow().ok()
    }
}

static DND: Mutex<Option<Dnd>> = Mutex::new(None);

/// Do not disturb as it is at `now`: off once its time is up, which the
/// shell hears of as of any other change, since nothing else tells it.
pub(crate) fn dnd(now: &Zoned) -> Option<Dnd> {
    let mut dnd = lock(&DND);
    if (dnd.as_ref()).is_some_and(|d| d.until.as_ref().is_some_and(|u| u <= now)) {
        *dnd = None;
        drop(dnd);
        server::tell();
        return None;
    }
    dnd.clone()
}

/// How long from `now` until Do not disturb ends by itself, a little past
/// its end, so that it has ended by then. It ends only as it is next read,
/// so what shows it wakes for this.
pub(crate) fn dnd_ends_in(now: &Zoned) -> Option<Duration> {
    (dnd(now).and_then(|d| d.until))
        .map(|u| now.duration_until(&u).unsigned_abs() + Duration::from_millis(5))
}

pub(crate) fn set_dnd(dnd: Option<Dnd>) {
    *lock(&DND) = dnd;
    server::tell();
}

/// Until when Do not disturb holds, as the panel's tile and the hover say
/// it.
fn until_text(dnd: &Dnd, now: &Zoned) -> String {
    match &dnd.until {
        None => "until you end it".into(),
        Some(u) if u.date() == now.date() => format!("until {}", u.strftime("%H:%M")),
        Some(u) => format!("until {} tomorrow", u.strftime("%H:%M")),
    }
}

/// What `tonish msg notifications` prints, and the bell shows on its
/// hover: how many are new, or why there are none.
pub(crate) fn summary(now: &Zoned) -> String {
    if let Some(why) = server::serving().why_not() {
        return why.into();
    }
    let (unseen, _) = server::unseen();
    match (dnd(now), unseen) {
        (Some(_), n) => format!("do not disturb, {n} held back"),
        (None, 0) => "nothing new".into(),
        (None, n) => format!("{n} new"),
    }
}

// ── The bell ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Bell {
    size: f32,
    k: f32,
    /// The icons' box, which the bell on the bar fills.
    side: f32,
    panel: panel::State,
}

impl Bell {
    pub fn new(
        settings: &config::NotificationsSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
    ) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            panel: panel::State::new(settings.dnd.morning),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }
}

impl Widget for Bell {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    /// The bell, or the moon while Do not disturb holds, and the count of
    /// those unseen on its corner, faint under the moon.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let theme = pen.theme;
        let side = self.side * self.k;
        let dnd = dnd(pen.now).is_some();
        let rest = pen.icons.rest(theme);
        let ink = match server::serving() {
            Serving::Yes => rest,
            _ => rest.faded(0.5),
        };
        let symbol = if dnd { Symbol::Moon } else { Symbol::Bell };
        pen.icon(scene, symbol, center, side, ink);
        let (unseen, _) = server::unseen();
        if unseen == 0 {
            return;
        }
        let text = if unseen > 9 {
            "9+".to_owned()
        } else {
            unseen.to_string()
        };
        let mut color = icon_badge::color(pen, icon_badge::Kind::Unseen);
        if dnd {
            color = icon_badge::faint(pen, color);
        }
        let badges = vec![(Inside::Digits(text), color)];
        icon_badge::stack(scene, pen, center, side, badges);
    }

    fn show(&self, now: &Zoned) -> String {
        summary(now)
    }

    /// How many are new and how many of them critical, or that Do not
    /// disturb holds, with how many it held back, or why there are none.
    fn hover(&self, now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let (unseen, critical) = server::unseen();
        let bell = Mark::Symbol(Symbol::Bell);
        let lead = |tone, value: String| super::Hover::lead(bell, tone, "Notifications", value);
        let h = match server::serving() {
            Serving::Waiting => lead(Tone::Faint, "Another program shows them".into()),
            Serving::Unavailable => lead(Tone::Faint, "Unavailable".into()),
            Serving::Off => lead(Tone::Faint, "Off".into()),
            Serving::Yes => match dnd(now) {
                Some(d) => super::Hover::lead(
                    Mark::Symbol(Symbol::Moon),
                    Tone::Second,
                    "Do not disturb",
                    until_text(&d, now),
                )
                .fact(bell, Tone::Faint, "Held back", unseen.to_string()),
                None if unseen == 0 => lead(Tone::Faint, "Nothing new".into()),
                None => lead(Tone::Accent, format!("{unseen} new")),
            },
        };
        let h = if critical > 0 {
            h.fact(bell, Tone::Bad, "Critical", critical.to_string())
        } else {
            h
        };
        Some(h)
    }

    /// Where the other panels with a band have it, grown as the panel is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = super::sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let (w, h) = self.panel.size(&server::history());
        (self.g(w), self.g(h))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.panel.draw(scene, rect, fade, pointer, pen, self.size);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        self.panel.press(at, rect, self.size)
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.panel.pressable(at, rect, self.size)
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], steps: f32) -> bool {
        self.panel.scroll(steps)
    }

    fn draws_resize(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        self.panel.closed();
    }

    /// At the end of Do not disturb. The server nudges the shell for the
    /// rest.
    fn next_change(&self, now: &Zoned) -> Option<Duration> {
        dnd_ends_in(now)
    }
}

// ── What the column and the panel share ──────────────────────────────────────

/// App `app`'s icon, `name` in the theme or a file, in `rect`, or its
/// initial where it has none that can be read. One on its way leaves its
/// room empty for the frame.
fn draw_icon(scene: &mut Scene, pen: &mut Pen, name: &str, app: &str, rect: [Point; 2], fade: f32) {
    let px = ((rect[1].x - rect[0].x) * pen.scale).round() as u32;
    match icons::icon(name, px) {
        Icon::Ready(p) => scene.push(Bitmap::new(p, rect[0], pen.scale, fade)),
        Icon::Coming => {}
        Icon::Missing => initial(scene, pen, app, rect, fade),
    }
}

/// App `app`'s first letter on a tile in the accent, in `rect`, for an
/// icon or a picture that can't be read.
fn initial(scene: &mut Scene, pen: &mut Pen, app: &str, [p0, p1]: [Point; 2], fade: f32) {
    let side = p1.x - p0.x;
    let theme = pen.theme;
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [side * 0.28; 4],
        color: theme.primary.alpha(0.3 * fade),
    });
    let letter: String = app.chars().take(1).flat_map(char::to_uppercase).collect();
    let c = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
    let size = side * 0.58;
    let at = Point::new(c.x, c.y - pen.capitals(0.0, size));
    let ink = theme.on_surface.alpha(0.9 * fade);
    pen.write(scene, &letter, at, Align::Middle, size, ink);
}

/// A dot that marks a notification unseen.
fn dot(scene: &mut Scene, center: Point, r: f32, color: Rgba) {
    scene.push(Circle { center, r, color });
}

/// Each notification's body in lines, as some width and size lay it out,
/// by its id, with the body it was laid out from, which a replacement
/// changes.
type Bodies = RefCell<HashMap<u32, (String, Vec<String>)>>;

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::server::{sample, serve_as, stand_in};
    use super::*;
    use crate::config::{BadgeCorner, BadgeStyle, Config};
    use crate::icons::symbols::drawn;
    use crate::panel::Orientation;
    use crate::testing::with_pen;

    fn bell() -> Bell {
        bell_in(&Config::default())
    }

    fn bell_in(c: &Config) -> Bell {
        let fit = Fit::new(Orientation::Horizontal, c.bar.thickness);
        Bell::new(&c.notifications, &Symbols::from_config(c), c.font.size, fit)
    }

    /// `hour`:`minute` on November `day`, 2026, in UTC.
    fn at(day: i8, hour: i8, minute: i8) -> Zoned {
        (date(2026, 11, day).at(hour, minute, 0, 0))
            .in_tz("UTC")
            .unwrap()
    }

    /// What the bell draws round the middle of a bar: its icons, the
    /// colours of the boxes under the count, and the count's boxes.
    fn drawing(b: &Bell) -> (Vec<Symbol>, Vec<Rgba>, Vec<[Point; 2]>) {
        with_pen(|pen| {
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| b.draw(&mut scene, Point::new(400.0, 22.0), pen));
            let shapes = scene.shapes.iter();
            let boxes = (shapes.clone())
                .filter(|s| s.coverage().is_none() && s.pixels().is_none())
                .map(|s| s.color());
            let texts = shapes
                .filter(|s| s.coverage().is_some())
                .map(|s| s.bounds());
            let symbols = icons.iter().map(|i| i.symbol).collect();
            (symbols, boxes.collect(), texts.collect())
        })
    }

    fn sent(app: &str, urgency: server::Urgency) -> u32 {
        let mut n = sample(app, "Hi");
        n.urgency = urgency;
        stand_in(0, n)
    }

    /// In its badge's colour on its corner, wider past nine, and none once
    /// they have been seen.
    #[test]
    fn the_bell_counts_the_unseen() {
        let b = bell();
        let theme = crate::theme::Theme::builtin();
        let unseen = with_pen(|pen| icon_badge::color(pen, icon_badge::Kind::Unseen));
        let now = Zoned::now();
        serve_as(Serving::Yes);
        assert_eq!(drawing(&b), (vec![Symbol::Bell], vec![], vec![]));
        assert_eq!(b.show(&now), "nothing new");
        for _ in 0..3 {
            sent("Mail", server::Urgency::Normal);
        }
        let (symbols, boxes, texts) = drawing(&b);
        assert_eq!(symbols, [Symbol::Bell]);
        assert_eq!(boxes, [theme.surface, unseen]);
        assert_eq!(texts.len(), 1);
        assert_eq!(b.show(&now), "3 new");
        for _ in 0..9 {
            sent("Mail", server::Urgency::Normal);
        }
        let (_, _, wide) = drawing(&b);
        let w = |[p0, p1]: [Point; 2]| p1.x - p0.x;
        assert!(w(wide[0]) > w(texts[0]) * 1.5, "{wide:?} {texts:?}");
        assert_eq!(b.show(&now), "12 new");
        server::mark_seen();
        assert_eq!(drawing(&b), (vec![Symbol::Bell], vec![], vec![]));
    }

    #[test]
    fn do_not_disturb_shows_a_moon_and_its_count_faint() {
        let b = bell();
        let theme = crate::theme::Theme::builtin();
        let faint = with_pen(|pen| {
            icon_badge::faint(pen, icon_badge::color(pen, icon_badge::Kind::Unseen))
        });
        let now = Zoned::now();
        sent("Mail", server::Urgency::Normal);
        sent("Chat", server::Urgency::Normal);
        set_dnd(Some(Quiet::Stopped.from(&now)));
        let (symbols, boxes, texts) = drawing(&b);
        assert_eq!(symbols, [Symbol::Moon]);
        assert_eq!(boxes, [theme.surface, faint]);
        assert_eq!(texts.len(), 1);
        assert_eq!(b.show(&now), "do not disturb, 2 held back");
        set_dnd(None);
        assert_eq!(drawing(&b).0, [Symbol::Bell]);
    }

    /// On the badges' corner of the bell, whichever it is, as every badge
    /// on the bar sits.
    #[test]
    fn the_count_sits_on_the_badges_corner() {
        let b = bell();
        sent("Mail", server::Urgency::Normal);
        let center = Point::new(400.0, 22.0);
        let unseen = with_pen(|pen| icon_badge::color(pen, icon_badge::Kind::Unseen));
        for corner in [BadgeCorner::BottomRight, BadgeCorner::TopLeft] {
            let scene = with_pen(|pen| {
                pen.icons.badge_corner = corner;
                let mut scene = Scene::new();
                b.draw(&mut scene, center, pen);
                scene
            });
            let disc = scene.shapes.iter().find(|s| s.color() == unseen);
            let [p0, p1] = disc.expect("the count's disc").bounds();
            let at = icon_badge::corner(center, b.side * b.k, corner);
            let (x, y) = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
            assert!(
                (x - at.x).abs() < 1e-3 && (y - at.y).abs() < 1e-3,
                "{corner:?}"
            );
        }
    }

    /// Under Do not disturb, the count in its colour mixed toward the
    /// bar's, whether that fills its disc, draws its line or writes its
    /// digits, and nowhere in its own.
    #[test]
    fn a_faint_badge_is_faint_in_every_style() {
        let b = bell();
        let now = Zoned::now();
        sent("Mail", server::Urgency::Normal);
        set_dnd(Some(Quiet::Stopped.from(&now)));
        let (unseen, faint) = with_pen(|pen| {
            let unseen = icon_badge::color(pen, icon_badge::Kind::Unseen);
            (unseen, icon_badge::faint(pen, unseen))
        });
        assert_ne!(unseen, faint);
        for style in [BadgeStyle::Filled, BadgeStyle::Outlined, BadgeStyle::Symbol] {
            let colors: Vec<Rgba> = with_pen(|pen| {
                pen.icons.badge_style = style;
                let mut scene = Scene::new();
                b.draw(&mut scene, Point::new(400.0, 22.0), pen);
                scene.shapes.iter().map(|s| s.color()).collect()
            });
            assert!(colors.contains(&faint), "{style:?}");
            assert!(!colors.contains(&unseen), "{style:?}");
        }
        set_dnd(None);
    }

    /// And off for good once it has, with the bell waking for its end.
    #[test]
    fn do_not_disturb_for_an_hour_ends_after_an_hour() {
        let now = Zoned::now();
        set_dnd(Some(Quiet::Hour.from(&now)));
        let later = |minutes: i64| now.checked_add(SignedDuration::from_mins(minutes)).unwrap();
        let wake = bell().next_change(&now).unwrap();
        assert!(wake >= Duration::from_secs(3600) && wake < Duration::from_secs(3601));
        assert_eq!(dnd(&later(59)).map(|d| d.quiet), Some(Quiet::Hour));
        assert_eq!(dnd(&later(60)), None);
        assert_eq!(dnd(&now), None);
        assert_eq!(bell().next_change(&now), None);
    }

    /// With the shipped settings, the next 08:00: the same day's before
    /// it, as for someone up past midnight, and the next day's from it on.
    #[test]
    fn until_tomorrow_ends_at_8() {
        let morning = Quiet::Morning(Config::default().notifications.dnd.morning);
        for (from, to) in [
            (at(22, 23, 30), at(23, 8, 0)),
            (at(23, 2, 0), at(23, 8, 0)),
            (at(23, 8, 0), at(24, 8, 0)),
        ] {
            let d = morning.from(&from);
            assert_eq!(d.until, Some(to), "from {from}");
        }
        let d = morning.from(&at(22, 23, 30));
        assert_eq!(until_text(&d, &at(22, 23, 30)), "until 08:00 tomorrow");
        assert_eq!(until_text(&d, &at(23, 2, 0)), "until 08:00");
        assert_eq!(morning.label(), "Until 08:00");
    }

    /// `notifications.dnd.morning` names the bell panel's middle button,
    /// which then lasts until that time next comes.
    #[test]
    fn the_morning_button_ends_at_the_hour_set() {
        let half_past_six = Time::constant(6, 30, 0, 0);
        let mut c = Config::default();
        c.notifications.dnd.morning = half_past_six;
        assert_eq!(bell_in(&c).panel, panel::State::new(half_past_six));
        let morning = Quiet::offered(half_past_six)[1];
        assert_eq!(morning, Quiet::Morning(half_past_six));
        assert_eq!(morning.label(), "Until 06:30");
        assert_eq!(morning.from(&at(22, 23, 30)).until, Some(at(23, 6, 30)));
        assert_eq!(morning.from(&at(23, 7, 0)).until, Some(at(24, 6, 30)));
        let d = morning.from(&at(22, 23, 30));
        assert_eq!(until_text(&d, &at(22, 23, 30)), "until 06:30 tomorrow");
    }

    /// Or why there are none: another program shows them, or there is no
    /// bus.
    #[test]
    fn the_hover_says_how_many_are_new_and_how_many_critical() {
        let b = bell();
        let now = Zoned::now();
        let said = |b: &Bell| {
            let h = b.hover(&now).unwrap();
            let figures = h.figures();
            (figures.iter())
                .map(|&(label, value)| format!("{label}: {value}"))
                .collect::<Vec<_>>()
        };
        serve_as(Serving::Yes);
        assert_eq!(said(&b), ["Notifications: Nothing new"]);
        sent("Mail", server::Urgency::Normal);
        sent("Mail", server::Urgency::Low);
        sent("Backup", server::Urgency::Critical);
        assert_eq!(said(&b), ["Notifications: 3 new", "Critical: 1"]);
        set_dnd(Some(Quiet::Stopped.from(&now)));
        assert_eq!(
            said(&b),
            [
                "Do not disturb: until you end it",
                "Held back: 3",
                "Critical: 1"
            ]
        );
        set_dnd(None);
        server::mark_seen();
        serve_as(Serving::Waiting);
        assert_eq!(said(&b), ["Notifications: Another program shows them"]);
        serve_as(Serving::Unavailable);
        assert_eq!(said(&b), ["Notifications: Unavailable"]);
    }
}
