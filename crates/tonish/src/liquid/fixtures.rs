//! The edges the liquid's tests hang cards from.

use engine::Side;

use super::Edge;

/// A card's width and height.
pub(super) const SIZE: (f32, f32) = (280.0, 180.0);

/// The edge of a bar 44 high along the top of a monitor 1920 × 1080,
/// straight all along.
pub(super) fn bar() -> Edge {
    Edge {
        side: Side::Below,
        edge: 44.0,
        overlap: 0.0,
        screen: (1920.0, 1080.0),
        straight: (0.0, 1920.0),
        bar: None,
    }
}

/// The left side of a frame 8 wide, with curves of 16 inside, below that
/// bar.
pub(super) fn left() -> Edge {
    Edge {
        side: Side::Right,
        edge: 8.0,
        straight: (60.0, 1056.0),
        ..bar()
    }
}

/// That frame's bottom.
pub(super) fn bottom() -> Edge {
    Edge {
        side: Side::Above,
        edge: 1072.0,
        straight: (24.0, 1896.0),
        ..bar()
    }
}
