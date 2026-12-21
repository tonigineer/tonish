//! The app's pixels, which [`App::zoom`](crate::App::zoom) sets, in the
//! compositor's logical ones. Each edge is rounded rather than each length,
//! so that surfaces that meet in the app's pixels, such as a bar and the
//! card that hangs from it, or the frame's tiles, still meet: lengths
//! rounded each on its own would leave a gap or an overlap of a pixel
//! between them.

use smithay_client_toolkit::shell::wlr_layer::Anchor;

use super::outputs::zone_side;
use crate::app::{PopupSpec, SurfaceSpec, WindowSpec};

fn edge(at: i32, zoom: f32) -> i32 {
    (at as f32 * zoom).round() as i32
}

/// `length` from `from`, where both are measured from an edge of the
/// monitor.
fn length(from: i32, length: i32, zoom: f32) -> i32 {
    edge(from + length, zoom) - edge(from, zoom)
}

/// Along one axis of a layer surface: its size, with the margin of the
/// edge it is anchored to, where it is anchored to one only. Anchored to
/// both or neither, the compositor centres it, and only its length rounds.
fn along(size: u32, near: Option<i32>, zoom: f32) -> u32 {
    let size = size as i32;
    let zoomed = match near {
        Some(margin) => length(margin, size, zoom),
        None => edge(size, zoom),
    };
    // 0 leaves the length to the compositor, which a length that rounds
    // to nothing must not.
    if size > 0 { zoomed.max(1) as u32 } else { 0 }
}

pub(super) fn surface(spec: SurfaceSpec, zoom: f32) -> SurfaceSpec {
    if zoom == 1.0 {
        return spec;
    }
    let a = spec.anchor;
    let (top, right, bottom, left) = spec.margin;
    // The margin of the one edge of an axis the surface is anchored to.
    let near = |start: Anchor, end: Anchor, m_start: i32, m_end: i32| match (
        a.contains(start),
        a.contains(end),
    ) {
        (true, false) => Some(m_start),
        (false, true) => Some(m_end),
        _ => None,
    };
    let across = near(Anchor::LEFT, Anchor::RIGHT, left, right);
    let down = near(Anchor::TOP, Anchor::BOTTOM, top, bottom);
    // The compositor adds the margin of the edge the zone is kept along to
    // the zone, so the zone ends where the margin and it together end.
    let zone_from = zone_side(a).map(|i| [top, right, bottom, left][i]);
    // A zone of 0 would let the surface move out of the others' zones
    // instead of keeping one.
    let exclusive = match (spec.exclusive, zone_from) {
        (e, _) if e <= 0 => e,
        (e, Some(m)) => length(m, e, zoom).max(1),
        (e, None) => edge(e, zoom).max(1),
    };
    // Each band rounds by itself, as a margin does, rather than as a length
    // that has to end where something else begins: its outer end meets
    // nothing. Rounded as its margin is, a band no wider than its margin
    // stays so, which keeps that margin from going below 0.
    let (st, sr, sb, sl) = spec.shade;
    let band = |s: u32| edge(s as i32, zoom).max(0) as u32;
    // The part's edges round from the monitor's edge, as the box's do,
    // where the box is placed from the top or the left: from the right or
    // the bottom, or centred, the box's corner is the compositor's to place,
    // and the part rounds from that corner instead, a pixel off at most.
    let origin = |start: Anchor, end: Anchor, margin: i32| {
        if a.contains(start) && !a.contains(end) {
            margin
        } else {
            0
        }
    };
    let (ox, oy) = (
        origin(Anchor::LEFT, Anchor::RIGHT, left),
        origin(Anchor::TOP, Anchor::BOTTOM, top),
    );
    let through = spec.through.map(|(x, y, w, h)| {
        (
            edge(ox + x, zoom) - edge(ox, zoom),
            edge(oy + y, zoom) - edge(oy, zoom),
            length(ox + x, w, zoom),
            length(oy + y, h, zoom),
        )
    });
    SurfaceSpec {
        size: (
            along(spec.size.0, across, zoom),
            along(spec.size.1, down, zoom),
        ),
        exclusive,
        margin: (
            edge(top, zoom),
            edge(right, zoom),
            edge(bottom, zoom),
            edge(left, zoom),
        ),
        shade: (band(st), band(sr), band(sb), band(sl)),
        through,
        ..spec
    }
}

/// The popup is placed from the monitor's top left corner, and what is on
/// it from its own, so each is rounded from the monitor's corner too.
pub(super) fn popup(spec: PopupSpec, zoom: f32) -> PopupSpec {
    if zoom == 1.0 {
        return spec;
    }
    let (x, y) = spec.at;
    let on = |(px, py): (i32, i32)| (length(x, px, zoom), length(y, py, zoom));
    let (w, h) = on((spec.size.0 as i32, spec.size.1 as i32));
    PopupSpec {
        at: (edge(x, zoom), edge(y, zoom)),
        size: (w.max(1) as u32, h.max(1) as u32),
        input: (spec.input.iter())
            .map(|&(ix, iy, iw, ih)| {
                let (zx, zy) = on((ix, iy));
                (zx, zy, length(x + ix, iw, zoom), length(y + iy, ih, zoom))
            })
            .collect(),
        parent_at: on(spec.parent_at),
        ..spec
    }
}

/// A window has no place of its own, so only its lengths round, and none
/// to nothing.
pub(super) fn window(spec: WindowSpec, zoom: f32) -> WindowSpec {
    if zoom == 1.0 {
        return spec;
    }
    let on = |(w, h): (u32, u32)| {
        (
            edge(w as i32, zoom).max(1) as u32,
            edge(h as i32, zoom).max(1) as u32,
        )
    };
    WindowSpec {
        size: on(spec.size),
        least: on(spec.least),
        ..spec
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Layer, OutputId, SurfaceId};

    fn spec(anchor: Anchor, size: (u32, u32), margin: (i32, i32, i32, i32)) -> SurfaceSpec {
        SurfaceSpec {
            name: "panel",
            layer: Layer::Top,
            anchor,
            size,
            exclusive: 0,
            margin,
            shade: (0, 0, 0, 0),
            input: true,
            through: None,
            gpu: true,
        }
    }

    #[test]
    fn at_one_nothing_changes() {
        let bar = spec(Anchor::TOP, (600, 44), (3, 0, 0, 0));
        assert_eq!(surface(bar.clone(), 1.0), bar);
    }

    #[test]
    fn a_bar_along_the_top_keeps_its_zone_and_stretches_across() {
        let bar = SurfaceSpec {
            exclusive: 44,
            ..spec(
                Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
                (0, 44),
                (0, 0, 0, 0),
            )
        };
        let zoomed = surface(bar, 1.5);
        assert_eq!((zoomed.size, zoomed.exclusive), ((0, 66), 66));
    }

    #[test]
    fn a_bar_off_its_edge_ends_where_its_gap_and_thickness_end() {
        // 4 × 1.1 and 44 × 1.1 round down, and 48 × 1.1 up: rounded each on
        // its own, the bar would end at 52, a pixel short of the card.
        let bar = SurfaceSpec {
            exclusive: 44,
            ..spec(
                Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
                (0, 44),
                (4, 0, 0, 0),
            )
        };
        let zoomed = surface(bar, 1.1);
        assert_eq!((zoomed.margin.0, zoomed.size.1), (4, 49));
        assert_eq!(zoomed.exclusive, 49);
        let card = PopupSpec {
            parent: (OutputId(1), SurfaceId(0)),
            at: (100, 48),
            size: (560, 400),
            grab: true,
            on_demand: false,
            input: vec![(0, 0, 560, 400)],
            parent_at: (-100, -44),
        };
        let card = popup(card, 1.1);
        assert_eq!(card.at.1, 4 + 49);
        // The bar's top left corner on the monitor, from the card's.
        assert_eq!(card.at.1 + card.parent_at.1, 4);
    }

    /// Each band by itself, as the margins round, so that one no wider
    /// than its margin stays so.
    #[test]
    fn a_shade_grows_with_the_zoom() {
        let bar = SurfaceSpec {
            shade: (7, 7, 11, 7),
            ..spec(Anchor::TOP, (600, 44), (7, 0, 0, 0))
        };
        let zoomed = surface(bar, 1.5);
        assert_eq!(zoomed.shade, (11, 11, 17, 11));
        assert_eq!(zoomed.margin.0, 11);
    }

    #[test]
    fn tiles_that_meet_still_meet() {
        let tiles = [(0, 7), (7, 7), (14, 9)];
        let zoomed: Vec<_> = (tiles.iter())
            .map(|&(x, w)| surface(spec(Anchor::TOP | Anchor::LEFT, (w, 5), (0, 0, 0, x)), 1.3))
            .map(|s| (s.margin.3, s.size.0 as i32))
            .collect();
        for pair in zoomed.windows(2) {
            assert_eq!(pair[0].0 + pair[0].1, pair[1].0, "{zoomed:?}");
        }
    }

    #[test]
    fn a_surface_from_the_right_rounds_from_the_right() {
        let corner = spec(Anchor::BOTTOM | Anchor::RIGHT, (10, 10), (0, 5, 3, 0));
        let zoomed = surface(corner, 1.25);
        assert_eq!(zoomed.margin, (0, 6, 4, 0));
        // From 6.25 to 18.75 on the right, and from 3.75 to 16.25 below.
        assert_eq!(zoomed.size, (13, 12));
    }

    /// Its edges round from the monitor's edge, as the surface's do, so
    /// that a part reaching the surface's end still ends there.
    #[test]
    fn the_part_let_through_is_zoomed_with_the_surface() {
        let column = SurfaceSpec {
            through: Some((0, 30, 100, 20)),
            ..spec(Anchor::TOP | Anchor::LEFT, (100, 50), (3, 0, 0, 5))
        };
        let zoomed = surface(column, 1.25);
        // From 3.75 to 66.25 down the monitor, and the part from 41.25.
        assert_eq!((zoomed.margin.0, zoomed.size), (4, (125, 62)));
        assert_eq!(zoomed.through, Some((0, 37, 125, 25)));
        let (_, y, _, h) = zoomed.through.unwrap();
        assert_eq!(y + h, zoomed.size.1 as i32);
    }

    #[test]
    fn no_length_rounds_to_nothing() {
        let room = SurfaceSpec {
            exclusive: 1,
            ..spec(Anchor::LEFT, (1, 1), (0, 0, 0, 0))
        };
        let zoomed = surface(room, 0.4);
        assert_eq!((zoomed.size, zoomed.exclusive), ((1, 1), 1));
    }

    #[test]
    fn a_window_s_size_and_its_least_grow_with_the_zoom_and_never_to_nothing() {
        let window = WindowSpec {
            name: "settings",
            title: "settings".into(),
            size: (980, 700),
            least: (420, 1),
            mode: crate::app::WindowMode::Normal,
        };
        assert_eq!(super::window(window.clone(), 1.0), window);
        let zoomed = super::window(window.clone(), 1.5);
        assert_eq!((zoomed.size, zoomed.least), ((1470, 1050), (630, 2)));
        assert_eq!((zoomed.name, &zoomed.title), (window.name, &window.title));
        assert_eq!(super::window(window, 0.4).least, (168, 1));
    }

    #[test]
    fn what_takes_the_pointer_on_the_cards_grows_with_them() {
        let card = PopupSpec {
            parent: (OutputId(1), SurfaceId(0)),
            at: (10, 20),
            size: (100, 50),
            grab: false,
            on_demand: false,
            input: vec![(4, 6, 30, 10), (50, 0, 10, 10)],
            parent_at: (0, 0),
        };
        let zoomed = popup(card, 2.0);
        assert_eq!((zoomed.at, zoomed.size), ((20, 40), (200, 100)));
        assert_eq!(zoomed.input, [(8, 12, 60, 20), (100, 0, 20, 20)]);
    }
}
