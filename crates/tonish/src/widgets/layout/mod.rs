//! The layout: how the workspace in view on its monitor tiles, on Hyprland.
//! On the bar, the layout's picture, and with `layout.label` its name; on a
//! scrolling workspace with columns out of view, a tab hanging from the bar
//! under the picture, with a dash for each column ([`tab`]); in its hover,
//! the layout, the workspace, how many windows it tiles and which columns
//! are in view. It has no panel.
//!
//! Hyprland posts no event as a layout changes, so the bar learns of one
//! at Hyprland's next event, or at once from `tonish msg layout`, which a
//! key that changes it can run.

pub mod tab;

use std::cell::RefCell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::hover::{Mark, Tone};
use super::{Align, Card, Fit, Hover, Line, Pen, Widget};
use crate::config::{self, HoverForm};
use crate::fonts::{Family, Fonts};
use crate::hyprland::{self, Columns, short};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;

pub const NAME: &str = "layout";

/// Along the bar at the shipped size: the room before the name, and at
/// either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;

/// Hyprland's own layouts, by the names it gives them
/// (`src/layout/supplementary/WorkspaceAlgoMatcher.cpp`, v0.57.2), and
/// their pictures. Any other is a layout from Lua or a plugin, by the name
/// it registers.
const LAYOUTS: [(&str, Symbol); 4] = [
    ("master", Symbol::LayoutMaster),
    ("scrolling", Symbol::LayoutScrolling),
    ("dwindle", Symbol::LayoutDwindle),
    ("monocle", Symbol::LayoutMonocle),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    size: f32,
    k: f32,
    /// The box its picture on the bar fills.
    side: f32,
    /// The layout's name after the picture on the bar.
    label: bool,
    /// The tab for the columns of a scrolling workspace.
    columns: bool,
    /// How long the bar's font writes the names in [`LAYOUTS`], and a
    /// letter of theirs on the mean, which another name is guessed from:
    /// measured as the widget is made, since the bar is laid out without
    /// the font.
    widths: [f32; 4],
    letter: f32,
    /// The monitor whose bar it is on, by its connector's name, which the
    /// shell gives it once the bar is laid out.
    monitor: String,
    /// The layout shown before the last change, which the shell tells it,
    /// as Hyprland tells no change.
    was: RefCell<Option<String>>,
}

/// What the bar's monitor shows: its layout, the workspace that tiles so,
/// how many windows it tiles, and where the view is along its columns
/// while some are out of view.
struct Shown {
    layout: String,
    workspace: String,
    tiled: usize,
    columns: Option<Columns>,
}

impl Shown {
    fn mark(&self) -> Mark {
        Mark::Symbol(symbol(&self.layout))
    }

    fn title(&self) -> String {
        format!("Workspace {}", self.workspace)
    }

    fn windows(&self) -> String {
        format!("{} tiled", self.tiled)
    }

    /// The columns in view, where some are out of view, by their label and
    /// their value: "Columns", "2–3 of 4".
    fn columns(&self) -> Option<(&'static str, String)> {
        let c = self.columns?;
        Some(match c.shown {
            1 => ("Column", format!("{} of {}", c.first + 1, c.count)),
            n => (
                "Columns",
                format!("{}–{} of {}", c.first + 1, c.first + n, c.count),
            ),
        })
    }

    fn line(&self) -> Line {
        let line = Line::new().figure(self.mark(), Tone::Accent, "Workspace", &self.workspace);
        let line = match self.columns() {
            Some((label, value)) => line.figure(None, Tone::Second, label, value),
            None => line,
        };
        line.figure(None, Tone::Second, "Windows", self.tiled.to_string())
    }

    fn card(&self) -> Card {
        let card = Card::new(self.title()).aside(&self.layout).row(
            Mark::Dot,
            Tone::Second,
            "Windows",
            self.windows(),
        );
        match self.columns() {
            Some((label, value)) => card.row(self.mark(), Tone::Accent, label, value),
            None => card,
        }
    }

    /// With columns out of view, its columns as a strip, those in view lit.
    fn pictures(&self) -> Card {
        let card = Card::new(self.title()).aside(&self.layout);
        let card = match self.columns {
            Some(c) => card.strip(c.count, c.first..c.first + c.shown, Tone::Accent),
            None => card,
        };
        card.row(Mark::Dot, Tone::Second, "Windows", self.windows())
    }

    fn hover(&self, form: HoverForm) -> Hover {
        match form {
            HoverForm::Line => Hover::Line(self.line()),
            HoverForm::Card => Hover::Card(self.card()),
            HoverForm::Pictures => Hover::Pictures(self.pictures()),
        }
    }
}

fn symbol(name: &str) -> Symbol {
    (LAYOUTS.iter())
        .find(|(n, _)| *n == name)
        .map_or(Symbol::LayoutOther, |&(_, s)| s)
}

impl Layout {
    pub fn new(
        settings: &config::LayoutSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        fonts: &mut Fonts,
    ) -> Self {
        let label = settings.label && fit.orientation == Orientation::Horizontal;
        let side = symbols.side;
        let widths = LAYOUTS.map(|(name, _)| fonts.measure(Family::Sans, name, size));
        let letters: usize = LAYOUTS.iter().map(|(name, _)| name.len()).sum();
        Self {
            size,
            k: fit.scale(side.max(size * super::LINE)),
            side,
            label,
            columns: settings.columns,
            widths,
            letter: widths.iter().sum::<f32>() / letters as f32,
            monitor: String::new(),
            was: RefCell::new(None),
        }
    }

    pub(crate) fn set_monitor(&mut self, name: &str) {
        self.monitor = name.into();
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    /// The layout the one shown changed from, which its announcement
    /// says.
    pub(crate) fn changed_from(&self, was: &str) {
        *self.was.borrow_mut() = Some(was.to_owned());
    }

    /// What its monitor shows, or where Hyprland has no monitor by that
    /// name, the focused one.
    fn shown(&self) -> Option<Shown> {
        let d = hyprland::desktop()?;
        let monitor = (d.monitors.iter())
            .find(|m| m.name == self.monitor)
            .or_else(|| d.focused())
            .or(d.monitors.first())?;
        let w = d.shown_on(&monitor.name)?;
        let layout = Some(w.layout.clone()).filter(|l| !l.is_empty())?;
        Some(Shown {
            layout,
            workspace: short(&w.name).to_owned(),
            tiled: d.clients_on(w.id).filter(|c| !c.floating).count(),
            columns: d.columns(&monitor.name),
        })
    }

    /// How far the picture's middle is along the bar from the widget's,
    /// which the tab hangs under: the name after it puts it at the start.
    fn picture_offset(&self) -> f32 {
        if self.label {
            (ROOM + self.side / 2.0) * self.k - self.length() / 2.0
        } else {
            0.0
        }
    }

    /// The columns its tab shows: on a scrolling workspace with some out
    /// of view, while `layout.columns` is on.
    pub(crate) fn tab_columns(&self) -> Option<Columns> {
        self.columns.then(|| self.shown()?.columns).flatten()
    }

    /// How long the bar's font writes layout `name`, before the widget is
    /// scaled to fit.
    fn width(&self, name: &str) -> f32 {
        match LAYOUTS.iter().position(|(n, _)| *n == name) {
            Some(i) => self.widths[i],
            None => name.chars().count() as f32 * self.letter,
        }
    }
}

impl Widget for Layout {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        let Some(s) = self.shown() else {
            return 0.0;
        };
        let text = (self.label).then(|| GAP + self.width(&s.layout));
        (self.side + 2.0 * ROOM + text.unwrap_or(0.0)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(s) = self.shown() else {
            return;
        };
        let k = self.k;
        let slot = self.side * k;
        let c = Point::new(center.x + self.picture_offset(), center.y);
        let theme = pen.theme;
        pen.icon(scene, symbol(&s.layout), c, slot, pen.icons.rest(theme));
        if self.label {
            let size = self.size * k;
            let x = c.x + slot / 2.0 + GAP * k;
            let at = Point::new(x, center.y - pen.capitals(0.0, size));
            let name = theme.on_surface.alpha(0.55);
            pen.write(scene, &s.layout, at, Align::Start, size, name);
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match self.shown() {
            Some(s) => s.layout,
            None => "no Hyprland".into(),
        }
    }

    fn panel_size(&self) -> (f32, f32) {
        (0.0, 0.0)
    }

    fn has_panel(&self) -> bool {
        false
    }

    fn draw_panel(&self, _: &mut Scene, _: [Point; 2], _: f32, _: Option<Point>, _: &mut Pen) {}

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    fn hover_line(&self, _now: &Zoned) -> Option<Line> {
        self.shown().map(|s| s.line())
    }

    fn hover_card(&self, _now: &Zoned) -> Option<Card> {
        self.shown().map(|s| s.card())
    }

    fn hover_pictures(&self, _now: &Zoned) -> Option<Card> {
        self.shown().map(|s| s.pictures())
    }

    /// From the layout before the change to the one shown now: on the
    /// line, the two layouts alone, and on a card, in its aside.
    fn announcement(&self, _now: &Zoned, form: HoverForm) -> Option<Hover> {
        let s = self.shown()?;
        let Some(was) = self.was.borrow().clone().filter(|was| *was != s.layout) else {
            return Some(s.hover(form));
        };
        Some(match s.hover(form) {
            Hover::Line(_) => Hover::Line(
                Line::new()
                    .figure(s.mark(), Tone::Accent, "", &s.layout)
                    .from(Mark::Symbol(symbol(&was)), was),
            ),
            Hover::Card(c) => Hover::Card(c.from(was)),
            Hover::Pictures(c) => Hover::Pictures(c.from(was)),
        })
    }
}

#[cfg(test)]
mod tests {
    use renderer::Rgba;

    use super::*;
    use crate::config::{Config, HoverForm};
    use crate::hyprland::{Client, Desktop};
    use crate::icons::symbols::{Drawn, drawn};
    use crate::testing::with_pen;
    use crate::theme::Theme;

    /// Along the top of a bar as thick as shipped.
    fn bar() -> Fit {
        Fit::new(Orientation::Horizontal, 44.0)
    }

    /// Where it is drawn round.
    fn middle() -> Point {
        Point::new(400.0, 22.0)
    }

    /// The widget on DP-1's bar, as `config` makes it to `fit`.
    fn widget_in(config: &Config, fit: Fit) -> Layout {
        let symbols = Symbols::from_config(config);
        let mut l =
            with_pen(|pen| Layout::new(&config.layout, &symbols, config.font.size, fit, pen.fonts));
        l.set_monitor("DP-1");
        l
    }

    fn widget(config: &Config) -> Layout {
        widget_in(config, bar())
    }

    /// The shipped settings, changed by `change`.
    fn with(change: impl FnOnce(&mut Config)) -> Config {
        let mut c = Config::default();
        change(&mut c);
        c
    }

    fn labelled() -> Config {
        with(|c| c.layout.label = true)
    }

    /// Hyprland's desktop with DP-1, 1920 wide, showing workspace 2, which
    /// tiles as `layout`: a window as high as the monitor and 960 wide from
    /// each of `columns`, along the scrolling row, and one floating over
    /// them.
    fn showing(layout: &str, columns: &[f32]) {
        let mut d = Desktop::sample();
        d.monitors[0].name = "DP-1".into();
        for w in &mut d.workspaces {
            w.layout = layout.into();
        }
        let kitty = d.clients[0].clone();
        d.clients.retain(|c| c.workspace != 2);
        for &x in columns {
            d.clients.push(Client {
                address: format!("kitty{x}"),
                at: (x, 0.0),
                size: (960.0, 1080.0),
                ..kitty.clone()
            });
        }
        d.clients.push(Client {
            address: "floating".into(),
            at: (300.0, 200.0),
            size: (600.0, 400.0),
            floating: true,
            ..kitty
        });
        hyprland::stand_in(d);
    }

    /// Two windows side by side, both in view.
    const SIDE_BY_SIDE: [f32; 2] = [0.0, 960.0];
    /// Four columns, the second and the third in view.
    const FOUR: [f32; 4] = [-960.0, 0.0, 960.0, 1920.0];

    /// What it draws round [`middle`] with a pen `set` sets: its icons, and
    /// the box and the colour of each line of text.
    fn drawing_with(
        l: &Layout,
        set: impl FnOnce(&mut Pen),
    ) -> (Vec<Drawn>, Vec<[Point; 2]>, Vec<Rgba>) {
        with_pen(|pen| {
            set(pen);
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| l.draw(&mut scene, middle(), pen));
            let texts = (scene.shapes.iter()).filter(|s| s.coverage().is_some());
            let boxes = texts.clone().map(|s| s.bounds()).collect();
            (icons, boxes, texts.map(|s| s.color()).collect())
        })
    }

    fn drawing(l: &Layout) -> (Vec<Drawn>, Vec<[Point; 2]>, Vec<Rgba>) {
        drawing_with(l, |_| {})
    }

    // ── On the bar ───────────────────────────────────────────────────────────

    /// Each of Hyprland's own by a picture of its own, in the box of the
    /// bar's icons, in the middle of the widget.
    #[test]
    fn master_and_scrolling_draw_their_pictures() {
        let l = widget(&Config::default());
        for (layout, symbol) in [
            ("master", Symbol::LayoutMaster),
            ("scrolling", Symbol::LayoutScrolling),
            ("dwindle", Symbol::LayoutDwindle),
            ("monocle", Symbol::LayoutMonocle),
        ] {
            showing(layout, &SIDE_BY_SIDE);
            let (icons, texts, _) = drawing(&l);
            assert_eq!(icons.len(), 1, "{layout}");
            let picture = icons[0];
            assert_eq!(picture.symbol, symbol, "{layout}");
            assert_eq!(picture.side, Config::default().font.size, "{layout}");
            assert_eq!(picture.center, middle(), "{layout}");
            assert!(texts.is_empty(), "{layout}");
        }
    }

    /// Its room guessed from the letters of the bar's font, as the bar is
    /// laid out without it: enough for its name.
    #[test]
    fn a_lua_layout_draws_the_own_picture_and_its_name() {
        showing("spiral-of-mine", &SIDE_BY_SIDE);
        let l = widget(&labelled());
        let (icons, texts, _) = drawing(&l);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::LayoutOther]);
        assert_eq!(texts.len(), 1);
        let end = middle().x + l.length() / 2.0;
        assert!(texts[0][1].x <= end, "{:?} past {end}", texts[0]);
        assert_eq!(l.show(&Zoned::now()), "spiral-of-mine");
    }

    /// At the widget's start, the name after it, both inside it; and down a
    /// side, where the name has no room across the bar, the picture alone.
    #[test]
    fn the_label_adds_the_name_after_the_picture() {
        showing("scrolling", &SIDE_BY_SIDE);
        let plain = widget(&Config::default());
        let named = widget(&labelled());
        assert!(named.length() > plain.length());
        let (icons, texts, _) = drawing(&named);
        let (picture, name) = (icons[0], texts[0]);
        let (start, end) = (
            middle().x - named.length() / 2.0,
            middle().x + named.length() / 2.0,
        );
        let left = picture.center.x - picture.side / 2.0;
        assert!((left - start - ROOM).abs() < 0.01, "{left} from {start}");
        let right = picture.center.x + picture.side / 2.0;
        assert!(name[0].x >= right + GAP - 1.0, "{name:?} after {right}");
        assert!(name[1].x <= end - ROOM + 1.0, "{name:?} before {end}");
        let down = widget_in(&labelled(), Fit::new(Orientation::Vertical, 44.0));
        assert_eq!(down.length(), plain.length());
        assert!(drawing(&down).1.is_empty());
    }

    /// Or from a Hyprland that names no layout.
    #[test]
    fn without_hyprland_it_takes_no_room() {
        let l = widget(&labelled());
        assert_eq!(l.length(), 0.0);
        let (icons, texts, _) = drawing(&l);
        assert!(icons.is_empty() && texts.is_empty());
        let none =
            |l: &Layout| (HoverForm::ALL.iter()).all(|&f| l.hover(&Zoned::now(), f).is_none());
        assert!(none(&l));
        assert_eq!(l.show(&Zoned::now()), "no Hyprland");
        showing("", &SIDE_BY_SIDE);
        assert_eq!(l.length(), 0.0);
        assert!(none(&l));
    }

    // ── Its hover ────────────────────────────────────────────────────────────

    /// What it changed from, where it did, whatever the form.
    fn before(h: &Hover) -> Option<&str> {
        match h {
            Hover::Line(l) => l.before(),
            Hover::Card(c) | Hover::Pictures(c) => c.before(),
        }
    }

    /// Headed by the workspace, the layout aside, over its tiled windows;
    /// a special workspace shown over the monitor's by its name without
    /// "special:".
    #[test]
    fn its_hover_gives_the_workspace_the_layout_and_its_windows() {
        showing("scrolling", &SIDE_BY_SIDE);
        let l = widget(&Config::default());
        let now = Zoned::now();
        let card = l.hover_card(&now).unwrap();
        assert_eq!(card.heading(), ("Workspace 2", "scrolling"));
        assert_eq!(card.rows(), [("Windows", "2 tiled")]);
        let line = l.hover_line(&now).unwrap();
        assert_eq!(line.figures(), [("Workspace", "2"), ("Windows", "2")]);
        let mut d = hyprland::desktop().unwrap();
        d.monitors[0].special = Some("special:scratchpad".into());
        hyprland::stand_in(d);
        let card = l.hover_card(&now).unwrap();
        assert_eq!(card.heading().0, "Workspace scratchpad");
        assert_eq!(card.rows(), [("Windows", "1 tiled")]);
    }

    /// In every form, while the pointer rests on it, the plain hover, and
    /// as the shell announces a change, from and to: on the line, the two
    /// layouts alone, and on a card, in its aside; but from the layout it
    /// shows, from nothing.
    #[test]
    fn the_layout_s_announcement_says_what_it_changed_from_in_every_form() {
        showing("master", &SIDE_BY_SIDE);
        let l = widget(&Config::default());
        let now = Zoned::now();
        for form in HoverForm::ALL {
            assert_eq!(before(&l.announcement(&now, form).unwrap()), None);
        }
        l.changed_from("scrolling");
        for form in HoverForm::ALL {
            let announced = l.announcement(&now, form).unwrap();
            assert_eq!(before(&announced), Some("scrolling"), "{form:?}");
            match announced {
                Hover::Line(line) => assert_eq!(line.figures(), [("", "master")]),
                Hover::Card(c) | Hover::Pictures(c) => assert_eq!(c.heading().1, "master"),
            }
            assert_eq!(before(&l.hover(&now, form).unwrap()), None, "{form:?}");
        }
        l.changed_from("master");
        for form in HoverForm::ALL {
            assert_eq!(before(&l.announcement(&now, form).unwrap()), None);
        }
    }

    /// With columns out of view, which columns are in view, on the line
    /// and on the card; and with one, that column.
    #[test]
    fn the_hover_says_which_columns_are_in_view() {
        let l = widget(&Config::default());
        let now = Zoned::now();
        let fact = |columns: &[f32]| {
            showing("scrolling", columns);
            let card = l.hover_card(&now).unwrap();
            let line = l.hover_line(&now).unwrap();
            let on_card = (card.rows().get(1)).map(|&(label, value)| format!("{label} {value}"));
            let on_line = (line.figures().get(1)).map(|&(label, value)| format!("{label} {value}"));
            assert_eq!(on_card.is_some(), line.figures().len() == 3);
            assert!(on_line.is_some());
            on_card.inspect(|c| assert_eq!(Some(c), on_line.as_ref()))
        };
        assert_eq!(fact(&FOUR).as_deref(), Some("Columns 2–3 of 4"));
        let one = fact(&[-1920.0, 0.0, 1920.0]);
        assert_eq!(one.as_deref(), Some("Column 2 of 3"));
        assert_eq!(fact(&SIDE_BY_SIDE), None);
    }

    /// With columns out of view, a column of the strip for each, those in
    /// view lit, over its windows; with every column in view, its windows
    /// alone.
    #[test]
    fn the_layout_s_pictures_strip_its_columns_only_where_it_scrolls() {
        let l = widget(&Config::default());
        let now = Zoned::now();
        showing("scrolling", &FOUR);
        let card = l.hover_pictures(&now).unwrap();
        assert_eq!(card.kinds(), ["strip", "row"]);
        assert_eq!(card.strip_shown(), Some((4, 1..3)));
        assert_eq!(card.heading(), ("Workspace 2", "scrolling"));
        showing("scrolling", &SIDE_BY_SIDE);
        let card = l.hover_pictures(&now).unwrap();
        assert_eq!(card.kinds(), ["row"]);
        assert_eq!(card.strip_shown(), None);
    }

    // ── Its size and colours ─────────────────────────────────────────────────

    /// The bar's icons' box, which the text's size stands in for at 0, as
    /// for the icons beside it.
    #[test]
    fn the_picture_takes_the_bar_s_icon_size() {
        showing("master", &SIDE_BY_SIDE);
        let side = |icons: f32| {
            let config = with(|c| c.icons.size = icons);
            drawing(&widget(&config)).0[0].side
        };
        assert_eq!(side(18.0), 18.0);
        assert_eq!(side(0.0), Config::default().font.size, "the text's");
    }

    /// The picture as the bar's other icons are at rest, and the name in
    /// the text's colour, faint, whatever colour those icons take.
    #[test]
    fn the_picture_takes_the_icons_colour_and_the_name_is_faint() {
        showing("master", &SIDE_BY_SIDE);
        let t = Theme::builtin();
        for (icons, want) in [
            ("second", t.secondary),
            ("text", t.on_surface.alpha(0.9)),
            ("accent", t.primary),
        ] {
            let l = widget(&labelled());
            let (drawn, _, colors) = drawing_with(&l, |pen| pen.icons.color = icons.into());
            assert_eq!(drawn[0].color, want, "{icons}");
            assert_eq!(colors, [t.on_surface.alpha(0.55)], "{icons}");
        }
    }

    // ── Columns ──────────────────────────────────────────────────────────────

    /// The dashes are on the tab, under the bar, so that nothing on the bar
    /// moves as they come and go.
    #[test]
    fn the_picture_keeps_its_place_with_columns_out_of_view() {
        let l = widget(&Config::default());
        showing("scrolling", &SIDE_BY_SIDE);
        assert_eq!(l.tab_columns(), None);
        let (before, length) = (drawing(&l).0, l.length());
        showing("scrolling", &FOUR);
        let want = Columns {
            count: 4,
            first: 1,
            shown: 2,
        };
        assert_eq!(l.tab_columns(), Some(want));
        let after = drawing(&l).0;
        assert_eq!(after.len(), 1, "the picture alone");
        assert_eq!(
            (after[0].center, after[0].side),
            (before[0].center, before[0].side)
        );
        assert_eq!(l.length(), length);
        let off = widget(&with(|c| c.layout.columns = false));
        assert_eq!(off.tab_columns(), None);
    }
}
