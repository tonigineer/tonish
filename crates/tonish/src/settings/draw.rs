use std::time::Instant;

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::layout::*;
use super::pages::{Control, Kind, MIXED, PAGES, Slider};
use super::picker::preview;
use super::scroll::{Run, mark};
use super::*;
use crate::changes::{Changes, Value};
use crate::config::Config;
use crate::fonts::Family;
use crate::looks::{self, Ink, Look};
use crate::motion::smoothstep;
use crate::widgets::glyphs::Glyph;
use crate::widgets::{Align, Pen, sheet};

impl Settings {
    /// On the card `card`, `fade` from 0 to 1 as it opens, on a monitor
    /// `screen` large in logical pixels, with the panel's `changes`, `now`
    /// being the frame's time, which the animations run by.
    pub fn draw(
        &mut self,
        scene: &mut Scene,
        card: [Point; 2],
        fade: f32,
        config: &Config,
        screen: (f32, f32),
        changes: &Changes,
        pen: &mut Pen,
        now: Instant,
    ) {
        if fade <= 0.0 {
            return;
        }
        let [p0, _] = card;
        let (_, size) = local((0.0, 0.0), card);
        let font = &config.font;
        self.m = Metrics::new(font);
        let measured = Some((font.family.clone(), font.weight, font.size.to_bits()));
        if self.measured != measured {
            self.widths.clear();
            self.labels.clear();
            self.lines.clear();
            self.measured = measured;
        }
        self.take_parts(config);
        self.measure(size, pen);
        self.measure_widgets(config, pen.fonts);
        let moving = self.moving();
        self.advance(now, size);
        // The rows move under a pointer at rest, which sends no motion.
        if moving && let Some(at) = self.pointer {
            let (local, _) = local(at, card);
            self.hovered = self.hit(local, size, changes);
        }
        let card = &mut Card {
            scene,
            pen,
            p0,
            fade,
            m: self.m,
        };
        self.draw_header(card, size);
        self.draw_pages(card, size.1);
        let laid = self.lay(size);
        self.draw_tabs(card, size, &laid.run);
        // Where the strip stays at the top of the room, what scrolls on
        // shows only beneath it, fading in there as it does at the room's
        // top; the strip and the panel are drawn after, over the room.
        let room = self.rows_window(card, size, &laid.run);
        let strip = laid.strip.map(|i| laid.groups[i].1);
        let beneath = laid.pin.map(|pin| Window {
            rect: [
                Point::new(room.rect[0].x, card.at(0.0, pin).y),
                room.rect[1],
            ],
            fade: [0.0, ROWS_FADE, 0.0, room.fade[3]],
        });
        let shown = card.scene.set_window(Some(beneath.unwrap_or(room)));
        let (x0, _) = self.column(size);
        // What lies wholly beyond the room is left out, which on a long page
        // is most of it.
        let [v0, v1] = self.view(size);
        let seen = |y0: f32, y1: f32| y1 >= v0.y && y0 <= v1.y;
        let (_, x1) = self.column(size);
        for (i, &(name, y)) in laid.headings.iter().enumerate() {
            if !seen(y, y + self.m.heading()) {
                continue;
            }
            let open = self.unfolded(i);
            let shade = match (open, self.lit(Hit::Heading(i))) {
                (_, true) => 0.07,
                (false, false) => 0.035,
                (true, false) => 0.0,
            };
            if shade > 0.0 {
                card.fill(heading_rect(self.m, x0, x1, y), 8.0, card.ink(shade));
            }
            let middle = y + self.m.heading() / 2.0;
            let theme = card.pen.theme;
            let arrow = theme.surface.mix(theme.on_surface, 0.6).alpha(card.fade);
            if self.bar_panel_opener(i) {
                full_button(card.scene, card.at(x0 + 15.0, middle), false, arrow);
            } else {
                chevron(card.scene, card.at(x0 + 15.0, middle), open, arrow);
            }
            let at = card.at(x0 + 27.0, middle + 1.0);
            card.write(name, at, Align::Start, self.m.label() + 1.0, card.ink(0.92));
        }
        let m = self.m;
        let group = move |card: &mut Card, title: &str, g: [Point; 2]| {
            card.fill(g, 10.0, card.ink(0.035));
            let y = g[0].y + m.title() / 2.0 + 2.0;
            let at = card.at(g[0].x + m.inset(), y);
            card.write(title, at, Align::Start, m.small(), card.ink(0.45));
        };
        for &(title, g) in &laid.groups {
            if !seen(g[0].y, g[1].y) || Some(g) == strip {
                continue;
            }
            group(card, title, g);
        }
        let stage = laid.stage.filter(|[a, b]| seen(a.y, b.y));
        let focused = stage.and(self.focused()).map(|(row, _)| row.path);
        let mut carets = None;
        let (stuck, rows): (Vec<_>, Vec<_>) =
            (laid.rows.into_iter()).partition(|p| Some(p.group) == strip);
        for p in rows {
            if !seen(p.top(), p.top() + p.height) {
                continue;
            }
            self.draw_row(card, &p, focused == Some(p.row.path), changes, size);
            carets = carets.or(self.draw_control(card, &p, config, screen));
        }
        // The motions' animation runs its frames only while it is in sight.
        self.staged = stage.is_some();
        if let Some(stage) = stage {
            self.draw_stage(card, stage, (config, screen, changes), now);
        }
        card.scene.set_window(Some(room));
        if let Some(i) = laid
            .strip
            .filter(|_| strip.is_some_and(|[a, b]| seen(a.y, b.y)))
        {
            let (title, g) = laid.groups[i];
            group(card, title, g);
        }
        for p in stuck {
            if !seen(p.top(), p.top() + p.height) {
                continue;
            }
            self.draw_row(card, &p, focused == Some(p.row.path), changes, size);
            carets = carets.or(self.draw_control(card, &p, config, screen));
        }
        // A widget's panel keeps the settings live, for its figures, only
        // while it is in sight.
        let preview = laid.preview.filter(|[a, b]| seen(a.y, b.y));
        self.previewing = preview.is_some();
        if let Some(r) = preview {
            self.draw_preview(card, r, config);
        }
        card.scene.set_window(shown);
        let sheet = self.picking.is_some()
            || self.font_list.is_some()
            || self.schemes
            || self.painting.is_some();
        if let Some((a, b)) = self.rows_thumb(size).filter(|_| !sheet) {
            let [_, v1] = self.view(size);
            let lit = self.lit(Hit::Bar(Bar::Rows)) || self.bar == Some(Bar::Rows);
            let x = v1.x + 6.0;
            let alpha = if lit { 0.5 } else { 0.28 };
            card.fill(rect(x - 1.5, a, x + 1.5, b), 1.5, card.ink(alpha));
        }
        if let Some(carets) = carets {
            self.carets = carets;
        }
        self.draw_codes(card, size);
        if let Some(kind) = self.picking {
            self.draw_picker(card, size, kind, config);
        }
        if self.schemes {
            self.draw_schemes(card, size, config);
        }
        self.draw_paints(card, size, config);
        if let Some(top) = self.font_list {
            self.draw_fonts(card, size, top, config);
        }
        self.draw_drag(card, Some(config));
    }

    pub(super) fn lit(&self, hit: Hit) -> bool {
        self.hovered == Some(hit)
    }

    /// The heading every panel has, the button that closes them left to the
    /// card, and before it the one that fills the monitor, which only the
    /// settings have.
    fn draw_header(&self, card: &mut Card, size: (f32, f32)) {
        let lit = |hit: Hit| if self.lit(hit) { 0.95 } else { 0.6 };
        let k = self.m.header() / sheet::BUTTON.1;
        let [f0, f1] = full_rect(self.m, size.0);
        let across = (card.p0.x + sheet::INSET * k, card.p0.x + f0.x + 18.0 * k);
        let color = card.pen.theme.primary;
        let (p0, fade) = (card.p0, card.fade);
        let words = ("Settings", "");
        let g = |v: f32| v * k;
        sheet::heading(
            card.scene,
            card.pen,
            p0,
            g,
            across,
            Glyph::Gear,
            words,
            color,
            fade,
        );
        let middle = card.at((f0.x + f1.x) / 2.0, self.m.header());
        let color = card.ink(lit(Hit::Full));
        full_button(card.scene, middle, self.full, color);
    }

    fn draw_pages(&self, card: &mut Card, h: f32) {
        for (i, page) in PAGES.iter().enumerate() {
            let r = page_rect(self.m, i, h);
            let chosen = i == self.page;
            if chosen {
                card.fill(r, 7.0, card.ink(0.06));
                let [a, b] = r;
                let bar = rect(a.x, a.y + 7.0, a.x + 3.0, b.y - 7.0);
                card.fill(bar, 1.5, card.accent(1.0));
            }
            let middle = (r[0].y + r[1].y) / 2.0;
            let ink = card.ink(emphasis(chosen, self.lit(Hit::Page(i))));
            let at = card.at(r[0].x + 16.0, middle);
            card.write(page.name, at, Align::Start, self.m.label(), ink);
        }
    }

    /// A rule: its caption, written as a group's title is, and a line from
    /// it to the group's far side.
    fn draw_rule(&self, card: &mut Card, p: &Placed) {
        let [g0, g1] = p.group;
        let size = self.m.small();
        let y = p.top() + p.height / 2.0 + 2.0;
        let (x0, x1) = (g0.x + self.m.inset(), g1.x - self.m.inset());
        let ink = card.ink(0.45);
        card.write(p.row.label, card.at(x0, y), Align::Start, size, ink);
        let w = card.pen.width(p.row.label, size);
        let mid = card.pen.capitals(card.p0.y + y, size) - card.p0.y;
        let line = rect(x0 + w + 10.0, mid - 0.5, x1, mid + 0.5);
        let ink = card.ink(0.12);
        card.fill(line, 0.5, ink);
    }

    /// Row `p` but for its control: lit while its motion's animation shows,
    /// the dot before it while the panel set what it sets, its label, and
    /// filling the monitor, what it does.
    fn draw_row(
        &self,
        card: &mut Card,
        p: &Placed,
        focused: bool,
        changes: &Changes,
        size: (f32, f32),
    ) {
        if matches!(p.row.control, Control::Rule) {
            self.draw_rule(card, p);
            return;
        }
        if focused {
            let [g0, g1] = p.group;
            let lit = rect(
                g0.x + 4.0,
                p.top() + 1.0,
                g1.x - 4.0,
                p.top() + p.height - 1.0,
            );
            card.fill(lit, 8.0, card.ink(0.045));
        }
        if p.row.set_here(changes) {
            let [a, b] = dot_rect(p);
            let y = card.pen.capitals(card.p0.y + p.label_y, self.m.label());
            let center = Point::new(card.p0.x + (a.x + b.x) / 2.0, y);
            let hover = self.lit(Hit::Unset(p.row.path));
            if hover {
                let color = card.ink(0.1);
                card.scene.push(Circle {
                    center,
                    r: 6.5,
                    color,
                });
            }
            let color = card.accent(if hover { 1.0 } else { 0.8 });
            revert(card.scene, center, color);
        }
        let label = card.at(p.group[0].x + self.m.lead(), p.label_y);
        card.write(
            p.row.label,
            label,
            Align::Start,
            self.m.label(),
            card.ink(0.85),
        );
        if p.lines > 0 {
            // Where the control starts, which the path beside the label
            // stops short of.
            let control = match p.row.control {
                // Its chips start where the label would.
                Control::Widgets(_) => p.group[0].x + self.m.lead(),
                Control::Strip => p.group[1].x,
                _ => (targets(p).iter())
                    .map(|(_, [a, _])| a.x)
                    .fold(p.track.0, f32::min),
            };
            draw_about(card, p, label, self.words(size), card.p0.x + control);
        }
    }

    /// Row `p`'s control, in the looks `config` gives the controls, on a
    /// monitor `screen` large. Returns where the caret goes in a text field
    /// while it is typed into, as [`Settings::draw_field`] does.
    fn draw_control(
        &self,
        card: &mut Card,
        p: &Placed,
        config: &Config,
        screen: (f32, f32),
    ) -> Option<Vec<f32>> {
        let value = (p.row.get)(config);
        let path = p.row.path;
        match p.row.control {
            Control::Slider(s) => {
                let s = s.on(screen, config.bar.orientation);
                self.draw_slider(card, p, s, &value, config);
            }
            Control::Widgets(part) => self.draw_widgets(card, p, part),
            Control::Strip => self.draw_strip(card, p, config),
            Control::Toggle => {
                let [a, _] = toggle_rect(p);
                let (at, c) = (card.at(a.x, a.y), card.looks());
                let (on, hover) = (value == Value::Bool(true), self.lit(Hit::Toggle(path)));
                looks::toggle(
                    card.scene,
                    card.pen,
                    config.controls.toggle,
                    at,
                    on,
                    hover,
                    c,
                );
            }
            Control::Choice(_) | Control::Presets(_) => {
                let (words, values): (Vec<&str>, Vec<&str>) =
                    p.row.control.options().into_iter().unzip();
                let n = words.len();
                let [a, _] = segment_rect(p, 0, n);
                let chosen = values
                    .iter()
                    .position(|v| value == Value::Text((*v).into()));
                let hover = (0..n).find(|&i| self.lit(Hit::Segment(path, i)));
                let width = n as f32 * SEGMENT;
                let (at, c) = (card.at(a.x, a.y), card.looks());
                let look = config.controls.choice;
                looks::choice(
                    card.scene, card.pen, look, at, width, &words, chosen, hover, c,
                );
            }
            Control::Picker(kind) => self.draw_picker_button(card, p, kind, config),
            Control::Font => self.draw_font_button(card, p, config),
            Control::Scheme => self.draw_scheme_button(card, p, config),
            Control::Board(b) => self.draw_board(card, p, b, config),
            Control::Rule => {}
            Control::Colors(colors) => self.draw_colors(card, p, colors, &value),
            Control::Paint(role) => self.draw_paint(card, p, role, &value),
            Control::Text(check) => {
                let lit = self.lit(Hit::Field(path));
                return self.draw_field(card, p, (&value, check), lit);
            }
        }
        None
    }

    fn draw_slider(&self, card: &mut Card, p: &Placed, s: Slider, value: &Value, config: &Config) {
        let held = self.held(p.row.path);
        let v = held.unwrap_or(value.number());
        let (x0, x1) = p.track;
        let hover = self.lit(Hit::Slider(p.row.path));
        let (origin, c) = (card.at(x0, p.middle - looks::SLIDER / 2.0), card.looks());
        let look = config.controls.slider;
        looks::slider(
            card.scene,
            look,
            origin,
            x1 - x0,
            s.share(v),
            hover,
            held.is_some(),
            c,
        );
        let end = card.at(p.group[1].x - self.m.inset(), p.middle);
        card.write(&s.show(v), end, Align::End, self.m.small(), card.ink(0.75));
        if let Some(corners) = s.corners {
            let lit = (0..4).find(|&i| self.lit(Hit::Corner(p.row.path, i)));
            draw_corners(card, p, (corners.get)(config), lit);
        }
    }

    fn draw_picker_button(&self, card: &mut Card, p: &Placed, kind: Kind, config: &Config) {
        let r = picker_rect(p);
        let open = self.picking == Some(kind);
        let a = if self.lit(Hit::Picker(kind)) || open {
            0.1
        } else {
            0.06
        };
        card.fill(r, 8.0, card.ink(a));
        let [b0, b1] = r;
        let name = kind.look(config).map_or(MIXED, Look::name);
        let at = card.at(b0.x + 10.0, p.middle);
        card.write(name, at, Align::Start, self.m.small(), card.ink(0.85));
        let arrow = card.at(b1.x - 12.0, p.middle);
        card.text("▾", arrow, self.m.small(), card.ink(0.5));
        // Clear of the longest name, Hardware or Material.
        if let Some(look) = kind.look(config) {
            let end = card.at(b1.x - 26.0, p.middle);
            let room = (b1.x - 26.0) - (b0.x + 80.0);
            preview(card, kind, look, end, room, Align::End);
        }
    }

    fn draw_colors(&self, card: &mut Card, p: &Placed, colors: &[(&str, &str)], value: &Value) {
        let n = colors.len();
        for (i, (_, hex)) in colors.iter().enumerate() {
            let (middle, _) = swatch(p, i, n);
            let center = card.at(middle.x, middle.y);
            let color = card.pen.theme.role(hex).unwrap_or(card.pen.theme.surface);
            // A ring round each, which keeps a colour as dark as the panel
            // in sight on it.
            let dot = Circle {
                center,
                r: SWATCH_R,
                color: color.alpha(card.fade),
            };
            card.scene.push(dot);
            let ring = card.ink(0.22);
            card.scene
                .push(Circle { r: SWATCH_R, ..dot }.outline(1.0, ring));
            let chosen = *value == Value::Text((*hex).into());
            let ring = match (chosen, self.lit(Hit::Segment(p.row.path, i))) {
                (true, _) => Some(card.accent(1.0)),
                (false, true) => Some(card.ink(0.5)),
                (false, false) => None,
            };
            if let Some(ring) = ring {
                let r = SWATCH_R + 3.0;
                card.scene.push(Circle { r, ..dot }.outline(1.5, ring));
            }
        }
    }

    /// For the layout, on a card `size` large: the width of each tab's
    /// name, and filling the monitor, how many lines what each row of the
    /// page does takes, in the font.
    fn measure(&mut self, size: (f32, f32), pen: &mut Pen) {
        let widgets = crate::widgets::KINDS.map(|k| k.title);
        for name in self.tabs().iter().map(|t| t.name).chain(widgets) {
            (self.widths)
                .entry(name)
                .or_insert_with(|| pen.width(name, self.m.label()));
        }
        for row in self.page_rows() {
            (self.labels)
                .entry(row.path)
                .or_insert_with(|| pen.width(row.label, self.m.label()));
        }
        if !self.full {
            return;
        }
        let words = self.words(size);
        for row in self.page_rows() {
            self.lines
                .entry((row.path, words as u32))
                .or_insert_with(|| wrap(pen, row.about, words, self.m.about_size()).len());
        }
    }

    /// The room the rows show in, on the monitor, fading at its top while
    /// rows lie above it, and at its bottom while rows lie below, as far in
    /// as they do, so that the fade comes as the page leaves its ends.
    fn rows_window(&self, card: &Card, size: (f32, f32), run: &Run) -> Window {
        let [a, b] = self.view(size);
        let at = self.scroll[self.page].at.clamp(0.0, run.most());
        // Wide enough for the groups' rounded boxes, which reach the
        // column's ends.
        Window {
            rect: [card.at(a.x - 1.0, a.y), card.at(b.x + 1.0, b.y)],
            fade: [
                0.0,
                at.min(ROWS_FADE),
                0.0,
                (run.most() - at).min(ROWS_FADE),
            ],
        }
    }

    /// In the motions' section, on `[d0, d1]`: the animation of the motion
    /// the pointer was last on, under its name, and what it is set to and
    /// where. It fades in as another motion takes its place.
    fn draw_stage(
        &mut self,
        card: &mut Card,
        [d0, d1]: [Point; 2],
        (config, screen, changes): (&Config, (f32, f32), &Changes),
        now: Instant,
    ) {
        let Some((row, since)) = self.focused() else {
            return;
        };
        // Shown before the pointer was on any, its time starts now.
        let since = since.unwrap_or_else(|| {
            self.focus = Some((row.path, now));
            now
        });
        let time = now.saturating_duration_since(since).as_secs_f32();
        let fade = card.fade * smoothstep(0.0, 1.0, time / 0.25);
        let card = &mut Card {
            scene: &mut *card.scene,
            pen: &mut *card.pen,
            p0: card.p0,
            fade,
            m: card.m,
        };
        let (x, w) = (card.p0.x + d0.x, d1.x - d0.x);
        let y = card.p0.y + d0.y + self.m.tabs() / 2.0;
        card.write(
            row.label,
            Point::new(x, y),
            Align::Start,
            self.m.label(),
            card.ink(0.9),
        );
        let value = demo::shown(row, screen, config, &(row.get)(config));
        let whence = if row.set_here(changes) {
            "set here"
        } else {
            "from config.luau"
        };
        let now_set = format!("{value}, {whence}");
        let end = Point::new(x + w, y);
        card.write(&now_set, end, Align::End, self.m.small(), card.ink(0.5));
        let top = card.p0.y + d0.y + self.m.tabs() + self.m.below_tabs();
        let h = card.p0.y + d1.y - top;
        let r = [Point::new(x, top), Point::new(x + w, top + h)];
        let before = (self.changed.as_ref())
            .filter(|(path, _)| *path == row.path)
            .map(|(_, v)| v);
        let held = self.held(row.path);
        demo::draw(
            card.scene, card.pen, r, row, config, screen, time, fade, held, before,
        );
    }

    /// A strip of the page's tabs over the rows, the one read marked in the
    /// accent and brighter, both moving on to the next as the rows scroll
    /// past the end of its section. A strip wider than its room slides with
    /// the mark and fades where it runs on.
    fn draw_tabs(&self, card: &mut Card, size: (f32, f32), run: &Run) {
        if !self.tabbed() {
            return;
        }
        let (x0, x1) = self.column(size);
        let spans = self.spans();
        let (slid, reading) = self.strip(size, run);
        let line = rect(
            x0,
            self.m.top() + self.m.tabs() - 1.0,
            x1,
            self.m.top() + self.m.tabs(),
        );
        card.fill(line, 0.0, card.ink(0.08));
        let total = spans.last().map_or(0.0, |s| s.1);
        let beyond = (total - (x1 - x0) - slid).max(0.0);
        let window = Window {
            rect: [
                card.at(x0, self.m.top()),
                card.at(x1, self.m.top() + self.m.tabs()),
            ],
            fade: [slid.min(STRIP_FADE), 0.0, beyond.min(STRIP_FADE), 0.0],
        };
        let shown = card.scene.set_window(Some(window));
        let middle = self.m.top() + self.m.tabs() / 2.0 - 1.0;
        for (i, (tab, &(a, b))) in self.tabs().iter().zip(&spans).enumerate() {
            // As near as the mark is, so that a name brightens as the mark
            // comes under it.
            let near = (1.0 - (reading - i as f32).abs()).clamp(0.0, 1.0);
            let lit = if self.lit(Hit::Tab(i)) { 0.25 } else { 0.0 };
            let ink = card.ink((0.55 + 0.4 * near).max(0.55 + lit));
            let at = card.at(x0 + (a + b) / 2.0 - slid, middle);
            card.text(tab.name, at, self.m.label(), ink);
        }
        let (a, b) = mark(&spans, reading);
        let under = rect(
            x0 + a + self.m.tab_pad() - slid,
            self.m.top() + self.m.tabs() - 2.0,
            x0 + b - self.m.tab_pad() - slid,
            self.m.top() + self.m.tabs(),
        );
        card.fill(under, 1.0, card.accent(1.0));
        card.scene.set_window(shown);
    }
}

/// Draws on the card whose top-left corner is `p0`, in logical pixels from
/// that corner, as it fades in by `fade`.
pub(super) struct Card<'a, 'b> {
    pub(super) scene: &'a mut Scene,
    pub(super) pen: &'a mut Pen<'b>,
    pub(super) p0: Point,
    pub(super) fade: f32,
    pub(super) m: Metrics,
}

impl Card<'_, '_> {
    pub(super) fn at(&self, x: f32, y: f32) -> Point {
        Point::new(self.p0.x + x, self.p0.y + y)
    }

    pub(super) fn ink(&self, a: f32) -> Rgba {
        self.pen.theme.on_surface.alpha(a * self.fade)
    }

    pub(super) fn accent(&self, a: f32) -> Rgba {
        self.pen.theme.primary.alpha(a * self.fade)
    }

    /// The colours the controls' looks are drawn in.
    pub(super) fn looks(&self) -> Ink {
        Ink::new(self.pen.theme, self.fade)
    }

    pub(super) fn fill(&mut self, [a, b]: [Point; 2], radius: f32, color: Rgba) {
        let (p0, p1) = (self.at(a.x, a.y), self.at(b.x, b.y));
        self.scene.push(RoundedRect {
            p0,
            p1,
            radii: [radius; 4],
            color,
        });
    }

    pub(super) fn ring(&mut self, [a, b]: [Point; 2], radii: [f32; 4], width: f32, color: Rgba) {
        let (p0, p1) = (self.at(a.x, a.y), self.at(b.x, b.y));
        let r = RoundedRect {
            p0,
            p1,
            radii,
            color,
        };
        self.scene.push(r.outline(width, color));
    }

    pub(super) fn write(&mut self, text: &str, at: Point, align: Align, size: f32, color: Rgba) {
        self.pen.write(self.scene, text, at, align, size, color);
    }

    /// As [`Card::write`], a step lighter, for what describes a setting.
    pub(super) fn write_light(
        &mut self,
        text: &str,
        at: Point,
        align: Align,
        size: f32,
        color: Rgba,
    ) {
        (self.pen).write_in(Family::Light, self.scene, text, at, align, size, color);
    }

    pub(super) fn text(&mut self, text: &str, center: Point, size: f32, color: Rgba) {
        self.pen.text(self.scene, text, center, size, color);
    }
}

/// How strongly the name of a page or a tab shows: chosen, under the
/// pointer, or neither.
fn emphasis(chosen: bool, lit: bool) -> f32 {
    match (chosen, lit) {
        (true, _) => 0.95,
        (false, true) => 0.8,
        (false, false) => 0.55,
    }
}

/// Filling the monitor, beside a row's label its name in `config.luau`,
/// as code in a pill, and under them what it does, lighter than the label,
/// from its label at `label`, in lines `words` wide.
fn draw_about(card: &mut Card, p: &Placed, label: Point, words: f32, control: f32) {
    let after = label.x + card.pen.width(p.row.label, card.m.label()) + 10.0;
    let size = card.m.about_size() - 1.5;
    let long = card.pen.width(p.row.path, size);
    let pad = 6.0;
    // A row without a label, the strip's, names no path either.
    let named = !p.row.label.is_empty();
    if named && after + long + 2.0 * pad + 12.0 <= control && !p.row.path.starts_with("about.") {
        let (h, y) = (size * 1.7, label.y);
        let pill = [
            Point::new(after - card.p0.x, y - h / 2.0 - card.p0.y),
            Point::new(
                after + long + 2.0 * pad - card.p0.x,
                y + h / 2.0 - card.p0.y,
            ),
        ];
        card.fill(pill, h / 2.0, card.ink(0.06));
        let at = Point::new(after + pad, y);
        let ink = card.ink(0.5);
        card.pen
            .write(card.scene, p.row.path, at, Align::Start, size, ink);
    }
    let lines = wrap(card.pen, p.row.about, words, card.m.about_size());
    for (k, line) in lines.iter().take(p.lines).enumerate() {
        let y = label.y + card.m.row() / 2.0 + 2.0 + (k as f32 + 0.5) * card.m.about_line();
        let at = Point::new(label.x, y);
        card.write_light(line, at, Align::Start, card.m.about_size(), card.ink(0.42));
    }
}

/// The small bar before a radius's slider, its round corners round and
/// marked in the accent, the one under the pointer ringed.
fn draw_corners(card: &mut Card, p: &Placed, radii: [f32; 4], lit: Option<usize>) {
    let r @ [a, b] = corners_rect(p);
    let (a, b) = (card.at(a.x, a.y), card.at(b.x, b.y));
    let round = radii.map(|r| r > 0.0);
    let radii = round.map(|on| if on { 7.0 } else { 1.5 });
    card.ring(r, radii, 1.3, card.ink(0.45));
    // On each corner's curve, or at its point where it is square.
    let inward = 7.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
    for (i, &(x, y, dx, dy)) in [
        (a.x, a.y, 1.0, 1.0),
        (b.x, a.y, -1.0, 1.0),
        (b.x, b.y, -1.0, -1.0),
        (a.x, b.y, 1.0, -1.0),
    ]
    .iter()
    .enumerate()
    {
        let k = if round[i] { inward } else { 0.0 };
        let center = Point::new(x + dx * k, y + dy * k);
        if lit == Some(i) {
            let color = card.ink(0.12);
            card.scene.push(Circle {
                center,
                r: 5.5,
                color,
            });
        }
        let (r, color) = if round[i] {
            (3.0, card.accent(1.0))
        } else {
            (2.2, card.ink(0.5))
        };
        card.scene.push(Circle { center, r, color });
    }
}

/// The button before a setting the panel changed, which drops the change:
/// an arrow round to the left, as an undo arrow is, drawn as a stroke of
/// small circles, since the renderer has no arc, and since the sans-serif
/// font may have no ↺.
fn revert(scene: &mut Scene, center: Point, color: Rgba) {
    const R: f32 = 3.6;
    const W: f32 = 1.3;
    const STEP: f32 = 0.35;
    let mut dot = |p: Point| {
        scene.push(Circle {
            center: p,
            r: W / 2.0,
            color,
        })
    };
    // Anticlockwise on the monitor from its tail, left of the top, round
    // to its head at the top, which leaves a gap between them.
    let (from, to) = (160f32.to_radians(), 470f32.to_radians());
    let at = |a: f32| Point::new(center.x + R * a.cos(), center.y - R * a.sin());
    let steps = ((to - from) * R / STEP).ceil() as usize;
    for k in 0..=steps {
        dot(at(from + (to - from) * k as f32 / steps as f32));
    }
    // The head: two strokes back from its tip, either side of its way.
    let tip = at(to);
    let back = (to.sin(), to.cos());
    for turn in [-0.8f32, 0.8] {
        let (s, c) = turn.sin_cos();
        let d = (back.0 * c - back.1 * s, back.0 * s + back.1 * c);
        let n = (2.4 / STEP).ceil() as usize;
        for k in 1..=n {
            let l = 2.4 * k as f32 / n as f32;
            dot(Point::new(tip.x + d.0 * l, tip.y + d.1 * l));
        }
    }
}

/// A section's fold arrow, its middle at `at`: pointing right while it is
/// folded and down while open, drawn as strokes of small circles, as
/// [`revert`] is, since the font may have no ▸.
pub(super) fn chevron(scene: &mut Scene, at: Point, open: bool, color: Rgba) {
    const ARM: f32 = 3.6;
    const W: f32 = 1.5;
    const STEP: f32 = 0.3;
    let (tip, ends) = if open {
        let tip = Point::new(at.x, at.y + ARM / 2.0);
        let y = at.y - ARM / 2.0;
        (tip, [Point::new(at.x - ARM, y), Point::new(at.x + ARM, y)])
    } else {
        let tip = Point::new(at.x + ARM / 2.0, at.y);
        let x = at.x - ARM / 2.0;
        (tip, [Point::new(x, at.y - ARM), Point::new(x, at.y + ARM)])
    };
    for end in ends {
        let n = ((end.x - tip.x).hypot(end.y - tip.y) / STEP).ceil() as usize;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let center = Point::new(tip.x + (end.x - tip.x) * t, tip.y + (end.y - tip.y) * t);
            scene.push(Circle {
                center,
                r: W / 2.0,
                color,
            });
        }
    }
}

/// The button that fills the monitor, as a box, or that makes it a panel
/// again, as a box over a smaller one, its middle at `at`.
fn full_button(scene: &mut Scene, at: Point, full: bool, color: Rgba) {
    let frame = |x0: f32, y0: f32, x1: f32, y1: f32| {
        RoundedRect {
            p0: Point::new(at.x + x0, at.y + y0),
            p1: Point::new(at.x + x1, at.y + y1),
            radii: [2.0; 4],
            color,
        }
        .outline(1.4, color)
    };
    if full {
        scene.push(frame(-5.5, -2.5, 2.5, 4.5));
        scene.push(frame(-2.5, -5.5, 5.5, 1.5));
    } else {
        scene.push(frame(-6.0, -5.0, 6.0, 5.0));
    }
}

/// `text` in lines no wider than `width` at `size`, broken between words.
fn wrap(pen: &mut Pen, text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if pen.width_in(Family::Light, &format!("{l} {word}"), size) <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}
