use engine::{Layer, Side};
use renderer::{Point, Shape};

use super::*;
use crate::frame;
use crate::testing::covered;

fn layout(text: &str) -> frame::Layout {
    let shell = shell_on_dp1(text);
    let screen = &shell.monitor(OutputId(1)).unwrap().screen;
    screen.layout((1920.0, 1080.0)).unwrap()
}

/// Whether the frame with the bar is solid at `x`, `y` on the monitor.
fn solid(l: &frame::Layout, x: f32, y: f32) -> bool {
    l.rim.distance(Point::new(x, y)) < 0.0
}

/// The point of drawing the frame in tiles: none drawn twice, which a
/// translucent colour would show, and none left out.
#[test]
fn the_frame_s_tiles_never_overlap_and_cover_all_of_it() {
    for text in [
        "return { frame = { width = 8, inverse_radius = 16 } }",
        "return { bar = { gap = 6 }, frame = { width = 8, inverse_radius = 16 } }",
        "return { bar = { length = 1000, inverse_radius = 14 }, frame = { width = 8 } }",
        "return { bar = { length = 1000, gap = 4 }, frame = { width = 8 } }",
        "return { bar = { orientation = Orientation.Vertical }, \
         frame = { width = 10, inverse_radius = 12 } }",
        "return { frame = { inverse_radius = 20 } }",
        "return { bar = { length = 1536, thickness = 32 }, \
         frame = { width = 32, inverse_radius = 10 } }",
        "return { bar = { length = 1000, thickness = 20, inverse_radius = 6 }, \
         frame = { width = 32, inverse_radius = 10 } }",
        "return { bar = { length = 1000, gap = 4 }, frame = { width = 8, inverse_radius = 30 } }",
        "return { bar = { length = 1900, inverse_radius = 4 }, \
         frame = { width = 8, inverse_radius = 30 } }",
        // With the tiles that hold only the glow, beside the others.
        "return { border = 2, border_glow = { width = 12 }, \
         frame = { width = 8, inverse_radius = 16 } }",
        "return { border = 3, border_glow = { width = 32 }, \
         bar = { length = 1000, gap = 4 }, frame = { width = 8, inverse_radius = 30 } }",
    ] {
        let l = layout(text);
        let rects: Vec<_> = l.tiles.iter().chain(&l.bar).map(|t| t.rect).collect();
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                let w = a[1].x.min(b[1].x) - a[0].x.max(b[0].x);
                let h = a[1].y.min(b[1].y) - a[0].y.max(b[0].y);
                assert!(w <= 0.0 || h <= 0.0, "{text}: {a:?} and {b:?} overlap");
            }
        }
        for y in (0..1080).step_by(3) {
            for x in (0..1920).step_by(3) {
                let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                if solid(&l, x, y) {
                    let inside = |r: &[Point; 2]| {
                        (r[0].x..r[1].x).contains(&x) && (r[0].y..r[1].y).contains(&y)
                    };
                    assert!(rects.iter().any(inside), "{text}: ({x}, {y}) in no tile");
                }
            }
        }
    }
}

#[test]
fn the_frame_s_tiles_come_first_keep_no_room_and_stay_on_the_cpu() {
    let mut shell = shell_on_dp1("return { frame = { width = 8 } }");
    let names = names(&mut shell);
    assert_eq!(
        names,
        [
            "frame",
            "frame",
            "frame",
            "panel",
            "room",
            "room",
            "room",
            "room",
            "hud",
            "indicator-edge"
        ]
    );
    let specs = shell.surfaces(&output(1, "DP-1"));
    // The bottom, under the bar along the top: its whole width.
    let bottom = &specs[0];
    assert_eq!(bottom.anchor, engine::Anchor::TOP | engine::Anchor::LEFT);
    assert_eq!((bottom.size, bottom.margin), ((1920, 8), (1072, 0, 0, 0)));
    for s in specs.iter().filter(|s| s.name != "hud") {
        assert!(!s.gpu, "{}", s.name);
    }
    for s in specs.iter().filter(|s| s.name == "frame") {
        assert_eq!((s.exclusive, s.input), (-1, false));
    }
    // Without a gap, at the monitor's edge in the frame's place,
    // keeping no room itself.
    let bar = &specs[3];
    assert_eq!(
        (bar.size, bar.exclusive, bar.margin),
        ((0, 44), -1, (0, 0, 0, 0))
    );
    let rooms: Vec<_> = specs[4..8]
        .iter()
        .map(|s| (s.anchor, s.exclusive))
        .collect();
    let (t, r, b, l) = (
        engine::Anchor::TOP,
        engine::Anchor::RIGHT,
        engine::Anchor::BOTTOM,
        engine::Anchor::LEFT,
    );
    assert_eq!(rooms, [(t, 44), (r, 8), (b, 8), (l, 8)]);
}

#[test]
fn with_a_gap_the_bar_sits_inside_the_frame() {
    let mut shell = shell_on_dp1("return { bar = { gap = 6 }, frame = { width = 8 } }");
    let specs = shell.surfaces(&output(1, "DP-1"));
    let bar = specs.iter().find(|s| s.name == "panel").unwrap();
    assert_eq!(bar.margin, (14, 8, 0, 8));
    let room = specs.iter().find(|s| s.name == "room").unwrap();
    assert_eq!((room.anchor, room.exclusive), (engine::Anchor::TOP, 58));
}

/// A shorter bar inside a frame is placed from the monitor's left rather
/// than centred by the compositor, which at a zoom rounds a half pixel up
/// on one monitor and down on another, so that its ends meet the tiles
/// beside it on every monitor; one along a vertical edge, from the top.
#[test]
fn a_shorter_bar_inside_a_frame_is_placed_where_the_tiles_beside_it_end() {
    let (t, l) = (engine::Anchor::TOP, engine::Anchor::LEFT);
    for (text, anchor) in [
        (
            "return { bar = { length = 1001 }, frame = { width = 8 } }",
            t | l,
        ),
        (
            "return { bar = { length = 601, orientation = Orientation.Vertical }, \
             frame = { width = 8 } }",
            l | t,
        ),
    ] {
        let mut shell = shell_on_dp1(text);
        let specs = shell.surfaces(&output(1, "DP-1"));
        let bar = specs.iter().find(|s| s.name == "panel").unwrap();
        assert_eq!(bar.anchor, anchor, "{text}");
        let vertical = text.contains("Vertical");
        let (start, length) = if vertical {
            (bar.margin.0, bar.size.1)
        } else {
            (bar.margin.3, bar.size.0)
        };
        let end = (start + length as i32) as f32;
        let start = start as f32;
        let tiles = layout(text).tiles;
        let along = |t: &frame::Tile| {
            if vertical {
                (t.rect[0].y, t.rect[1].y)
            } else {
                (t.rect[0].x, t.rect[1].x)
            }
        };
        assert!(tiles.iter().any(|t| along(t).1 == start), "{text}: {start}");
        assert!(tiles.iter().any(|t| along(t).0 == end), "{text}: {end}");
    }
    let mut shell = shell_on_dp1("return { bar = { length = 1001 } }");
    let specs = shell.surfaces(&output(1, "DP-1"));
    let bar = specs.iter().find(|s| s.name == "panel").unwrap();
    assert_eq!((bar.anchor, bar.margin.3), (t, 0), "without a frame");
}

/// On the top layer, which a fullscreen window covers, so that Hyprland
/// can pass the window straight to the monitor; on the overlay layer when
/// they are to show over it.
#[test]
fn the_corners_are_on_the_top_layer_and_as_large_as_a_corner() {
    let mut shell = shell_on_dp1("return { corners = { radius = 12 } }");
    let specs = shell.surfaces(&output(1, "DP-1"));
    let corners: Vec<_> = specs.iter().filter(|s| s.name == "corner").collect();
    assert_eq!(corners.len(), 4);
    for c in &corners {
        let got = (c.layer, c.size, c.exclusive, c.input, c.gpu);
        assert_eq!(got, (Layer::Top, (12, 12), -1, false, false));
    }
    let settings = "return { corners = { radius = 12, over_fullscreen = true } }";
    let specs = shell_on_dp1(settings).surfaces(&output(1, "DP-1"));
    let over = specs.iter().filter(|s| s.name == "corner");
    assert!(over.map(|c| c.layer).eq([Layer::Overlay; 4]));
    // Without a frame, the bar keeps its room itself, and draws itself.
    assert_eq!((specs[0].name, specs[0].exclusive), ("panel", 44));
    // The corner at the top left: black at the monitor's corner, nothing
    // inside the curve.
    let si = specs.iter().position(|s| s.name == "corner").unwrap();
    let scene = paint(&mut shell, On::Surface(OutputId(1), SurfaceId(si)));
    assert!(covered(&scene, 0.5, 0.5) && !covered(&scene, 11.0, 11.0));
}

#[test]
fn the_frame_runs_along_every_edge() {
    let l = layout("return { frame = { width = 8 } }");
    assert!(solid(&l, 4.0, 500.0) && !solid(&l, 12.0, 500.0));
    assert!(solid(&l, 1916.0, 500.0) && solid(&l, 900.0, 1076.0));
    // Square inside, at the bottom left.
    assert!(!solid(&l, 9.0, 1071.0));
}

#[test]
fn the_frame_s_inside_corners_curve_with_its_inverse_radius() {
    let text = "return { bar = { length = 1000 }, frame = { width = 8, inverse_radius = 16 } }";
    let l = layout(text);
    // At the bottom left, and at the top left beside the shorter bar.
    assert!(solid(&l, 9.0, 1071.0) && !solid(&l, 8.0 + 16.0, 1072.0 - 16.0));
    assert!(solid(&l, 9.0, 9.0) && !solid(&l, 8.0 + 16.0, 8.0 + 16.0));
}

/// The edges a card on DP-1 may dock to: side, where across,
/// and where straight along.
fn docks(text: &str) -> Vec<(Side, f32, (f32, f32))> {
    let mut shell = shell_on_dp1(text);
    let si = panel_surface(&mut shell);
    // Small enough to fit beside a shorter bar too.
    let place = shell.place(OutputId(1), si, (280.0, 180.0));
    (place.unwrap().docks.iter())
        .map(|d| (d.edge.side, d.edge.edge, d.edge.straight))
        .collect()
}

#[test]
fn a_card_docks_to_the_bar_and_the_frame_s_sides_inside_its_curves() {
    let framed = docks("return { frame = { width = 8, inverse_radius = 16 } }");
    assert_eq!(
        framed,
        [
            (Side::Below, 44.0, (24.0, 1896.0)),
            (Side::Above, 1072.0, (24.0, 1896.0)),
            (Side::Right, 8.0, (60.0, 1056.0)),
            (Side::Left, 1912.0, (60.0, 1056.0)),
        ]
    );
    // A bar no thicker than the frame runs on into it as one edge.
    let text = "return { bar = { length = 1536, thickness = 32 }, \
                frame = { width = 32, inverse_radius = 10 } }";
    assert_eq!(
        docks(text)[..2],
        [
            (Side::Below, 32.0, (42.0, 1878.0)),
            (Side::Above, 1048.0, (42.0, 1878.0)),
        ]
    );
}

#[test]
fn without_a_frame_a_card_docks_to_the_monitor_s_edges_beside_the_bar() {
    // The bar's surface from 446 to 1474, with its curves.
    let text = "return { bar = { length = 1000, inverse_radius = 14 }, corners = { radius = 12 } }";
    assert_eq!(
        docks(text)[1..],
        [
            (Side::Below, 0.0, (12.0, 446.0)),
            (Side::Below, 0.0, (1474.0, 1908.0)),
            (Side::Above, 1080.0, (12.0, 1908.0)),
            (Side::Right, 0.0, (12.0, 1068.0)),
            (Side::Left, 1920.0, (12.0, 1068.0)),
        ]
    );
}

#[test]
fn each_tile_draws_its_own_part_where_it_is() {
    let mut shell = shell_on_dp1("return { frame = { width = 8 } }");
    // The left side, under the bar: from 44 down to the bottom side.
    let specs = shell.surfaces(&output(1, "DP-1"));
    let si = specs
        .iter()
        .position(|s| s.name == "frame" && s.margin == (44, 0, 0, 0))
        .unwrap();
    assert_eq!(specs[si].size, (8, 1080 - 44 - 8));
    let scene = paint(&mut shell, On::Surface(OutputId(1), SurfaceId(si)));
    assert!(covered(&scene, 4.0, 10.0) && !covered(&scene, 9.0, 10.0));
}

#[test]
fn a_bar_that_spans_the_frame_curves_into_it_below() {
    let l = layout("return { frame = { width = 8, inverse_radius = 16 } }");
    // The bar's body, in the frame's place along the top.
    assert!(solid(&l, 500.0, 30.0) && !solid(&l, 500.0, 46.0));
    // Where its far side meets the frame's left side.
    assert!(solid(&l, 9.0, 45.0));
    assert!(!solid(&l, 8.0 + 16.0, 44.0 + 16.0));
    // The bar's own surface draws its part, the whole of it in the
    // bar's colour.
    assert_eq!(l.bar.len(), 1);
    assert!(l.bar[0].bar);
}

#[test]
fn a_shorter_bar_hangs_from_the_frame_with_its_own_curves() {
    let text = "return { bar = { length = 600, inverse_radius = 14 }, frame = { width = 8 } }";
    let l = layout(text);
    // The bar from 660 to 1260, 44 from the monitor's edge, and the
    // frame's top side running on beside it.
    assert!(solid(&l, 900.0, 30.0) && solid(&l, 300.0, 4.0));
    assert!(!solid(&l, 300.0, 12.0));
    // Curving out into the frame at its ends, in the frame's colour.
    assert!(solid(&l, 659.0, 9.0));
    assert!(!solid(&l, 659.0 - 14.0, 8.0 + 14.0));
    let colours: Vec<_> = l.bar.iter().map(|t| t.bar).collect();
    assert_eq!(colours, [false, true, false]);
}

#[test]
fn a_card_hangs_from_the_bar_in_the_frame() {
    let open = |text: &str| {
        let mut shell = panel_opening_on(text);
        play(&mut shell, 1.0);
        card(&shell).1
    };
    assert_eq!(open("return { frame = { width = 8 } }"), 44);
    // Below the bar's far side, 8 + 6 + 44 down.
    let gap = "return { bar = { gap = 6 }, frame = { width = 8 } }";
    assert_eq!(open(gap), 58);
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const NOTHING: [u8; 4] = [0; 4];

/// A bar too short to span the monitor, which the popup draws while a panel
/// hangs from it, from 10 to 1910: past the curves at the corners, and
/// under the corners' own surfaces.
#[test]
fn an_open_panel_keeps_the_corners_where_its_bar_reaches_them() {
    let text = clock_and("corners = { radius = 40 }, bar = { length = 1900, inverse_radius = 0 }");
    let mut shell = panel_opening_on(&text);
    play(&mut shell, 1.5);
    let px = popup_pixels(&mut shell, &[(11, 1), (1908, 1), (30, 30)]);
    assert_eq!(px[..2], [BLACK, BLACK]);
    assert_ne!(px[2], BLACK, "the bar inside the curve");
}

#[test]
fn a_panel_away_from_the_corners_adds_nothing_to_them() {
    let mut shell = panel_opening_on(&clock_and("corners = { radius = 12 }"));
    play(&mut shell, 1.5);
    let corners = [(0, 0), (1919, 0), (0, 1079), (1919, 1079)];
    assert_eq!(popup_pixels(&mut shell, &corners), [NOTHING; 4]);
    let mut square = panel_opening_on(&clock_and(""));
    play(&mut square, 1.5);
    let count = |shell: &mut Shell| paint(shell, POPUP).shapes.len();
    assert_eq!(count(&mut shell), count(&mut square), "no shape at all");
}

/// On a monitor that shows a window in fullscreen, the frame's tiles and
/// the corners draw nothing, rather than go, which would make the surfaces
/// after them anew, over the window on Hyprland; they are drawn again as
/// the window comes and goes, and with `over_fullscreen` they stay.
#[test]
fn a_fullscreen_window_leaves_out_the_frame_and_the_corners() {
    let frame_on = |over: bool| {
        format!(
            "return {{ frame = {{ width = 8 }}, \
             corners = {{ radius = 12, over_fullscreen = {over} }} }}"
        )
    };
    let mut shell = shell_on_dp1(&frame_on(false));
    shell.to_redraw();
    let specs = shell.surfaces(&output(1, "DP-1"));
    let frame: Vec<On> = (specs.iter().enumerate())
        .filter(|(_, s)| s.name == "frame" || s.name == "corner")
        .map(|(si, _)| On::Surface(OutputId(1), SurfaceId(si)))
        .collect();
    assert!(frame.len() > 4);
    let drawn = |shell: &mut Shell| -> Vec<bool> {
        (frame.iter())
            .map(|&on| !paint(shell, on).shapes.is_empty())
            .collect()
    };
    let asked = |shell: &mut Shell| match shell.to_redraw() {
        Redraw::Surfaces(ons) => frame.iter().all(|on| ons.contains(on)),
        Redraw::Everything => true,
        Redraw::Nothing => false,
    };
    assert!(drawn(&mut shell).iter().all(|&d| d));
    hyprland("DP-1", &["DP-1"]);
    assert!(asked(&mut shell));
    assert!(drawn(&mut shell).iter().all(|&d| !d));
    hyprland("DP-1", &[]);
    assert!(asked(&mut shell));
    assert!(drawn(&mut shell).iter().all(|&d| d));
    let mut shell = shell_on_dp1(&frame_on(true));
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    assert!(drawn(&mut shell).iter().all(|&d| d));
}

/// The left side, under the bar, of the frame `text` sets: its tile, from
/// the bar down, and what it shows across at `y` on it, pixel by pixel,
/// `true` where the line is, in the colour `line` gives in the scheme.
fn left_side(
    text: &str,
    y: f32,
    line: impl Fn(&crate::theme::Theme) -> renderer::Rgba,
) -> (SurfaceSpec, Vec<Option<bool>>) {
    let mut shell = shell_on_dp1(text);
    let specs = shell.surfaces(&output(1, "DP-1"));
    let si = (specs.iter())
        .position(|s| s.name == "frame" && s.margin.3 == 0 && s.size.0 < 100)
        .unwrap();
    let spec = specs[si].clone();
    let scene = paint(&mut shell, On::Surface(OutputId(1), SurfaceId(si)));
    let outline = line(&shell.theme);
    let shows = (0..spec.size.0)
        .map(|x| {
            let at = Point::new(x as f32 + 0.5, y);
            let top = scene.shapes.iter().rev().find(|s| s.distance(at) < 0.0);
            top.map(|s| s.color() == outline)
        })
        .collect();
    (spec, shows)
}

#[test]
fn the_frame_s_line_lies_on_the_windows_side_of_its_width() {
    let text = "return { border = 4, frame = { width = 8 } }";
    let (spec, shows) = left_side(text, 500.0, |t| t.outline);
    assert_eq!(spec.size.0, 12);
    let want: Vec<_> = (0..12).map(|x| Some(x >= 8)).collect();
    assert_eq!(shows, want);
}

#[test]
fn the_frame_s_line_takes_the_border_colour() {
    let text = r#"return { border = 4, border_color = "second", frame = { width = 8 } }"#;
    let (_, shows) = left_side(text, 500.0, |t| t.secondary);
    let want: Vec<_> = (0..12).map(|x| Some(x >= 8)).collect();
    assert_eq!(shows, want);
}

#[test]
fn windows_keep_clear_of_the_frame_s_line() {
    let mut shell = shell_on_dp1("return { border = 4, frame = { width = 8 } }");
    let specs = shell.surfaces(&output(1, "DP-1"));
    let rooms: Vec<_> = (specs.iter())
        .filter(|s| s.name == "room")
        .map(|s| s.exclusive)
        .collect();
    // Along the top, the bar's 44 and its line.
    assert_eq!(rooms, [48, 12, 12, 12]);
}

/// The fill curves 16 round inside, about (24, 1056) at the bottom left,
/// and its line 12, outside the fill's curve.
#[test]
fn the_frame_s_inside_corners_keep_their_curve_inside_the_line() {
    let text = "return { border = 4, frame = { width = 8, inverse_radius = 16 } }";
    let l = layout(text);
    let (cx, cy) = (8.0 + 4.0 + 12.0, 1080.0 - 8.0 - 4.0 - 12.0);
    let at = |r: f32| {
        let d = r / std::f32::consts::SQRT_2;
        solid(&l, cx - d, cy + d)
    };
    assert!(at(12.5) && !at(11.5));
    // Down the side, past the curve, out to the line's outside.
    assert!(solid(&l, 11.5, 500.0) && !solid(&l, 12.5, 500.0));
}

/// Joined into the frame, the bar keeps its 44 for its widgets, with its
/// line under them, and a card hangs from the line's outside.
#[test]
fn a_bar_joined_into_the_frame_keeps_its_thickness() {
    let text = "return { border = 4, frame = { width = 8 } }";
    let l = layout(text);
    assert!(solid(&l, 500.0, 47.5) && !solid(&l, 500.0, 48.5));
    let mut shell = panel_opening_on(text);
    play(&mut shell, 1.0);
    assert_eq!(shell.popup.as_ref().unwrap().rect()[0].y, 48.0);
}

/// DP-1, 1920 × 1080 logical pixels, at `own` physical pixels to each.
fn monitor_at(own: f32) -> Output {
    Output {
        mode: Some((((1920.0 * own) as _, (1080.0 * own) as _), 60_000)),
        scale: own.ceil() as i32,
        ..output(1, "DP-1")
    }
}

/// Frames and bars with edges between the whole physical pixels of a
/// monitor at 1.25, which every fourth logical pixel is: a bar that is the
/// frame's top, one a gap inside it, shorter ones hanging from it and a
/// gap off it, and one down its side.
const OFF_THE_GRID: [&str; 5] = [
    "frame = { width = 50, inverse_radius = 25 }",
    "bar = { gap = 6, thickness = 45 }, frame = { width = 10, inverse_radius = 17 }",
    "bar = { length = 1001, thickness = 33, inverse_radius = 14 }, frame = { width = 9 }",
    "bar = { length = 1000, gap = 5 }, frame = { width = 7, inverse_radius = 30 }",
    "bar = { orientation = Orientation.Vertical }, frame = { width = 10, inverse_radius = 13 }",
];

/// A surface of the frame's or the bar's, with where it lies on its
/// monitor, its band included, in logical pixels: left, top, right and
/// bottom.
type Lying = (SurfaceId, SurfaceSpec, [i32; 4]);

/// The frame's and the bar's surfaces on DP-1 at `own`, with the settings
/// `source`.
fn lying_at(source: &str, own: f32) -> (Shell, Vec<Lying>) {
    let mut shell = Shell::new(source.into());
    let specs = shell.surfaces(&monitor_at(own));
    let m = &shell.monitors[&DP1];
    let lying = (specs.into_iter().enumerate())
        .filter(|(_, s)| s.name == "frame" || s.name == "panel")
        .map(|(i, s)| {
            let l = engine::lands(&s, m.output.size, m.config.scale);
            let (_, right, bottom, _) = s.shade;
            let (x1, y1) = (l.band.0 + l.size.0, l.band.1 + l.size.1);
            let (x, y) = l.at;
            let at = [x, y, x + x1 + right as i32, y + y1 + bottom as i32];
            (SurfaceId(i), s, at)
        })
        .collect();
    (shell, lying)
}

/// On a monitor at 1.25: every edge of the frame's and the bar's surfaces
/// lies on a whole physical pixel, since both surfaces would cover a part
/// of the one an edge ended inside, and what is under them show through as
/// a line; no two of them overlap; and together they cover the frame.
fn meets_without_a_seam(source: &str) {
    let own = 1.25;
    let (shell, lying) = lying_at(source, own);
    let m = &shell.monitors[&DP1];
    assert_eq!(m.own_scale(), own);
    for (_, spec, at) in &lying {
        assert!(spec.logical, "{source}: {} at {at:?}", spec.name);
        for edge in at {
            let physical = *edge as f32 * own;
            let off = (physical - physical.round()).abs();
            assert!(off < 1e-3, "{source}: {} at {at:?}", spec.name);
        }
    }
    for (i, (_, _, a)) in lying.iter().enumerate() {
        for (_, _, b) in &lying[i + 1..] {
            let w = a[2].min(b[2]) - a[0].max(b[0]);
            let h = a[3].min(b[3]) - a[1].max(b[1]);
            assert!(w <= 0 || h <= 0, "{source}: {a:?} and {b:?} overlap");
        }
    }
    let (l, zoom) = (m.screen.layout(m.size()).unwrap(), m.config.scale);
    for y in (0..1080).step_by(3) {
        for x in (0..1920).step_by(3) {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            if solid(&l, x / zoom, y / zoom) {
                let inside = |(_, _, r): &Lying| {
                    (r[0] as f32..r[2] as f32).contains(&x)
                        && (r[1] as f32..r[3] as f32).contains(&y)
                };
                assert!(
                    lying.iter().any(inside),
                    "{source}: ({x}, {y}) in no surface"
                );
            }
        }
    }
}

#[test]
fn at_a_scale_of_1_25_every_shared_edge_lands_on_a_whole_physical_pixel() {
    for source in OFF_THE_GRID {
        meets_without_a_seam(&format!("return {{ {source} }}"));
    }
}

/// tonish's own whole pixels land on only some of the logical ones, so the
/// surfaces are asked for in logical pixels.
#[test]
fn at_tonish_s_scale_of_1_25_on_a_monitor_at_1_25_every_shared_edge_lands_on_a_whole_physical_pixel()
 {
    for source in OFF_THE_GRID {
        meets_without_a_seam(&format!("return {{ scale = 1.25, {source} }}"));
    }
}

/// By less than the grid's step on each side, with its box where it was,
/// so that the bar itself shows where it did. At a whole scale its surface
/// is its box.
#[test]
fn the_bar_s_surface_grows_onto_the_grid_and_never_shrinks() {
    let mut grew = 0;
    for scale in ["", "scale = 1.25, "] {
        for source in OFF_THE_GRID {
            let source = format!("return {{ {scale}{source} }}");
            let (shell, lying) = lying_at(&source, 1.25);
            let m = &shell.monitors[&DP1];
            let (id, spec, grown) = (lying.iter()).find(|(_, s, _)| s.name == "panel").unwrap();
            let panel = m.panel(*id).unwrap();
            let (screen, zoom) = (m.output.size, m.config.scale);
            let boxed = engine::lands(&panel.boxed(m.size()), screen, zoom);
            let landed = engine::lands(spec, screen, zoom);
            let corner = |l: &engine::Landing| (l.at.0 + l.band.0, l.at.1 + l.band.1);
            let (x, y) = corner(&boxed);
            assert_eq!(
                (corner(&landed), landed.size),
                ((x, y), boxed.size),
                "{source}"
            );
            let was = [x, y, x + boxed.size.0, y + boxed.size.1];
            for (side, (grown, was)) in grown.iter().zip(was).enumerate() {
                let by = if side < 2 { was - grown } else { grown - was };
                assert!((0..4).contains(&by), "{source}: {grown} from {was}");
                grew += by;
            }
        }
    }
    assert!(grew > 0, "none of them off the grid");
    let source = format!("return {{ {} }}", OFF_THE_GRID[0]);
    let (shell, lying) = lying_at(&source, 2.0);
    let m = &shell.monitors[&DP1];
    let (id, spec, _) = lying.iter().find(|(_, s, _)| s.name == "panel").unwrap();
    assert_eq!(*spec, m.panel(*id).unwrap().boxed(m.size()));
}

/// Where every logical pixel is a whole number of physical ones there is
/// no grid: the surfaces are asked for in tonish's pixels, on whole ones.
#[test]
fn at_whole_scales_the_tiles_are_as_before() {
    for scale in ["", "scale = 1.25, "] {
        for source in OFF_THE_GRID {
            let source = format!("return {{ {scale}{source} }}");
            let specs = |own: f32| -> Vec<SurfaceSpec> {
                let (_, lying) = lying_at(&source, own);
                lying.into_iter().map(|(_, spec, _)| spec).collect()
            };
            let (once, twice) = (specs(1.0), specs(2.0));
            assert_eq!(once, twice, "{source}");
            assert!(once.iter().all(|s| !s.logical), "{source}");
            let (shell, _) = lying_at(&source, 2.0);
            let m = &shell.monitors[&DP1];
            let l = m.screen.layout(m.size()).unwrap();
            for tile in l.tiles.iter().chain(&l.bar) {
                assert_eq!(tile.logical, None, "{source}");
                let [p0, p1] = tile.rect;
                let whole = [p0.x, p0.y, p1.x, p1.y].iter().all(|v| v.fract() == 0.0);
                assert!(whole, "{source}: {:?}", tile.rect);
            }
        }
    }
}

/// How opaque the surfaces `lying` leave each physical pixel of DP-1, a
/// monitor at `own` of `w` by `h` of them, row by row: each surface drawn
/// as the engine draws it and placed as the compositor places it.
fn shown_by(shell: &mut Shell, lying: &[Lying], own: f32, (w, h): (usize, usize)) -> Vec<u8> {
    let zoom = shell.monitors[&DP1].config.scale;
    let factor = own * zoom;
    let mut shown = vec![0u8; w * h];
    let physical = |v: i32| (v as f32 * own).round() as usize;
    for (id, spec, at) in lying {
        let (top, right, bottom, left) = spec.shade;
        let across = (at[2] - at[0]) as u32 - left - right;
        let down = (at[3] - at[1]) as u32 - top - bottom;
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (across as f32 / zoom, down as f32 / zoom),
            scale: factor,
            time: Instant::now(),
        };
        shell.draw(DP1, *id, &mut paint);
        let (x0, y0) = (physical(at[0]), physical(at[1]));
        let (bw, bh) = (physical(at[2]) - x0, physical(at[3]) - y0);
        let mut px = vec![0; bw * bh * 4];
        let origin = (physical(left as i32) as i32, physical(top as i32) as i32);
        renderer::cpu::draw_at(&mut px, bw, bh, factor, origin, &scene.shapes);
        for y in 0..bh {
            for x in 0..bw {
                let over = u32::from(px[(y * bw + x) * 4 + 3]);
                let under = &mut shown[(y0 + y) * w + x0 + x];
                *under = (over + u32::from(*under) * (255 - over) / 255) as u8;
            }
        }
    }
    shown
}

/// The settings of a frame with a line 2 wide that glows 12 wide at full
/// strength, round an empty bar: `frame` is the rest of them.
fn glowing(frame: &str) -> String {
    format!(
        "return {{ border = 2, border_glow = {{ width = 12, strength = 1 }}, \
         widgets = {{ left = {{}}, center = {{}}, right = {{}} }}, {frame} }}"
    )
}

/// DP-1's frame with its bar as one surface over the whole monitor would
/// draw it, the glow first, under the line and the fill, with its layout.
fn as_one_surface(shell: &Shell) -> (frame::Layout, Scene) {
    let m = &shell.monitors[&DP1];
    let (w, h) = m.size();
    let l = m.screen.layout((w, h)).unwrap();
    let whole = frame::Tile {
        rect: [Point::new(0.0, 0.0), Point::new(w, h)],
        bar: false,
        logical: None,
        glow: false,
    };
    let mut scene = Scene::new();
    let f = m.screen.frame.as_ref().unwrap();
    frame::draw(
        &mut scene,
        &l.rim,
        &[whole],
        Point::default(),
        f,
        &shell.theme,
    );
    (l, scene)
}

/// Round a spanning bar, a shorter one that hangs from the frame, and a
/// frame without sides: the frame's and the bar's surfaces, with those
/// that hold only the glow, show together what one surface over the whole
/// monitor would, the glow past the frame's tiles too, drawn once
/// everywhere and nowhere cut short.
#[test]
fn the_frame_s_glow_falls_beside_it_without_a_seam_between_its_surfaces() {
    let (w, h) = (1920usize, 1080usize);
    for frame in [
        "frame = { width = 8, inverse_radius = 16 }",
        "bar = { length = 1000, inverse_radius = 14 }, frame = { width = 8, inverse_radius = 16 }",
        "frame = { inverse_radius = 20 }",
    ] {
        let source = glowing(frame);
        let (mut shell, lying) = lying_at(&source, 1.0);
        let shown = shown_by(&mut shell, &lying, 1.0, (w, h));
        let (l, scene) = as_one_surface(&shell);
        let mut px = vec![0u8; w * h * 4];
        renderer::cpu::draw(&mut px, w, h, 1.0, &scene.shapes);
        let mut beside = 0;
        for (i, shown) in shown.iter().enumerate() {
            let want = px[i * 4 + 3];
            let (x, y) = (i % w, i / w);
            assert!(
                shown.abs_diff(want) <= 1,
                "{source}: ({x}, {y}) shows {shown}, {want} as a whole"
            );
            let at = Point::new(x as f32 + 0.5, y as f32 + 0.5);
            beside += usize::from(want > 0 && l.rim.distance(at) > 1.0);
        }
        assert!(beside > 10_000, "{source}: {beside} pixels glow beside it");
    }
}

/// How opaque the glow alone is at each pixel of DP-1 with the frame
/// `frame`, row by row, beside what a plain soft band round the frame's
/// whole edge would be, and the frame's layout.
fn glow_alone(frame: &str) -> (frame::Layout, Vec<u8>, Vec<u8>) {
    let (w, h) = (1920usize, 1080usize);
    let (shell, _) = lying_at(&glowing(frame), 1.0);
    let (l, scene) = as_one_surface(&shell);
    let plain: Box<dyn Shape> = Box::new(renderer::Rim {
        stroke: 12.0,
        soft: 12.0,
        color: scene.shapes[0].color(),
        ..l.rim
    });
    let alpha = |shape: &[Box<dyn Shape>]| {
        let mut px = vec![0u8; w * h * 4];
        renderer::cpu::draw(&mut px, w, h, 1.0, shape);
        px.as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect::<Vec<u8>>()
    };
    let (glow, plain) = (alpha(&scene.shapes[..1]), alpha(&[plain]));
    (l, glow, plain)
}

/// A frame without sides has its line past the monitor's edges, and on the
/// monitor only where a corner curves and along the bar. A band round its
/// whole edge would glow all along the monitor's edges, round no line: the
/// glow fades out along each curve with the line instead, so that no
/// surface beside the frame is needed for it but along the bar. A frame
/// with sides, whose line never leaves the monitor, glows as the plain
/// band does.
#[test]
fn the_glow_of_a_frame_without_sides_ends_where_its_line_leaves_the_monitor() {
    let (w, h) = (1920usize, 1080usize);
    let (l, glow, plain) = glow_alone("frame = { inverse_radius = 20 }");
    let at = |px: &[u8], x: usize, y: usize| px[y * w + x];
    // Below the bar, 46 thick, the corners curve 20 round: none glows along
    // the left and right edges between the curves, nor along the bottom.
    assert!(at(&plain, 0, 78) > 128, "{}", at(&plain, 0, 78));
    for y in 66..h - 20 {
        for x in [0, w - 1] {
            assert_eq!(at(&glow, x, y), 0, "({x}, {y})");
        }
    }
    for x in 20..w - 20 {
        assert_eq!(at(&glow, x, h - 1), 0, "({x}, {})", h - 1);
    }
    // Along the bottom-left curve, about (20, 1060): whole at its middle,
    // and less 10 degrees from either end, where the line is leaving.
    let middle = at(&glow, 5, 1074);
    assert!(middle >= 250, "{middle}");
    for (x, y) in [(0, 1063), (16, 1079)] {
        let near_end = at(&glow, x, y);
        assert!((1..128).contains(&near_end), "({x}, {y}): {near_end}");
    }
    // The bottom corners' own tiles hold all of their glow.
    let beside: Vec<_> = l.tiles.iter().filter(|t| t.glow).collect();
    assert!(!beside.is_empty());
    for tile in beside {
        assert!(tile.rect[1].y < 540.0, "{:?}", tile.rect);
    }

    let (_, glow, plain) = glow_alone("frame = { width = 16, inverse_radius = 20 }");
    assert!(glow.contains(&255));
    if let Some(i) = (0..w * h).find(|i| glow[*i] != plain[*i]) {
        let (x, y) = (i % w, i / w);
        panic!("({x}, {y}) glows {}, {} as a band", glow[i], plain[i]);
    }
}

/// They lie over the windows' edges, where a click is the window's.
#[test]
fn the_surfaces_of_the_frame_s_glow_take_no_pointer_and_keep_no_room() {
    let frames = |text: &str| {
        let mut shell = shell_on_dp1(text);
        let specs = specs(&mut shell, DP1);
        let frames: Vec<_> = specs.into_iter().filter(|s| s.name == "frame").collect();
        frames
    };
    let lined = "return { border = 2, frame = { width = 8, inverse_radius = 16 } }";
    let glowing = "return { border = 2, border_glow = { width = 12 }, \
                   frame = { width = 8, inverse_radius = 16 } }";
    let (plain, with) = (frames(lined), frames(glowing));
    let beside = layout(glowing).tiles.iter().filter(|t| t.glow).count();
    assert!(beside > 0);
    assert_eq!(with.len(), plain.len() + beside);
    for s in &with {
        assert_eq!((s.exclusive, s.input, s.gpu), (-1, false, false));
        assert_eq!(s.shade, (0, 0, 0, 0));
    }
    // Without a glow that shows, or a line for it to lie round, none.
    for text in [
        lined,
        "return { border_glow = { width = 12 }, frame = { width = 8 } }",
        "return { border = 2, border_glow = { width = 12, strength = 0 }, frame = { width = 8 } }",
    ] {
        assert!(layout(text).tiles.iter().all(|t| !t.glow), "{text}");
    }
}

/// Each surface lays the gradient from its own corner, and all of them
/// across the one monitor: from its top-left corner to its bottom-right
/// at 30 degrees.
#[test]
fn the_bar_s_line_and_the_frame_s_meet_in_one_colour_under_a_gradient() {
    let text = r##"return { border = 2, border_color = "#ffc40b",
        border_gradient = { on = true, to = "#0140ff", angle = 30 },
        frame = { width = 8 } }"##;
    let mut shell = shell_on_dp1(text);
    let specs = specs(&mut shell, DP1);
    let mut axes = Vec::new();
    for (i, spec) in specs.iter().enumerate() {
        if spec.name != "frame" && spec.name != "panel" {
            continue;
        }
        let scene = paint(&mut shell, On::Surface(DP1, SurfaceId(i)));
        let (top, _, _, left) = spec.margin;
        let (ox, oy) = (left as f32, top as f32);
        let lines: Vec<_> = scene.shapes.iter().filter_map(|s| s.gradient()).collect();
        assert!(!lines.is_empty(), "{} at {:?}", spec.name, spec.margin);
        for g in lines {
            let axis = [g.p0.x + ox, g.p0.y + oy, g.p1.x + ox, g.p1.y + oy];
            axes.push((spec.name, axis, g.to));
        }
    }
    assert!(axes.iter().any(|(name, ..)| *name == "panel"));
    assert!(axes.iter().filter(|(name, ..)| *name == "frame").count() >= 3);
    let (_, first, to) = axes[0];
    for (name, axis, other) in &axes {
        let apart = (0..4)
            .map(|i| (axis[i] - first[i]).abs())
            .fold(0.0, f32::max);
        assert!(apart < 0.01, "{name}: {axis:?}, not {first:?}");
        assert_eq!(*other, to, "{name}");
    }
    assert_eq!(to, renderer::Rgba::from_hex(0x0140ff, 1.0));
    // The foot of each corner on the axis is one of its ends.
    let [x0, y0, x1, y1] = first;
    let (ax, ay) = (x1 - x0, y1 - y0);
    let along = |x: f32, y: f32| ((x - x0) * ax + (y - y0) * ay) / (ax * ax + ay * ay);
    assert!(along(0.0, 0.0).abs() < 1e-4 && (along(1920.0, 1080.0) - 1.0).abs() < 1e-4);
}

/// Each surface drawn as the engine draws it and placed as the compositor
/// places it, on the physical pixels of a monitor at 1.25: every pixel
/// inside the frame's and the bar's shape is covered whole, those along
/// the edges two surfaces share too, which a tile cut or drawn a part of a
/// pixel off its surface would leave thin.
#[test]
fn at_a_scale_of_1_25_no_pixel_between_the_frame_s_surfaces_shows_through() {
    let own = 1.25;
    let (w, h) = (2400usize, 1350usize);
    for scale in ["", "scale = 1.25, "] {
        for source in [OFF_THE_GRID[0], OFF_THE_GRID[2]] {
            let source = format!("return {{ {scale}{source} }}");
            let (mut shell, lying) = lying_at(&source, own);
            let zoom = shell.monitors[&DP1].config.scale;
            let factor = own * zoom;
            let shown = shown_by(&mut shell, &lying, own, (w, h));
            let m = &shell.monitors[&DP1];
            let l = m.screen.layout(m.size()).unwrap();
            for y in 0..h {
                for x in 0..w {
                    let at = Point::new((x as f32 + 0.5) / factor, (y as f32 + 0.5) / factor);
                    // Further in than the shape's own soft edge.
                    if l.rim.distance(at) < -1.5 / factor {
                        assert_eq!(shown[y * w + x], 255, "{source}: ({x}, {y})");
                    }
                }
            }
        }
    }
}

/// On a monitor at 1.25 with tonish's own scale at 1.25, across each of
/// the frame's inside edges, the bar's along the left for the frame's
/// there, clear of the corners: every physical pixel is the frame's whole
/// or none of it. An edge that ended inside a pixel's row would leave it
/// a part of the frame over the window under it, a thin line of the two
/// mixed all along the frame.
#[test]
fn at_a_scale_of_1_25_the_frame_s_inside_edges_land_on_whole_physical_pixels() {
    let source = r#"return { scale = 1.25, border = 0,
        widgets = { left = {}, center = {}, right = {} },
        bar = { orientation = Orientation.Vertical, thickness = 40 },
        frame = { width = 10, inverse_radius = 25 } }"#;
    let mut shell = Shell::new(source.into());
    let shown = shown_at_1_25(&mut shell, Instant::now());
    let alpha = |x: usize, y: usize| crate::testing::at(&shown, 1920, (x, y))[3];
    let sides = [
        ("top", 8..28, 150..1800, true),
        ("bottom", 1172..1192, 150..1800, true),
        ("left", 50..75, 100..1100, false),
        ("right", 1895..1915, 100..1100, false),
    ];
    for (side, across, along, rows) in sides {
        let mut seen = [false; 2];
        for a in across {
            for b in along.clone().step_by(50) {
                let (x, y) = if rows { (b, a) } else { (a, b) };
                let alpha = alpha(x, y);
                assert!(
                    alpha == 0 || alpha == 255,
                    "{side}: ({x}, {y}) is covered {alpha} of 255"
                );
                seen[usize::from(alpha == 255)] = true;
            }
        }
        assert_eq!(seen, [true; 2], "{side}: the edge lies elsewhere");
    }
}

// ── A hover in the frame's corner ────────────────────────────────────────────

/// A bar down the left, 40 across, merged into a frame 8 wide whose inside
/// curves 15 round, with the widgets `start`, `middle` and `end` name on
/// it and the hovers in `form`.
fn cornered(start: &str, middle: &str, end: &str, form: &str) -> String {
    format!(
        "return {{ bar = {{ orientation = Orientation.Vertical, thickness = 40 }},
        frame = {{ width = 8, inverse_radius = 15 }}, hover = {{ form = HoverForm.{form} }},
        widgets = {{ left = {{ {start} }}, center = {{ {middle} }}, right = {{ {end} }} }} }}"
    )
}

/// The pointer on widget `name` of DP-1's bar, rested there as long as the
/// hover waits, and its hover at rest: where the widget's middle is on the
/// monitor.
fn hover_of(shell: &mut Shell, name: &'static str) -> (f32, f32) {
    let on = panel_on(shell);
    let at = widget_on_bar(shell, name);
    shell.moved(on, at);
    shell.resting.as_mut().unwrap().since = Instant::now() - crate::shell::hover::HOVER;
    shell.to_redraw();
    assert_eq!(shell.content, Content::Hover(name));
    play(shell, 1.0);
    on_popup(shell, at)
}

/// Along the bar, the sides of DP-1's hover with its line, and the end at
/// which it lies flush in a corner, with where the edge across is.
fn hover_sides(shell: &Shell) -> ([f32; 2], Option<(usize, f32)>) {
    let line = hover_line(shell);
    let p = shell.popup.as_ref().unwrap();
    let [a, b] = p.rect();
    let flush = place::hover_flush(p, line).map(|(end, c)| (end, c.edge));
    ([a.y - line, b.y + line], flush)
}

/// The OS's logo at the bar's start and the clock at its end: each one's
/// hover beside it, its side on the frame's inside, at 8 and at 1072, and
/// filling the frame's curve there, rather than held some 25 along the bar
/// by a concave corner clear of the curve.
#[test]
fn in_the_frame_s_corner_a_hover_hangs_against_the_frame_beside_its_widget() {
    for (name, end, frame) in [("os", 0, 8.0), ("clock", 1, 1072.0)] {
        let mut shell = shell_on_dp1(&cornered(r#""os""#, "", r#""clock""#, "Line"));
        let at = hover_of(&mut shell, name);
        let (sides, flush) = hover_sides(&shell);
        assert_eq!(flush, Some((end, frame)), "{name}: {sides:?}");
        assert!((sides[end] - frame).abs() < 0.01, "{name}: {sides:?}");
        assert!(sides[0] < at.1 && at.1 < sides[1], "{name}: {sides:?}");
        let bar = shell.popup.as_ref().unwrap().edge.edge as usize;
        let curve = [(bar + 10, 18), (bar + 10, 1061)][end];
        let px = popup_pixels(&mut shell, &[curve])[0];
        assert!(is(px, shell.theme.surface), "{name} at {curve:?}: {px:?}");
    }
}

#[test]
fn away_from_the_corner_a_hover_is_centred_on_its_widget() {
    let mut shell = shell_on_dp1(&cornered("", r#""clock""#, "", "Line"));
    let at = hover_of(&mut shell, "clock");
    let (sides, flush) = hover_sides(&shell);
    assert_eq!(flush, None);
    let middle = (sides[0] + sides[1]) / 2.0;
    assert!((middle - at.1).abs() < 0.5, "{middle} beside {at:?}");
}

/// The NZXT widget's card at the bar's end, as its devices are read:
/// longer by their rows, back along the bar from the frame, rather than
/// about its middle and over the frame.
#[test]
fn a_flush_hover_that_grows_keeps_its_side_on_the_frame() {
    use crate::widgets::{nzxt, powermode};
    powermode::stand_in();
    nzxt::stand_in(None);
    let mut shell = shell_on_dp1(&cornered("", "", r#""nzxt""#, "Card"));
    hover_of(&mut shell, nzxt::NAME);
    let (before, flush) = hover_sides(&shell);
    assert_eq!(flush, Some((1, 1072.0)), "{before:?}");
    nzxt::stand_in(Some(super::nzxt::read_at(31.5)));
    shell.to_redraw();
    play(&mut shell, 1.0);
    let (now, flush) = hover_sides(&shell);
    assert_eq!(flush, Some((1, 1072.0)), "{now:?}");
    assert!((now[1] - 1072.0).abs() < 0.01, "{now:?}");
    assert!(now[0] < before[0] - 20.0, "{before:?} to {now:?}");
}
