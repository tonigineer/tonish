# Drawing

## Shapes are distances

A shape in tonish isn't a set of pixels or a path. It's a function that gives the signed distance from any point to the shape's edge: negative inside, positive outside. That one number gives three things:
- antialiased edges, from how far a pixel's centre is from the edge;
- outlines, by folding the distance into a band around the edge;
- independence from the monitor's scale, because shapes live in the app's pixels, which the engine maps onto the monitor's physical ones.

The GPU's fragment shader works with the same number, so the CPU and the GPU draw the same scenes, see [The GPU](#the-gpu).

The shapes so far are `Rect`, `RoundedRect`, with a radius of its own at each corner, and `Circle`; `Fillet`, a concave corner, which laid between two shapes of the same colour joins them in a curve; `Liquid`, a rounded box melted into an edge, straight or with waves on it, as a panel into the bar, or joined to it by [liquid](#the-liquid) across a gap, and giving as a soft body does; `Rim`, the space between a rectangle's edge and a rounded rectangle inside it with a box joined into it, as the frame round the monitor with the bar; `Text`, a line of text; `Bitmap`, a picture in pixels of their own colours, such as an app's icon; `Streak`, a line through points whose opacity changes evenly along its length, round at both ends and with a glow round it, as a light on the border's line with its fading tail, made as pixels for one scale, as `Text` is; `Outline`, which draws any shape as a band around its edge; `Arc`, part of the outline of a pill or a circle with round ends, as the bar's meters draw a ring's reading and a line that stops short; `Slice`, a slice of a pie, a circle kept between two straight sides that meet at a pivot, as the disks' panel draws what a drive holds; `Clip`, which shows any shape only inside a `Window`; `Faded`, which draws any shape at a share of its opacity; `Cutout`, a rounded box that clears what lies under it, for what [shows through](#cutouts) the surface; and `Shadow`, which casts any shape's shadow, moved and faded across its edge, as the bar and the panels cast theirs. Every shape implements the `Shape` trait in `crates/renderer/src/shapes/`, one file per shape:

| Method | What it gives |
|---|---|
| `bounds` | A box around the shape. The rasteriser looks at nothing outside it. |
| `color` | The shape's colour, with its opacity. |
| `distance` | The signed distance from a point to the edge. It has to be the true distance near the edge, or edges and outlines come out uneven. |
| `inside` | On one row, the stretch that is at least a given depth inside the shape. |
| `hole` | On one row, the stretch inside the bounds that is at least a given depth outside the shape, such as the middle of an outline. |
| `sdf` | The shape in the one form the GPU's shader knows. `None` leaves frames with the shape to the CPU. |
| `soft` | The width of the fade across the shape's edge, in the scene's pixels, for a `Shadow`; 0, the default, for an edge across one physical pixel. A wrapper passes on that of the shape it wraps. |
| `window` | The box the shape shows in, if it is clipped. A wrapper, such as `Outline`, passes on the window of the shape it wraps. |
| `clears` | Whether the shape takes away what lies under it rather than painting over it, as a `Cutout` does; see [Cutouts](#cutouts). `false` for every other shape, and a wrapper passes on that of the shape it wraps. |
| `pixels` | For a picture, its pixels, which both backends draw as they are instead of the distance; see [Pictures](#pictures). `None` for every other shape. A wrapper passes on the pixels of the shape it wraps, and `Faded` their opacity at its share. |

## Windows

A `Window` is a box with a fade at each of its edges: from the edge, what is drawn fades in over that many pixels, eased, or with no fade is cut as a shape's own edge is, across one physical pixel. The settings' rows show in one, fading where more of them lie beyond, as do its tabs, where the strip runs past its room. `Scene::set_window` clips every shape pushed after it, so that whatever draws a part of a surface needs no window of its own, and gives back the window before, to put back after.

The window isn't part of a shape's distance. Both backends multiply a pixel's coverage by `Window::coverage`, which `shape.frag` and `text.frag` have again as `window_coverage`, so it cuts text too, which has coverage rather than a distance, and an outline of a clipped shape follows the shape rather than the cut. A clipped shape's bounds, and its `inside`, stop where the window does not show it whole, so the rasteriser's solid stretches need no look at the window, and the GPU's quad stops at the window.

## Fading

`Scene::fade` wraps every shape pushed since a point in the scene, which `shapes.len()` gave before them, in a `Faded`, so that whatever drew them fades as a whole without knowing it: the bar fades the widgets the launcher's field covers this way. A wrapper rather than a faded colour reaches every shape alike, a widget's own colours, text, and pictures, whose opacity is in their pixels rather than their colour, at no cost to the shapes themselves, and the backends need nothing new: they draw the colour `color` gives, and the opacity `pixels` gives. Each shape fades on its own, so where two shapes of one widget overlap, the lower shows through the upper as they fade. A share of 1 wraps nothing, and the shapes it fades to nothing go, as `Scene::push` drops them. `the_gpu_fades_text_and_bitmaps_as_the_cpu_does` holds the GPU to the CPU for the two whose opacity isn't a distance's, and `random_shape` fades some of the shapes of the random scenes.

## Shadows

`Shape::shadow` wraps any shape in a `Shadow`: the shape moved by an offset, in a colour of its own, its edge fading across a width, its `softness`, centred on the moved edge. It is a fade by distance rather than a blur, since both backends draw a shape from its distance at each pixel and neither has a pass over the finished pixels, which a blur needs. `Shape::soft` gives that width, and both backends cover a pixel with `coverage` in `shapes/sdf.rs`, which `shape.frag` has again: across a soft edge a smoothstep, whole from half the width inside, half at the edge and gone half the width past it, so that it has no visible start or end; at a width of 0, the ramp across one physical pixel, which makes a sharp shadow, antialiased as any edge. Its bounds are the shape's, moved, and grown by half the width, and its `inside` is the shape's half the width deeper, where the fade is whole, so that the rasteriser fills that stretch outright with the bytes the fade gives. Its window moves with it, so that a clipped shape casts the shadow of what shows of it. Past the edge, where the fade has no solid stretch, every pixel goes through `distance` on the CPU.

On the GPU, `Sdf` carries the move as `shift` and the width as `soft`, which reach the shader as `a_shadow`. The shader moves and fades a shape once, so the shadow of a shadow is drawn on the CPU, and so is the shadow of an outline, which nothing casts. Every other shape has a `shift` and a `soft` of 0, which leave it as it is. The bar and every panel cast theirs through `hang::shadow` and `liquid::add`, what hangs from an edge as a badge through `Badge::shadow`, cut at that edge, and the menus over a panel through `sheet::shadow`, cut to the panel, all in the shell; see [The shell](architecture.md#the-shell).

## Cutouts

A `Cutout` is a rounded box, with a `RoundedRect`'s corners, that leaves a hole in the surface, so that what lies under the surface shows through, as the video does through its card from an [inlay](architecture.md#inlays), a surface of its own under the popup. `Shape::clears` says so to the backends, and both multiply every premultiplied channel of the pixels under it by one less its alpha there, its coverage times its opacity, rather than blending its colour over them: on the CPU, `erase`, and `erase_all` over its solid stretch; on the GPU, `Gpu::cut`, a draw call of its own with the blend function `ZERO, ONE_MINUS_SRC_ALPHA`. Its colour is opaque black, and its opacity says how much it clears, so a cutout that fades with its card clears less. It has `inside` and `sdf`, and needs no `hole`. The GPU never counts it as a box that [hides](#what-an-opaque-box-hides) what lies under it, since it leaves nothing there. `the_gpu_cuts_out_what_the_cpu_cuts_out` holds the GPU to the CPU.

A frame pushes one with `Scene::cut_out`, which also names the `InlayId` that shows through it and records where, in `Scene::inlays`, so that the engine places the inlay from the very frame that cuts its hole.

## The CPU rasteriser

`cpu::draw` paints a scene into a buffer, row by row. On each row, every shape that crosses it splits the row into three kinds of pixels:

- **Solid**, from `inside`: covered completely. An opaque colour is written straight in, and a translucent one is blended at its own opacity.
- **Empty**, from `hole`: skipped.
- **Edge**, everything else: the rasteriser computes `distance` at the pixel's centre and turns it into coverage across one physical pixel, or across a soft edge, as described [below](#shadows).

A panel is almost all solid background, so almost no pixel needs the distance. Drawing row by row also keeps each row in the cache while every shape is drawn on it.

`cpu::draw_at` draws a scene with its origin at a whole physical pixel of the buffer rather than at its corner, for a surface that draws past the box its scene fills, as the bar does for its shadow. In whole pixels, so that text and pictures, which are pixels already, move with the rest without being drawn again.

`inside` and `hole` may give a shorter stretch than the true one, which only costs time, but never a longer one, which would paint over an antialiased edge. Both return `None` by default, so a new shape draws correctly before it has them, only more slowly.

The solid and empty stretches must not change a single byte of the result. [The reference test](testing.md#unit-tests) in `cpu.rs`, `solid_and_empty_stretches_change_no_pixel`, holds `draw` against the plain algorithm, every pixel of the buffer through `distance`.

The engine draws into buffers from one shared-memory pool, sctk's `SlotPool`, a new one for each frame while the compositor holds the frames before. The kernel gives the pool's memory page by page as the rasteriser first writes to it, so the first frames of a surface as large as the monitor each pay for fresh pages: measured on a card that covered a monitor of 3840×2160, its first opening faulted in 95 MB, and its first three frames took 11 to 25 ms where later openings took 4 to 7. The pool never shrinks and reuses freed slots first, so `Engine::warm_pool` writes once to three frames of the largest monitor, after the first frame, and every later buffer comes from memory already written. It does so only while the CPU draws the popups, with `--disable-gpu`, CPU Only, or after the GPU has failed: EGL draws into buffers of its own, and warming the pool for it would only hold memory. The pool holds that memory from the first frame rather than from the first panel, about 100 MB at 3840×2160.

## The GPU

`gpu::Gpu` in the renderer draws a scene with OpenGL ES 3.0. Every shape becomes an instance of a quad over its box, but for the pixels [an opaque box drawn after it hides](#what-an-opaque-box-hides), and the instances go in one draw call, until text, a picture or the clear of the largest opaque box comes between them. The fragment shader, `gpu/shape.frag`, computes the distance at each pixel's centre and turns it into coverage exactly as the CPU rasteriser does.

A shader can't call `distance`, so every shape describes itself with `sdf`, in the one form the shader knows: a box with a radius at each corner, which with every radius at half its size is a circle, melted into an edge or not, with liquid between the two or not, which is how a `Liquid` gets its shape, with a circle cut out of it or not, which is how a `Fillet` gets its curve, folded into an outline or not, with only part of it kept or not, which is how an `Arc` gets its ends and a `Slice` its sides, and moved and faded across a soft edge or not, which is how a `Shadow` gets its shape. `Gpu::draw_at` takes the scene's origin as `cpu::draw_at` does, and every program of the GPU's, the shapes', the text's and the pictures', adds it.

The part an `Arc` keeps is a `Sweep`, a turn clockwise about the centre of one of the box's round ends: a point outside it is as far as it is from the nearer end, less half the line's width, so the ends are round. That is exact only because both ends, and the gap between them, lie on that round end, where every ray from its centre meets the outline square, so the point's nearest place on the outline is one of the ends. `Arc::new` asserts it in debug builds. A part of any outline would need the distance along its perimeter, in the shader too, and an outline cut by windows would end square and paint a translucent colour twice where its pieces overlap.

A `Slice` keeps the same `Sweep` of a circle without an outline, and then the part kept ends in straight sides from the pivot rather than round: inside it, a point is as far as it is from the nearer side, and past a side, as far as it is from that side, or behind the pivot from the pivot itself. A side's line goes on past the pivot, across the circle, and measured to the line, a narrow slice would show again there as a faint line. A pie leaves a gap between its slices by moving each slice's pivot out from the centre along its middle, so that its sides run beside its neighbours' at one distance; its `inside` cuts a row's chord by both sides, which is what lies between them only up to half a turn, and asks for every pixel past it. The shader folds the distance once, so it would keep the sweep of an outline of a slice with round ends, as an arc's: such an outline is drawn on the CPU.

### The liquid

A `Liquid` joins its box and its edge with hg_sdf's round union, `max(r, min(a, b)) − |max((r − a, r − b), 0)|`, rather than a smooth minimum. Where the two meet at a right angle, as a panel's side meets the bar, it is the exact distance to concave corners of radius `r`, so the shape shrunk by a border's width, with `r` grown by it, is the inside of that border, and a border keeps its width round the corners. A smooth minimum would thicken it there by up to √2. Across a gap between parallel sides, as between a card and an edge it nears, the round union joins the two once the gap is at most `(2 − √2) · r`; the shrunk shape, with its larger radius, would join them only at √2 times the border less, and between the two the line would cross the gap as a band the fill doesn't cover. So the shell brings the fill's side that much nearer the edge, and a pixel more for the line's antialiasing, as the line comes to join them. The bar's side of the edge is a half-plane, cut off square at the ends of its `extent`, where the bar's straight edge ends, and the whole `Liquid` is clipped to its bounds. A corner that curved into edge past an end would be cut into a spike, so the shell narrows a card's corners to the room its sides have, and the liquid between a card and its edge spreads no further than the edge runs on from its middle.

A box that has come away from its edge is joined to it by a `Meniscus` instead, the liquid across the gap, which the round union can't bridge: its corners are exact only where the two meet, so a `Liquid` with a meniscus has a `blend` of 0, and the meniscus joins the plain union of the edge and the box. Liquid that wets two sides meets both without a corner, and a free surface at rest bends alike all along, so each side of the bridge is one arc of a circle that touches the edge and the box. The two circles, `spread` either side of the bridge's middle, are all there is to it: rolled round the box's corners, they are the concave corners of a box in its edge; rolled in between the box and the edge, they pinch the bridge; and where they meet, it parts, leaving a drop on either side. A drop is the two circles' sides with the distance from its middle, `x`, taken as `hypot(x, tip)`, which is all but `x` away from the tip and flat over it, so that its tip rounds off as it draws back: an arc of its own for the tip would touch the sides, but bend the other way from there on, and the eye takes that for a corner. Over a gap wider than the box is long, no two circles fit, and they stretch into ellipses, whose distance is exact to first order. `foot` and `head` are the bridge's middle at the edge and at the box, and `lean` shears it so that it trails a box that moves along the edge. The edge's waves fade on the way across it to the box. `Meniscus::inset` gives the fill a border in: the circles keep their centres and grow by the border's width, so that the border keeps its width all round the bridge.

A `Liquid` can also give, as a soft body does that is pulled at: its `Give` moves the point the box is measured at, by nothing at the edge and more the nearer it is to the box, so that the liquid between the two bends with the box and still meets both without a corner. `drawn` is how far the box's side at the edge is drawn toward it, below 0 as it springs back past flat, and `swing` and `sag` how far what trails its motion across and down does so. How the rest of the box follows is its `Form`'s table, `Form::bends`, Arch, Drop, Round, Bell or Waist, of which `FORMS` in `gpu/shape.frag` is a copy. The clip is measured where the point is, not where the give moves it, so that it cuts the box where it ends up. On the GPU, the meniscus, its circles and the give take attributes of their own, and the form, as its place in `Form::ALL`, shares `a_shadow` with the shadow's move and width, since the 16 attributes OpenGL ES 3.0 promises are all taken. A `Bulge` is a bell rising out of the edge, as the bar's edge kicked as the liquid lets go of a card or a card docks. Waves and a bulge flatten to nothing within 24 pixels of the edge's ends.

The shell draws the cards that hang from the bar with these shapes, in `crates/tonish/src/liquid/`: `draw` turns a card's `Pose` into one `Liquid` with the bar while the liquid joins them or a drop is left of it, and into a shape of its own once the card is free and the drops have sunk back: a `RoundedRect`, or while it still gives, a `Liquid` whose edge lies far out of reach, so that it keeps its `Give`. Its `Span` turns the pose's bond, the one value [the card's springs](architecture.md#the-shell) give for everything the liquid does, into the meniscus: at a bond of 1 the circles are the concave corners between the bar and the card's side, reaching further past its sides the wider the gap is, as `animation.liquid.spread` says; as the bond falls to 0 they roll round the card's corners and in under it, as wide as the gap there, until they meet; from 0 to -1 they are the two drops, which sink back and spread, their tips rounded as `animation.liquid.roundness` says. The pose's `drawn`, `swing` and `sag` become the card's `Give`, in the form `animation.wobble.shape` names, which stops near the edges across a card's corners, where two liquids make up the card. A widget's hover, the layout's tab and the notifications' column hang from the bar as badges, and the sound's indicator from the monitor's right edge, each a `liquid::badge::Badge`, which draws as one `Liquid` too, with no wave, bulge, meniscus or give: its concave corners are arcs of the one shape, so they go wherever its box goes as it comes out of the bar, and no seam shows where they meet it, as one would between a box and two `Fillet`s laid side by side, each antialiased on the column they share.

The edge can carry a `Wave`: two round crests that run apart from a point, as on water after a drop falls in, and as Vitreus's do, each a bell 22 pixels round along the edge, `reach` from the point, which add up near it into one round mound that splits as they run apart. A train of crests, as on deep water, reads as a saw at the height Vitreus's rise to. Its distance is the height over the edge divided by the length of the slope's normal, exact on a straight edge and close enough near a crest for antialiasing and a border. Crests only rise out of the edge, never into it, because the panel is drawn over the bar and can't take from it.

### What an opaque box hides

Every pixel of a quad runs the whole of `shape.frag`, and on Mesa's software renderer, which CI's desktop tests draw with, that is most of what a draw costs. The bar's shadow lies under the bar's body, which is opaque, so most of the shadow's pixels would be drawn only for the body to cover them. `Gpu::draw_at` leaves them out. `covered` gives the pixels a box covers whole: a box that is plain, with no melt, cut, outline, sweep or soft edge, opaque and without a window, and of its pixels, those whose centres lie a physical pixel or more inside its sides and inside what its corners leave straight, where its coverage is 1 with half a pixel to spare. Walking the scene from the front, each shape gets the largest such box drawn after it as `Instance::hidden`, and `shape.vert` draws the shape's quad as a ring of eight triangles round those pixels rather than two triangles over them. The box blends over the pixels left out at an alpha of exactly 1, so every frame keeps every byte it had with each quad drawn whole.

A ring leaves out one rectangle, so a shape is spared the pixels of one box only, the largest drawn after it. The frame's largest box writes its own whole pixels with a `glClear` cut to them by the scissor, which runs no shader: `Gpu::fill`, in the box's place in the scene, after the instances under it have been drawn. No other box gets a clear, since each would need a draw call of what lies under it first. On an Intel Core i9-13900K with nothing else running, on Mesa's software renderer, the two took `gpu/bar-shadow/1920x33@1.25` from 300 to 114 µs, and the bar's draw with `--draw-always` in a headless sway from 9.3 to 3.8 ms of CPU time.

## Text

`Font` in `crates/renderer/src/text.rs` sets a line of text with ab_glyph: each character is its font's glyph, at its advance, without shaping, which is right for the figures and labels a panel shows. A font draws only the signs it has: `Fonts::runs`, in tonish's `fonts.rs`, cuts a text where it needs another, and a sign the settings' font lacks is set in the one fontconfig picks for its `:charset=`, with the signs after it that the settings' font lacks too. `Pen::write_mixed` writes such a text on the settings' font's baseline, as the hovers do, and `Fonts::measure_mixed` measures it; the launcher and the workspaces set a whole text in the one font that `Pen::fallback` names. A sign no font has stays in the settings' font, as its empty box. A face holds its font's file and reads a glyph's outline from it only when the glyph is first drawn, so that it costs about its file's size and loads in about a millisecond on an Intel Core i9-13900K. tonish's sizes are pixels to the em, and ab_glyph's are the height of a line, from its ascent to its descent, so `Font` turns the one into the other: passed on as they are, they would set text smaller by as much as a fifth. A variable font draws the named instance it is opened at, counted from 1 as fontconfig counts them, and its default at 0 or at an instance it lacks; `Font` reads the instance's coordinates from the font's `fvar` table itself, since ttf-parser reads only its axes. It rasterises each glyph once per size, on whole physical pixels, and makes a `Text` of the coverage. A `Text`'s `distance` is not a distance: it is the value that makes the rasteriser's coverage of each pixel the glyph's own, `(0.5 − coverage) / scale`, so the CPU draws text exactly as the font made it, without a second way of drawing. The GPU draws a `Text` as its coverage, which `Shape::coverage` hands it: a texture of one channel over a quad on its pixels, between the instances of the shapes before and after it, so that the scene keeps its order and text costs the GPU one small upload and one draw call each. Both backends then draw the same pixels, and a panel with text animates on the GPU. `Sdf::distance` is the shader's function written again in Rust, so that the tests can check every shape's `sdf` against its `distance` without a GPU. The two have to change together.

A scene with a shape that has no `sdf`, such as an outline of an outline, is drawn by the CPU rasteriser, and the GPU shows the result as a texture. The surface stays with EGL even then: a compositor with explicit sync, such as Hyprland with NVIDIA's driver, ends the connection when a surface that EGL has drawn into gets a shared-memory buffer.

The two backends agree to within 2 per channel, which `the_gpu_draws_what_the_cpu_draws` in `gpu/tests.rs` checks, see [Testing](testing.md#unit-tests).

## Pictures

A `Bitmap` is a picture in pixels of their own colours, such as an app's icon, drawn once, at the size it shows at, into a `Pixmap`: straight RGBA, shared through an `Arc` by every frame that shows it. Its first pixel lies on a whole physical pixel, so that each of its pixels covers one of the buffer's and none is resampled. Its distance is only its box: both backends draw its `pixels` instead. The CPU blends each pixel over what is under it, at the bitmap's opacity and the window's coverage, as it blends a shape's colour; the GPU draws a quad over it with `gpu/bitmap.frag`, which fetches each pixel from a texture. A pixmap has an id of its own, by which the GPU keeps its texture from frame to frame rather than uploading it again; a texture that no frame has drawn for 600 frames goes, and so do the oldest beyond 256. The pixmaps of a `Reel`, which show one at a time in one place, as a GIF's frames do, share one texture, which the GPU fills with each as it shows: with a texture for each frame, a long GIF would fill the cache, and keep it full once it stopped, since only a frame drawn lets textures go. `a_reel_s_pixmaps_take_turns_in_one_texture` checks that a reel's pixmaps each show their own pixels from the one texture. `the_gpu_draws_bitmaps_where_the_cpu_does_between_other_shapes` holds the two to the same 2 per channel as every other shape.

## Icons

The icons tonish draws itself, on the bar, on the panels and in their chrome, are in `crates/tonish/src/icons/symbols.rs`, each a `Symbol`. A symbol is a few parts on a 24-unit grid, its ink from 2.75 to 21.25 units: shapes, which the solid styles fill and the others stroke; cuts, which the solid styles take out of a shape; lines; and dots, any of them dim, as a Wi-Fi arc the signal doesn't reach. Each `IconStyle` writes those parts as an SVG, with its own line width, caps, joins, corner radii and fills, and resvg draws it. They are SVGs rather than shapes with distances because the styles come from a page of SVGs the user chose them from, so that what was chosen is what is drawn, and resvg brings the masks, caps and joins they need, which would each be a distance of their own in every style. `Symbols::draw` draws one in a box `side` logical pixels square, as a `Bitmap` whose first pixel lies on a whole physical pixel: every place calls it through `Pen::icon`, in the set and the style the pen carries from the [`icons` settings](../reference/settings.md#icons), but for the settings' pickers, whose samples each show a set or a style of their own.

A symbol is drawn once for each style and size, in white, as a mask of each pixel's alpha, and a colour only colours that mask: its red, green and blue, with the mask's alpha, into a `Pixmap`. The colour's own alpha is the `Bitmap`'s opacity rather than the pixmap's, so that an icon fading with its panel is one pixmap, and one texture of the GPU's, on every frame of the fade, which `an_icon_that_fades_keeps_its_pixmap` checks, and `a_badge_that_fades_keeps_its_pixmap` for a badge's glyph. While one colour scheme crosses over into another, every icon's colour changes at every frame for 0.3 s. The colouring is on the CPU rather than a tint the backends apply to a `Bitmap`, which would change the renderer, both backends and the test that compares them, for no time worth having: during a crossover, the bar's draws, about 21 a monitor in its 0.3 s, one a frame at 60 Hz, took a median of 0.14 ms with the icons in Line or in Glow, no longer than a redraw without one, as [`just bench-desktop`](#on-the-gpu-in-a-compositor) measured on an NVIDIA RTX 4090 and an Intel Core i9-13900K. A style that takes two colours draws two masks: Accent duotone's fills and Glow's halo are in the colour scheme's accent, under the rest in the icon's colour, as a `Bitmap` each, the accent's first. The masks are kept by set, symbol, style, size in physical pixels and layer, and the coloured pixmaps by those and the colour; each store is cleared once it holds more than 1,024 masks or 512 pixmaps, since a bar and an open panel ask for a few dozen each and the rest are sizes and colours no longer shown.

Glow's halo is a plain line 1.8 times as wide as the icon's, which tonish blurs itself: five box blurs, down the columns and then along the rows, sized from the blur's deviation as resvg's `create_box_gauss` sizes them, in `filter/box_blur.rs` of resvg 0.48, after Ivan Kutskir's "Fastest Gaussian blur". With resvg's own `feGaussianBlur`, an icon's halo and line took 220 to 470 µs to draw, and with the boxes they take 60 to 90 µs, for a 30 to 60 px box on the same machine. resvg blurs with the same boxes from a deviation of 2 px, a box of 37 px or more, and with an IIR filter below that, where the boxes, which can't be narrower than three pixels, spread the halo wider, by up to 34 of 255 at 30 px. Glow's pixmaps reach an eighth of the box past it on every side, so that the halo isn't cut off at the box's edge.

The sets others drew are in `icons/sets.rs`: `IconSet`, and for each set a table from every `Symbol` to its `Drawing`, a file of `assets/icons/` built in with `include_str!`. A set drawn in one colour goes through the same masks: its drawing is scaled round its middle so that its median ink spans 18.5 of 24 units, as tonish's own does, and drawn in white. Pixelarticons, in a box of 24 pixels or more, is scaled by the largest whole number that fits instead, with `usvg::Options::shape_rendering` set to crisp edges, which turns resvg's antialiasing off, since any other scale would blur each of its pixels. Glyphs Poly keeps its colours, as `IconSet::keeps_colours` says: its drawings are drawn as they are, once for each size, a new colour draws them nothing new, and an icon that is off fades through the bitmap's opacity. Every set draws every symbol from a file. Where its authors drew none, its table names a drawing tonish made in the set's manner, in `assets/icons/tonish/`, or makes one of the set's own: `Slash` lays tonish's two-unit line from corner to corner over one at 0.4, and `Dim` draws one at a lower alpha. `Own`, tonish's symbol in the style, is for tonish's own set alone, so a set's drawing is the same in every style. `Symbols::fills` says whether a symbol's shapes are solid, for the tray's letter on its tile, which is then cut out of it. In a badge, `Symbols::draw_filled` fills tonish's own icons whatever the style, since a badge is too small for a line. Glow's halo for a set is its ink mask, blurred. An SVG that resvg can't read draws nothing, without a word in the log: tonish writes its own, and the tests draw every symbol in every style and in every set.

The graphs on the panels and in the hovers, `widgets::graph`, are not drawn this way: their frames, lines and columns are `RoundedRect`s, which the GPU draws, so that a graph keeps nothing between frames and a new reading only draws a few shapes again. A column's corners are round to a pixel at most, grown with the text, so that a narrow column has round ends and a wide one, as a day on the OS panel's boots, is a box with soft corners rather than a pill.

## The GPU's thread

The engine draws the first frame on the CPU and starts the GPU only after it, so that the panels never wait for the GPU. libEGL is loaded only then, and not at all with `--disable-gpu`, so tonish runs where there is none.

Everything EGL and OpenGL do happens on a thread of its own, `gles::Thread`, which starts EGL, compiles the shaders and then draws every surface's GPU frames for the rest of the run. The one exception is the [inlays](architecture.md#inlays), each drawn on a thread of its own, with a context of its own on the EGL display the GPU's thread started. That display may outlive the GPU's thread, so the thread lets go of its context as it ends: EGL destroys a context only once no thread has it current. Starting takes about 0.1 s, which on the engine's thread would stall every surface. And NVIDIA's driver makes the first frame cost about 45 ms on any thread but the one that started EGL, and about 2 ms on that one, so the thread that started EGL keeps it. The thread compiles the shaders on a context without a surface, which `EGL_KHR_surfaceless_context` allows and Mesa and NVIDIA's driver offer.

Until the thread reports that it has started, the engine draws every surface on the CPU. Then it draws every surface once more, which moves it to the GPU. From then on, the engine builds each frame's scene and sends it to the thread, which is why shapes are `Send`. The thread draws only the latest frame of each surface, so it never falls behind, and draws a scene with a shape the GPU has no form for on the CPU itself. A surface whose `SurfaceSpec` says `gpu: false` never moves: it stays on the CPU for good, as the frame's tiles, the rooms and the corners do. They are drawn once and small, which costs the CPU microseconds, while an EGL window would hold its buffers for as long as the surface lives.

A `Rim` is meant to be drawn in parts, each surface cutting out its own with `clip`, so that the parts meet without a seam and no pixel is drawn twice, which a translucent colour would show. A border is the shape `inset` by half its width and folded into a band by `stroke`, and its fill is the shape inset by the whole width, so the two never overlap either; the fold comes before the clip, where an `Outline` round a clipped shape would draw a line along every cut. The shader has no form for it, so it is drawn on the CPU.

The thread makes a surface's EGL window at its first frame, and right after that frame, draws it twice more. EGL allocates a window's buffers only as frames need them, and with NVIDIA's driver each allocation stalls a swap for 0.2 to 2 ms. The extra frames get that done while the surface shows the same image, rather than in the first frames of an animation, and coming after the first frame, they don't hold it up. An EGL window has to be destroyed before its surface: the engine holds a `gles::Window` for each, and dropping one destroys the window on the thread and waits for that, for no longer than tonish waits for the thread as it [ends](architecture.md#the-event-loop). The thread then calls glibc's `malloc_trim`, through `engine::trim`, since glibc keeps freed memory for the process to allocate again, and a card's frames, as large as the monitor, freed as the card closes, would stay in tonish's memory. Which vendor's EGL libglvnd loads, `engine::choose_vendor` decides before any thread starts, from the drivers of the machine's GPUs: NVIDIA's alone where every GPU runs its driver, and Mesa's alone where none does. The other vendor's libraries would only take memory, about 95 MB for Mesa's with its LLVM. Before it, `main` calls `engine::one_arena`, which has every thread allocate from glibc's main arena: `malloc_trim` hands back the free chunks of an arena a thread has to itself but never its free top, where 5 to 33 MiB of the faces read on the `fonts` threads stayed after a sweep down the settings' list of fonts. A thread keeps the arena it has, so `one_arena` has to come before any thread starts. `vendor.rs` holds the two and `engine::trim`, with the tests of the vendor's choice.

Once a surface is on the GPU, a commit without a frame, such as the one that gives it a new size, goes through the thread too, so that it falls between two of the surface's frames: one from the engine's thread could fall between a frame's attach and its commit, and a compositor with explicit sync ends the connection for a buffer committed without its sync point. The engine waits until the thread has made the commit, for no longer than it waits for a window's end, so that the commit reaches the compositor before the requests the engine makes after it. The order matters for a [reshape](architecture.md#reshaping): a bar whose size it changes takes the last configure that comes before the compositor answers the `wl_display.sync` the reshape sends after its commits. If its commit reached sway only after the sync, the bar could take a configure that sway sent with its old size as another surface changed, and draw its new look cut to it.

A frame that the driver refuses without an error, as NVIDIA's does now and then, `Display::show` tries again after 1, 10 and 50 ms, for the surfaces and the inlays alike, with a warning each time. It calls `eglSwapBuffers` itself, since khronos-egl's `swap_buffers` panics where the driver names no error.

If EGL or OpenGL fails, a frame is refused four times in a row, or the thread panics, every window is gone before the thread reports it. The engine then logs a warning, replaces the surfaces that were on the GPU with new ones, and draws everything on the CPU from then on.

## Adding a shape

1. Add a file in `crates/renderer/src/shapes/` with the struct and its `Shape` implementation, and export it from `shapes/mod.rs`. The struct has to be `Send`, because scenes go to the GPU's thread.
2. Implement `inside`, and `hole` if the shape is hollow, unless it is always small. Without them, every pixel it covers goes through `distance`.
3. Implement `sdf`, so that the GPU draws the shape. If it doesn't fit the shader's form, the form has to grow: in `signed_distance` in `gpu/shape.frag` and in `Sdf::distance` in `shapes/sdf.rs`, the same way.
4. Add it to `every_shape` in `shapes/mod.rs`, the list that three tests go through:
   - `bounds_enclose_every_shape` checks that `bounds` really contains the shape;
   - `stretches_hold_for_every_shape` checks `inside` and `hole` against `distance`;
   - `sdf_matches_distance_for_every_shape` checks `sdf` against `distance`.
5. Let `random_shape`, in the test fixtures in `shapes/fixtures.rs`, produce it, so that the reference test and the GPU test cover it.

## Adding an icon

1. Add a variant to `Symbol` in `crates/tonish/src/icons/symbols.rs`, and to `Symbol::ALL`, which the tests go through. The compiler can't tell whether `ALL` holds every symbol, so `all_holds_every_symbol` reads the variants from the enum's source and fails for one left out.
2. Give it its parts in `Symbol::parts`, on the 24-unit grid with its ink between 2.75 and 21.25 units: a `shape` for what the solid styles fill, a `cut` for what they take out of it, `line`s and `dot`s, and `.dim(true)` on a part that shows faintly.
3. Give it a line in every set's table in `crates/tonish/src/icons/sets.rs`. Each table is a match through the `table!` macro, so the build fails until every set has one:
   - `File("name")`, the set's drawing of it;
   - `Slash("name")`, one of the set's drawings faded, with tonish's slash over it, for an "off" the set doesn't draw;
   - `Dim("name", alpha)`, one of the set's drawings at a lower alpha, for a weaker Wi-Fi or a quieter speaker;
   - `From("folder", "name")`, a drawing from another folder of `assets/icons/`, for a drawing made for tonish in the set's manner, which goes in `tonish/`, named after the icon and the set's manner, as Solar's memory module is `From("tonish", "memory-duotone")`;
   - `SlashFrom("folder", "name")`, one of those faded, with the slash over it.

   A name is a file's in the set's folder of `assets/icons/`, or for `From` and `SlashFrom`, in the folder it names, without `.svg`, and a name with no file fails the build too.
4. Copy each new drawing of the set's own into its set's folder from the set's Iconify package:

   ```sh
   just fetch-icons solar skip-next-bold-duotone
   ```

   `assets/icons/fetch.py` takes the package and its version from the table in `assets/icons/README.md`, so that the drawing comes from the version the set's others came from, and writes the package's own drawing as a whole SVG, with only its `style` attributes dropped. It refuses a drawing with anything but shapes, paints and masks in it, or with a link to anything outside it, rather than change it.

   A drawing in `tonish/` is drawn by hand instead, on the set's square and in its line width, caps and corners, and `assets/icons/README.md` lists it under its set. `fetch.py` never writes there.
5. Run the tests, which catch a slip:
   - `all_holds_every_symbol` finds a symbol missing from `Symbol::ALL`;
   - `every_symbol_draws_in_every_style` draws each symbol in each style and finds ink;
   - `every_set_draws_every_symbol` does the same for every set;
   - `every_set_draws_the_same_icons_from_files` finds a set that draws a symbol from no file;
   - `every_vendored_file_is_named_in_a_table` finds a file in `assets/icons/` that no table names, those in `tonish/` too;
   - `every_stroked_set_s_line_is_its_drawings_stroke_width` finds a stroked set's drawing, one in `tonish/` too, whose line is not the set's.

## Measuring

At 160 Hz a frame has 6.25 ms for everything, drawing included. `crates/renderer/benches/draw.rs` measures the cases that matter, on the CPU and on the GPU:
- bars at scale 1 and 2, and 200 pixels thick;
- a bar at scale 1.25 with the shipped shadow under it, as `hang::shadow` casts it;
- 64 small translucent shapes;
- an opaque full screen;
- the overlay: a translucent layer over the whole screen with a card on it, the heaviest frame a launcher would draw.

```sh
just bench                 # every case, on the CPU and the GPU
just bench gpu             # only the GPU, or only the CPU with cpu
just bench-save before     # on the code as it was
just bench-compare before  # after your change
```

The GPU benchmarks draw into a framebuffer without a display, and wait for each frame to be finished. They need an EGL that offers Mesa's surfaceless platform, as [the GPU tests](testing.md#unit-tests) do, and are skipped without one. Neither kind includes showing the frame.

The lights round the border's line are timed in the shell's own tests instead, since only the shell lays out the shapes their outline is walked round: see [the timing tests](testing.md#unit-tests).

Measured on an Intel Core i9-13900K, with the renderer built for that CPU, as `.cargo/config.toml` does, and an NVIDIA RTX 4090 with the 615 driver:

| Case | CPU | GPU |
|---|---|---|
| `bar/1920x44@2` | 0.11 ms | 0.013 ms |
| `bar/1920x200@2` | 0.25 ms | 0.017 ms |
| `fullscreen/1920x1080@2` | 1.4 ms | 0.038 ms |
| `overlay/1920x1080@2` | 5.1 ms | 0.074 ms |

About 13 µs of every GPU time is a fixed cost, the same for any small surface, for handing the frame over and waiting for it.

### On the GPU, in a compositor

The benchmarks above stop before a frame is shown. `just bench-desktop` times the whole draw, as tonish's log reports it, from building the scene to swapping it: it starts tonish in a headless sway that composites on this machine's GPU, with two 3840×2160 monitors at scale 2, and prints the median and the slowest `took` of these cases:

- **warm redraws**, `tonish msg redraw` a tenth of a second apart, as in an animation;
- **resizes**, the bar's thickness changed back and forth in its settings, for which EGL allocates the surface's buffers again;
- **crossovers**, `theme.mode` turned from dark to light and back in the settings, with the icons in Line and then in Glow, a case each: every draw of the bar while the colours cross over, in which every icon is coloured again at every frame;
- **cold redraws**, each after ten seconds without one. With NVIDIA's driver, the first draw after that has taken 1 to 2 ms instead of 0.1, unless something else, such as a game, keeps the GPU busy.

`tonish --draw-always` draws every panel again as soon as it has drawn it, without waiting for the compositor's next frame, so that the figures in the corner show the most frames a second tonish reaches, and each draw's time, in your own session. On an NVIDIA RTX 4090, in a headless sway with two monitors at scale 2 and the engine logging at debug level, a bar 3840 by 88 pixels reached about 3,000 frames a second on each monitor on the GPU, and about 3,350 on the CPU, which then kept 82 % of a core busy. The frame itself takes 0.12 to 0.15 ms either way; the rest is handing the frame to the compositor.

A redraw counts with the slower of its two monitors' draws, a crossover with every draw of either, and `waited` is the longest that a draw waited for the GPU's thread, busy with the other monitor. Arguments change how many of each it measures and how long it idles, such as `just bench-desktop --cold 5 --idle 20`. It needs sway and a GPU that sway can composite on, and passes sway `--unsupported-gpu` for NVIDIA's driver. The [timing tests](testing.md#desktop-tests) hold the redraws and resizes to a budget.

### In your session

With `TONISH_LOG=engine=debug`, tonish logs each draw in your own session, with its size, the time it took, and `on=cpu` or `on=gpu`. Here tonish starts, gets `tonish msg redraw`, and ends with Ctrl+C:

```text
   0.000068827s  INFO engine::socket: listening socket=/run/user/1000/tonish-wayland-1.sock
   0.000345361s  INFO engine::wayland::outputs: monitor added monitor=HEADLESS-1 size=(1920.0, 1080.0) scale=2 zoom=1.0 surfaces=1
   0.000822006s DEBUG engine::wayland::draw: drew monitor=HEADLESS-1 surface=0 size=(3840, 88) on=cpu took=434.15µs
   0.025970083s DEBUG engine::gles: EGL started vendor=NVIDIA took=25.082495ms
   0.073747646s  INFO engine::gles: GPU started device=NVIDIA GeForce RTX 4090/PCIe/SSE2 took=72.860185ms
   0.076255002s DEBUG engine::gles: moved to the GPU monitor=HEADLESS-1 surface=0 took=2.471874ms
   0.076309759s DEBUG engine::gles: drew monitor=HEADLESS-1 surface=0 size=(3840, 88) on=gpu took=49.795µs waited=8.395µs
   1.501222744s DEBUG engine::wayland: message msg=redraw reply=ok
   1.501401184s DEBUG engine::gles: drew monitor=HEADLESS-1 surface=0 size=(3840, 88) on=gpu took=139.086µs waited=21.584µs
   1.802231057s  INFO engine::wayland: shutting down signal=SIGINT
```

`tonish msg redraw` draws every panel again, so you can time a draw whenever you like, and `--disable-gpu` keeps the panels on the CPU to compare. For a GPU draw, `took` is the time spent on the frame, building its scene on the engine's thread and drawing and swapping it on the GPU's thread, and `waited` is how long it waited in between for the GPU's thread, busy with other frames. Neither is the GPU's own work, which only the benchmarks measure. `moved to the GPU` is the time it took to make the surface's EGL window, before its first frame. Starting the GPU is no part of any draw: the `GPU started` line has a time of its own.
