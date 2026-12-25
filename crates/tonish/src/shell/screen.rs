use engine::{Layer, SurfaceId, SurfaceSpec};
use renderer::Point;

use crate::config::{self, Config};
use crate::fonts::Fonts;
use crate::frame::{self, Frame, Tile};
use crate::panel::{self, Anchor, Component, Panel};
use crate::widgets::{self, Fit, launcher};

pub struct Screen {
    /// Drawn in tiles on surfaces of their own, under the panels, with the
    /// bar's body.
    pub frame: Option<Frame>,
    pub panels: Vec<Panel>,
    /// Every widget with a panel that the bar doesn't hold, whose panel a
    /// message opens all the same. Their symbols show nowhere, and what
    /// gathers their figures starts only while their panels show
    /// (`Shell::wanting`).
    pub unheld: Vec<Component>,
    pub corners: config::Corners,
}

/// A monitor's edges, in CSS's order, which Hyprland's gaps come in too.
const EDGES: [Anchor; 4] = [Anchor::Top, Anchor::Right, Anchor::Bottom, Anchor::Left];

/// What one of a monitor's surfaces shows.
#[derive(Clone, Copy)]
pub enum Piece<'a> {
    /// A part of the frame.
    Tile(Tile),
    Panel(&'a Panel),
    /// Keeps this many logical pixels along this edge free of windows, for
    /// the frame and what sits inside it, and shows nothing.
    Room(Anchor, f32),
    /// One of the monitor's corners, by the way into the monitor from it.
    Corner((f32, f32), config::Corners),
}

impl Screen {
    /// What the settings make of a monitor `screen` large, in logical
    /// pixels, at `scale` physical pixels to one, exactly.
    pub fn new(config: &Config, screen: (f32, f32), scale: f32, fonts: &mut Fonts) -> Self {
        let panels = panel::layout(config, screen, scale, fonts);
        let held: Vec<_> = (panels.iter().flat_map(|p| &p.components))
            .filter_map(Component::widget)
            .map(|w| w.name())
            .collect();
        // Made with the bar, as the widgets would be, so that logind is
        // asked what the machine can do before the key that opens the power
        // menu is pressed, and the menu opens with the entries logind keeps.
        // No other widget starts anything as it is made.
        let fit = Fit::new(config.bar.orientation, config.bar.thickness);
        let unheld = (widgets::KINDS.iter().map(|k| k.name))
            .filter(|name| !held.contains(name))
            .filter_map(|name| panel::component(name, config, fit, fonts))
            .filter(|c| c.widget().is_some_and(|w| w.has_panel()))
            .collect();
        launcher::configure(&config.launcher, fit);
        Screen {
            frame: Frame::new(config, scale),
            panels,
            unheld,
            corners: config.corners,
        }
    }

    /// Tells the widgets that show what is on one monitor which it is.
    pub fn on_monitor(&mut self, name: &str) {
        let held = self.panels.iter_mut().flat_map(|p| &mut p.components);
        for c in held.chain(&mut self.unheld) {
            match c {
                Component::Workspaces(w) => w.set_monitor(name),
                Component::Layout(l) => l.set_monitor(name),
                Component::Brightness(b) => b.set_monitor(name),
                _ => {}
            }
        }
    }

    /// The bar: the first panel along an edge, as the frame takes it, and
    /// the one panel that hides.
    pub fn bar(&self) -> Option<&Panel> {
        self.panels.iter().find(|p| p.along_edge())
    }

    pub fn bar_mut(&mut self) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|p| p.along_edge())
    }

    /// The surface of [`Screen::bar`].
    pub fn bar_surface(&self, screen: (f32, f32)) -> Option<SurfaceId> {
        let index = self.panels.iter().position(Panel::along_edge)?;
        self.panel_surface(screen, index)
    }

    /// The panel that is surface `surface`, if it is one.
    pub fn panel(&self, screen: (f32, f32), surface: SurfaceId) -> Option<&Panel> {
        match self.pieces(screen).get(surface.0).copied() {
            Some(Piece::Panel(p)) => Some(p),
            _ => None,
        }
    }

    /// The place among the panels of the panel that is surface `surface`.
    pub fn panel_index(&self, screen: (f32, f32), surface: SurfaceId) -> Option<usize> {
        let p = self.panel(screen, surface)?;
        self.panels.iter().position(|q| std::ptr::eq(q, p))
    }

    /// The surface of the panel at place `index` among the panels.
    pub fn panel_surface(&self, screen: (f32, f32), index: usize) -> Option<SurfaceId> {
        let panel = self.panels.get(index)?;
        (self.pieces(screen).iter())
            .position(|piece| matches!(piece, Piece::Panel(p) if std::ptr::eq(*p, panel)))
            .map(SurfaceId)
    }

    /// The frame and the bar as one shape, and the tiles it is drawn in, on
    /// a monitor `screen` large.
    pub fn layout(&self, screen: (f32, f32)) -> Option<frame::Layout> {
        let f = self.frame.as_ref()?;
        Some(frame::Layout::new(screen, f, &self.panels))
    }

    /// The room kept for windows along each edge, in tonish's pixels, in
    /// CSS's order (top, right, bottom, left), with the bar at its own
    /// depth, as it keeps it unless it has hidden.
    pub fn room(&self) -> [f32; 4] {
        EDGES.map(|edge| self.kept(edge, true))
    }

    /// The room the panels along `edge` keep for windows there, and the
    /// frame, in tonish's pixels: with the bar `shown`, as at its own depth
    /// rather than the room it keeps now. Without a frame, each panel keeps
    /// its own, which the compositor stacks.
    fn kept(&self, edge: Anchor, shown: bool) -> f32 {
        let inside: f32 = (self.panels.iter())
            .filter(|p| p.anchor == edge && p.along_edge())
            .map(|p| {
                let depth = if shown { p.own_depth() } else { p.room_depth() };
                p.inset() + p.gap + depth
            })
            .sum();
        // At least the frame and its line, which a panel without a gap
        // covers.
        (self.frame.as_ref()).map_or(inside, |f| f.inner_edge().max(inside))
    }

    /// In the order the engine makes their surfaces, which is also the
    /// order they stack in: the frame first, under the panels. The shell's
    /// own surfaces, such as the figures in the corner, come after these.
    pub fn pieces(&self, screen: (f32, f32)) -> Vec<Piece<'_>> {
        let mut pieces: Vec<_> = (self.layout(screen))
            .map(|l| l.tiles.into_iter().map(Piece::Tile).collect())
            .unwrap_or_default();
        pieces.extend(self.panels.iter().map(Piece::Panel));
        if self.frame.is_some() {
            for edge in EDGES {
                let room = self.kept(edge, false);
                if room > 0.0 {
                    pieces.push(Piece::Room(edge, room));
                }
            }
        }
        if self.corners.radius > 0.0 {
            for toward in frame::CORNERS {
                pieces.push(Piece::Corner(toward, self.corners));
            }
        }
        pieces
    }
}

impl Piece<'_> {
    pub fn surface(&self, screen: (f32, f32)) -> SurfaceSpec {
        let (t, b, l, r) = (
            engine::Anchor::TOP,
            engine::Anchor::BOTTOM,
            engine::Anchor::LEFT,
            engine::Anchor::RIGHT,
        );
        match *self {
            Piece::Panel(p) => p.surface(screen),
            // From the monitor's corner: with an exclusive zone of -1, no
            // room another surface keeps moves it.
            // Its edges rounded, rather than its corner and size cut short:
            // at a scale, the monitor's far edges are a fraction, and the
            // tiles along them would stop a pixel short of it. On the
            // frame's grid, in logical pixels, which its edges are whole
            // ones of.
            Piece::Tile(tile) => {
                let zoom = tile.logical.unwrap_or(1.0);
                let [p0, p1] =
                    (tile.rect).map(|p| Point::new((p.x * zoom).round(), (p.y * zoom).round()));
                SurfaceSpec {
                    name: "frame",
                    layer: Layer::Top,
                    anchor: t | l,
                    size: ((p1.x - p0.x) as u32, (p1.y - p0.y) as u32),
                    exclusive: -1,
                    margin: (p0.y as i32, 0, 0, p0.x as i32),
                    shade: (0, 0, 0, 0),
                    input: false,
                    through: None,
                    gpu: false,
                    logical: tile.logical.is_some(),
                }
            }
            // One pixel: the room it keeps doesn't depend on its size.
            Piece::Room(edge, room) => SurfaceSpec {
                name: "room",
                layer: Layer::Top,
                anchor: edge.into(),
                size: (1, 1),
                exclusive: room.ceil() as i32,
                margin: (0, 0, 0, 0),
                shade: (0, 0, 0, 0),
                input: false,
                through: None,
                gpu: false,
                logical: false,
            },
            // On the top layer, which goes under a fullscreen window by
            // itself, made after the frame and the panels so that they lie
            // over them. The overlay layer shows over such a window, and a
            // surface there that shows even nothing keeps Hyprland from
            // passing the window straight to the monitor (its
            // `solitaryBlockedBy` says "other overlays").
            Piece::Corner((x, y), c) => {
                let side = c.radius.ceil() as u32;
                SurfaceSpec {
                    name: "corner",
                    layer: if c.over_fullscreen {
                        Layer::Overlay
                    } else {
                        Layer::Top
                    },
                    anchor: (if x > 0.0 { l } else { r }) | (if y > 0.0 { t } else { b }),
                    size: (side, side),
                    exclusive: -1,
                    margin: (0, 0, 0, 0),
                    shade: (0, 0, 0, 0),
                    input: false,
                    through: None,
                    gpu: false,
                    logical: false,
                }
            }
        }
    }
}
