use std::time::Instant;

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::areas::{AREAS, Control, Kind, MIXED, Part, Section, Slider};
use super::layout::*;
use super::picker::preview;
use super::scroll::{Run, TAG_FADE, in_sight, mark, through};
use super::*;
use crate::changes::{Changes, Value};
use crate::config::Config;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::looks::{self, Ink};
use crate::motion::smoothstep;
use crate::widgets::{Align, Pen};

impl Settings {
    /// On the window `card`, `fade` from 0 to 1, with the settings `config`
    /// of a monitor `screen` large in tonish's pixels, and the window's
    /// `changes`, `now` being the frame's time, which the animations run
    /// by.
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
            self.names.clear();
            self.widest.clear();
            self.lines.clear();
            self.titles.clear();
            self.said.clear();
            self.measured = measured;
        }
        self.take(config);
        self.theme = Some(pen.theme.clone());
        self.measure(size, pen);
        self.previews.measure(config, pen.fonts);
        let moving = self.moving();
        self.advance(now, size);
        // The rows move under a pointer at rest, which sends no motion.
        if moving && let Some(at) = self.pointer {
            let (local, _) = local(at, card);
            self.described = self.describing(local, size);
            self.hovered = self.hit(local, size, changes);
        }
        if self.described.is_some() && self.shipped.is_none() {
            self.shipped = Some(Box::new(Config::default()));
        }
        self.measure_card(size, changes, pen);
        let card = &mut Card {
            scene,
            pen,
            p0,
            fade,
            m: self.m,
        };
        self.draw_title(card, size);
        let laid = self.lay(size);
        self.draw_tabs(card, size);
        let room = self.rows_window(card, size, &laid.run);
        let shown = card.scene.set_window(Some(room));
        // What lies wholly beyond the room is left out, which of a long
        // page is most of it.
        let [v0, v1] = self.view(size);
        let seen = |y0: f32, y1: f32| y1 >= v0.y && y0 <= v1.y;
        let m = self.m;
        for &(part, h) in &laid.headings {
            if seen(h[0].y, h[1].y) {
                self.draw_section_heading(card, &self.area().parts[part], h);
            }
        }
        for (title, g) in &laid.groups {
            if !seen(g[0].y, g[1].y) {
                continue;
            }
            card.fill(*g, 10.0, card.ink(0.035));
            let at = card.at(g[0].x + m.inset(), g[0].y + m.title() / 2.0 + 2.0);
            card.write(title, at, Align::Start, m.small(), card.ink(0.45));
        }
        if self.indexing() {
            self.draw_index(card, size);
        }
        if laid.groups.is_empty() && self.searching() {
            let at = card.at(v0.x + m.inset(), v0.y + m.row() / 2.0);
            let none = "No setting by that name.";
            card.write(none, at, Align::Start, m.label(), card.ink(0.5));
        }
        let stages: Vec<_> = (laid.stages.iter().copied())
            .filter(|(_, [a, b])| seen(a.y, b.y))
            .collect();
        let focused: Vec<_> = (stages.iter())
            .filter_map(|&(part, _)| Some(self.focused(part)?.0.path))
            .collect();
        let beside = self.beside(size);
        let mut carets = None;
        // Until the About area's Now block draws them: its graphs slide
        // and zoom only while they are in sight, as the previews replay.
        self.plotted = false;
        self.previews.unseen();
        for p in &laid.rows {
            if !seen(p.top(), p.top() + p.height) {
                continue;
            }
            let path = Some(p.row.path);
            let lit = focused.contains(&p.row.path) || (beside && self.described == path);
            self.draw_row(card, p, lit, beside, changes);
            carets = carets.or(self.draw_control(card, p, config, screen, now));
        }
        // Over the rows round its cell, as every one is drawn before it.
        self.draw_gif_preview(card, &laid.rows, [v0, v1], config, now);
        // The motions' animation runs its frames only while it is in sight.
        self.staged = !stages.is_empty();
        if let Some(held) = laid.held {
            // Whole, where the rows it lies over fade out at the top.
            card.scene.set_window(Some(Window {
                fade: [room.fade[0], 0.0, room.fade[2], room.fade[3]],
                ..room
            }));
            card.fill(held, 0.0, card.pen.theme.surface.alpha(card.fade));
            let [a, b] = held;
            card.fill(rect(a.x, b.y - 1.0, b.x, b.y), 0.0, card.ink(0.08));
        }
        for stage in stages {
            self.draw_stage(card, stage, (config, screen, changes), now);
        }
        card.scene.set_window(shown);
        let gauge = self.gauge(size);
        if !gauge.is_empty() {
            self.draw_gauge(card, size, &gauge);
        } else if let Some((a, b)) = self.rows_thumb(size).filter(|_| !self.sheet_open()) {
            let lit = self.lit(Hit::Bar(Bar::Rows)) || self.bar == Some(Bar::Rows);
            let x = v1.x + 6.0;
            let alpha = if lit { 0.5 } else { 0.28 };
            card.fill(rect(x - 1.5, a, x + 1.5, b), 1.5, card.ink(alpha));
        }
        if let Some(d) = self.card(size, changes) {
            self.draw_card(card, &d);
        }
        carets = self.draw_search(card, size, config).or(carets);
        // After the page and the find bar, which the sidebar lies over
        // while it is folded out.
        if self.sidebar(size) {
            self.draw_side(card, size);
        }
        if let Some(carets) = carets {
            self.carets = carets;
        }
        if let Some(kind) = self.picking {
            self.draw_picker(card, size, kind, config);
        }
        if self.schemes {
            self.draw_schemes(card, size, config);
        }
        self.draw_profiles(card, size);
        self.draw_overriding(card, size);
        self.draw_paints(card, size, config);
        match self.font_list {
            Some(top) => self.draw_fonts(card, size, top, config),
            None => card.pen.fonts.end_preview(),
        }
        self.draw_adding(card, size);
        self.draw_drag(card);
    }

    pub(super) fn lit(&self, hit: Hit) -> bool {
        self.hovered == Some(hit)
    }

    /// The line over the page: the area's name, or what the search looks
    /// for, before it, in a window too narrow for the sidebar, the button
    /// that brings the sidebar out, and at its end the ✕ that closes the
    /// window.
    fn draw_title(&self, card: &mut Card, size: (f32, f32)) {
        if self.folded(size) {
            let r @ [a, b] = self.menu_rect();
            let lit = self.lit(Hit::Menu) || self.drawer;
            card.fill(r, 7.0, card.ink(if lit { 0.12 } else { 0.06 }));
            // Three bars, which no symbol of tonish's draws: a menu's mark
            // would need a drawing in every icon set for this one button.
            let (cx, cy) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            for dy in [-4.5, 0.0, 4.5] {
                let bar = rect(cx - 7.0, cy + dy - 0.75, cx + 7.0, cy + dy + 0.75);
                card.fill(bar, 0.75, card.ink(0.8));
            }
        }
        let quit @ [a, b] = self.quit_rect(size);
        if self.lit(Hit::Quit) {
            card.fill(quit, 7.0, card.ink(0.12));
        }
        let middle = card.at((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        card.icon(Symbol::Close, middle, 13.0, card.ink(0.7));
        let title = if self.searching() {
            format!("“{}”", self.query.trim())
        } else if self.index {
            Section::Widgets.name().to_owned()
        } else {
            self.area().name.to_owned()
        };
        let x = self.title_at(size);
        let size_of = self.m.label() + 4.0;
        let room = self.title_end(size) - x;
        let title = card.pen.fit_in(Family::Sans, &title, room, size_of);
        let at = card.at(x, self.m.header());
        card.write(&title, at, Align::Start, size_of, card.ink(0.95));
    }

    /// The sidebar: the profile and the areas, each section's under its
    /// heading, the one that shows marked in the accent. Folded out over
    /// the page, it has a ground of its own.
    fn draw_side(&self, card: &mut Card, size: (f32, f32)) {
        if self.folded(size) {
            let side @ [_, b] = self.side_rect(size);
            card.fill(side, 0.0, card.pen.theme.surface.alpha(card.fade));
            card.fill(side, 0.0, card.ink(0.03));
            card.fill(rect(b.x - 1.0, 0.0, b.x, b.y), 0.0, card.ink(0.1));
        }
        self.draw_profiles_button(card);
        // In a window too short for them all, the areas scroll, and fade
        // where more of them lie beyond.
        let [v0, v1] = self.areas_view(size);
        let most = self.areas_most(size);
        let at = self.side_scroll.clamp(0.0, most);
        let window = Window {
            rect: [card.at(v0.x, v0.y), card.at(v1.x, v1.y)],
            fade: [0.0, at.min(ROWS_FADE), 0.0, (most - at).min(ROWS_FADE)],
        };
        let shown = card.scene.set_window(Some(window));
        for section in Section::ALL {
            let Some([a, b]) = self.section_rect(section, size) else {
                continue;
            };
            // Fainter than an area's name, since it is none; the widgets'
            // alone takes a press, and so lights up and has an arrow, and
            // is marked while their index shows.
            let index = section == Section::Widgets;
            let (chosen, lit) = (index && self.indexing(), index && self.lit(Hit::Index));
            let alpha = if chosen || lit {
                emphasis(chosen, lit)
            } else {
                0.4
            };
            let (ink, small) = (card.ink(alpha), self.m.small());
            // Nearer its own areas than the section before.
            let middle = b.y - small;
            let at = card.at(a.x + 12.0, middle);
            card.write(section.name(), at, Align::Start, small, ink);
            if index {
                let at = card.at(b.x - 12.0, middle);
                card.icon(Symbol::ChevronRight, at, small, ink);
            }
        }
        for (i, area) in AREAS.iter().enumerate() {
            let r @ [a, b] = self.area_rect(i, size);
            // What the search found is of every area, and so of none, as
            // the widgets' index is.
            let chosen = i == self.area && !self.searching() && !self.index;
            let lit = self.lit(Hit::Area(i));
            if chosen {
                card.fill(r, 7.0, card.ink(0.06));
                let bar = rect(a.x, a.y + 7.0, a.x + 3.0, b.y - 7.0);
                card.fill(bar, 1.5, card.accent(1.0));
            } else if lit {
                card.fill(r, 7.0, card.ink(0.035));
            }
            let middle = (a.y + b.y) / 2.0;
            let ink = card.ink(emphasis(chosen, lit));
            let side = self.m.label() + 4.0;
            card.icon(
                area.symbol,
                card.at(a.x + 12.0 + side / 2.0, middle),
                side,
                ink,
            );
            let at = card.at(a.x + 20.0 + side, middle);
            card.write(area.name, at, Align::Start, self.m.label(), ink);
        }
        card.scene.set_window(shown);
    }

    /// Row `p` but for its control: `lit` while its motion's animation
    /// shows or the card describes it, the arrow that drops what the window
    /// set, its label, set in where it hangs on another row, and what it
    /// does. `beside` the column, the card says what a row with a label
    /// does, shows its path and has its Reset, and the arrow stands in the
    /// group's margin rather than in the page's column of arrows.
    pub(super) fn draw_row(
        &self,
        card: &mut Card,
        p: &Placed,
        lit: bool,
        beside: bool,
        changes: &Changes,
    ) {
        if lit {
            let [g0, g1] = p.group;
            let lit = rect(
                g0.x + 4.0,
                p.top() + 1.0,
                g1.x - 4.0,
                p.top() + p.height - 1.0,
            );
            card.fill(lit, 8.0, card.ink(0.045));
        }
        // A block's words lead it, and its arrow stands on their first line.
        let block = p.row.label.is_empty();
        let carded = beside && !block;
        if p.row.set_here(changes) {
            // The margin is narrower than the column's arrow, which keeps
            // the controls' size, so each is drawn to its own box.
            let ([a, b], side, disc) = if beside {
                (
                    margin_arrow_rect(p),
                    self.m.margin_arrow(),
                    self.m.inset() / 2.0 - 1.0,
                )
            } else {
                (arrow_rect(p), 15.0, 6.5)
            };
            let y = on_capitals(card, p, (a.y + b.y) / 2.0);
            let center = Point::new(card.p0.x + (a.x + b.x) / 2.0, y);
            let hover = self.lit(Hit::Unset(p.row.path));
            if hover {
                let color = card.ink(0.1);
                card.scene.push(Circle {
                    center,
                    r: disc,
                    color,
                });
            }
            let color = card.accent(if hover { 1.0 } else { 0.8 });
            card.icon(Symbol::Undo, center, side, color);
        }
        let x = label_x(p);
        let words = self.words(p.row, (p.group[0].x, p.group[1].x));
        if block {
            let top = card.at(x, p.top());
            draw_said(card, p, top, words);
            return;
        }
        let label = card.at(x, p.middle);
        card.write(
            p.row.label,
            label,
            Align::Start,
            self.m.label(),
            card.ink(0.85),
        );
        // Only while it is asked for: the pointer on the name, or a search,
        // whose rows come from every area.
        if !carded && (self.lit(Hit::Label(p.row.path)) || self.searching()) {
            draw_path(card, p, label, card.p0.x + arrow_rect(p)[0].x);
        }
        // A command's words are under its field, which draws them, since
        // what is wrong with its text takes their place.
        if let Control::Command(_) = p.row.control {
            return;
        }
        let under = Point::new(label.x, label.y + card.m.row() / 2.0 + 2.0);
        draw_said(card, p, under, words);
    }

    /// Row `p`'s control, in the looks `config` gives the controls, on a
    /// monitor `screen` large, at the frame's time `now`. Returns where the
    /// caret goes in a text field while it is typed into, as
    /// [`Settings::draw_field`] does.
    pub(super) fn draw_control(
        &mut self,
        card: &mut Card,
        p: &Placed,
        config: &Config,
        screen: (f32, f32),
        now: Instant,
    ) -> Option<Vec<f32>> {
        let value = (p.row.get)(config);
        let path = p.row.path;
        match p.row.control {
            Control::Slider(s) => {
                let s = s.on(screen, config.bar.orientation);
                self.draw_slider(card, p, s, &value, config);
            }
            Control::Arrange => self.draw_editor(card, p),
            Control::Codes(codes) => self.draw_codes(card, p, codes),
            Control::Toggle => {
                let [a, _] = toggle_rect(p);
                let (at, c) = (card.at(a.x, a.y), card.looks());
                let (on, hover) = (value == Value::Bool(true), self.lit(Hit::Toggle(path)));
                looks::toggle(card.scene, config.controls.toggle, at, on, hover, c);
            }
            Control::Choice(_) | Control::Presets(_) | Control::Place(_) | Control::Offers(..) => {
                let (words, values): (Vec<&str>, Vec<&str>) =
                    p.row.control.options().into_iter().unzip();
                let n = words.len();
                let [a, _] = segment_rect(p, 0, n);
                // A widget's part of the bar is no value of its row's: the
                // bar's lists hold it.
                let chosen = match p.row.control {
                    Control::Place(widget) => Some(self.place_of(widget)),
                    _ => (values.iter()).position(|v| value == Value::Text((*v).into())),
                };
                let hover = (0..n).find(|&i| self.lit(Hit::Segment(path, i)));
                let width = n as f32 * p.segment;
                // Cut short only in a row too narrow for them, which
                // `segment` leaves no wider.
                let room = p.segment - 2.0 * SEGMENT_PAD_LEAST;
                let cut: Vec<String> = (words.iter())
                    .map(|w| card.pen.fit_in(Family::Sans, w, room, looks::WORD))
                    .collect();
                let words: Vec<&str> = cut.iter().map(String::as_str).collect();
                let (at, c) = (card.at(a.x, a.y), card.looks());
                let look = config.controls.choice;
                looks::choice(
                    card.scene, card.pen, look, at, width, &words, chosen, hover, c,
                );
            }
            Control::Picker(kind) => self.draw_picker_button(card, p, kind, config),
            Control::Font => self.draw_font_button(card, p, config),
            Control::Scheme => self.draw_scheme_button(card, p, config),
            Control::Board(b) => self.draw_board(card, p, b, now),
            Control::Preview(which) => self.draw_preview(card, p, which, (config, screen), now),
            Control::Colors(colors) => self.draw_colors(card, p, colors, &value),
            Control::Paint(role) => {
                let theme = card.pen.theme;
                self.draw_paint(card, p, theme, role, &value);
            }
            Control::Override { light, role } => {
                let own = self.own_side(light);
                self.draw_paint(card, p, &own, role.word(), &value);
            }
            Control::Badge(kind) => self.draw_badge(card, p, kind, &value),
            Control::Nzxt(block) => self.draw_block(card, p, block, config),
            Control::Text(check) => {
                let lit = self.lit(Hit::Field(path));
                return self.draw_field(card, p, (&value, check), lit);
            }
            Control::Path(check, _) => {
                self.draw_choose(card, p);
                let lit = self.lit(Hit::Field(path));
                return self.draw_field(card, p, (&value, check), lit);
            }
            Control::Command(check) => {
                let lit = self.lit(Hit::Field(path));
                return self.draw_command(card, p, (&value, check), lit);
            }
            Control::Button(word, _) => {
                self.draw_button(card, p, word, self.lit(Hit::Button(path)))
            }
            Control::AddOverride { light } => self.draw_add_override(card, p, light),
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

    /// The button beside path `p`'s field that opens the file chooser, lit
    /// while one is open for it.
    fn draw_choose(&self, card: &mut Card, p: &Placed) {
        let choosing = crate::chooser::choosing(p.row.path);
        let lit = self.lit(Hit::Choose(p.row.path)) || choosing;
        let word = if choosing { CHOOSING } else { CHOOSE };
        self.draw_button(card, p, word, lit);
    }

    fn draw_button(&self, card: &mut Card, p: &Placed, word: &str, lit: bool) {
        let r = button_rect(p);
        card.fill(r, 6.0, card.ink(if lit { 0.1 } else { 0.06 }));
        let [b0, b1] = r;
        let at = card.at((b0.x + b1.x) / 2.0, p.middle);
        card.write(word, at, Align::Middle, self.m.small(), card.ink(0.85));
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
        let chosen = kind.chosen(config);
        let name = chosen.map_or(MIXED, |i| kind.option_name(i));
        let at = card.at(b0.x + 10.0, p.middle);
        card.write(name, at, Align::Start, self.m.small(), card.ink(0.85));
        let arrow = card.at(b1.x - 12.0, p.middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::ChevronDown, arrow, self.m.small() + 1.0, ink);
        // Clear of the longest look's name, Hardware or Terminal, so that
        // the looks' samples line up from row to row, and of a set's name,
        // which is longer.
        if let Some(i) = chosen {
            let end = card.at(b1.x - 26.0, p.middle);
            let named = 10.0 + card.pen.width(name, self.m.small()) + 12.0;
            let room = (b1.x - 26.0) - (b0.x + named.max(80.0));
            preview(card, (kind, i), config, end, room, Align::End);
        }
    }

    fn draw_colors(&self, card: &mut Card, p: &Placed, colors: &[(&str, &str)], value: &Value) {
        let n = colors.len();
        for (i, (_, hex)) in colors.iter().enumerate() {
            let (middle, _) = swatch(p, i, n);
            let center = card.at(middle.x, middle.y);
            // Bar's colour stands for the scheme's surface, as on the frame.
            let t = &card.pen.theme;
            let color = t.role(hex).map_or(t.surface, |c| t.or_surface(c));
            // A ring round each, which keeps a colour as dark as the window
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

    /// For the layout, in a window `size` large: the width of each part's
    /// name, of each row's label, alone and with its path, and of each
    /// choice's widest word, and how many lines what each row that shows
    /// does takes across its group, in the font.
    fn measure(&mut self, size: (f32, f32), pen: &mut Pen) {
        for part in self.area().parts {
            (self.widths)
                .entry(part.name)
                .or_insert_with(|| pen.width(part.name, self.m.label()));
        }
        (self.widths)
            .entry(THROUGH)
            .or_insert_with(|| pen.width(THROUGH, self.m.small()));
        let across = self.column(size);
        let mut named = Vec::new();
        for s in self.shown().into_iter().flat_map(|s| s.groups) {
            for row in s.rows {
                let words = self.words(row, across);
                self.lines
                    .entry((row.path, words as u32))
                    .or_insert_with(|| wrap(pen, row.about, words, self.m.about_size()).len());
                (self.widths)
                    .entry(row.label)
                    .or_insert_with(|| pen.width(row.label, self.m.label()));
                if segmented(row.control) {
                    self.widest.entry(row.path).or_insert_with(|| {
                        (row.control.options().iter())
                            .map(|(word, _)| pen.width(word, looks::WORD))
                            .fold(0.0, f32::max)
                    });
                }
                named.push(row);
            }
        }
        for row in named.into_iter().filter(|r| shows_path(r)) {
            (self.names).entry(row.path).or_insert_with(|| {
                let path = pen.width(row.path, path_size(self.m));
                pen.width(row.label, self.m.label()) + PATH_GAP + path
            });
        }
        self.measure_editor(size, pen);
    }

    /// The `gauge` of the page's parts after the column: each part's
    /// stretch faint, and coloured over them in the accent what of the page
    /// is in sight, across two stretches where two parts are. Beside each
    /// stretch stands its part's name, where the window has the room, the
    /// one whose tab is marked with how far the view is through it.
    fn draw_gauge(&self, card: &mut Card, size: (f32, f32), gauge: &[Stretch]) {
        if self.sheet_open() {
            return;
        }
        let x = self.gauge_x(size);
        let bar = |a: f32, b: f32| rect(x - GAUGE / 2.0, a, x + GAUGE / 2.0, b);
        let [v0, v1] = self.view(size);
        let at = self.scrolled().at;
        let view = (at, at + v1.y - v0.y);
        let mut seen: Option<(f32, f32)> = None;
        for s in gauge {
            let (a, b) = s.span;
            let lit = self.lit(Hit::Gauge(s.part));
            card.fill(
                bar(a, b),
                GAUGE / 2.0,
                card.ink(if lit { 0.24 } else { 0.1 }),
            );
            let Some((c, d)) = in_sight(view, s.page, s.span) else {
                continue;
            };
            seen = Some((seen.map_or(c, |(start, _)| start), d));
            if d - c >= 1.0 {
                // A sliver at a stretch's end is no rounder than it is long.
                let round = (GAUGE / 2.0).min((d - c) / 2.0);
                card.fill(bar(c, d), round, card.accent(1.0));
            }
        }
        let part = self.part_index();
        let Some(current) = gauge.iter().find(|s| s.part == part) else {
            return;
        };
        let (from, to) = current.page;
        let percent = (through(at, (from, to - (view.1 - view.0))) * 100.0).round();
        let percent = format!("{percent} %");
        let (label, small) = (self.m.label(), self.m.small());
        let marks = self.marks(size, gauge);
        for m in &marks {
            let [a, b] = m.name;
            let middle = (a.y + b.y) / 2.0;
            let name = self.area().parts[m.part].name;
            if m.part != part {
                let lit = self.lit(Hit::Tab(m.part)) || self.lit(Hit::Gauge(m.part));
                let ink = card.ink(if lit { 0.8 } else { 0.4 });
                let name = card.pen.fit_in(Family::Sans, name, b.x - a.x, label);
                card.write(&name, card.at(a.x, middle), Align::Start, label, ink);
                continue;
            }
            let room = b.x - a.x - PATH_GAP - card.pen.width(&percent, small);
            let name = card.pen.fit_in(Family::Sans, name, room, label);
            let after = a.x + card.pen.width(&name, label) + PATH_GAP;
            card.write(
                &name,
                card.at(a.x, middle),
                Align::Start,
                label,
                card.ink(0.95),
            );
            let at = card.at(after, middle);
            card.write(&percent, at, Align::Start, small, card.accent(1.0));
        }
        if !marks.is_empty() {
            return;
        }
        // Without the room for the names, a tag by the gauge: the name of
        // another part's stretch under the pointer, or else of the part at
        // the top with how far through it, by what is coloured. It stands
        // after the gauge, and before it only where the column couldn't
        // make room.
        let pointed = gauge.iter().find(|s| self.lit(Hit::Gauge(s.part)));
        let held = self.bar == Some(Bar::Gauge);
        let alpha = if pointed.is_some() || held || self.scrolled().moving() {
            1.0
        } else {
            (self.tag_left / TAG_FADE).min(1.0)
        };
        if alpha <= 0.0 {
            return;
        }
        let other = pointed.filter(|s| s.part != part && !held);
        let (name, percent, level) = match other {
            Some(s) => (self.area().parts[s.part].name, None, s.span),
            None => {
                let name = self.area().parts[part].name;
                (name, Some(percent), seen.unwrap_or(current.span))
            }
        };
        let pad = self.m.tab_pad();
        let h = self.m.about_line() + pad;
        let figure = (percent.as_deref()).map_or(0.0, |p| card.pen.width(p, small) + PATH_GAP);
        let w = card.pen.width(name, label) + figure + 2.0 * pad;
        let start = if self.tag_after(size) {
            x + GAUGE / 2.0 + pad
        } else {
            x - GAUGE / 2.0 - pad - w
        };
        let end = start + w;
        // Level with what it names, as far as the room has it whole.
        let low = (v1.y - h / 2.0).max(v0.y + h / 2.0);
        let middle = ((level.0 + level.1) / 2.0).clamp(v0.y + h / 2.0, low);
        let tag = rect(start, middle - h / 2.0, end, middle + h / 2.0);
        let surface = card.pen.theme.surface;
        let card = &mut card.faint(alpha);
        card.fill(tag, 6.0, surface.alpha(card.fade));
        card.fill(tag, 6.0, card.ink(0.1));
        if let Some(percent) = &percent {
            let at = card.at(end - pad, middle);
            card.write(percent, at, Align::End, small, card.accent(1.0));
        }
        let at = card.at(end - pad - figure, middle);
        card.write(name, at, Align::End, label, card.ink(0.9));
    }

    /// For the card's layout, in a window `size` large with the window's
    /// `changes`: how many lines what the row it describes does, its
    /// shipped value and what it takes each take on it, in the font.
    fn measure_card(&mut self, size: (f32, f32), changes: &Changes, pen: &mut Pen) {
        let Some(d) = self.card(size, changes) else {
            return;
        };
        let (inner, width) = self.card_widths();
        let mut texts = vec![(d.row.about.to_owned(), inner)];
        if let Some(f) = d.facts {
            texts.push((f.shipped.0, width));
            texts.push((f.takes.0, width));
        }
        let size = self.m.about_size();
        for (text, w) in texts.into_iter().filter(|(t, _)| !t.is_empty()) {
            let lines = wrap(pen, &text, w, size).len().max(1);
            self.said.entry((text, w as u32)).or_insert(lines);
        }
    }

    /// The card beside the column that describes row `d.row`: its label,
    /// its path, what it does, its shipped value and what it takes, and
    /// Reset where the window changed it.
    fn draw_card(&self, card: &mut Card, d: &Described) {
        let m = self.m;
        card.fill(d.rect, 10.0, card.ink(0.05));
        let x = d.rect[0].x + m.inset();
        let row = d.row;
        let at = card.at(x, d.label);
        card.write(row.label, at, Align::Start, m.label() + 1.0, card.ink(0.95));
        if let Some(y) = d.path {
            let at = card.at(x, y);
            card.write(row.path, at, Align::Start, path_size(m), card.ink(0.4));
        }
        let (inner, width) = self.card_widths();
        let lines = |card: &mut Card, text: &str, (x, top): (f32, f32), w: f32, n: usize, ink| {
            for (k, line) in wrap(card.pen, text, w, m.about_size())
                .iter()
                .take(n)
                .enumerate()
            {
                let at = card.at(x, top + (k as f32 + 0.5) * m.about_line());
                card.write_light(line, at, Align::Start, m.about_size(), ink);
            }
        };
        let (top, n) = d.about;
        lines(card, row.about, (x, top), inner, n, card.ink(0.6));
        if let Some(f) = &d.facts {
            for (name, (text, top, n)) in [(SHIPPED, &f.shipped), (TAKES, &f.takes)] {
                let at = card.at(x, top + m.about_line() / 2.0);
                card.write_light(name, at, Align::Start, m.about_size(), card.ink(0.4));
                lines(card, text, (f.x, *top), width, *n, card.ink(0.9));
            }
        }
        if let Some(r @ [a, b]) = d.reset {
            let lit = self.lit(Hit::Unset(row.path));
            card.fill(r, 6.0, card.ink(if lit { 0.1 } else { 0.06 }));
            let middle = (a.y + b.y) / 2.0;
            let side = m.small() + 3.0;
            let icon = card.at(a.x + 10.0 + side / 2.0, middle);
            card.icon(Symbol::Undo, icon, side, card.accent(1.0));
            let at = card.at(a.x + 16.0 + side, middle);
            card.write("Reset", at, Align::Start, m.small(), card.accent(1.0));
        }
    }

    /// The room the rows show in, in the window, fading at its top while
    /// rows lie above it, and at its bottom while rows lie below, as far in
    /// as they do, so that the fade comes as the page leaves its ends.
    fn rows_window(&self, card: &Card, size: (f32, f32), run: &Run) -> Window {
        let [a, b] = self.view(size);
        let at = self.scrolled().at.clamp(0.0, run.most());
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

    /// In part `part`, on `[d0, d1]`: the animation of its motion the pointer
    /// was last on, under its name, and what it is set to and where. It
    /// fades in as another motion takes its place.
    fn draw_stage(
        &mut self,
        card: &mut Card,
        (part, [d0, d1]): (usize, [Point; 2]),
        (config, screen, changes): (&Config, (f32, f32), &Changes),
        now: Instant,
    ) {
        let Some((row, since)) = self.focused(part) else {
            return;
        };
        // Shown before the pointer was on any, its time starts now.
        let since = since.unwrap_or_else(|| {
            self.look_at(row, now);
            now
        });
        let time = now.saturating_duration_since(since).as_secs_f32();
        let card = &mut card.faint(smoothstep(0.0, 1.0, time / 0.25));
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
        let held = (self.held(row.path).map(Value::Number)).or_else(|| self.tried(row));
        demo::draw(
            card.scene, card.pen, r, row, config, screen, time, card.fade, held, before,
        );
    }

    /// A strip of the area's parts over the page, the one marked in the
    /// accent and brighter. A strip wider than its room slides to keep the
    /// tab marked in sight, and fades where it runs on.
    fn draw_tabs(&self, card: &mut Card, size: (f32, f32)) {
        if !self.tabbed() {
            return;
        }
        let (x0, x1) = self.column(size);
        let spans = self.spans();
        let slid = self.strip(size);
        let top = self.m.top();
        let line = rect(x0, top + self.m.tabs() - 1.0, x1, top + self.m.tabs());
        card.fill(line, 0.0, card.ink(0.08));
        let total = spans.last().map_or(0.0, |s| s.1);
        let beyond = (total - (x1 - x0) - slid).max(0.0);
        let window = Window {
            rect: [card.at(x0, top), card.at(x1, top + self.m.tabs())],
            fade: [slid.min(STRIP_FADE), 0.0, beyond.min(STRIP_FADE), 0.0],
        };
        let shown = card.scene.set_window(Some(window));
        let middle = top + self.m.tabs() / 2.0 - 1.0;
        let part = self.part_index();
        for (i, (tab, &(a, _))) in self.tabs().iter().zip(&spans).enumerate() {
            let ink = card.ink(emphasis(i == part, self.lit(Hit::Tab(i))));
            let x = x0 + a - slid + self.m.tab_pad();
            card.write(
                tab.name,
                card.at(x, middle),
                Align::Start,
                self.m.label(),
                ink,
            );
        }
        let (a, b) = mark(&spans, part);
        let under = rect(
            x0 + a + self.m.tab_pad() - slid,
            top + self.m.tabs() - 2.0,
            x0 + b - self.m.tab_pad() - slid,
            top + self.m.tabs(),
        );
        card.fill(under, 1.0, card.accent(1.0));
        card.scene.set_window(shown);
    }

    /// The heading of `part`'s section of the page, in `[a, b]`: its name,
    /// a step larger than its tab's; after it, on a widget's part, where the
    /// bar holds the widget, smaller and fainter, as a group's title; and a
    /// faint line on to the column's end, as under the strip.
    fn draw_section_heading(&self, card: &mut Card, part: &Part, [a, b]: [Point; 2]) {
        let middle = (a.y + b.y) / 2.0;
        let size = self.m.heading_text();
        let at = card.at(a.x, middle);
        card.write(part.name, at, Align::Start, size, card.ink(0.9));
        let mut end = a.x + card.pen.width(part.name, size);
        if let Some(widget) = whole_widget(part) {
            let (x, small) = (end + PATH_GAP, self.m.small());
            let words = (card.pen).fit_in(Family::Sans, &self.whereabouts(widget), b.x - x, small);
            let at = card.at(x, middle);
            card.write(&words, at, Align::Start, small, card.ink(0.45));
            end = x + card.pen.width(&words, small);
        }
        // Level with the middle of the name's capitals, which sit a little
        // above the middle of its line.
        let y = card.pen.capitals(middle, size).round();
        let start = end + self.m.tab_pad() * 2.0;
        if start < b.x {
            card.fill(rect(start, y, b.x, y + 1.0), 0.0, card.ink(0.08));
        }
    }
}

/// Draws on the window, whose top-left corner is `p0`, in tonish's pixels
/// from that corner, at the strength `fade`.
pub(super) struct Card<'a, 'b> {
    pub(super) scene: &'a mut Scene,
    pub(super) pen: &'a mut Pen<'b>,
    pub(super) p0: Point,
    pub(super) fade: f32,
    pub(super) m: Metrics,
}

impl<'b> Card<'_, 'b> {
    pub(super) fn at(&self, x: f32, y: f32) -> Point {
        Point::new(self.p0.x + x, self.p0.y + y)
    }

    /// At `alpha` of its strength, for what is drawn faint.
    pub(super) fn faint(&mut self, alpha: f32) -> Card<'_, 'b> {
        Card {
            scene: &mut *self.scene,
            pen: &mut *self.pen,
            p0: self.p0,
            fade: self.fade * alpha,
            m: self.m,
        }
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

    /// A plus at `c`, or without `plus` a minus, its arms `arm` long from
    /// the middle.
    pub(super) fn sign(&mut self, c: Point, arm: f32, plus: bool, color: Rgba) {
        let half = 0.6;
        self.fill(
            rect(c.x - arm, c.y - half, c.x + arm, c.y + half),
            half,
            color,
        );
        if plus {
            self.fill(
                rect(c.x - half, c.y - arm, c.x + half, c.y + arm),
                half,
                color,
            );
        }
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

    pub(super) fn icon(&mut self, symbol: Symbol, center: Point, side: f32, color: Rgba) {
        self.pen.icon(self.scene, symbol, center, side, color);
    }
}

/// How strongly the name of an area or a tab shows: chosen, under the
/// pointer, or neither.
fn emphasis(chosen: bool, lit: bool) -> f32 {
    match (chosen, lit) {
        (true, _) => 0.95,
        (false, true) => 0.8,
        (false, false) => 0.55,
    }
}

/// Where an arrow on row `p`'s first line stands down the window, `y` being
/// the middle of its box: on the capitals of that line's text, the label's
/// or a block's words', so that it reads level with them.
fn on_capitals(card: &mut Card, p: &Placed, y: f32) -> f32 {
    let text = if p.row.label.is_empty() {
        card.m.about_size()
    } else {
        card.m.label()
    };
    card.pen.capitals(card.p0.y + y, text)
}

/// The size a row's path is written at after its label.
pub(super) fn path_size(m: Metrics) -> f32 {
    m.about_size() - 1.5
}

/// After a row's label at `label`, its name in `config.luau`, faint, where
/// it ends short of `end`, the arrow's place, whether the arrow shows or
/// not, so that the path never runs into the control.
fn draw_path(card: &mut Card, p: &Placed, label: Point, end: f32) {
    if !shows_path(p.row) {
        return;
    }
    let path = p.row.path;
    let after = label.x + card.pen.width(p.row.label, card.m.label()) + PATH_GAP;
    let size = path_size(card.m);
    if after + card.pen.width(path, size) > end {
        return;
    }
    let ink = card.ink(0.4);
    let at = Point::new(after, label.y);
    card.pen
        .write(card.scene, path, at, Align::Start, size, ink);
}

/// What row `p` does, lighter than its label, in lines `words` wide from
/// `top` down.
pub(super) fn draw_said(card: &mut Card, p: &Placed, top: Point, words: f32) {
    if p.lines == 0 {
        return;
    }
    let lines = wrap(card.pen, p.row.about, words, card.m.about_size());
    for (k, line) in lines.iter().take(p.lines).enumerate() {
        let y = top.y + (k as f32 + 0.5) * card.m.about_line();
        let at = Point::new(top.x, y);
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

/// The side of a fold arrow's box.
pub(super) const CHEVRON: f32 = 14.0;

/// What the button beside a path's field says.
pub(super) const CHOOSE: &str = "Choose…";
/// What it says while the file chooser is open for it.
pub(super) const CHOOSING: &str = "Choosing…";

/// A fold arrow, as before a part of the memory in the About area: pointing
/// right while it is folded and down while open.
pub(super) fn chevron(open: bool) -> Symbol {
    if open {
        Symbol::ChevronDown
    } else {
        Symbol::ChevronRight
    }
}

/// `text` in lines no wider than `width` at `size`, broken between words.
pub(super) fn wrap(pen: &mut Pen, text: &str, width: f32, size: f32) -> Vec<String> {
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
