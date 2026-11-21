//! Small pictures of what a figure measures, for the bar and the panels.
//! They are built of rounded boxes, rings and dots, which the GPU draws as
//! they are, rather than taken from the icon theme: a theme need not have
//! them, and a picture there would be drawn on the CPU and kept as pixels,
//! where these follow the bar's scale and colours at no cost. Strokes are
//! a share of the size, so that they stay as heavy as the text beside them
//! at any size.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// A chip with two pins on each side.
    Cpu,
    /// A memory module with its chips and its contacts.
    Memory,
    /// A graphics card with its fan.
    Gpu,
    /// A cog, for the settings.
    Gear,
    /// A clock's face at ten past.
    Clock,
    /// One machine above, joined to two below.
    Network,
    /// A magnifying glass, for the launcher.
    Search,
    /// A thermometer, for a temperature.
    Thermometer,
    /// Three bars rising, for a ping.
    Signal,
    /// A leaf of a calendar, for the week.
    Calendar,
}

impl Glyph {
    #[cfg(test)]
    pub(crate) const ALL: [Glyph; 10] = [
        Glyph::Cpu,
        Glyph::Memory,
        Glyph::Gpu,
        Glyph::Gear,
        Glyph::Clock,
        Glyph::Network,
        Glyph::Search,
        Glyph::Thermometer,
        Glyph::Signal,
        Glyph::Calendar,
    ];
}

/// The stroke of every glyph, as a share of its size.
const STROKE: f32 = 0.1;

impl Glyph {
    /// The glyph in a square `size` on a side, its middle at `c`.
    pub(crate) fn draw(self, scene: &mut Scene, c: Point, size: f32, color: Rgba) {
        // A point of the square from its top-left corner, in shares of it.
        let at = |x: f32, y: f32| Point::new(c.x + (x - 0.5) * size, c.y + (y - 0.5) * size);
        let fill = |scene: &mut Scene, (x0, y0): (f32, f32), (x1, y1): (f32, f32), r: f32| {
            scene.push(RoundedRect {
                p0: at(x0, y0),
                p1: at(x1, y1),
                radii: [r * size; 4],
                color,
            });
        };
        let stroke = STROKE * size;
        // An outline is centred on the edge it follows, so a box is inset
        // by half the stroke to keep the outline inside the square. The
        // outline ignores the colour of the shape it follows.
        let frame = |scene: &mut Scene, (x0, y0): (f32, f32), (x1, y1): (f32, f32), r: f32| {
            let h = STROKE / 2.0;
            let body = RoundedRect {
                p0: at(x0 + h, y0 + h),
                p1: at(x1 - h, y1 - h),
                radii: [r * size; 4],
                color,
            };
            scene.push(body.outline(stroke, color));
        };
        match self {
            Glyph::Cpu => {
                frame(scene, (0.2, 0.2), (0.8, 0.8), 0.14);
                fill(scene, (0.38, 0.38), (0.62, 0.62), 0.04);
                let pin = 0.09;
                for at_ in [0.36, 0.64] {
                    let (a, b) = (at_ - pin / 2.0, at_ + pin / 2.0);
                    fill(scene, (a, 0.04), (b, 0.2), 0.0);
                    fill(scene, (a, 0.8), (b, 0.96), 0.0);
                    fill(scene, (0.04, a), (0.2, b), 0.0);
                    fill(scene, (0.8, a), (0.96, b), 0.0);
                }
            }
            Glyph::Memory => {
                frame(scene, (0.04, 0.22), (0.96, 0.7), 0.08);
                for x in [0.2, 0.42, 0.64] {
                    fill(scene, (x, 0.36), (x + 0.16, 0.56), 0.03);
                }
                for x in [0.16, 0.32, 0.48, 0.64, 0.8] {
                    fill(scene, (x - 0.035, 0.7), (x + 0.035, 0.82), 0.0);
                }
            }
            Glyph::Gpu => {
                frame(scene, (0.14, 0.2), (0.98, 0.72), 0.1);
                // The bracket that holds it to the case, down past it.
                fill(scene, (0.02, 0.12), (0.02 + STROKE, 0.88), 0.0);
                fill(scene, (0.02, 0.12), (0.18, 0.12 + STROKE), 0.0);
                let fan = Circle {
                    center: at(0.46, 0.46),
                    r: 0.15 * size,
                    color,
                };
                scene.push(fan.outline(stroke, color));
                scene.push(Circle {
                    center: at(0.46, 0.46),
                    r: 0.05 * size,
                    color,
                });
                fill(scene, (0.68, 0.36), (0.84, 0.56), 0.03);
                // The contacts it sits in its slot by.
                fill(scene, (0.4, 0.72), (0.86, 0.84), 0.0);
            }
            Glyph::Gear => {
                let ring = |r: f32| Circle {
                    center: at(0.5, 0.5),
                    r: r * size,
                    color,
                };
                scene.push(ring(0.24).outline(1.5 * stroke, color));
                // Teeth square to the sides, and round ones between, as
                // no shape here turns.
                let w = 0.07;
                fill(scene, (0.5 - w, 0.06), (0.5 + w, 0.24), 0.02);
                fill(scene, (0.5 - w, 0.76), (0.5 + w, 0.94), 0.02);
                fill(scene, (0.06, 0.5 - w), (0.24, 0.5 + w), 0.02);
                fill(scene, (0.76, 0.5 - w), (0.94, 0.5 + w), 0.02);
                let d = 0.3 * std::f32::consts::FRAC_1_SQRT_2;
                for (x, y) in [(-d, -d), (d, -d), (-d, d), (d, d)] {
                    scene.push(Circle {
                        center: at(0.5 + x, 0.5 + y),
                        r: 0.085 * size,
                        color,
                    });
                }
            }
            Glyph::Clock => {
                let face = Circle {
                    center: at(0.5, 0.5),
                    r: (0.44 - STROKE / 2.0) * size,
                    color,
                };
                scene.push(face.outline(stroke, color));
                fill(scene, (0.46, 0.22), (0.54, 0.54), 0.04);
                fill(scene, (0.46, 0.46), (0.72, 0.54), 0.04);
            }
            Glyph::Network => {
                frame(scene, (0.36, 0.06), (0.64, 0.32), 0.06);
                fill(scene, (0.46, 0.32), (0.54, 0.5), 0.0);
                fill(scene, (0.2, 0.46), (0.8, 0.54), 0.0);
                fill(scene, (0.16, 0.5), (0.24, 0.68), 0.0);
                fill(scene, (0.76, 0.5), (0.84, 0.68), 0.0);
                frame(scene, (0.06, 0.68), (0.34, 0.94), 0.06);
                frame(scene, (0.66, 0.68), (0.94, 0.94), 0.06);
            }
            Glyph::Search => {
                let (c, r) = (0.42, 0.26);
                let lens = Circle {
                    center: at(c, c),
                    r: r * size,
                    color,
                };
                scene.push(lens.outline(stroke, color));
                // The handle, as a stroke of round dots, since there is no
                // line shape to draw it with.
                let d = std::f32::consts::FRAC_1_SQRT_2;
                for i in 0..=8 {
                    let l = r + 0.04 + 0.32 * i as f32 / 8.0;
                    scene.push(Circle {
                        center: at(c + d * l, c + d * l),
                        r: 0.075 * size,
                        color,
                    });
                }
            }
            Glyph::Thermometer => {
                frame(scene, (0.38, 0.04), (0.62, 0.7), 0.12);
                fill(scene, (0.46, 0.36), (0.54, 0.72), 0.0);
                scene.push(Circle {
                    center: at(0.5, 0.76),
                    r: 0.17 * size,
                    color,
                });
            }
            Glyph::Signal => {
                fill(scene, (0.1, 0.64), (0.3, 0.92), 0.04);
                fill(scene, (0.4, 0.4), (0.6, 0.92), 0.04);
                fill(scene, (0.7, 0.12), (0.9, 0.92), 0.04);
            }
            Glyph::Calendar => {
                frame(scene, (0.08, 0.16), (0.92, 0.92), 0.12);
                fill(scene, (0.08, 0.16), (0.92, 0.36), 0.04);
                fill(scene, (0.28, 0.04), (0.36, 0.24), 0.0);
                fill(scene, (0.64, 0.04), (0.72, 0.24), 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_keeps_inside_its_square() {
        let (c, size) = (Point::new(40.0, 30.0), 16.0);
        for glyph in Glyph::ALL {
            let mut scene = Scene::new();
            glyph.draw(&mut scene, c, size, Rgba::from_hex(0xffffff, 1.0));
            assert!(scene.shapes.len() >= 3, "{glyph:?}");
            for s in &scene.shapes {
                let [a, b] = s.bounds();
                // Half a pixel for the outlines' edges.
                let inside = a.x >= c.x - size / 2.0 - 0.5
                    && a.y >= c.y - size / 2.0 - 0.5
                    && b.x <= c.x + size / 2.0 + 0.5
                    && b.y <= c.y + size / 2.0 + 0.5;
                assert!(inside, "{glyph:?}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn every_glyph_has_a_form_the_gpu_draws() {
        for glyph in Glyph::ALL {
            let mut scene = Scene::new();
            glyph.draw(
                &mut scene,
                Point::new(10.0, 10.0),
                14.0,
                Rgba::from_hex(0xffffff, 1.0),
            );
            assert!(scene.shapes.iter().all(|s| s.sdf().is_some()), "{glyph:?}");
        }
    }
}
