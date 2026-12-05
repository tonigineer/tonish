//! Where a surface's edge that the shell places lands on the monitor at
//! tonish's `scale`. The shell places surfaces on whole pixels of its own,
//! and the engine rounds each edge to a whole logical pixel at the zoom
//! (`engine`'s `wayland/zoom.rs`), so that an edge lands up to half a
//! logical pixel from where the shell put it. What is drawn against a
//! surface's edge, or hangs from another surface's, has to follow the edge
//! to where it lands: drawn where the shell put it, it leaves a seam where
//! two surfaces meet, a row of what lies under them, or of a line one of
//! them draws.

use renderer::Point;

/// Where an edge at `v`, in the app's pixels, lands at `zoom` logical
/// pixels to one of the app's, in the app's pixels. A fractional `v` is
/// placed on its nearest whole pixel first, as the frame's tiles are. At
/// 1.35, an edge at 22 lands on 30 logical pixels, 22.22 of the app's.
pub(crate) fn landed(v: f32, zoom: f32) -> f32 {
    (v.round() * zoom).round() / zoom
}

/// As [`landed`], for a corner, such as a surface's top left.
pub(crate) fn point(p: Point, zoom: f32) -> Point {
    Point::new(landed(p.x, zoom), landed(p.y, zoom))
}

/// The box of the app's whole pixels that covers `[p0, p1]` wherever the
/// engine lands its edges at `zoom`. Rounded out to whole pixels alone, an
/// edge could still land up to half a logical pixel back inside: at 1.25,
/// a column asked for from 22 to cover a bar's line from there landed at
/// 22.4, and a row of the line showed across it.
pub(crate) fn covering([p0, p1]: [Point; 2], zoom: f32) -> [Point; 2] {
    let low = |v: f32| {
        let w = v.floor();
        if landed(w, zoom) > v { w - 1.0 } else { w }
    };
    let high = |v: f32| {
        let w = v.ceil();
        if landed(w, zoom) < v { w + 1.0 } else { w }
    };
    [
        Point::new(low(p0.x), low(p0.y)),
        Point::new(high(p1.x), high(p1.y)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_lands_on_the_logical_pixel_the_engine_rounds_it_to() {
        // 22 × 1.35 = 29.7, on 30; 18 × 1.25 = 22.5, on 23.
        assert!((landed(22.0, 1.35) - 30.0 / 1.35).abs() < 1e-4);
        assert_eq!(landed(18.0, 1.25), 18.4);
        // Placed on a whole pixel of the app's first, as the shell asks.
        assert_eq!(landed(17.6, 1.25), 18.4);
        assert_eq!(landed(24.0, 1.0), 24.0);
    }

    #[test]
    fn a_box_of_whole_pixels_covers_what_it_is_asked_to_wherever_it_lands() {
        // From 22, at 1.25, a surface lands on 22.4: from 21, on 20.8.
        let asked = [Point::new(22.0, 22.0), Point::new(40.0, 40.0)];
        let [p0, p1] = covering(asked, 1.25);
        assert_eq!((p0, p1), (Point::new(21.0, 21.0), Point::new(40.0, 40.0)));
        let [q0, q1] = [p0, p1].map(|p| point(p, 1.25));
        assert!(q0.x <= 22.0 && q0.y <= 22.0 && q1.x >= 40.0 && q1.y >= 40.0);
        let fractions = [Point::new(3.3, 3.3), Point::new(9.6, 9.6)];
        assert_eq!(
            covering(fractions, 1.0),
            [Point::new(3.0, 3.0), Point::new(10.0, 10.0)]
        );
    }
}
