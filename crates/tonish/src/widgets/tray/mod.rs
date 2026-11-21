//! The system tray: on the bar, the icons apps leave there, which a click
//! activates, as the app's window showing, and a right-click opens the menu
//! of, as a panel hanging under the icon that stays where it opens.

mod sni;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::Button;
use jiff::Zoned;
use renderer::{Bitmap, Circle, Pixmap, Point, Rgba, RoundedRect, Scene, Shape};

use super::{Align, BarPress, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::panel::Orientation;
use crate::sync::lock;
use sni::{Entry, Item, Look};
pub(crate) use sni::{changed, follow};

pub const NAME: &str = "tray";

/// Along the bar at the shipped size, at either end.
const ROOM: f32 = 6.0;
/// The menu at the shipped size: its width; its heading; an entry's row; a
/// separator's; the room above the heading and under the last row; and in
/// from the sides.
const WIDTH: f32 = 270.0;
const HEAD: f32 = 44.0;
const ROW: f32 = 32.0;
const SEPARATOR: f32 = 13.0;
const PAD: f32 = 8.0;
const SIDE: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Tray {
    size: f32,
    k: f32,
    orientation: Orientation,
    /// An icon's size and the room between two, at the shipped size.
    icon: f32,
    gap: f32,
    /// The room between two entries of a menu, at the shipped size.
    spacing: f32,
    /// Whether a click opens the menu rather than activating the app.
    click_menu: bool,
    passive: bool,
    mono: bool,
    /// The apps to leave off, by their names in lower case.
    hide: Vec<String>,
    /// The menu that shows, while it does.
    open: RefCell<Option<Open>>,
    /// Another icon's menu, asked for while one shows: the shell closes
    /// that one first, which would forget it, so it waits here until then.
    next: RefCell<Option<Open>>,
    /// In the settings' strip: with no app in the tray, the widget still
    /// shows a place, or it could not be clicked or dragged there.
    stand_in: bool,
}

/// An item's menu as it shows: whose, where along the bar its icon is from
/// the widget's middle, what it read, the submenus opened into, by their
/// places, and the room between two entries.
#[derive(Clone, Debug, PartialEq)]
struct Open {
    key: String,
    along: f32,
    entries: Vec<Entry>,
    /// The number of the tray thread's read the entries are from, none
    /// before one came.
    read: Option<u64>,
    path: Vec<usize>,
    spacing: f32,
}

/// A row of the menu: its heading, which leads back out of a submenu, or
/// an entry.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Head,
    Entry(usize),
}

impl Open {
    /// Item `key`'s menu as it was last read, while the tray's thread reads
    /// it again: the menu shows at once, and changes once the app answers,
    /// rather than the click waiting for it.
    fn of(key: String, along: f32, spacing: f32) -> Self {
        sni::ask_menu(&key);
        let mut open = Self {
            key,
            along,
            entries: Vec::new(),
            read: None,
            path: Vec::new(),
            spacing,
        };
        open.catch_up();
        open
    }

    /// The entries of the tray thread's last read, where it is newer.
    fn catch_up(&mut self) {
        if let Some((n, read)) = sni::read_menu(&self.key)
            && self.read != Some(n)
        {
            self.entries = read.unwrap_or_default();
            self.read = Some(n);
        }
    }

    /// The entries of the submenu opened into, or of the menu itself.
    fn shown(&self) -> &[Entry] {
        let mut list = &self.entries[..];
        for &i in &self.path {
            match list.get(i) {
                Some(e) => list = &e.children,
                None => break,
            }
        }
        list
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

    /// A submenu's heading's height, which shrinks as the entries' rows do
    /// where the spacing is below 0.
    fn head(&self) -> f32 {
        HEAD + self.spacing.min(0.0)
    }

    /// Each row's place down the menu, its top and its height, at the
    /// shipped size. The heading only in a submenu, where it leads back
    /// out; the menu itself starts with its first entry.
    fn rows(&self) -> Vec<(Row, f32, f32)> {
        let mut rows = Vec::new();
        let mut y = PAD;
        if !self.path.is_empty() {
            rows.push((Row::Head, PAD, self.head()));
            y = PAD + self.head() + 4.0 + self.spacing.max(0.0);
        }
        // Spacing above 0 is room between two entries, which a separator
        // has of its own; below 0, the entries' rows get shorter, so that
        // one lit doesn't reach over its neighbours.
        let row = ROW + self.spacing.min(0.0);
        let gap = self.spacing.max(0.0);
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
        if self.shown().is_empty() {
            rows.push((Row::Entry(usize::MAX), y, ROW));
        }
        rows
    }

    fn height(&self) -> f32 {
        self.rows().last().map_or(PAD, |&(_, top, h)| top + h) + PAD
    }
}

/// The window of `item`'s app that was used last, in Hyprland: one of its
/// process or of a process it started, as a browser's windows may be;
/// else one whose class its name holds.
fn window_of(item: &Item) -> Option<crate::hyprland::Client> {
    let d = crate::hyprland::desktop()?;
    let pid = sni::pid(&item.key);
    let mut found: Vec<_> = (d.clients.iter())
        .filter(|c| pid.is_some_and(|p| descends(c.pid, p)))
        .collect();
    if found.is_empty() {
        let name = item.title.to_lowercase();
        found = (d.clients.iter())
            .filter(|c| c.class.len() > 2 && name.contains(&c.class.to_lowercase()))
            .collect();
    }
    found.sort_by_key(|c| c.focus);
    found.first().map(|c| (*c).clone())
}

/// Whether process `pid` is `ancestor` or was started by it, a few
/// generations down at most.
fn descends(mut pid: i64, ancestor: i64) -> bool {
    for _ in 0..6 {
        if pid == ancestor {
            return true;
        }
        if pid <= 1 {
            return false;
        }
        // The parent is the fourth field, after the program's name in
        // parentheses, which may hold spaces and parentheses itself.
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return false;
        };
        let after = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
        let Some(parent) = after.split_whitespace().nth(1).and_then(|p| p.parse().ok()) else {
            return false;
        };
        pid = parent;
    }
    false
}

/// Whether an entry quits its app, which the menu marks.
fn quits(label: &str) -> bool {
    let l = label.trim().to_lowercase();
    ["quit", "exit", "beenden", "close app"]
        .iter()
        .any(|q| l == *q || l.starts_with(&format!("{q} ")))
}

impl Tray {
    pub fn new(settings: &config::TraySettings, size: f32, fit: Fit) -> Self {
        let hide = (settings.hide.split(','))
            .map(|n| n.trim().to_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        Self {
            size,
            k: fit.scale(settings.size),
            orientation: fit.orientation,
            icon: settings.size,
            gap: settings.gap,
            spacing: settings.spacing,
            click_menu: settings.click == "menu",
            passive: settings.passive,
            mono: settings.mono,
            hide,
            open: RefCell::new(None),
            next: RefCell::new(None),
            stand_in: false,
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.icon * self.k
    }

    /// For the settings' preview of its panel: the menu of the first icon
    /// that has one, as a right-click on it would open it.
    pub(crate) fn preview(&mut self) {
        self.stand_in = true;
        let items = self.shown();
        let Some(item) = items.iter().find(|i| i.menu) else {
            self.open.replace(Some(Open {
                key: String::new(),
                along: 0.0,
                entries: Vec::new(),
                read: None,
                path: Vec::new(),
                spacing: self.spacing,
            }));
            return;
        };
        let entries = sni::kept_menu(&item.key);
        self.open.replace(Some(Open {
            key: item.key.clone(),
            along: 0.0,
            read: (!entries.is_empty()).then_some(0),
            entries,
            path: Vec::new(),
            spacing: self.spacing,
        }));
    }

    /// The menus open and waiting, with what the tray's thread read since.
    fn catch_up(&self) {
        for slot in [&self.open, &self.next] {
            if let Some(o) = slot.borrow_mut().as_mut() {
                o.catch_up();
            }
        }
    }

    /// An empty slot where icons come: a rounded square's edge round three
    /// dots, in the text colour, faint.
    fn draw_stand_in(&self, scene: &mut Scene, c: Point, side: f32, pen: &Pen) {
        let ink = pen.theme.on_surface.alpha(0.55);
        let h = side / 2.0;
        scene.push(
            RoundedRect {
                p0: Point::new(c.x - h, c.y - h),
                p1: Point::new(c.x + h, c.y + h),
                radii: [side * 0.28; 4],
                color: ink,
            }
            .outline((side * 0.09).max(1.0), ink),
        );
        let r = (side * 0.08).max(0.8);
        for dx in [-1.0, 0.0, 1.0] {
            scene.push(Circle {
                center: Point::new(c.x + dx * side * 0.24, c.y),
                r,
                color: ink,
            });
        }
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The items to show: one that rests keeps out of sight unless the
    /// settings show those, and those the settings hide.
    fn shown(&self) -> Vec<Item> {
        (sni::items().into_iter())
            .filter(|i| self.passive || i.status != "Passive")
            .filter(|i| !self.hide.contains(&i.title.to_lowercase()))
            .collect()
    }

    /// The middle of icon `i` of `n`, along the bar from the widget's middle.
    fn along(&self, i: usize, n: usize) -> f32 {
        let step = (self.icon + self.gap) * self.k;
        (i as f32 - (n as f32 - 1.0) / 2.0) * step
    }

    /// The icon at `along` from the widget's middle, of those shown.
    fn icon_at(&self, along: f32, items: &[Item]) -> Option<usize> {
        let half = (self.icon + self.gap) * self.k / 2.0;
        (0..items.len()).find(|&i| (along - self.along(i, items.len())).abs() <= half)
    }

    /// An item's icon, `side` long, its middle at `c`: by its name from the
    /// theme, or from its own pixels, in one colour where the settings ask,
    /// or its first letter on a tile where it has none that can be shown.
    fn draw_look(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        look: &Look,
        title: &str,
        c: Point,
        side: f32,
        fade: f32,
    ) {
        let theme = pen.theme;
        let px = (side * pen.scale).round() as u32;
        let p0 = Point::new(c.x - side / 2.0, c.y - side / 2.0);
        let pixmap = match look {
            Look::Named(name) => match icons::icon(name, px) {
                Icon::Ready(p) => Some(p),
                _ => None,
            },
            Look::Pixels { size, argb, hash } => Some(scaled(*size, argb, *hash, px as usize)),
            Look::Nothing => None,
        };
        match pixmap {
            Some(p) => {
                let p = if self.mono {
                    tinted(&p, theme.on_surface.alpha(0.9))
                } else {
                    p
                };
                scene.push(Bitmap::new(p, p0, pen.scale, fade));
            }
            None => {
                scene.push(RoundedRect {
                    p0,
                    p1: Point::new(c.x + side / 2.0, c.y + side / 2.0),
                    radii: [side * 0.28; 4],
                    color: theme.on_surface.alpha(0.16 * fade),
                });
                let letter: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
                let ink = theme.on_surface.alpha(0.9 * fade);
                pen.text(scene, &letter, c, side * 0.58, ink);
            }
        }
    }

    /// The row of the open menu under `at`, on the panel whose top left is
    /// `p0`.
    fn row_at(&self, open: &Open, at: Point, p0: Point) -> Option<Row> {
        if at.x < p0.x || at.x > p0.x + self.g(WIDTH) {
            return None;
        }
        (open.rows().into_iter())
            .find(|&(_, top, h)| {
                let y = at.y - p0.y;
                y >= self.g(top) && y < self.g(top + h)
            })
            .map(|(row, ..)| row)
    }

    /// A submenu's heading: the way back out of it, and the submenu's name;
    /// and a line under it. The menu itself has none.
    fn draw_head(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        open: &Open,
        p0: Point,
        lit: bool,
        fade: f32,
    ) {
        let Some(sub) = open.submenu() else {
            return;
        };
        let theme = pen.theme;
        let ink = |a: f32| theme.on_surface.alpha(a * fade);
        let (x0, x1) = (p0.x + self.g(SIDE), p0.x + self.g(WIDTH - SIDE));
        let top = p0.y + self.g(PAD);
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
        // A round button, back out of the submenu.
        scene.push(Circle {
            center: c,
            r: side / 2.0,
            color: ink(0.08),
        });
        pen.icon(scene, Symbol::ChevronLeft, c, side * 0.7, ink(0.75));
        let title = sub.label.clone();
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
}

/// `from` in `color`, its own alpha kept, for icons in one colour; kept by
/// the pixmap and the colour.
fn tinted(from: &Arc<Pixmap>, color: Rgba) -> Arc<Pixmap> {
    type Kept = HashMap<(usize, [u8; 4]), Arc<Pixmap>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let key = (
        Arc::as_ptr(from) as usize,
        [color.r, color.g, color.b, color.a],
    );
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(p) = kept.get(&key) {
        return p.clone();
    }
    if kept.len() > 64 {
        kept.clear();
    }
    let rgba = (from.rgba().as_chunks::<4>().0.iter())
        .flat_map(|p| {
            let a = (u16::from(p[3]) * u16::from(color.a) / 255) as u8;
            [color.r, color.g, color.b, a]
        })
        .collect();
    let p = Pixmap::new(from.size(), rgba);
    kept.insert(key, p.clone());
    p
}

/// An app's own ARGB pixels, scaled to `px` square, each pixel the average
/// of those it covers, as straight RGBA; kept by what they hold and the
/// size, so that a frame draws a pixmap the GPU already has.
fn scaled(size: (usize, usize), argb: &[u8], hash: u64, px: usize) -> Arc<Pixmap> {
    type Kept = HashMap<(u64, usize), Arc<Pixmap>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(p) = kept.get(&(hash, px)) {
        return p.clone();
    }
    if kept.len() > 64 {
        kept.clear();
    }
    let (w, h) = size;
    let n = px.max(1);
    let long = w.max(h) as f32;
    let step = long / n as f32;
    let (ox, oy) = ((long - w as f32) / 2.0, (long - h as f32) / 2.0);
    let samples = step.ceil().max(1.0) as usize;
    let mut rgba = vec![0u8; n * n * 4];
    for ty in 0..n {
        for tx in 0..n {
            let mut sum = [0.0f32; 4];
            let (x0, y0) = (tx as f32 * step - ox, ty as f32 * step - oy);
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = (x0 + (sx as f32 + 0.5) * step / samples as f32).floor();
                    let y = (y0 + (sy as f32 + 0.5) * step / samples as f32).floor();
                    if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
                        continue;
                    }
                    let i = (y as usize * w + x as usize) * 4;
                    // In network order, alpha first; premultiplied here so
                    // that clear pixels lend the average no colour.
                    let a = argb[i] as f32 / 255.0;
                    sum[0] += argb[i + 1] as f32 * a;
                    sum[1] += argb[i + 2] as f32 * a;
                    sum[2] += argb[i + 3] as f32 * a;
                    sum[3] += a;
                }
            }
            let o = (ty * n + tx) * 4;
            if sum[3] > 0.0 {
                rgba[o] = (sum[0] / sum[3]).round() as u8;
                rgba[o + 1] = (sum[1] / sum[3]).round() as u8;
                rgba[o + 2] = (sum[2] / sum[3]).round() as u8;
            }
            rgba[o + 3] = (sum[3] / (samples * samples) as f32 * 255.0).round() as u8;
        }
    }
    let p = Pixmap::new((n, n), rgba);
    kept.insert((hash, px), p.clone());
    p
}

impl Widget for Tray {
    fn name(&self) -> &'static str {
        NAME
    }

    /// As many icons as apps show, which slides the widgets beside it along
    /// as they come and go; none takes no room.
    fn length(&self) -> f32 {
        let n = self.shown().len() as f32;
        if n == 0.0 {
            return if self.stand_in {
                (self.icon + 2.0 * ROOM) * self.k
            } else {
                0.0
            };
        }
        (n * (self.icon + self.gap) - self.gap + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let items = self.shown();
        let side = self.icon * self.k;
        if items.is_empty() && self.stand_in {
            self.draw_stand_in(scene, center, side, pen);
        }
        for (i, item) in items.iter().enumerate() {
            let d = self.along(i, items.len());
            let c = match self.orientation {
                Orientation::Horizontal => Point::new(center.x + d, center.y),
                Orientation::Vertical => Point::new(center.x, center.y + d),
            };
            self.draw_look(scene, pen, &item.look, &item.title, c, side, 1.0);
            // An app that asks for attention, as a chat with a new message.
            if item.status == "NeedsAttention" {
                scene.push(Circle {
                    center: Point::new(c.x + side * 0.42, c.y - side * 0.42),
                    r: side * 0.14,
                    color: pen.theme.primary,
                });
            }
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        let titles: Vec<String> = self.shown().into_iter().map(|i| i.title).collect();
        if titles.is_empty() {
            "empty".into()
        } else {
            titles.join(", ")
        }
    }

    /// A click activates the icon under it, or opens its menu where the
    /// settings or the app ask for that; a right-click opens its menu, a
    /// middle click does its second action; on the icon whose menu shows,
    /// either closes it.
    fn press_bar(&self, along: f32, button: Button) -> BarPress {
        let items = self.shown();
        let Some(i) = self.icon_at(along, &items) else {
            return BarPress::Done;
        };
        let item = items[i].clone();
        let showing = self
            .open
            .borrow()
            .as_ref()
            .is_some_and(|o| o.key == item.key);
        let another = self.open.borrow().is_some() && !showing;
        let menu_click = self.click_menu || item.is_menu;
        let wants_menu = button == Button::Right || (button == Button::Left && menu_click);
        match button {
            _ if showing => {
                self.open.replace(None);
                BarPress::Close
            }
            Button::Middle => {
                sni::secondary(&item.key);
                BarPress::Done
            }
            _ if wants_menu && item.menu => {
                let menu = Open::of(item.key, self.along(i, items.len()), self.spacing);
                let slot = if another { &self.next } else { &self.open };
                slot.replace(Some(menu));
                BarPress::Panel
            }
            // Where the app has a window, to the workspace it is on rather
            // than asking the app: an Electron app's Activate hides a
            // window that shows.
            Button::Left => {
                match window_of(&item) {
                    Some(c) => crate::hyprland::show_window(&c),
                    None => sni::activate(&item.key),
                }
                BarPress::Done
            }
            _ => BarPress::Done,
        }
    }

    /// The menu's, or, while another waits to take its place, that one's.
    fn panel_size(&self) -> (f32, f32) {
        self.catch_up();
        let next = self.next.borrow();
        let open = self.open.borrow();
        let h = (next.as_ref().or(open.as_ref())).map_or(ROW, Open::height);
        (self.g(WIDTH), self.g(h))
    }

    fn panel_offset(&self) -> f32 {
        let next = self.next.borrow();
        let open = self.open.borrow();
        (next.as_ref().or(open.as_ref())).map_or(0.0, |o| o.along)
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.catch_up();
        let open = self.open.borrow();
        let Some(open) = open.as_ref() else {
            return;
        };
        let theme = pen.theme;
        let ink = |a: f32| theme.on_surface.alpha(a * fade);
        let lit = pointer.and_then(|at| self.row_at(open, at, p0));
        let in_sub = !open.path.is_empty();
        self.draw_head(scene, pen, open, p0, in_sub && lit == Some(Row::Head), fade);
        let (x0, x1) = (p0.x + self.g(SIDE), p0.x + self.g(WIDTH - SIDE));
        let size = self.g(11.5);
        let lift = pen.capitals(0.0, size);
        let shown = open.shown();
        // A column before the labels for the icons and checks, where any
        // entry has one.
        let marks = shown
            .iter()
            .any(|e| (e.checked.is_some() && e.radio) || !e.icon.is_empty());
        let text_x = x0 + self.g(if marks { 38.0 } else { 14.0 });
        for (row, top, h) in open.rows() {
            let Row::Entry(i) = row else {
                continue;
            };
            let y0 = p0.y + self.g(top);
            let middle = y0 + self.g(h) / 2.0;
            let Some(e) = shown.get(i) else {
                let at = Point::new(x0 + self.g(14.0), middle - lift);
                let text = if open.key.is_empty() {
                    "No app has an icon here now"
                } else if open.read.is_none() {
                    "Asking the app…"
                } else {
                    "Nothing to choose"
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

    /// A click on an entry chooses it and closes the menu; on a submenu,
    /// opens it in the menu's place, and on the heading of one, the menu
    /// above.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        self.catch_up();
        let mut open = self.open.borrow_mut();
        let Some(o) = open.as_mut() else {
            return Pressed::Nothing;
        };
        match self.row_at(o, at, p0) {
            Some(Row::Head) if !o.path.is_empty() => {
                o.path.pop();
                Pressed::Redraw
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

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        let open = self.open.borrow();
        let Some(o) = open.as_ref() else {
            return false;
        };
        match self.row_at(o, at, p0) {
            Some(Row::Head) => !o.path.is_empty(),
            Some(Row::Entry(i)) => (o.shown().get(i)).is_some_and(|e| e.enabled && !e.separator),
            None => false,
        }
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        let next = self.next.take();
        self.open.replace(next);
    }

    /// Its thread nudges the shell as the icons change.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}
