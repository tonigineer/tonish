//! OpenGL ES 3.0, on whichever context is current, so that the engine can
//! draw into a Wayland surface and the tests into a framebuffer without a
//! display. Every shape becomes one instance of a quad over its box, and the
//! fragment shader evaluates its [`Sdf`] at each pixel's
//! centre, with the same coverage as [`cpu::draw`](crate::cpu::draw), so
//! that both backends draw the same pixels to within rounding.
//!
//! Text, and any shape that is [`Shape::coverage`] rather than a distance,
//! is a quad of its own between the instances, with its coverage as a
//! texture, so that the scene keeps its order.
//!
//! The instances of one draw call share one [`Gradient`], or none, as
//! uniforms, since every vertex attribute is taken: a shape painted across
//! another gradient than the one before it starts a draw call of its own.
//!
//! A scene with a shape the GPU has no form for is drawn by the CPU and
//! shown with [`Gpu::draw_image`]. Handing the surface back to the CPU
//! instead would mean committing a shared-memory buffer to it, which a
//! compositor with explicit sync rejects once EGL has drawn into it.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::offset_of;

use glow::HasContext;

use crate::scene::Rgba;
use crate::shapes::{Coverage, Gradient, Pixels, Sdf, Shape, Window};

const SHAPE: [&str; 2] = [include_str!("shape.vert"), include_str!("shape.frag")];
const IMAGE: [&str; 2] = [include_str!("image.vert"), include_str!("image.frag")];
const TEXT: [&str; 2] = [include_str!("text.vert"), include_str!("text.frag")];
/// A bitmap's quad is placed as text's is.
const BITMAP: [&str; 2] = [include_str!("text.vert"), include_str!("bitmap.frag")];

/// The layout of the attributes `new` declares, field by field.
#[repr(C)]
#[derive(Clone, Copy)]
struct Instance {
    rect: [f32; 4],
    radii: [f32; 4],
    /// The cut's centre and radius, and the outline's width.
    cut: [f32; 4],
    /// The edge's normal and offset, and the corners' radius, which is
    /// below 0 for a shape that melts into nothing.
    melt: [f32; 4],
    /// The melted shape's clip, as its corners.
    clip: [f32; 4],
    /// The waves on its edge: centre, amplitude and reach, with an amplitude
    /// of 0 for none, and how far its meniscus's tips are rounded off.
    wave: [f32; 4],
    /// The meniscus's foot, head, rise and lean: a rise of 0 for none, and
    /// below 0 for one parted into two drops.
    meniscus: [f32; 4],
    /// Its circles' spread, radii and turn.
    more: [f32; 4],
    /// The bulge's centre and height, 0 for none, and the edge's extent.
    bulge: [f32; 4],
    color: [u8; 4],
    /// The window's corners, and its edges' fades, as [`Window`] has them.
    window: [f32; 4],
    fade: [f32; 4],
    /// The sweep's pivot, from and turn, with a turn below 0 for none.
    sweep: [f32; 4],
    /// The shift and the width of the fade across the edge, as [`Sdf`] has
    /// them, and the form the box gives in, as its discriminant, which is its
    /// place in [`Form::ALL`](crate::shapes::Form::ALL). It shares this one
    /// because the 16 attributes OpenGL ES 3.0 promises are all taken.
    shadow: [f32; 4],
    /// The framebuffer's pixels a later shape covers whole and opaque, as
    /// [`covered`] gives them, which the quad leaves out; none where the
    /// right is not past the left.
    hidden: [f32; 4],
    /// As [`Give`](crate::shapes::Give) has it, but for its form, 0 for none.
    give: [f32; 4],
}

/// So far out that a shape without a window shows whole.
const NO_WINDOW: Window = Window {
    rect: [
        crate::scene::Point { x: -1e9, y: -1e9 },
        crate::scene::Point { x: 1e9, y: 1e9 },
    ],
    fade: [0.0; 4],
};

/// The framebuffer a scene is drawn into: its size in physical pixels, the
/// physical pixels per one of the scene's, and where the scene's origin is
/// in it.
struct Frame {
    size: (u32, u32),
    scale: f32,
    origin: (i32, i32),
}

/// A shape without [`Shape::sdf`], [`Shape::coverage`] or
/// [`Shape::pixels`] is in the scene. Nothing was drawn, so the caller can
/// draw the frame on the CPU and show it with [`Gpu::draw_image`].
#[derive(Debug, PartialEq)]
pub struct Unsupported;

/// Frees nothing when dropped: its GL objects go with the context.
pub struct Gpu {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    size: Option<glow::UniformLocation>,
    scale: Option<glow::UniformLocation>,
    origin: Option<glow::UniformLocation>,
    to: Option<glow::UniformLocation>,
    axis: Option<glow::UniformLocation>,
    /// Kept between frames so that its allocation is reused.
    instances: Vec<Instance>,
    /// What the instances gathered are painted across, which holds for a
    /// whole draw call.
    across: Option<Gradient>,
    /// For each shape of the frame, the pixels a later one covers, as
    /// [`Instance::hidden`] has them, kept for the same reason.
    hidden: Vec<[f32; 4]>,
    image: glow::Program,
    /// Without attributes, because the image program takes none, while the
    /// shapes' array would feed it their instances.
    image_vao: glow::VertexArray,
    image_height: Option<glow::UniformLocation>,
    texture: glow::Texture,
    /// Reallocated only when the size changes.
    texture_size: (u32, u32),
    text: glow::Program,
    text_rect: Option<glow::UniformLocation>,
    text_size: Option<glow::UniformLocation>,
    text_color: Option<glow::UniformLocation>,
    text_scale: Option<glow::UniformLocation>,
    text_window: Option<glow::UniformLocation>,
    text_fade: Option<glow::UniformLocation>,
    text_origin: Option<glow::UniformLocation>,
    /// One channel, and filled again for each text.
    coverage: glow::Texture,
    bitmap: glow::Program,
    bitmap_rect: Option<glow::UniformLocation>,
    bitmap_size: Option<glow::UniformLocation>,
    bitmap_opacity: Option<glow::UniformLocation>,
    bitmap_scale: Option<glow::UniformLocation>,
    bitmap_window: Option<glow::UniformLocation>,
    bitmap_fade: Option<glow::UniformLocation>,
    bitmap_origin: Option<glow::UniformLocation>,
    /// Each texture by the pixmap's id or its reel's, with the frame it was
    /// drawn in last and the pixmap it holds: an icon shown frame after
    /// frame is uploaded once, and a reel's frames each in turn.
    pixmaps: HashMap<u64, (glow::Texture, u64, u64)>,
    /// Frames drawn, by which a texture no frame has drawn for a while goes.
    frame: u64,
}

/// How many frames a pixmap's texture stays undrawn before it goes, and the
/// most textures kept: a list of icons scrolled through keeps those it may
/// show again soon, and no more.
const PIXMAP_FRAMES: u64 = 600;
const PIXMAPS: usize = 256;

/// # Safety
///
/// `gl` has to be current on this thread.
unsafe fn compile(
    gl: &glow::Context,
    [vertex, fragment]: [&str; 2],
) -> Result<glow::Program, String> {
    // SAFETY: the caller keeps the context current.
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            // Only marked for deletion: the program keeps it.
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

/// # Safety
///
/// `gl` has to be current on this thread.
unsafe fn nearest_texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    // SAFETY: the caller keeps the context current.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        // Without mipmaps a texture is only complete with a filter that
        // needs none; `texelFetch` ignores the filter itself.
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        Ok(texture)
    }
}

impl Gpu {
    /// Compiles the shaders. `load` looks up a GL function by name, as
    /// `eglGetProcAddress` does.
    ///
    /// # Safety
    ///
    /// The context `load` belongs to has to be current on this thread now,
    /// and whenever the returned `Gpu` is used.
    pub unsafe fn new(load: impl FnMut(&str) -> *const c_void) -> Result<Self, String> {
        // SAFETY: the caller keeps the context current, which every call
        // below needs.
        unsafe {
            let gl = glow::Context::from_loader_function(load);
            let program = compile(&gl, SHAPE)?;
            let image = compile(&gl, IMAGE)?;
            let text = compile(&gl, TEXT)?;
            let bitmap = compile(&gl, BITMAP)?;
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            let stride = size_of::<Instance>() as i32;
            // The indices are the locations in `shape.vert`.
            for (index, kind, offset) in [
                (0, glow::FLOAT, offset_of!(Instance, rect)),
                (1, glow::FLOAT, offset_of!(Instance, radii)),
                (2, glow::FLOAT, offset_of!(Instance, cut)),
                (3, glow::UNSIGNED_BYTE, offset_of!(Instance, color)),
                (4, glow::FLOAT, offset_of!(Instance, melt)),
                (5, glow::FLOAT, offset_of!(Instance, clip)),
                (6, glow::FLOAT, offset_of!(Instance, wave)),
                (7, glow::FLOAT, offset_of!(Instance, meniscus)),
                (8, glow::FLOAT, offset_of!(Instance, more)),
                (9, glow::FLOAT, offset_of!(Instance, bulge)),
                (10, glow::FLOAT, offset_of!(Instance, window)),
                (11, glow::FLOAT, offset_of!(Instance, fade)),
                (12, glow::FLOAT, offset_of!(Instance, sweep)),
                (13, glow::FLOAT, offset_of!(Instance, shadow)),
                (14, glow::FLOAT, offset_of!(Instance, hidden)),
                (15, glow::FLOAT, offset_of!(Instance, give)),
            ] {
                gl.enable_vertex_attrib_array(index);
                // Normalised, so that the colour bytes arrive as 0..1.
                let normalised = kind == glow::UNSIGNED_BYTE;
                gl.vertex_attrib_pointer_f32(index, 4, kind, normalised, stride, offset as i32);
                gl.vertex_attrib_divisor(index, 1);
            }
            let image_vao = gl.create_vertex_array()?;
            let texture = nearest_texture(&gl)?;
            let coverage = nearest_texture(&gl)?;
            Ok(Self {
                bitmap_rect: gl.get_uniform_location(bitmap, "u_rect"),
                bitmap_size: gl.get_uniform_location(bitmap, "u_size"),
                bitmap_opacity: gl.get_uniform_location(bitmap, "u_opacity"),
                bitmap_scale: gl.get_uniform_location(bitmap, "u_scale"),
                bitmap_window: gl.get_uniform_location(bitmap, "u_window"),
                bitmap_fade: gl.get_uniform_location(bitmap, "u_fade"),
                bitmap_origin: gl.get_uniform_location(bitmap, "u_origin"),
                bitmap,
                pixmaps: HashMap::new(),
                frame: 0,
                size: gl.get_uniform_location(program, "u_size"),
                scale: gl.get_uniform_location(program, "u_scale"),
                origin: gl.get_uniform_location(program, "u_origin"),
                to: gl.get_uniform_location(program, "u_to"),
                axis: gl.get_uniform_location(program, "u_axis"),
                image_height: gl.get_uniform_location(image, "u_height"),
                text_rect: gl.get_uniform_location(text, "u_rect"),
                text_size: gl.get_uniform_location(text, "u_size"),
                text_color: gl.get_uniform_location(text, "u_color"),
                text_scale: gl.get_uniform_location(text, "u_scale"),
                text_window: gl.get_uniform_location(text, "u_window"),
                text_fade: gl.get_uniform_location(text, "u_fade"),
                text_origin: gl.get_uniform_location(text, "u_origin"),
                text,
                coverage,
                gl,
                program,
                vao,
                buffer,
                instances: Vec::new(),
                across: None,
                hidden: Vec::new(),
                image,
                image_vao,
                texture,
                texture_size: (0, 0),
            })
        }
    }

    /// The GPU and its driver, as `GL_RENDERER` names them, for the log.
    pub fn device(&self) -> String {
        // SAFETY: `new`'s caller keeps the context current.
        unsafe { self.gl.get_parameter_string(glow::RENDERER) }
    }

    /// Clears the framebuffer bound now, `w` × `h` physical pixels, and
    /// draws the shapes into it, as [`cpu::draw`](crate::cpu::draw) does
    /// into its buffer.
    pub fn draw(
        &mut self,
        w: u32,
        h: u32,
        scale: f32,
        shapes: &[Box<dyn Shape>],
    ) -> Result<(), Unsupported> {
        self.draw_at(w, h, scale, (0, 0), shapes)
    }

    /// As [`Gpu::draw`], with the scene's origin at the physical pixel
    /// `origin`, as [`cpu::draw_at`](crate::cpu::draw_at) has it.
    pub fn draw_at(
        &mut self,
        w: u32,
        h: u32,
        scale: f32,
        origin: (i32, i32),
        shapes: &[Box<dyn Shape>],
    ) -> Result<(), Unsupported> {
        // Text's shader paints in one colour, so text across two is the
        // CPU's too.
        if shapes.iter().any(|s| {
            s.sdf().is_none()
                && (s.coverage().is_none() || s.gradient().is_some())
                && s.pixels().is_none()
        }) {
            return Err(Unsupported);
        }
        let gl = &self.gl;
        // SAFETY: `new`'s caller keeps the context current.
        unsafe {
            gl.viewport(0, 0, w as i32, h as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            // Premultiplied source-over, as the CPU rasteriser blends.
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.instances.clear();
        let frame = Frame {
            size: (w, h),
            scale,
            origin,
        };
        // Front to back, each shape gets the largest box drawn after it, of
        // those that cover pixels whole and opaque: a bar's shadow lies
        // under its body, which draws over the shadow's fragments there.
        // Every fragment costs the whole shader, so that on Mesa's software
        // renderer the shadow's alone made a draw of the bar 1.6 times as
        // slow. Left out, they change no pixel: the box blends over them at
        // an alpha of exactly 1.
        self.hidden.clear();
        self.hidden.resize(shapes.len(), [0.0; 4]);
        let (mut largest, mut filled) = ([0.0; 4], None);
        for (k, shape) in shapes.iter().enumerate().rev() {
            self.hidden[k] = largest;
            if let Some(c) = covered(shape.as_ref(), &frame)
                && area(c) > area(largest)
            {
                (largest, filled) = (c, Some(k));
            }
        }
        for (k, shape) in shapes.iter().enumerate() {
            let window = shape.window().unwrap_or(NO_WINDOW);
            match (shape.sdf(), shape.coverage()) {
                (Some(sdf), _) if shape.clears() => {
                    self.shapes(&frame);
                    self.across = shape.gradient();
                    let hidden = self.hidden[k];
                    self.instances
                        .push(instance(&sdf, shape.color(), window, hidden));
                    self.cut(&frame);
                }
                (Some(sdf), _) => {
                    if self.across != shape.gradient() {
                        self.shapes(&frame);
                        self.across = shape.gradient();
                    }
                    let mut hidden = self.hidden[k];
                    // The largest box's whole pixels too, a bar's body, are
                    // fragments of the whole shader for one colour, which a
                    // clear writes instead, in the box's place in the
                    // scene's order. One box at most, since each takes a
                    // draw call of what lies under it first.
                    if filled == Some(k) {
                        self.shapes(&frame);
                        self.fill(&frame, largest, shape.color());
                        hidden = largest;
                    }
                    self.instances
                        .push(instance(&sdf, shape.color(), window, hidden));
                }
                (None, Some(coverage)) => {
                    self.shapes(&frame);
                    self.text(&frame, &coverage, shape.color(), window);
                }
                (None, None) => {
                    let Some(pixels) = shape.pixels() else {
                        unreachable!("checked above")
                    };
                    self.shapes(&frame);
                    self.bitmap(&frame, &pixels, window);
                }
            }
        }
        self.shapes(&frame);
        self.forget_pixmaps();
        Ok(())
    }

    /// Lets go of the textures of pixmaps no frame has drawn for a while,
    /// and of the oldest past the most kept.
    fn forget_pixmaps(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        let mut gone: Vec<u64> = (self.pixmaps.iter())
            .filter(|(_, (_, at, _))| frame - at > PIXMAP_FRAMES)
            .map(|(id, _)| *id)
            .collect();
        if self.pixmaps.len() - gone.len() > PIXMAPS {
            let mut by_age: Vec<(u64, u64)> = (self.pixmaps.iter())
                .filter(|(id, _)| !gone.contains(id))
                .map(|(id, (_, at, _))| (*at, *id))
                .collect();
            by_age.sort_unstable();
            let over = by_age.len() - PIXMAPS;
            gone.extend(by_age[..over].iter().map(|(_, id)| *id));
        }
        for id in gone {
            if let Some((texture, ..)) = self.pixmaps.remove(&id) {
                // SAFETY: `new`'s caller keeps the context current.
                unsafe { self.gl.delete_texture(texture) };
            }
        }
    }

    /// Draws the instances gathered so far and empties them: one draw call
    /// for them all, which OpenGL blends in order, keeping the scene's
    /// back-to-front order.
    fn shapes(&mut self, frame: &Frame) {
        let Frame {
            size: (w, h),
            scale,
            origin: (ox, oy),
        } = *frame;
        if self.instances.is_empty() {
            return;
        }
        // SAFETY: `Instance` is `repr(C)` from 4-byte fields, so it has no
        // padding, and every byte of it is initialised.
        let bytes = unsafe {
            std::slice::from_raw_parts(
                self.instances.as_ptr().cast::<u8>(),
                size_of_val(self.instances.as_slice()),
            )
        };
        let gl = &self.gl;
        // SAFETY: `new`'s caller keeps the context current.
        unsafe {
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(self.size.as_ref(), w as f32, h as f32);
            gl.uniform_1_f32(self.scale.as_ref(), scale);
            gl.uniform_2_f32(self.origin.as_ref(), ox as f32, oy as f32);
            let f = |v: u8| v as f32 / 255.0;
            let (to, [p0, p1]) = (self.across).map_or(
                (Rgba::from_rgb(0, 0, 0, 0.0), [Default::default(); 2]),
                |g| (g.to, [g.p0, g.p1]),
            );
            gl.uniform_4_f32(self.to.as_ref(), f(to.r), f(to.g), f(to.b), f(to.a));
            gl.uniform_4_f32(self.axis.as_ref(), p0.x, p0.y, p1.x, p1.y);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            // A ring of eight triangles round the hidden pixels, as
            // `shape.vert` places them.
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 10, self.instances.len() as i32);
        }
        self.instances.clear();
    }

    /// Draws the instances gathered so far as [`Gpu::shapes`] does, but
    /// taking away what lies under them rather than painting over it, as
    /// [`Shape::clears`] asks: what is there keeps one less their alpha of
    /// every channel, and their colour adds nothing. In a batch of their
    /// own, since the blend function holds for a whole draw call.
    fn cut(&mut self, frame: &Frame) {
        // SAFETY: `new`'s caller keeps the context current.
        unsafe {
            self.gl.blend_func(glow::ZERO, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.shapes(frame);
        // SAFETY: as above.
        unsafe { self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA) };
    }

    /// Clears the framebuffer's pixels `[x0, y0, x1, y1]`, counted from its
    /// top left, to `color`, opaque, which blending it at an alpha of 1
    /// would write too.
    fn fill(&mut self, frame: &Frame, [x0, y0, x1, y1]: [f32; 4], color: Rgba) {
        let (w, h) = (frame.size.0 as f32, frame.size.1 as f32);
        let (x0, y0, x1, y1) = (x0.max(0.0), y0.max(0.0), x1.min(w), y1.min(h));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let gl = &self.gl;
        let f = |v: u8| v as f32 / 255.0;
        // SAFETY: `new`'s caller keeps the context current.
        unsafe {
            gl.enable(glow::SCISSOR_TEST);
            // OpenGL counts rows from the bottom.
            let (x, y) = (x0 as i32, (h - y1) as i32);
            gl.scissor(x, y, (x1 - x0) as i32, (y1 - y0) as i32);
            gl.clear_color(f(color.r), f(color.g), f(color.b), 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.disable(glow::SCISSOR_TEST);
        }
    }

    /// One text's coverage, uploaded as a texture of one channel and drawn
    /// over its pixels, which the quad covers whole, since the coverage
    /// starts on a whole physical pixel.
    fn text(&mut self, frame: &Frame, c: &Coverage<'_>, color: Rgba, window: Window) {
        let Frame {
            size: (w, h),
            scale,
            origin: (ox, oy),
        } = *frame;
        let (cw, ch) = (c.size.0 as i32, c.size.1 as i32);
        if cw == 0 || ch == 0 {
            return;
        }
        let gl = &self.gl;
        // SAFETY: `new`'s caller keeps the context current, and `data`
        // holds the cw × ch bytes the upload reads, in rows packed tight,
        // which an unpack alignment of 1 says.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.coverage));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                cw,
                ch,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&c.data[..(cw * ch) as usize])),
            );
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.use_program(Some(self.text));
            let (x, y) = ((c.origin.0 + ox) as f32, (c.origin.1 + oy) as f32);
            gl.uniform_4_f32(self.text_rect.as_ref(), x, y, cw as f32, ch as f32);
            gl.uniform_2_f32(self.text_size.as_ref(), w as f32, h as f32);
            let f = |v: u8| v as f32 / 255.0;
            let (r, g, b, a) = (f(color.r), f(color.g), f(color.b), f(color.a));
            gl.uniform_4_f32(self.text_color.as_ref(), r, g, b, a);
            gl.uniform_1_f32(self.text_scale.as_ref(), scale);
            let [p0, p1] = window.rect;
            gl.uniform_4_f32(self.text_window.as_ref(), p0.x, p0.y, p1.x, p1.y);
            let [left, top, right, bottom] = window.fade;
            gl.uniform_4_f32(self.text_fade.as_ref(), left, top, right, bottom);
            gl.uniform_2_f32(self.text_origin.as_ref(), ox as f32, oy as f32);
            gl.bind_vertex_array(Some(self.image_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    /// One bitmap's pixels, uploaded as an RGBA texture and drawn over its
    /// pixels one to one, as text's coverage is.
    fn bitmap(&mut self, frame: &Frame, b: &Pixels<'_>, window: Window) {
        let Frame {
            size: (w, h),
            scale,
            origin: (ox, oy),
        } = *frame;
        let (bw, bh) = (b.size.0 as i32, b.size.1 as i32);
        if bw == 0 || bh == 0 {
            return;
        }
        let frame = self.frame;
        let gl = &self.gl;
        // SAFETY: `new`'s caller keeps the context current, and `rgba`
        // holds the bw × bh pixels the upload reads.
        unsafe {
            let held = match self.pixmaps.get_mut(&b.reel) {
                Some((texture, at, held)) => {
                    *at = frame;
                    gl.bind_texture(glow::TEXTURE_2D, Some(*texture));
                    std::mem::replace(held, b.id) == b.id
                }
                None => {
                    let Ok(texture) = nearest_texture(gl) else {
                        return;
                    };
                    self.pixmaps.insert(b.reel, (texture, frame, b.id));
                    false
                }
            };
            if !held {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    bw,
                    bh,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&b.rgba[..(bw * bh * 4) as usize])),
                );
            }
            gl.use_program(Some(self.bitmap));
            let (x, y) = ((b.origin.0 + ox) as f32, (b.origin.1 + oy) as f32);
            gl.uniform_4_f32(self.bitmap_rect.as_ref(), x, y, bw as f32, bh as f32);
            gl.uniform_2_f32(self.bitmap_size.as_ref(), w as f32, h as f32);
            gl.uniform_1_f32(self.bitmap_opacity.as_ref(), b.opacity);
            gl.uniform_1_f32(self.bitmap_scale.as_ref(), scale);
            let [p0, p1] = window.rect;
            gl.uniform_4_f32(self.bitmap_window.as_ref(), p0.x, p0.y, p1.x, p1.y);
            let [left, top, right, bottom] = window.fade;
            gl.uniform_4_f32(self.bitmap_fade.as_ref(), left, top, right, bottom);
            gl.uniform_2_f32(self.bitmap_origin.as_ref(), ox as f32, oy as f32);
            gl.bind_vertex_array(Some(self.image_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    /// Copies `px`, a frame as [`cpu::draw`](crate::cpu::draw) leaves it,
    /// into the framebuffer bound now, unchanged.
    ///
    /// # Panics
    ///
    /// If `px` is shorter than `w * h * 4` bytes.
    pub fn draw_image(&mut self, w: u32, h: u32, px: &[u8]) {
        let px = &px[..(w * h * 4) as usize];
        let gl = &self.gl;
        // SAFETY: `new`'s caller keeps the context current, and `px` holds
        // the w × h pixels the upload reads.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            let data = glow::PixelUnpackData::Slice(Some(px));
            if self.texture_size == (w, h) {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    data,
                );
            } else {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w as i32,
                    h as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    data,
                );
                self.texture_size = (w, h);
            }
            gl.viewport(0, 0, w as i32, h as i32);
            // A copy, not a blend: the frame is complete as it is.
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.image));
            gl.uniform_1_f32(self.image_height.as_ref(), h as f32);
            gl.bind_vertex_array(Some(self.image_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }
}

/// The framebuffer's pixels `shape` covers whole and opaque, in a `frame`,
/// as the top-left and bottom-right corners of the rectangle they fill, if
/// it is a box without a window: those whose centres lie a physical pixel
/// or more inside its sides, and inside the rectangle its corners leave
/// straight, where its coverage is 1 by half a pixel to spare. Never a
/// shape that clears, which leaves nothing there rather than its opaque
/// colour, nor one painted across two colours, which a clear to one can't
/// stand in for, and whose other colour may not be opaque.
fn covered(shape: &dyn Shape, frame: &Frame) -> Option<[f32; 4]> {
    if shape.clears() || shape.gradient().is_some() {
        return None;
    }
    let sdf = shape.sdf()?;
    let plain = sdf.melt.is_none()
        && sdf.cut_radius <= 0.0
        && sdf.outline <= 0.0
        && sdf.sweep.is_none()
        && sdf.soft <= 0.0;
    if !plain || shape.color().a != 255 || shape.window().is_some() {
        return None;
    }
    let s = frame.scale;
    let inset = sdf.radii.into_iter().fold(1.0 / s, f32::max);
    let first = |centre: f32, half: f32, origin: i32| {
        ((centre - half + inset) * s + origin as f32 - 0.5).ceil()
    };
    let past = |centre: f32, half: f32, origin: i32| {
        ((centre + half - inset) * s + origin as f32 - 0.5).floor() + 1.0
    };
    let (cx, cy) = (sdf.center.x + sdf.shift.x, sdf.center.y + sdf.shift.y);
    let (ox, oy) = frame.origin;
    let (x0, x1) = (first(cx, sdf.half.x, ox), past(cx, sdf.half.x, ox));
    let (y0, y1) = (first(cy, sdf.half.y, oy), past(cy, sdf.half.y, oy));
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

fn area([x0, y0, x1, y1]: [f32; 4]) -> f32 {
    (x1 - x0).max(0.0) * (y1 - y0).max(0.0)
}

/// A shape's form as the shader takes it.
fn instance(sdf: &Sdf, c: Rgba, window: Window, hidden: [f32; 4]) -> Instance {
    let (melt, clip, wave, meniscus, more, bulge) = match sdf.melt {
        Some(m) => (
            [m.normal.x, m.normal.y, m.offset, m.radius],
            [m.clip[0].x, m.clip[0].y, m.clip[1].x, m.clip[1].y],
            {
                let tip = m.meniscus.and_then(|l| l.tip).unwrap_or(0.0);
                m.wave.map_or([0.0, 0.0, 0.0, tip], |w| {
                    [w.center, w.amplitude, w.reach, tip]
                })
            },
            m.meniscus.map_or([0.0; 4], |l| {
                let rise = if l.tip.is_some() { -l.rise } else { l.rise };
                [l.foot, l.head, rise, l.lean]
            }),
            m.meniscus
                .map_or([0.0; 4], |l| [l.spread, l.radii.x, l.radii.y, l.turn]),
            {
                let [lo, hi] = m.extent;
                m.bulge
                    .map_or([0.0, 0.0, lo, hi], |b| [b.center, b.height, lo, hi])
            },
        ),
        None => (
            [0.0, 0.0, 0.0, -1.0],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
        ),
    };
    Instance {
        rect: [sdf.center.x, sdf.center.y, sdf.half.x, sdf.half.y],
        radii: sdf.radii,
        cut: [sdf.cut.x, sdf.cut.y, sdf.cut_radius, sdf.outline],
        melt,
        clip,
        wave,
        meniscus,
        more,
        bulge,
        color: [c.r, c.g, c.b, c.a],
        window: {
            let [p0, p1] = window.rect;
            [p0.x, p0.y, p1.x, p1.y]
        },
        fade: window.fade,
        sweep: sdf.sweep.map_or([0.0, 0.0, 0.0, -1.0], |s| {
            [s.pivot.x, s.pivot.y, s.from, s.turn]
        }),
        shadow: {
            let form = (sdf.melt.and_then(|m| m.give)).map_or(0.0, |g| g.form as u8 as f32);
            [sdf.shift.x, sdf.shift.y, sdf.soft, form]
        },
        hidden,
        give: (sdf.melt.and_then(|m| m.give))
            .map_or([0.0; 4], |g| [g.drawn, g.swing, g.sag, g.inset]),
    }
}

#[cfg(test)]
mod headless;

#[cfg(test)]
mod tests;
