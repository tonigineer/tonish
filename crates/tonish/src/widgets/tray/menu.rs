//! An app's menu, as the tray's panel shows it: the switch that keeps the
//! app on the bar or puts it under the chevron, then the entries the app
//! gave, its submenus opened in its place, each with a heading that leads
//! back, as one opened from the panel under the chevron has, back to it.

use renderer::{Bitmap, Circle, Point, RoundedRect, Scene, Shape};

use super::sni::{self, Entry, Item};
use super::{Pen, Pressed, Tray};
use crate::changes::Value;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::widgets::{Align, grown};

/// The menu at the shipped size: its heading; an entry's row; and a
/// separator's.
const HEAD: f32 = 44.0;
const ROW: f32 = 32.0;
const SEPARATOR: f32 = 13.0;

/// The room the settings give a menu, at the shipped size: its width, the
/// room between its entries and its edges, and between two entries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    pub(super) width: f32,
    pub(super) padding: f32,
    pub(super) spacing: f32,
}

/// An item's menu as it shows: whose, where along the bar it hangs from the
/// widget's middle, what it read, the submenus opened into, by their
/// places, and its room.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Open {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) along: f32,
    /// Opened from the panel under the chevron, in its place, which its
    /// heading leads back to.
    pub(super) in_grid: bool,
    /// Whether the app has a menu of its own to ask for, past the switch.
    asks: bool,
    pub(super) entries: Vec<Entry>,
    /// The number of the tray thread's read the entries are from, none
    /// before one came.
    pub(super) read: Option<u64>,
    pub(super) path: Vec<usize>,
    pub(super) room: Room,
}

/// A row of the menu: its heading, which leads back out of a submenu or to
/// the panel under the chevron, the switch, or an entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Row {
    Head,
    Keep,
    Entry(usize),
}

/// The switch's label, which says what it does while it is on.
const KEEP: &str = "Keep on the bar";

impl Open {
    /// `item`'s menu as it was last read, while the tray's thread reads it
    /// again: the menu shows at once, and changes once the app answers,
    /// rather than the click waiting for it.
    pub(super) fn of(item: &Item, along: f32, room: Room, in_grid: bool) -> Self {
        if item.menu {
            sni::ask_menu(&item.key);
        }
        let mut open = Self {
            key: item.key.clone(),
            title: item.title.clone(),
            along,
            in_grid,
            asks: item.menu,
            read: None,
            entries: Vec::new(),
            path: Vec::new(),
            room,
        };
        open.catch_up();
        open
    }

    /// The entries of the tray thread's last read, where it is newer.
    pub(super) fn catch_up(&mut self) {
        if self.asks
            && let Some((n, read)) = sni::read_menu(&self.key)
            && self.read != Some(n)
        {
            self.entries = read.unwrap_or_default();
            self.read = Some(n);
        }
    }

    /// The entries of the submenu opened into, or of the menu itself.
    pub(super) fn shown(&self) -> &[Entry] {
        let mut list = &self.entries[..];
        for &i in &self.path {
            match list.get(i) {
                Some(e) => list = &e.children,
                None => break,
            }
        }
        list
    }

    /// Whether it has a heading: in a submenu, or opened from the panel
    /// under the chevron.
    fn headed(&self) -> bool {
        !self.path.is_empty() || self.in_grid
    }

    /// The submenu opened into, if one is.
    fn submenu(&self) -> Option<&Entry> {
        let mut list = &self.entries[..];
        let mut at = None;
        for &i in &self.path {
            at = list.get(i);
            list = at.map_or(&[][..], |e| &e.children[..]);
        }
        at
    }

    /// The heading's height, which shrinks as the entries' rows do where
    /// the spacing is below 0.
    fn head(&self) -> f32 {
        HEAD + self.room.spacing.min(0.0)
    }

    /// Each row's place down the menu, its top and its height, at the
    /// shipped size. The heading only where it leads somewhere; the switch
    /// at the top of the menu itself, and a separator's room under it
    /// before the entries.
    pub(super) fn rows(&self) -> Vec<(Row, f32, f32)> {
        let Room {
            padding, spacing, ..
        } = self.room;
        let mut rows = Vec::new();
        let mut y = padding;
        if self.headed() {
            rows.push((Row::Head, padding, self.head()));
            y = padding + self.head() + 4.0 + spacing.max(0.0);
        }
        // Spacing above 0 is room between two entries, which a separator
        // has of its own; below 0, the entries' rows get shorter, so that
        // one lit doesn't reach over its neighbours.
        let row = ROW + spacing.min(0.0);
        let gap = spacing.max(0.0);
        let switch = self.path.is_empty() && !self.key.is_empty();
        if switch {
            rows.push((Row::Keep, y, row));
            y += row;
        }
        // Nothing to say once the switch shows, but that the app's own
        // entries are coming.
        let waiting = self.key.is_empty() || (self.asks && self.read.is_none());
        let none = self.shown().is_empty() && !(waiting && self.path.is_empty());
        if switch && !none {
            y += SEPARATOR;
        }
        let mut after_entry = false;
        for (i, e) in self.shown().iter().enumerate() {
            let h = if e.separator { SEPARATOR } else { row };
            if after_entry && !e.separator {
                y += gap;
            }
            rows.push((Row::Entry(i), y, h));
            y += h;
            after_entry = !e.separator;
        }
        if self.shown().is_empty() && !none {
            rows.push((Row::Entry(usize::MAX), y, ROW));
        }
        rows
    }

    /// Where its rows start and end across, on the panel whose top left is
    /// `p0`, at the bar's text `size`.
    fn across(&self, p0: Point, size: f32) -> (f32, f32) {
        let Room { width, padding, .. } = self.room;
        (
            p0.x + grown(size, padding),
            p0.x + grown(size, width - padding),
        )
    }

    /// At the shipped size.
    pub(super) fn size(&self) -> (f32, f32) {
        (self.room.width, self.height())
    }

    fn height(&self) -> f32 {
        let padding = self.room.padding;
        self.rows().last().map_or(padding, |&(_, top, h)| top + h) + padding
    }
}

/// Whether an entry quits its app, which the menu marks.
fn quits(label: &str) -> bool {
    let l = label.trim().to_lowercase();
    ["quit", "exit", "beenden", "close app"]
        .iter()
        .any(|q| l == *q || l.starts_with(&format!("{q} ")))
}

impl Tray {
    /// The row of the open menu under `at`, on the panel whose top left is
    /// `p0`.
    pub(super) fn row_at(&self, open: &Open, at: Point, p0: Point) -> Option<Row> {
        if at.x < p0.x || at.x > p0.x + self.g(open.room.width) {
            return None;
        }
        (open.rows().into_iter())
            .find(|&(_, top, h)| {
                let y = at.y - p0.y;
                y >= self.g(top) && y < self.g(top + h)
            })
            .map(|(row, ..)| row)
    }

    /// The heading: the way back out of a submenu, or to the panel under
    /// the chevron, and the submenu's name or the app's; and a line under
    /// it. The menu opened from the bar has none.
    fn draw_head(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        open: &Open,
        p0: Point,
        lit: bool,
        fade: f32,
    ) {
        if !open.headed() {
            return;
        }
        let title = open.submenu().map_or(&open.title, |sub| &sub.label).clone();
        let theme = pen.theme;
        let ink = |a: f32| theme.on_surface.alpha(a * fade);
        let (x0, x1) = open.across(p0, self.size);
        let top = p0.y + self.g(open.room.padding);
        let middle = top + self.g(open.head()) / 2.0;
        let x = x0 + self.g(8.0);
        let side = self.g(22.0);
        let c = Point::new(x + side / 2.0, middle);
        if lit {
            scene.push(RoundedRect {
                p0: Point::new(x0, top + 2.0),
                p1: Point::new(x1, top + self.g(open.head()) - 2.0),
                radii: [self.g(10.0); 4],
                color: ink(0.06),
            });
        }
        // A round button, back out.
        scene.push(Circle {
            center: c,
            r: side / 2.0,
            color: ink(0.08),
        });
        pen.icon(scene, Symbol::ChevronLeft, c, side * 0.7, ink(0.75));
        let size = self.g(12.5);
        let tx = x + side + self.g(14.0);
        let title = pen.fit_in(Family::Sans, &title, x1 - tx, size);
        let at = Point::new(tx, middle - pen.capitals(0.0, size));
        pen.write(scene, &title, at, Align::Start, size, ink(0.92));
        let y = top + self.g(open.head()) + self.g(2.0);
        scene.push(RoundedRect {
            p0: Point::new(x0 + self.g(6.0), y),
            p1: Point::new(x1 - self.g(6.0), y + 1.0),
            radii: [0.0; 4],
            color: ink(0.07),
        });
    }

    /// `open`, on the panel whose top left is `p0`.
    pub(super) fn draw_menu(
        &self,
        scene: &mut Scene,
        open: &Open,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let theme = pen.theme;
        let ink = |a: f32| theme.on_surface.alpha(a * fade);
        let lit = pointer.and_then(|at| self.row_at(open, at, p0));
        self.draw_head(scene, pen, open, p0, lit == Some(Row::Head), fade);
        let (x0, x1) = open.across(p0, self.size);
        let size = self.g(11.5);
        let lift = pen.capitals(0.0, size);
        let shown = open.shown();
        // A column before the labels for the icons and checks, where any
        // entry has one.
        let marks = shown
            .iter()
            .any(|e| (e.checked.is_some() && e.radio) || !e.icon.is_empty());
        let text_x = x0 + self.g(if marks { 38.0 } else { 14.0 });
        let rows = open.rows();
        let parted = (rows.iter()).any(|(row, ..)| matches!(row, Row::Entry(_)));
        for (row, top, h) in rows {
            let y0 = p0.y + self.g(top);
            let middle = y0 + self.g(h) / 2.0;
            let i = match row {
                Row::Head => continue,
                Row::Keep => {
                    let r = [Point::new(x0, y0), Point::new(x1, y0 + self.g(h))];
                    let kept = !self.rules.hides(&open.title);
                    self.draw_keep(scene, pen, r, kept, lit == Some(row), fade);
                    if parted {
                        let y = r[1].y + self.g(SEPARATOR) / 2.0;
                        scene.push(RoundedRect {
                            p0: Point::new(x0 + self.g(14.0), y - 0.5),
                            p1: Point::new(x1 - self.g(14.0), y + 0.5),
                            radii: [0.0; 4],
                            color: ink(0.08),
                        });
                    }
                    continue;
                }
                Row::Entry(i) => i,
            };
            let Some(e) = shown.get(i) else {
                let at = Point::new(x0 + self.g(14.0), middle - lift);
                let text = if open.key.is_empty() {
                    "No app has an icon here now"
                } else {
                    "Asking the app…"
                };
                pen.write(scene, text, at, Align::Start, size, ink(0.4));
                continue;
            };
            if e.separator {
                scene.push(RoundedRect {
                    p0: Point::new(x0 + self.g(14.0), middle - 0.5),
                    p1: Point::new(x1 - self.g(14.0), middle + 0.5),
                    radii: [0.0; 4],
                    color: ink(0.08),
                });
                continue;
            }
            let quit = quits(&e.label);
            let tone = if quit { theme.alert } else { theme.primary };
            if lit == Some(row) && e.enabled {
                scene.push(RoundedRect {
                    p0: Point::new(x0, y0 + 1.0),
                    p1: Point::new(x1, y0 + self.g(h) - 1.0),
                    radii: [self.g(9.0); 4],
                    color: tone.faded(0.14 * fade),
                });
            }
            let mark = Point::new(x0 + self.g(21.0), middle);
            match e.checked {
                Some(checked) if e.radio => {
                    let r = self.g(6.5);
                    let ring = if checked { tone.faded(fade) } else { ink(0.4) };
                    scene.push(
                        RoundedRect {
                            p0: Point::new(mark.x - r, mark.y - r),
                            p1: Point::new(mark.x + r, mark.y + r),
                            radii: [r; 4],
                            color: ring,
                        }
                        .outline(self.g(1.5), ring),
                    );
                    if checked {
                        scene.push(Circle {
                            center: mark,
                            r: r * 0.5,
                            color: tone.faded(fade),
                        });
                    }
                }
                // A check item's toggle is at the row's end, below.
                Some(_) => {}
                None if !e.icon.is_empty() => {
                    let side = self.g(16.0);
                    let px = (side * pen.scale).round() as u32;
                    if let Icon::Ready(p) = icons::icon(&e.icon, px) {
                        let at = Point::new(mark.x - side / 2.0, mark.y - side / 2.0);
                        let alpha = if e.enabled { fade } else { 0.4 * fade };
                        scene.push(Bitmap::new(p, at, pen.scale, alpha));
                    }
                }
                None => {}
            }
            let alpha = if e.enabled { 0.9 } else { 0.35 };
            let color = if quit && e.enabled {
                theme.alert.faded(fade)
            } else {
                ink(alpha)
            };
            let mut room = x1 - self.g(30.0) - text_x;
            // A check item: a toggle at the row's end, in the toggle's look
            // the settings chose, as every panel's switches are.
            if let Some(checked) = e.checked.filter(|_| !e.radio) {
                let (w, h) = crate::looks::TOGGLE;
                let at = Point::new(x1 - self.g(10.0) - w, middle - h / 2.0);
                let ink = crate::looks::Ink::new(theme, fade);
                let look = pen.controls.toggle;
                let hover = lit == Some(row) && e.enabled;
                crate::looks::toggle(scene, pen, look, at, checked, hover, ink);
                room -= w;
            }
            let label = pen.fit_in(Family::Sans, &e.label, room, size);
            let at = Point::new(text_x, middle - lift);
            pen.write(scene, &label, at, Align::Start, size, color);
            // A submenu's chevron, at the right.
            if !e.children.is_empty() {
                let side = self.g(14.0);
                let at = Point::new(x1 - self.g(10.0) - side / 2.0, middle);
                pen.icon(scene, Symbol::ChevronRight, at, side, ink(0.5));
            }
        }
    }

    /// The switch's row, `r` on the panel: on while the app is `kept` on
    /// the bar.
    fn draw_keep(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        [a, b]: [Point; 2],
        kept: bool,
        lit: bool,
        fade: f32,
    ) {
        let theme = pen.theme;
        let ink = |a: f32| theme.on_surface.alpha(a * fade);
        let (x0, x1) = (a.x, b.x);
        let middle = (a.y + b.y) / 2.0;
        if lit {
            scene.push(RoundedRect {
                p0: Point::new(x0, a.y + 1.0),
                p1: Point::new(x1, b.y - 1.0),
                radii: [self.g(9.0); 4],
                color: theme.primary.faded(0.14 * fade),
            });
        }
        let (w, th) = crate::looks::TOGGLE;
        let at = Point::new(x1 - self.g(10.0) - w, middle - th / 2.0);
        let look = pen.controls.toggle;
        let toggle_ink = crate::looks::Ink::new(theme, fade);
        crate::looks::toggle(scene, pen, look, at, kept, lit, toggle_ink);
        let size = self.g(11.5);
        let at = Point::new(x0 + self.g(14.0), middle - pen.capitals(0.0, size));
        pen.write(scene, KEEP, at, Align::Start, size, ink(0.9));
    }

    /// A click on an entry of `o` chooses it and closes the menu; on a
    /// submenu, opens it in the menu's place, and on the heading of one,
    /// the menu above. A click on the switch moves the app to the bar or
    /// under the chevron, and closes the menu, since the icon it hung from
    /// has moved.
    pub(super) fn press_menu(&self, o: &mut Open, at: Point, p0: Point) -> Pressed {
        match self.row_at(o, at, p0) {
            Some(Row::Head) if !o.path.is_empty() => {
                o.path.pop();
                Pressed::Redraw
            }
            Some(Row::Keep) => {
                let keep = self.rules.hides(&o.title);
                let hidden = self.rules.kept(&o.title, keep);
                Pressed::ChangeAndClose(vec![("tray.overflow.apps", Value::List(hidden))])
            }
            Some(Row::Entry(i)) => {
                let Some(e) = o.shown().get(i).cloned() else {
                    return Pressed::Nothing;
                };
                if e.separator || !e.enabled {
                    return Pressed::Nothing;
                }
                if !e.children.is_empty() {
                    o.path.push(i);
                    return Pressed::Redraw;
                }
                sni::click(&o.key, e.id);
                Pressed::Close
            }
            _ => Pressed::Nothing,
        }
    }

    pub(super) fn menu_pressable(&self, o: &Open, at: Point, p0: Point) -> bool {
        match self.row_at(o, at, p0) {
            Some(Row::Head) => o.headed(),
            Some(Row::Keep) => true,
            Some(Row::Entry(i)) => (o.shown().get(i)).is_some_and(|e| e.enabled && !e.separator),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sni::entry;
    use super::*;
    use crate::config::Config;
    use crate::icons::symbols::Symbols;
    use crate::panel::Orientation;
    use crate::widgets::Fit;

    /// The tray with `config`'s settings, on a bar along the top.
    fn tray(config: &Config) -> Tray {
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let symbols = Symbols::from_config(config);
        Tray::new(&config.tray, &symbols, config.font.size, fit)
    }

    /// App "Chat"'s menu, opened from the bar, as read: a submenu, a
    /// separator, an entry it disabled, and Quit.
    fn chat_s_menu(tray: &Tray) -> Open {
        let mut recent = entry(1, "Recent");
        recent.children = vec![entry(11, "a.txt"), entry(12, "b.txt")];
        let mut line = entry(2, "");
        line.separator = true;
        let mut away = entry(3, "Away");
        away.enabled = false;
        Open {
            key: "org.example.Chat/StatusNotifierItem".into(),
            title: "Chat".into(),
            along: 0.0,
            in_grid: false,
            asks: true,
            entries: vec![recent, line, away, entry(4, "Quit")],
            read: Some(0),
            path: Vec::new(),
            room: tray.menu,
        }
    }

    /// The middle of `row` on the panel whose top left is at the origin.
    fn on(tray: &Tray, o: &Open, row: Row) -> Point {
        let (_, top, h) = (o.rows().into_iter())
            .find(|&(r, ..)| r == row)
            .unwrap_or_else(|| panic!("{row:?} in {:?}", o.rows()));
        Point::new(tray.g(o.room.width / 2.0), tray.g(top + h / 2.0))
    }

    const P0: Point = Point { x: 0.0, y: 0.0 };

    /// A submenu opens in the menu's place, under a heading that leads
    /// back, which the menu itself, opened from the bar, has none of.
    #[test]
    fn a_submenu_opens_in_the_menu_s_place_and_its_heading_leads_back() {
        let tray = tray(&Config::default());
        let mut o = chat_s_menu(&tray);
        assert!(!o.rows().iter().any(|&(r, ..)| r == Row::Head));
        let recent = on(&tray, &o, Row::Entry(0));
        assert_eq!(tray.press_menu(&mut o, recent, P0), Pressed::Redraw);
        assert_eq!(o.path, [0]);
        let labels: Vec<_> = o.shown().iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["a.txt", "b.txt"]);
        assert_eq!(o.submenu().map(|e| e.id), Some(1));
        assert!(tray.menu_pressable(&o, on(&tray, &o, Row::Head), P0));
        let head = on(&tray, &o, Row::Head);
        assert_eq!(tray.press_menu(&mut o, head, P0), Pressed::Redraw);
        assert!(o.path.is_empty());
    }

    /// A click on an entry chooses it and closes the menu; on a separator
    /// or an entry the app disabled, it does nothing, and the pointer over
    /// them shows nothing to press.
    #[test]
    fn a_click_chooses_an_entry_but_not_a_separator_or_a_disabled_one() {
        let tray = tray(&Config::default());
        let mut o = chat_s_menu(&tray);
        for i in [1, 2] {
            let at = on(&tray, &o, Row::Entry(i));
            assert!(!tray.menu_pressable(&o, at, P0), "entry {i}");
            assert_eq!(
                tray.press_menu(&mut o, at, P0),
                Pressed::Nothing,
                "entry {i}"
            );
        }
        let quit = on(&tray, &o, Row::Entry(3));
        assert!(tray.menu_pressable(&o, quit, P0));
        assert_eq!(tray.press_menu(&mut o, quit, P0), Pressed::Close);
        let beside = Point::new(tray.g(o.room.width) + 1.0, quit.y);
        assert_eq!(tray.press_menu(&mut o, beside, P0), Pressed::Nothing);
    }

    /// The switch at the menu's top puts an app on the bar under the
    /// chevron, after those there, and one under the chevron back on the
    /// bar, through `tray.overflow.apps`, and closes the menu.
    #[test]
    fn the_switch_moves_the_app_between_the_bar_and_the_chevron() {
        let mut config = Config::default();
        config.tray.overflow.apps = vec!["Steam".into()];
        let tray = tray(&config);
        let apps = |names: &[&str]| {
            let names = names.iter().map(|n| (*n).to_owned()).collect();
            Pressed::ChangeAndClose(vec![("tray.overflow.apps", Value::List(names))])
        };
        let mut o = chat_s_menu(&tray);
        let switch = on(&tray, &o, Row::Keep);
        assert_eq!(
            tray.press_menu(&mut o, switch, P0),
            apps(&["Steam", "Chat"])
        );
        o.title = "Steam".into();
        assert_eq!(tray.press_menu(&mut o, switch, P0), apps(&[]));
    }

    #[test]
    fn an_entry_that_quits_its_app_is_known_by_its_label() {
        for label in [
            "Quit",
            " quit ",
            "Quit Vesktop",
            "Exit",
            "Beenden",
            "Close app",
        ] {
            assert!(quits(label), "{label:?}");
        }
        for label in ["Quitter", "Exited", "Close", "Open", ""] {
            assert!(!quits(label), "{label:?}");
        }
    }
}
