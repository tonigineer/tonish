//! Shared by the tests of every shape, of the scene and of both backends, so
//! that the numbers in their expectations all refer to the same few shapes,
//! and both backends are held to the same random scenes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::{
    Arc, Bitmap, Circle, Cutout, Fillet, Joined, Liquid, Pixmap, Rect, Rim, RoundedRect, Shape,
    Slice, Streak, Sweep, Text, Window,
};
use crate::scene::{Point, Rgba};

pub fn white() -> Rgba {
    Rgba::from_hex(0xffffff, 1.0)
}

pub fn orange() -> Rgba {
    Rgba::from_hex(0xff8000, 1.0)
}

pub fn transparent() -> Rgba {
    Rgba::from_hex(0xffffff, 0.0)
}

pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32, color: Rgba) -> Rect {
    Rect {
        p0: Point::new(x0, y0),
        p1: Point::new(x1, y1),
        color,
    }
}

/// At the origin with round numbers, so expected distances can be
/// checked by eye.
pub fn square() -> Rect {
    Rect {
        p0: Point::new(0.0, 0.0),
        p1: Point::new(10.0, 10.0),
        color: orange(),
    }
}

/// Clear of the origin, so that its outlines stay at positive
/// coordinates.
pub fn circle() -> Circle {
    Circle {
        center: Point::new(10.0, 10.0),
        r: 8.0,
        color: orange(),
    }
}

/// Wider than tall, so that the arcs of its corners meet straight sides
/// on every side.
pub fn rounded() -> RoundedRect {
    RoundedRect {
        p0: Point::new(0.0, 0.0),
        p1: Point::new(30.0, 20.0),
        radii: [4.0; 4],
        color: orange(),
    }
}

/// A different radius at every corner, one of them square.
pub fn uneven() -> RoundedRect {
    RoundedRect {
        radii: [6.0, 0.0, 3.0, 8.0],
        ..rounded()
    }
}

/// [`rounded`]'s box, which it clears.
pub fn cutout() -> Cutout {
    let RoundedRect { p0, p1, radii, .. } = rounded();
    Cutout { p0, p1, radii }
}

/// A quarter of [`circle`]'s outline, from three o'clock to six, as a
/// gauge's reading.
pub fn arc() -> Arc {
    let sweep = Sweep {
        pivot: Point::new(10.0, 10.0),
        from: 0.0,
        turn: FRAC_PI_2,
    };
    Arc::new(
        [Point::new(2.0, 2.0), Point::new(18.0, 18.0)],
        2.0,
        sweep,
        orange(),
    )
}

/// The outline of a pill 30 by 10, broken for a radian of its right end,
/// up to six o'clock, where that end meets the bottom side.
pub fn broken() -> Arc {
    let sweep = Sweep {
        pivot: Point::new(25.0, 5.0),
        from: FRAC_PI_2,
        turn: TAU - 1.0,
    };
    Arc::new(
        [Point::new(0.0, 0.0), Point::new(30.0, 10.0)],
        1.5,
        sweep,
        orange(),
    )
}

/// A narrow slice of [`circle`], 0.4 of a radian from twelve o'clock, its
/// sides meeting out from the centre along its middle so that a gap of a
/// pixel lies between them and its neighbours', as between a pie's slices.
pub fn slice() -> Slice {
    sliced(-FRAC_PI_2, 0.4)
}

/// Most of [`circle`], 4 radians from three o'clock, past half of it, where
/// what lies between its sides is no longer one stretch of a row.
pub fn wide_slice() -> Slice {
    sliced(0.0, 4.0)
}

/// `turn` radians of [`circle`] from `from`, with a gap of 1 to its
/// neighbours.
fn sliced(from: f32, turn: f32) -> Slice {
    let c = circle();
    let (sin, cos) = (from + turn / 2.0).sin_cos();
    let shift = 0.5 / (turn / 2.0).sin();
    Slice {
        center: c.center,
        r: c.r,
        sweep: Sweep {
            pivot: Point::new(c.center.x + shift * cos, c.center.y + shift * sin),
            from,
            turn,
        },
        color: orange(),
    }
}

/// Filled at (10, 0), reaching left and down, as beside the left edge of
/// a card that hangs from a bar.
pub fn fillet() -> Fillet {
    Fillet {
        p0: Point::new(2.0, 0.0),
        p1: Point::new(10.0, 8.0),
        center: Point::new(2.0, 8.0),
        r: 8.0,
        color: orange(),
    }
}

/// A rim 4 wide round a box 60 by 40, with a box from 20 to 40 joined
/// into its top side, down to 14, as a bar into a frame.
pub fn rim() -> Rim {
    Rim {
        outer: [Point::new(0.0, 0.0), Point::new(60.0, 40.0)],
        inner: [Point::new(4.0, 4.0), Point::new(56.0, 36.0)],
        radii: [0.0, 0.0, 6.0, 6.0],
        joined: Some(Joined {
            p0: Point::new(20.0, 0.0),
            p1: Point::new(40.0, 14.0),
            radii: [0.0, 0.0, 3.0, 3.0],
            blend: 3.0,
        }),
        inset: 0.0,
        stroke: 0.0,
        soft: 0.0,
        clip: [Point::new(0.0, 0.0), Point::new(60.0, 40.0)],
        color: orange(),
    }
}

/// Part of [`rim`], drawn a border's width in, as the fill inside a
/// border on one of the surfaces that share it.
pub fn rim_part() -> Rim {
    Rim {
        inset: 1.5,
        clip: [Point::new(10.0, 0.0), Point::new(45.0, 25.0)],
        ..rim()
    }
}

/// The border round the same part.
pub fn rim_line() -> Rim {
    Rim {
        inset: 0.75,
        stroke: 1.5,
        ..rim_part()
    }
}

/// Hanging below an edge at y = 10 from x 20 to 40, as a panel below a
/// bar along the top, with a bar's strip as wide again on either side.
pub fn liquid() -> Liquid {
    Liquid {
        p0: Point::new(20.0, 4.0),
        p1: Point::new(40.0, 35.0),
        radii: [4.0; 4],
        normal: Point::new(0.0, 1.0),
        offset: 10.0,
        blend: 6.0,
        wave: None,
        bulge: None,
        meniscus: None,
        extent: Liquid::ENDLESS,
        give: None,
        bounds: [Point::new(0.0, 0.0), Point::new(60.0, 35.0)],
        color: orange(),
    }
}

/// [`liquid`] pulled off its edge, a leaning bridge joining the two, the edge
/// swelling under it.
pub fn pulled() -> Liquid {
    Liquid {
        p0: Point::new(20.0, 16.0),
        p1: Point::new(40.0, 34.0),
        bulge: Some(super::Bulge {
            center: 30.0,
            height: 3.0,
        }),
        blend: 0.0,
        meniscus: Some(super::Meniscus {
            foot: 28.5,
            head: 30.0,
            lean: 0.25,
            rise: 6.0,
            spread: 5.0,
            radii: Point::new(2.5, 3.0),
            turn: 1.0,
            tip: None,
        }),
        // The bar ends 10 past the box on either side.
        extent: [10.0, 50.0],
        bounds: [Point::new(0.0, 0.0), Point::new(60.0, 36.0)],
        ..liquid()
    }
}

/// [`pulled`], its bridge parted into two drops with round tips.
pub fn parted() -> Liquid {
    Liquid {
        meniscus: Some(super::Meniscus {
            foot: 29.0,
            head: 30.0,
            lean: 0.1,
            rise: 6.0,
            spread: 5.0,
            radii: Point::new(5.5, 5.5),
            turn: 0.0,
            tip: Some(0.6),
        }),
        ..pulled()
    }
}

/// [`pulled`], the box giving to the liquid that draws its side out and to
/// its own way down and to the right.
pub fn giving() -> Liquid {
    Liquid {
        give: Some(super::Give {
            form: super::Form::Drop,
            drawn: 1.6,
            swing: 2.0,
            sag: 1.5,
            inset: 0.0,
        }),
        ..pulled()
    }
}

/// The edge of [`liquid`] with waves on it, the box sunk into the edge's
/// side, as after the card has folded back.
pub fn waves() -> Liquid {
    Liquid {
        p0: Point::new(30.0, 0.0),
        p1: Point::new(30.0, 2.0),
        wave: Some(super::Wave {
            center: 30.0,
            amplitude: 6.0,
            reach: 8.0,
        }),
        // Ending close enough that the waves flatten towards both ends.
        extent: [5.0, 55.0],
        ..liquid()
    }
}

/// A light 3 wide round a corner, with a glow 2 wide, whole at its head and
/// gone at its tail, at scale 2.
pub fn streak() -> Streak {
    let points = [(14.0, 4.0), (6.0, 4.0), (6.0, 12.0)].map(|(x, y)| Point::new(x, y));
    let within = [Point::new(0.0, 0.0), Point::new(20.0, 16.0)];
    Streak::new(&points, [1.0, 0.0], 3.0, 2.0, within, 2.0, white())
}

/// Three by two physical pixels of coverage from (2, 2), at scale 2, so
/// from (1, 1) in logical pixels.
pub fn text() -> Text {
    Text {
        origin: (2, 2),
        size: (3, 2),
        coverage: vec![0, 128, 64, 32, 200, 255],
        scale: 2.0,
        color: white(),
    }
}

/// Three by two physical pixels from (2, 2), at scale 2, so from (1, 1) in
/// logical pixels: an opaque red, a half transparent green and a clear
/// pixel, then a row of opaque blues.
pub fn bitmap() -> Bitmap {
    let rgba = vec![
        255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 0, 0, //
        0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255,
    ];
    Bitmap::new(Pixmap::new((3, 2), rgba), Point::new(1.0, 1.0), 2.0, 1.0)
}

/// xorshift, so that the scenes are random but the same on every run,
/// and a failure can be reproduced.
pub struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }

    pub fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.roll()
    }

    /// Half the time on the half-pixel grid, because edges on whole
    /// pixels put pixel centres exactly at the depth the stretches are
    /// cut at, which is where rounding would show.
    pub fn coordinate(&mut self, lo: f32, hi: f32) -> f32 {
        let v = self.between(lo, hi);
        if self.roll() < 0.5 {
            (v * 2.0).round() / 2.0
        } else {
            v
        }
    }
}

pub fn random_shape(dice: &mut Dice, (w, h): (f32, f32)) -> Box<dyn Shape> {
    let opacity = if dice.roll() < 0.5 { 1.0 } else { dice.roll() };
    let channel = |dice: &mut Dice| (dice.roll() * 255.0) as u8;
    let color = Rgba::from_rgb(channel(dice), channel(dice), channel(dice), opacity);
    let (x, y) = (
        dice.coordinate(-5.0, w + 5.0),
        dice.coordinate(-5.0, h + 5.0),
    );
    let (dx, dy) = (
        dice.coordinate(0.0, w / 2.0),
        dice.coordinate(0.0, h / 2.0 + 2.0),
    );
    let rect = Rect {
        p0: Point::new(x - dx, y - dy),
        p1: Point::new(x + dx, y + dy),
        color,
    };
    let circle = Circle {
        center: Point::new(x, y),
        r: dice.coordinate(0.5, h.max(4.0)),
        color,
    };
    let width = dice.coordinate(0.5, 4.0);
    let most = dx.min(dy);
    let rounded = RoundedRect {
        p0: rect.p0,
        p1: rect.p1,
        radii: [(); 4].map(|()| dice.between(0.0, most)),
        color,
    };
    let r = dice.coordinate(0.5, h.max(4.0) / 2.0);
    let corner = Point::new(x + dice.between(-r, r), y + dice.between(-r, r));
    let fillet = Fillet {
        p0: rect.p0,
        p1: rect.p1,
        center: corner,
        r: r + dice.between(0.0, 2.0),
        color,
    };
    // An edge along one of the four sides, as a bar's, through the
    // rectangle, with the bounds reaching past it into the edge's side.
    let normal =
        [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)][(dice.roll() * 4.0) as usize % 4];
    let normal = Point::new(normal.0, normal.1);
    let into = dice.between(0.0, 2.0 * dx.min(dy).max(1.0));
    let offset = (x * normal.x + y * normal.y) - dx.min(dy) + into / 2.0;
    let reach = dice.between(0.0, 3.0 * r);
    let liquid = Liquid {
        p0: rect.p0,
        p1: rect.p1,
        radii: rounded.radii,
        normal,
        offset,
        blend: dice.between(0.0, r),
        wave: (dice.roll() < 0.5).then(|| super::Wave {
            center: dice.coordinate(-5.0, w + 5.0),
            amplitude: dice.between(-4.0, 8.0),
            reach: dice.between(0.0, 40.0),
        }),
        bulge: (dice.roll() < 0.4).then(|| super::Bulge {
            center: dice.coordinate(-5.0, w + 5.0),
            height: dice.between(-6.0, 10.0),
        }),
        meniscus: (dice.roll() < 0.4).then(|| {
            let s = if normal.y != 0.0 { x } else { y };
            let (rise, spread) = (dice.between(0.5, 2.0 * r), dice.between(0.5, 3.0 * r));
            let foot = s + dice.between(-r, r);
            let lean = dice.between(-0.5, 0.5);
            super::Meniscus {
                foot,
                head: foot + lean * rise,
                lean,
                rise,
                spread,
                radii: Point::new(dice.between(0.5, 2.0 * r), dice.between(0.5, 2.0 * r)),
                turn: dice.between(-1.0, 1.0),
                tip: (dice.roll() < 0.5).then(|| dice.between(0.0, spread)),
            }
        }),
        extent: if dice.roll() < 0.5 {
            Liquid::ENDLESS
        } else {
            let s = if normal.y != 0.0 { x } else { y };
            let half = dx.max(dy);
            [
                s - dice.between(-half, 2.0 * half),
                s + dice.between(-half, 2.0 * half),
            ]
        },
        give: (dice.roll() < 0.4).then(|| super::Give {
            form: super::Form::ALL[dice.between(0.0, 4.99) as usize],
            drawn: dice.between(-6.0, 8.0),
            // As far as holds a point back from the edge's side.
            swing: dice.between(-30.0, 30.0),
            sag: dice.between(-30.0, 30.0),
            inset: dice.between(0.0, 2.0),
        }),
        bounds: [
            Point::new(rect.p0.x - reach, rect.p0.y - reach),
            Point::new(rect.p1.x + reach, rect.p1.y + reach),
        ],
        color,
    };
    // A rim round the rectangle, its inner corners and a joined box no
    // larger than they can be exact for.
    let t = dice.between(0.5, most.max(0.5));
    let (ih_x, ih_y) = ((dx - t).max(0.0), (dy - t).max(0.0));
    let ir = ih_x.min(ih_y);
    let a = dice.between(0.5, dx.max(0.5));
    let deep = dice.between(t, 2.0 * dy.max(t));
    let jr = a.min(deep / 2.0);
    let rim = Rim {
        outer: [rect.p0, rect.p1],
        inner: [
            Point::new(rect.p0.x + t, rect.p0.y + t),
            Point::new(rect.p1.x - t, rect.p1.y - t),
        ],
        radii: [(); 4].map(|()| dice.between(0.0, ir)),
        joined: (dice.roll() < 0.6).then(|| Joined {
            p0: Point::new(x - a, rect.p0.y),
            p1: Point::new(x + a, rect.p0.y + deep),
            radii: [(); 4].map(|()| dice.between(0.0, jr)),
            blend: dice.between(0.0, t),
        }),
        inset: dice.between(0.0, 2.0),
        stroke: if dice.roll() < 0.5 {
            0.0
        } else {
            dice.between(0.5, 3.0)
        },
        soft: 0.0,
        clip: [
            Point::new(rect.p0.x - 1.0 + dice.between(0.0, dx), rect.p0.y - 1.0),
            Point::new(rect.p1.x + 1.0 - dice.between(0.0, dx), rect.p1.y + 1.0),
        ],
        color,
    };
    // Part of the outline of a pill or a circle round the rectangle's middle,
    // its gap within one of its round ends, which is all `Arc` is exact for.
    let (ax, ay) = (dx.max(0.5), dy.max(0.5));
    let ar = ax.min(ay);
    let end = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
    let (pivot, outward) = if ax >= ay {
        let out = if end > 0.0 { 0.0 } else { PI };
        (Point::new(x + end * (ax - ar), y), out)
    } else {
        (Point::new(x, y + end * (ay - ar)), end * FRAC_PI_2)
    };
    let gap = dice.between(0.0, PI);
    let middle = outward + dice.between(-1.0, 1.0) * (FRAC_PI_2 - gap / 2.0);
    let arc = Arc::new(
        [Point::new(x - ax, y - ay), Point::new(x + ax, y + ay)],
        width,
        Sweep {
            pivot,
            from: middle + gap / 2.0,
            turn: TAU - gap,
        },
        color,
    );
    let shape: Box<dyn Shape> = match (dice.roll() * 12.0) as u32 {
        0 => Box::new(rect),
        1 => Box::new(circle),
        2 => Box::new(rect.outline(width, color)),
        3 => Box::new(circle.outline(width, color)),
        4 => Box::new(rounded),
        5 => Box::new(rounded.outline(width, color)),
        6 => Box::new(liquid),
        7 => Box::new(liquid.outline(width, color)),
        8 | 9 => Box::new(rim),
        10 => Box::new(arc),
        _ => Box::new(fillet),
    };
    // Rolled after the shape, so that the shapes stay those the seeds gave
    // before there were slices. A slice of the circle, its sides meeting
    // out from the centre as a pie's do, by no more than a pie moves them.
    let shape: Box<dyn Shape> = if dice.roll() < 1.0 / 12.0 {
        let (from, turn) = (dice.between(-PI, PI), dice.between(0.05, TAU));
        let shift = dice.between(0.0, 0.2 * circle.r);
        let (sin, cos) = (from + turn / 2.0).sin_cos();
        let sweep = Sweep {
            pivot: Point::new(x + shift * cos, y + shift * sin),
            from,
            turn,
        };
        Box::new(Slice {
            center: circle.center,
            r: circle.r,
            sweep,
            color,
        })
    } else {
        shape
    };
    // Rolled after the shape, so that the shapes stay those the seeds gave
    // before there were windows.
    let shape: Box<dyn Shape> = if dice.roll() < 0.3 {
        let (cx, cy) = (dice.coordinate(0.0, w), dice.coordinate(0.0, h));
        let (hx, hy) = (dice.coordinate(0.5, w / 2.0), dice.coordinate(0.5, h / 2.0));
        let fade = [(); 4].map(|()| {
            if dice.roll() < 0.5 {
                0.0
            } else {
                dice.between(0.2, 8.0)
            }
        });
        let window = Window {
            rect: [Point::new(cx - hx, cy - hy), Point::new(cx + hx, cy + hy)],
            fade,
        };
        Box::new(shape.clip(window))
    } else {
        shape
    };
    // So that the shape and its window stay those the seeds gave before
    // there were fades.
    let shape: Box<dyn Shape> = if dice.roll() < 0.25 {
        Box::new(shape.faded(dice.between(0.0, 1.0)))
    } else {
        shape
    };
    // Last of what the scene's dice roll, so that the shape, its window and
    // its fade stay those the seeds gave before there were shadows. A fade
    // narrower than half a pixel would turn the backends' rounding of the
    // distance into whole steps.
    let shape: Box<dyn Shape> = if dice.roll() < 1.0 / 6.0 {
        let offset = Point::new(dice.between(-8.0, 8.0), dice.between(-8.0, 8.0));
        let softness = if dice.roll() < 0.2 {
            0.0
        } else {
            dice.between(0.5, 16.0)
        };
        let color = Rgba::from_rgb(0, 0, 0, dice.between(0.05, 1.0));
        Box::new(shape.shadow(offset, softness, color))
    } else {
        shape
    };
    // Over a shadow too, which is how a glow is painted: a shadow over a
    // gradient would drop it, drawing in a colour of its own. Rolled by
    // dice of its own, started where the scene's are, so that every scene
    // stays the one its seed gave before there were gradients: a roll more
    // of the scene's would change every shape after this one. The axis may
    // end anywhere, on the buffer or off it. An xorshift never leaves 0.
    let dice = &mut Dice((dice.0 ^ 0x5bd1_e995).max(1));
    if dice.roll() < 0.2 {
        let opacity = if dice.roll() < 0.5 { 1.0 } else { dice.roll() };
        let to = Rgba::from_rgb(channel(dice), channel(dice), channel(dice), opacity);
        let end =
            |dice: &mut Dice| Point::new(dice.between(-5.0, w + 5.0), dice.between(-5.0, h + 5.0));
        let (p0, p1) = (end(dice), end(dice));
        return Box::new(shape.across(to, p0, p1));
    }
    shape
}
