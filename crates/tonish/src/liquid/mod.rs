//! Cards of liquid that hang from an edge: one grows out of the bar like a
//! drop, can be pulled off it, joined to it by a bridge of the same liquid
//! until that parts, left anywhere and docked again, to the bar or to any
//! other straight edge it is given, such as the frame's, and folds back into
//! the edge it hangs from, as pleama's cards do. Any panel that opens from the
//! bar can be one, with a size of its own.
//!
//! [`Edge`] is where an edge runs, and a [`Dock`] where along it a card may
//! hang. [`Card`] is a card's life on springs and under the pointer, [`Pose`]
//! is where it is and what its liquid is doing at one moment, and [`draw()`]
//! turns a pose into shapes, with the [`Look`] the settings give it.

pub(crate) mod badge;
mod card;
mod draw;
mod edge;
#[cfg(test)]
mod fixtures;
mod pose;

pub use card::Card;
// For the settings' animations, which show what the springs and the liquid do
// with the same sums.
pub(crate) use card::{
    ARRIVE, ARRIVE_AFTER, BOND, BREAK_WOBBLE, HANG, HANG_KICK, LANDED, LANDING_WOBBLE, LEAVE,
    RECOIL, shake, squash,
};
// For the notifications' column, which becomes the bar's island as a card
// does, on the same motion, and fills at the same point of its growth.
pub(crate) use card::{ISLAND_SHOWS, REACHING};
pub use draw::{Layers, Look, add, draw};
pub(crate) use draw::{Span, flare, wave};
pub(crate) use draw::{bar_shapes, drawn_box};
pub use edge::{Bar, Dock, Edge};
pub(crate) use edge::{along_across, flush_at, rest};
pub use pose::Pose;
pub(crate) use pose::held;
