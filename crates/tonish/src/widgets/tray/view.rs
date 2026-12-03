//! What the tray's panel shows, how far the apps under the chevron have
//! slid out onto the bar, and the icon dragged, kept here rather than in
//! the widget, which a settings change makes anew, as the switch in an
//! app's menu and a drop do: the panel shows on, and so does the menu it
//! waits to show. One for every monitor's tray, as there is one card for a
//! widget's panel, and one pointer to drag with.

use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use renderer::Point;

use super::SLIDE;
use super::menu::Open;
use crate::motion::ease;
use crate::sync::lock;
use crate::widgets::Held;

/// What the panel holds: the apps under the chevron, or an app's menu.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Showing {
    Grid,
    Menu(Open),
}

/// The apps under the chevron sliding out onto the bar, or back: from
/// which share of the way out, since when, and whether out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slide {
    from: f32,
    since: Instant,
    pub(super) out: bool,
}

impl Slide {
    /// How far out they are, from 0, under the chevron, to 1.
    pub(super) fn share(&self) -> f32 {
        let to = if self.out { 1.0 } else { 0.0 };
        let t = self.since.elapsed().as_secs_f32() / SLIDE;
        self.from + (to - self.from) * ease(t)
    }

    pub(super) fn moving(&self) -> bool {
        self.since.elapsed().as_secs_f32() < SLIDE
    }
}

/// Where a dragged icon was taken: on the bar, this far along it from the
/// widget's middle, or at this point on the panel under the chevron.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Taken {
    Bar(f32),
    Grid(Point),
}

/// Where a dragged icon would land, let go now: among the bar's icons, or
/// those under the chevron, before the one at that place of those left
/// once it is taken out; or nowhere, which changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Where {
    Bar(usize),
    Hidden(usize),
    Away,
}

/// An icon held, from the press on it until the button goes up: a click,
/// until it has moved, and dragged from then on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drag {
    /// The app's item, by its key.
    pub(super) key: String,
    pub(super) taken: Taken,
    /// Moved past [`DRAG`](super::DRAG) from where it was taken, or off
    /// what it was taken from.
    pub(super) moved: bool,
    pub(super) at: Held,
    pub(super) to: Where,
}

impl Drag {
    pub(super) fn new(key: String, taken: Taken) -> Self {
        let at = match taken {
            Taken::Bar(along) => Held::Bar(along),
            // The panel's rect is only read as the pointer moves.
            Taken::Grid(at) => Held::Panel(at, [at; 2]),
        };
        Self {
            key,
            taken,
            moved: false,
            at,
            to: Where::Away,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct View {
    /// What the panel shows, while it does.
    pub(super) showing: Option<Showing>,
    /// What another press asked for while the panel shows: the shell closes
    /// that panel first, which would forget it, so it waits here until
    /// then.
    pub(super) next: Option<Showing>,
    /// Since the chevron was first clicked with the apps under it opening
    /// on the bar.
    pub(super) slide: Option<Slide>,
    pub(super) drag: Option<Drag>,
}

impl View {
    /// What the panel shows, or is about to.
    pub(super) fn shown(&self) -> Option<&Showing> {
        self.next.as_ref().or(self.showing.as_ref())
    }

    /// Whether the panel shows what hangs from the chevron: the grid, or a
    /// menu opened from it.
    pub(super) fn hangs_from_chevron(&self) -> bool {
        match &self.showing {
            Some(Showing::Grid) => true,
            Some(Showing::Menu(o)) => o.in_grid,
            None => false,
        }
    }

    /// Asked for while the panel shows `showing`, or with nothing showing.
    pub(super) fn ask(&mut self, showing: Showing) {
        if self.showing.is_some() {
            self.next = Some(showing);
        } else {
            self.showing = Some(showing);
        }
    }

    /// How far the apps under the chevron are out on the bar.
    pub(super) fn slid(&self) -> f32 {
        self.slide.map_or(0.0, |s| s.share())
    }

    /// Whether the apps under the chevron are out on the bar, or on their
    /// way.
    pub(super) fn out(&self) -> bool {
        self.slide.is_some_and(|s| s.out)
    }

    /// Slides the apps under the chevron out, or back, from where they are,
    /// as a click mid-way turns them round.
    pub(super) fn turn(&mut self) {
        self.slide = Some(Slide {
            from: self.slid(),
            since: Instant::now(),
            out: !self.out(),
        });
    }

    /// The panel closed: what waited shows, if anything did.
    pub(super) fn closed(&mut self) {
        self.showing = self.next.take();
    }

    /// The menus showing and waiting, with what the tray's thread read
    /// since.
    pub(super) fn catch_up(&mut self) {
        for slot in [&mut self.showing, &mut self.next] {
            if let Some(Showing::Menu(o)) = slot {
                o.catch_up();
            }
        }
    }
}

static VIEW: Mutex<View> = Mutex::new(View {
    showing: None,
    next: None,
    slide: None,
    drag: None,
});

pub(super) fn view() -> MutexGuard<'static, View> {
    lock(&VIEW)
}
