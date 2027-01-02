//! The system tray: on the bar, the icons apps leave there, which a click
//! activates, as the app's window showing, and a right-click opens the menu
//! of, as a panel hanging under the icon that stays where it opens. The
//! apps the settings put under the chevron at its start wait there, and a
//! click on the chevron opens them in a panel of their own. An icon dragged
//! along the bar moves there, and dragged onto the chevron or off it, or
//! between the bar and the panel, hides or shows its app.

mod arrange;
mod drag;
mod grid;
mod logos;
mod menu;
mod sni;
mod view;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::Button;
use jiff::Zoned;
use renderer::{Bitmap, Pixmap, Point, Rgba, Scene};

use super::icon_badge::{self, Inside, Kind};
use super::{BarPress, Fit, Held, Pen, Pressed, Widget, grown};
use crate::config::{self, Overflow, TrayLook};
use crate::icons::symbols::{Symbol, Symbols};
use crate::icons::{self, Icon};
use crate::panel::Orientation;
use crate::sync::lock;
use arrange::{Arranged, Rules};
use menu::{Open, Room, Row};
use sni::{Item, Look};
pub(crate) use sni::{changed, follow};
use view::{Drag, Showing, Taken, View, Where, view};

pub const NAME: &str = "tray";

#[derive(Clone, Debug, PartialEq)]
pub struct Tray {
    size: f32,
    k: f32,
    orientation: Orientation,
    /// An icon's size, the room between two and the room at either end,
    /// at the shipped size.
    icon: f32,
    gap: f32,
    padding: f32,
    menu: Room,
    overflow: config::TrayOverflow,
    /// Whether a click opens the menu rather than activating the app.
    click_menu: bool,
    app_icons: TrayLook,
    rules: Rules,
}

/// What shows where: each place an app, or the room a dragged icon would
/// land in.
struct Shown<'a> {
    bar: Vec<Option<&'a Item>>,
    hidden: Vec<Option<&'a Item>>,
    /// Once an icon is dragged far enough, the chevron shows whether or not
    /// an app waits under it, for the icon to be dropped on it.
    chevron: bool,
}

/// What is along the bar, each at its middle, from the tray's start, at
/// the shipped size.
struct Places {
    chevron: Option<f32>,
    /// The apps under the chevron out on the bar, each with how far it has
    /// come out from under the chevron, from 0 to 1.
    hidden: Vec<(f32, f32)>,
    bar: Vec<f32>,
    length: f32,
}

/// What a point along the bar is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    Chevron,
    Hidden(usize),
    Bar(usize),
}

/// How long the apps under the chevron take to slide out onto the bar, or
/// back, in seconds.
const SLIDE: f32 = 0.22;

/// How much fainter the chevron is than the icons while what it hides
/// doesn't show, so that it reads as a way to them rather than as an app.
const DIM: f32 = 0.6;

/// How far a press on an icon may move, in logical pixels, and still be a
/// click when it is let go.
const DRAG: f32 = 4.0;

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

impl Tray {
    /// Its icons in the bar's icons' box, so that the apps' logos are as
    /// large as the icons beside them, but for its look's scale, which
    /// `fit` brings.
    pub fn new(settings: &config::TraySettings, symbols: &Symbols, size: f32, fit: Fit) -> Self {
        let icon = symbols.side;
        Self {
            size,
            k: fit.scale(icon),
            orientation: fit.orientation,
            icon,
            gap: settings.gap,
            padding: settings.padding,
            menu: Room {
                width: settings.menu_width,
                padding: settings.menu_padding,
                spacing: settings.spacing,
            },
            overflow: settings.overflow.clone(),
            click_menu: settings.click == "menu",
            app_icons: settings.app_icons,
            rules: Rules::new(settings),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.icon * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    fn arranged(&self) -> Arranged {
        arrange::arrange(sni::items(), &self.rules)
    }

    /// What shows where, as `view` has it: an icon dragged leaves its place
    /// and opens a room where it would land.
    fn shown<'a>(&self, a: &'a Arranged, view: &View) -> Shown<'a> {
        let mut bar: Vec<_> = a.bar.iter().map(Some).collect();
        let mut hidden: Vec<_> = a.hidden.iter().map(Some).collect();
        let drag = view.drag.as_ref().filter(|d| d.moved);
        if let Some(d) = drag {
            let other = |i: &Option<&Item>| i.is_none_or(|i| i.key != d.key);
            bar.retain(other);
            hidden.retain(other);
            match d.to {
                Where::Bar(i) => bar.insert(i.min(bar.len()), None),
                Where::Hidden(i) => hidden.insert(i.min(hidden.len()), None),
                Where::Away => {}
            }
        }
        Shown {
            chevron: !a.hidden.is_empty() || drag.is_some_and(|d| d.far),
            bar,
            hidden,
        }
    }

    /// Where the chevron and the icons on the bar are: the chevron at the
    /// start, with its gap before the first icon after it. With the apps
    /// under it opening on the bar, they come out from under it as `view`
    /// has them slide, the room they take growing as they do, and the icons
    /// after them sliding along with them.
    fn places(&self, a: &Shown, view: &View) -> Places {
        let mut x = self.padding;
        let chevron = a.chevron.then(|| {
            x += self.icon;
            x - self.icon / 2.0
        });
        let gap = self.overflow.chevron_gap;
        let after = if a.bar.is_empty() { 0.0 } else { gap };
        let slid = match self.overflow.opens {
            Overflow::Bar if chevron.is_some() => view.slid(),
            _ => 0.0,
        };
        let mut hidden = Vec::new();
        if slid > 0.0 && !a.hidden.is_empty() {
            let n = a.hidden.len() as f32;
            let before = if a.bar.is_empty() { 0.0 } else { self.gap };
            let out = gap + n * self.icon + (n - 1.0) * self.gap + before;
            let room = after + (out - after) * slid;
            // Out of the room they would take, as far back as it falls short.
            let back = out - room;
            let start = x;
            hidden = (0..a.hidden.len())
                .map(|j| {
                    let c =
                        start + gap + j as f32 * (self.icon + self.gap) + self.icon / 2.0 - back;
                    let shown = ((c - start) / (self.icon / 2.0 + gap)).clamp(0.0, 1.0);
                    (c, shown)
                })
                .collect();
            x += room;
        } else {
            x += if chevron.is_some() { after } else { 0.0 };
        }
        let bar = (0..a.bar.len())
            .map(|i| {
                if i > 0 {
                    x += self.gap;
                }
                x += self.icon;
                x - self.icon / 2.0
            })
            .collect();
        let shows = chevron.is_some() || !a.bar.is_empty();
        let length = if shows { x + self.padding } else { 0.0 };
        Places {
            chevron,
            hidden,
            bar,
            length,
        }
    }

    /// `x` from the tray's start, along the bar from its middle.
    fn along(&self, x: f32, places: &Places) -> f32 {
        (x - places.length / 2.0) * self.k
    }

    /// What is at `along` from the widget's middle: the nearest of the
    /// chevron and the icons, as far as half the room to its neighbours.
    /// An app under the chevron counts once it is half out.
    fn slot_at(&self, along: f32, places: &Places) -> Option<Slot> {
        let chevron = (places.chevron.iter())
            .map(|&x| (Slot::Chevron, x, self.overflow.chevron_gap.max(self.gap)));
        let hidden = (places.hidden.iter().enumerate())
            .filter(|(_, (_, shown))| *shown >= 0.5)
            .map(|(i, &(x, _))| (Slot::Hidden(i), x, self.gap));
        let bar = (places.bar.iter().enumerate()).map(|(i, &x)| (Slot::Bar(i), x, self.gap));
        (chevron.chain(hidden).chain(bar))
            .map(|(slot, x, room)| {
                let off = (along - self.along(x, places)).abs();
                (slot, off, (self.icon + room) * self.k / 2.0)
            })
            .filter(|&(_, off, reach)| off <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(slot, ..)| slot)
    }

    /// The point `along` from `center` along the bar.
    fn on_bar(&self, center: Point, along: f32) -> Point {
        match self.orientation {
            Orientation::Horizontal => Point::new(center.x + along, center.y),
            Orientation::Vertical => Point::new(center.x, center.y + along),
        }
    }

    /// The chevron points where what it hides opens: down out of a bar
    /// along the top, and out to the side of one down a side, or along the
    /// bar, where the tray grows as they slide out. No set draws a chevron
    /// up, for a bar along the bottom, so it never turns round, and lights
    /// up instead while what it hides shows.
    fn chevron(&self) -> Symbol {
        match (self.overflow.opens, self.orientation) {
            (Overflow::Panel, Orientation::Horizontal) => Symbol::ChevronDown,
            (Overflow::Panel, Orientation::Vertical) => Symbol::ChevronRight,
            (Overflow::Bar, Orientation::Horizontal) => Symbol::ChevronLeft,
            (Overflow::Bar, Orientation::Vertical) => Symbol::ChevronDown,
        }
    }

    /// Whether what the chevron hides shows: in its panel, or out on the
    /// bar; or whether an icon dragged would land under it.
    fn chevron_lit(&self, view: &View) -> bool {
        let shows = match self.overflow.opens {
            Overflow::Panel => view.hangs_from_chevron(),
            Overflow::Bar => view.out(),
        };
        let dropped =
            (view.drag.as_ref()).is_some_and(|d| d.moved && matches!(d.to, Where::Hidden(_)));
        shows || dropped
    }

    /// An item's icon, `side` long, its middle at `c`, as `tray.app_icons`
    /// has it: its logo, or its first letter on a tile; or its own
    /// icon, by its name from the theme or from its own pixels, in one
    /// colour where the look asks, or its letter on a tile where it has
    /// none that can be shown.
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
        let rest = pen.icons.rest(theme).faded(fade);
        let pixmap = match (self.app_icons, look) {
            (TrayLook::Logos, _) => {
                if let Some(logo) = logos::logo(title) {
                    pen.icon(scene, Symbol::Logo(logo), c, side, rest);
                    return;
                }
                None
            }
            (_, Look::Named(name)) => match icons::icon(name, (side * pen.scale).round() as u32) {
                Icon::Ready(p) => Some(p),
                _ => None,
            },
            (_, Look::Pixels(p)) => Some(p.scaled((side * pen.scale).round() as usize)),
            (_, Look::Nothing) => None,
        };
        if let Some(p) = pixmap {
            let p = if self.app_icons == TrayLook::Mono {
                tinted(&p, theme.on_surface.alpha(0.9))
            } else {
                p
            };
            let p0 = Point::new(c.x - side / 2.0, c.y - side / 2.0);
            scene.push(Bitmap::new(p, p0, pen.scale, fade));
            return;
        }
        // Written on the tile in the icon's colour, or cut out of it in the
        // bar's where the style, or the set's drawing, fills the tile.
        pen.icon(scene, Symbol::Tile, c, side, rest);
        let letter: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
        let ink = if pen.icons.fills(Symbol::Tile) {
            theme.surface.faded(fade)
        } else {
            rest
        };
        let size = side * LETTER;
        let at = Point::new(c.x, c.y - pen.capitals(0.0, size));
        pen.text(scene, &letter, at, size, ink);
    }

    /// `item`'s icon with its badges: the state of its sync, where its
    /// logo is drawn and its icon tells one, and the dot where it asks for
    /// attention, after it, so that the state stays whole in the corner.
    fn draw_item(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        item: &Item,
        c: Point,
        side: f32,
        fade: f32,
    ) {
        self.draw_look(scene, pen, &item.look, &item.title, c, side, fade);
        let state = match self.app_icons {
            TrayLook::Logos => {
                logos::logo(&item.title).and_then(|logo| logos::sync(logo, &item.look))
            }
            TrayLook::Own | TrayLook::Mono => None,
        };
        let state = state.map(|state| {
            let (kind, inside) = state.badge();
            (inside, icon_badge::color(pen, kind))
        });
        let dot = (item.status == "NeedsAttention").then(|| attention(pen));
        let badges = state.into_iter().chain(dot).collect();
        let from = scene.shapes.len();
        icon_badge::stack(scene, pen, c, side, self.orientation, badges);
        scene.fade(from, fade);
    }

    /// What `showing` takes on the panel, at the size it is drawn.
    fn size_of(&self, showing: Option<&Showing>, a: &Shown) -> (f32, f32) {
        match showing {
            Some(Showing::Grid) => self.grid_size(a.hidden.len()),
            Some(Showing::Menu(o)) => {
                let (w, h) = o.size();
                (self.g(w), self.g(h))
            }
            None => (self.g(self.menu.width), 0.0),
        }
    }
}

/// An app's letter on its tile, to the em, as a share of the icon's box:
/// its capitals stand about as high as a logo's details.
const LETTER: f32 = 11.0 / 24.0;

/// The dot on the corner of the icon of an app that asks for attention,
/// as a chat with a new message does: in the colour of the bell's unseen
/// notifications, which say the same.
fn attention(pen: &Pen) -> (Inside, Rgba) {
    (Inside::Nothing, icon_badge::color(pen, Kind::Unseen))
}

/// Shows `item`'s app: where it has a window, the workspace it is on
/// rather than asking the app, since an Electron app's Activate hides a
/// window that shows.
fn activate(item: &Item) {
    match window_of(item) {
        Some(c) => crate::hyprland::show_window(&c),
        None => sni::activate(&item.key),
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

impl Widget for Tray {
    fn name(&self) -> &'static str {
        NAME
    }

    /// As many icons as apps show, and the chevron where any wait under it,
    /// which slides the widgets beside it along as they come and go; none
    /// takes no room.
    fn length(&self) -> f32 {
        let a = self.arranged();
        let view = view();
        self.places(&self.shown(&a, &view), &view).length * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let a = self.arranged();
        let view = view();
        let shown = self.shown(&a, &view);
        let places = self.places(&shown, &view);
        let side = self.icon * self.k;
        if let Some(x) = places.chevron {
            let c = self.on_bar(center, self.along(x, &places));
            let rest = pen.icons.rest(pen.theme);
            let lit = self.chevron_lit(&view);
            let ink = if lit { rest } else { rest.faded(DIM) };
            pen.icon(scene, self.chevron(), c, side, ink);
            // An app under it that asks for attention, while it can't show
            // its own badge.
            let out = self.overflow.opens == Overflow::Bar && view.out();
            if !out && a.hidden.iter().any(|i| i.status == "NeedsAttention") {
                let badges = vec![attention(pen)];
                icon_badge::stack(scene, pen, c, side, self.orientation, badges);
            }
        }
        // On the bar, the icon dragged follows the pointer, as far as the
        // tray's ends.
        let dragged = (view.drag.as_ref())
            .filter(|d| d.moved && d.to != Where::Away)
            .and_then(|d| match d.at {
                Held::Bar(along) => Some((drag::item(&a, &d.key)?, along)),
                _ => None,
            });
        drop(view);
        for (item, &(x, out)) in shown.hidden.iter().zip(&places.hidden) {
            if let Some(item) = item {
                let c = self.on_bar(center, self.along(x, &places));
                self.draw_item(scene, pen, item, c, side, out);
            }
        }
        for (item, &x) in shown.bar.iter().zip(&places.bar) {
            if let Some(item) = item {
                let c = self.on_bar(center, self.along(x, &places));
                self.draw_item(scene, pen, item, c, side, 1.0);
            }
        }
        if let Some((item, along)) = dragged {
            let half = (places.length / 2.0 - self.padding - self.icon / 2.0).max(0.0) * self.k;
            let c = self.on_bar(center, along.clamp(-half, half));
            self.draw_item(scene, pen, item, c, side, 1.0);
        }
    }

    /// Every app that shows, those on the bar first, then those under the
    /// chevron, by the titles the logos are matched by.
    fn show(&self, _now: &Zoned) -> String {
        let a = self.arranged();
        let titles: Vec<String> = (a.bar.into_iter().chain(a.hidden))
            .map(|i| i.title)
            .collect();
        if titles.is_empty() {
            "empty".into()
        } else {
            titles.join(", ")
        }
    }

    /// A click activates the icon under it, once let go where it was
    /// pressed, since it may be dragged, or opens its menu where the
    /// settings or the app ask for that; a right-click opens its menu, a
    /// middle click does its second action; on the icon whose menu shows,
    /// either closes it. A click on the chevron opens the panel of the apps
    /// under it, or slides them out onto the bar, and back again.
    fn press_bar(&self, along: f32, button: Button) -> BarPress {
        let a = self.arranged();
        let mut view = view();
        let shown = self.shown(&a, &view);
        let places = self.places(&shown, &view);
        let (item, x) = match self.slot_at(along, &places) {
            None => return BarPress::Done,
            Some(Slot::Chevron) if button == Button::Middle => return BarPress::Done,
            Some(Slot::Chevron) if self.overflow.opens == Overflow::Bar => {
                view.turn();
                return BarPress::Redraw;
            }
            Some(Slot::Chevron) if view.hangs_from_chevron() => {
                view.showing = None;
                return BarPress::Close;
            }
            Some(Slot::Chevron) => {
                view.ask(Showing::Grid);
                return BarPress::Panel;
            }
            Some(Slot::Hidden(i)) => (shown.hidden[i], places.hidden[i].0),
            Some(Slot::Bar(i)) => (shown.bar[i], places.bar[i]),
        };
        let Some(item) = item else {
            return BarPress::Done;
        };
        let showing =
            matches!(&view.showing, Some(Showing::Menu(o)) if o.key == item.key && !o.in_grid);
        let menu_click = self.click_menu || item.is_menu;
        let wants_menu = button == Button::Right || (button == Button::Left && menu_click);
        match button {
            _ if showing => {
                view.showing = None;
                BarPress::Close
            }
            Button::Middle => {
                sni::secondary(&item.key);
                BarPress::Done
            }
            _ if wants_menu => {
                let along = self.along(x, &places);
                view.ask(Showing::Menu(Open::of(item, along, self.menu, false)));
                BarPress::Panel
            }
            Button::Left => {
                view.drag = Some(Drag::new(item.key.clone(), Taken::Bar(along)));
                BarPress::Hold
            }
            _ => BarPress::Done,
        }
    }

    /// What shows, or, while another waits to take its place, that.
    fn panel_size(&self) -> (f32, f32) {
        let a = self.arranged();
        let mut view = view();
        view.catch_up();
        self.size_of(view.shown(), &self.shown(&a, &view))
    }

    /// From the chevron, for what hangs from it; from an app's icon, for
    /// the menu opened from it.
    fn panel_offset(&self) -> f32 {
        let a = self.arranged();
        let view = view();
        let places = self.places(&self.shown(&a, &view), &view);
        match view.shown() {
            Some(Showing::Grid) => (places.chevron).map_or(0.0, |x| self.along(x, &places)),
            Some(Showing::Menu(o)) => o.along,
            None => 0.0,
        }
    }

    /// The panel of the apps under the chevron, and a menu opened in it,
    /// which takes its place; a menu from an icon on the bar belongs to
    /// that icon, as a context menu does.
    fn panel_by_setting(&self) -> bool {
        view().will_hang_from_chevron()
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let mut view = view();
        view.catch_up();
        match view.showing.clone() {
            Some(Showing::Grid) => {
                let a = self.arranged();
                let shown = self.shown(&a, &view);
                // In the panel, the icon dragged follows the pointer.
                let dragged = (view.drag.as_ref())
                    .filter(|d| d.moved)
                    .and_then(|d| match d.at {
                        Held::Panel(at, _) => Some((drag::item(&a, &d.key)?, at)),
                        _ => None,
                    });
                drop(view);
                self.draw_grid(scene, &shown.hidden, p0, fade, pointer, pen);
                if let Some((item, at)) = dragged {
                    self.draw_item(scene, pen, item, at, self.icon, fade);
                }
            }
            Some(Showing::Menu(open)) => {
                drop(view);
                self.draw_menu(scene, &open, p0, fade, pointer, pen);
            }
            None => {}
        }
    }

    /// In the panel of the apps under the chevron, a click activates one,
    /// held as on the bar, and a right-click opens its menu in the panel's
    /// place, whose heading leads back. In a menu, a click chooses.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: Button) -> Pressed {
        let mut view = view();
        view.catch_up();
        let a = self.arranged();
        match view.showing {
            Some(Showing::Grid) => {
                let Some(i) = self.cell_at(at, p0, a.hidden.len()) else {
                    return Pressed::Nothing;
                };
                let item = &a.hidden[i];
                let wants_menu = button == Button::Right || self.click_menu || item.is_menu;
                if wants_menu {
                    let places = self.places(&self.shown(&a, &view), &view);
                    let along = (places.chevron).map_or(0.0, |x| self.along(x, &places));
                    let open = Open::of(item, along, self.menu, true);
                    view.showing = Some(Showing::Menu(open));
                    return Pressed::Redraw;
                }
                view.drag = Some(Drag::new(item.key.clone(), Taken::Grid(at)));
                Pressed::Hold
            }
            Some(Showing::Menu(ref mut o)) if button == Button::Left => {
                let back = o.in_grid && o.path.is_empty();
                if back && self.row_at(o, at, p0) == Some(Row::Head) {
                    view.showing = Some(Showing::Grid);
                    return Pressed::Redraw;
                }
                self.press_menu(o, at, p0)
            }
            _ => Pressed::Nothing,
        }
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        match &view().showing {
            Some(Showing::Grid) => {
                let n = self.arranged().hidden.len();
                self.cell_at(at, p0, n).is_some()
            }
            Some(Showing::Menu(o)) => self.menu_pressable(o, at, p0),
            None => false,
        }
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        view().closed();
    }

    /// Its thread nudges the shell as the icons change.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    fn held(&self, held: Held) -> bool {
        self.hold_moved(held)
    }

    fn let_go(&self, held: Held) -> Pressed {
        self.drop_at(held)
    }

    /// While the apps under the chevron slide out onto the bar, or back.
    fn moving(&self) -> bool {
        self.overflow.opens == Overflow::Bar && view().slide.is_some_and(|s| s.moving())
    }
}

/// Has the widget show an app for each of `titles` on this thread, as if
/// its thread had read them, for the tests, whose thread never starts.
/// Nextcloud names the icon its client names when all is synced, so that
/// the widget's picture shows the badge of a sync.
#[cfg(test)]
pub(crate) fn stand_in(titles: &[&str]) {
    let item = |title: &&str| Item {
        key: format!("org.example.{title}/StatusNotifierItem"),
        title: (*title).into(),
        status: "Active".into(),
        look: match logos::logo(title) {
            Some(crate::icons::logos::Logo::Nextcloud) => Look::Named("state-ok".into()),
            _ => Look::Nothing,
        },
        menu: true,
        is_menu: false,
        tooltip: String::new(),
    };
    sni::pretend(titles.iter().map(item).collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BadgeCorner, Config};
    use crate::icons::badge;
    use crate::icons::logos::Logo;
    use crate::icons::symbols::{Drawn, drawn};
    use crate::panel::Orientation;
    use crate::testing::with_pen;

    fn item(title: &str, status: &str, look: Look) -> Item {
        Item {
            key: format!("org.example.{title}/StatusNotifierItem"),
            title: title.into(),
            status: status.into(),
            look,
            menu: true,
            is_menu: false,
            tooltip: String::new(),
        }
    }

    /// The shipped tray on a bar along the top, its icons as `looks` has
    /// them.
    fn tray(looks: TrayLook) -> Tray {
        let mut config = Config::default();
        config.tray.app_icons = looks;
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let symbols = Symbols::from_config(&config);
        Tray::new(&config.tray, &symbols, config.font.size, fit)
    }

    /// Nextcloud with `status`, naming the icon `name`, as a tray whose
    /// icons are as `looks` has them draws it at `fade`: its shapes, the
    /// icons among them, and the badges' glyphs.
    fn nextcloud(
        looks: TrayLook,
        status: &str,
        name: &str,
        fade: f32,
    ) -> (Scene, Vec<Drawn>, Vec<badge::Drawn>) {
        let item = item("Nextcloud", status, Look::Named(name.into()));
        let tray = tray(looks);
        let ((scene, icons), glyphs) = badge::drawn(|| {
            drawn(|| {
                with_pen(|pen| {
                    let mut scene = Scene::new();
                    let c = Point::new(100.0, 20.0);
                    tray.draw_item(&mut scene, pen, &item, c, tray.icon, fade);
                    scene
                })
            })
        });
        (scene, icons, glyphs)
    }

    /// The middle of the one shape in `color`.
    fn middle_in(scene: &Scene, color: Rgba) -> Point {
        let mut found = scene.shapes.iter().filter(|s| s.color() == color);
        let [a, b] = found.next().expect("a badge in its colour").bounds();
        assert!(found.next().is_none(), "one badge in its colour");
        Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
    }

    fn color_of(kind: Kind) -> Rgba {
        with_pen(|pen| icon_badge::color(pen, kind))
    }

    #[test]
    fn nextcloud_syncing_wears_the_arrows_in_the_syncing_colour() {
        let (scene, icons, glyphs) = nextcloud(TrayLook::Logos, "Active", "state-sync", 1.0);
        let logo = Symbol::Logo(Logo::Nextcloud);
        assert!(icons.iter().any(|i| i.symbol == logo), "on its logo");
        let [arrows] = glyphs[..] else {
            panic!("one badge: {glyphs:?}");
        };
        assert_eq!(Some(arrows.glyph), badge::glyph(Symbol::Refresh));
        let disc = middle_in(&scene, color_of(Kind::Syncing));
        let off = (disc.x - arrows.center.x).abs() + (disc.y - arrows.center.y).abs();
        assert!(off < 1e-3, "{disc:?} round {:?}", arrows.center);
    }

    /// The state on the corner, over the dot, which peeks out from under it
    /// away from the icon.
    #[test]
    fn nextcloud_that_asks_for_attention_wears_its_state_and_the_dot_beside_it() {
        let (scene, icons, glyphs) =
            nextcloud(TrayLook::Logos, "NeedsAttention", "state-error", 1.0);
        let held: Vec<_> = glyphs.iter().map(|g| Some(g.glyph)).collect();
        assert_eq!(held, [badge::glyph(Symbol::Close)]);
        let (state, unseen) = (color_of(Kind::SyncError), color_of(Kind::Unseen));
        let logo = icons[0];
        let corner = icon_badge::corner(logo.center, logo.side, BadgeCorner::BottomRight);
        let cross = middle_in(&scene, state);
        // A glyph is seated on whole pixels, half a pixel off at the most.
        assert!((cross.x - corner.x).abs() <= 0.5 + 1e-3, "on the corner");
        assert!(middle_in(&scene, unseen).x > cross.x + 1.0, "beside it");
        let place = |color| scene.shapes.iter().position(|s| s.color() == color);
        assert!(place(unseen) < place(state), "the state over the dot");
    }

    #[test]
    fn with_the_apps_own_icons_nextcloud_wears_no_state() {
        for looks in [TrayLook::Own, TrayLook::Mono] {
            let (_, _, glyphs) = nextcloud(looks, "Active", "state-sync", 1.0);
            assert_eq!(glyphs, [], "{looks:?}");
        }
    }

    #[test]
    fn nextcloud_with_a_name_tonish_does_not_know_shows_its_plain_logo() {
        let (scene, icons, glyphs) = nextcloud(TrayLook::Logos, "Active", "nextcloud", 1.0);
        assert_eq!(glyphs, []);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Logo(Logo::Nextcloud)]);
        let badged = nextcloud(TrayLook::Logos, "Active", "state-ok", 1.0).0;
        assert!(scene.shapes.len() < badged.shapes.len(), "the logo alone");
    }

    /// As the panel under the chevron opens, and as the apps slide out from
    /// under it onto the bar, where a badge at its full opacity would lie on
    /// the chevron before its icon shows.
    #[test]
    fn the_badges_fade_with_their_icon() {
        let at = |fade| nextcloud(TrayLook::Logos, "NeedsAttention", "state-sync", fade).0;
        let opacities = |scene: &Scene| -> Vec<u8> {
            let colors = [Kind::Syncing, Kind::Unseen].map(color_of);
            (scene.shapes.iter().map(|s| s.color()))
                .filter(|c| colors.iter().any(|k| c.alpha(1.0) == *k))
                .map(|c| c.a)
                .collect()
        };
        assert_eq!(opacities(&at(1.0)), [255, 255], "the dot and the state");
        assert_eq!(opacities(&at(0.5)), [128, 128]);
        assert!(at(0.0).shapes.iter().all(|s| s.color().a == 0));
    }

    /// On its icon's corner, the one every badge takes, in the colour of
    /// the bell's unseen notifications.
    #[test]
    fn an_app_that_asks_for_attention_wears_a_dot_on_the_badges_corner() {
        sni::pretend(vec![item("Chat", "NeedsAttention", Look::Nothing)]);
        let tray = tray(TrayLook::Logos);
        let unseen = with_pen(|pen| icon_badge::color(pen, Kind::Unseen));
        for corner in [BadgeCorner::BottomRight, BadgeCorner::TopLeft] {
            let (scene, icons) = drawn(|| {
                with_pen(|pen| {
                    pen.icons.badge_corner = corner;
                    let mut scene = Scene::new();
                    tray.draw(&mut scene, Point::new(100.0, 20.0), pen);
                    scene
                })
            });
            let tile = icons.iter().find(|d| d.symbol == Symbol::Tile).unwrap();
            let dot = scene.shapes.iter().find(|s| s.color() == unseen);
            let [a, b] = dot.expect("a dot").bounds();
            let at = icon_badge::corner(tile.center, tile.side, corner);
            let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let near = (middle.x - at.x).abs() < 1e-3 && (middle.y - at.y).abs() < 1e-3;
            assert!(near, "{corner:?}: {middle:?} for {at:?}");
        }
    }
}
