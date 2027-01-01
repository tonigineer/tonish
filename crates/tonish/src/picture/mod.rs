//! Pictures from files, decoded and scaled in pure Rust, for the
//! wallpaper the settings window shows ([`crate::wallpaper`]), the
//! pictures the NZXT Kraken's screen shows ([`crate::widgets::nzxt`]) and
//! the players' covers ([`crate::widgets::player`]): a JPEG or a PNG
//! decoded as it is, a GIF frame by frame as it shows, and scaled down with
//! a box filter, since a bitmap is never resampled once it is drawn.

use std::path::Path;

#[cfg(test)]
mod tests;

/// A picture as decoded: `size.1` rows of `size.0` pixels from the top,
/// each `channels` bytes, grey, grey and alpha, RGB or straight RGBA.
pub(crate) struct Picture {
    pub size: (usize, usize),
    pub channels: usize,
    pub bytes: Vec<u8>,
}

#[cfg(test)]
impl Picture {
    pub fn from_fn(size: (usize, usize), rgba: impl Fn(usize, usize) -> [u8; 4]) -> Self {
        let bytes = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .flat_map(|(x, y)| rgba(x, y))
            .collect();
        Self {
            size,
            channels: 4,
            bytes,
        }
    }
}

/// The picture in the file at `path`, as [`decode_bytes`] reads it.
pub(crate) fn decode(path: &Path) -> Result<Picture, String> {
    decode_bytes(std::fs::read(path).map_err(|e| e.to_string())?)
}

/// The picture whose file holds `data`, a JPEG or a PNG by its first bytes.
/// Wallpapers, photos and covers are nearly always one or the other, and
/// WebP, BMP and SVG would each need another decoder.
pub(crate) fn decode_bytes(data: Vec<u8>) -> Result<Picture, String> {
    match data.as_slice() {
        [0xff, 0xd8, 0xff, ..] => jpeg(data),
        [0x89, b'P', b'N', b'G', ..] => png(&data),
        _ => Err("it is neither a JPEG nor a PNG".into()),
    }
}

fn jpeg(data: Vec<u8>) -> Result<Picture, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
    let bytes = decoder.decode().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the JPEG has no size")?;
    let size = (usize::from(info.width), usize::from(info.height));
    let channels = bytes.len() / (size.0 * size.1).max(1);
    if channels != 3 {
        return Err(format!("the JPEG decoded to {channels} bytes a pixel"));
    }
    Ok(Picture {
        size,
        channels,
        bytes,
    })
}

fn png(data: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("the PNG is too large")?];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        // EXPAND makes indexed colours RGB or RGBA.
        png::ColorType::Indexed => return Err("the PNG's colours stayed indexed".into()),
    };
    bytes.truncate(info.buffer_size());
    Ok(Picture {
        size: (info.width as usize, info.height as usize),
        channels,
        bytes,
    })
}

/// `picture` scaled to cover a frame `pixels` large, cut to its
/// proportions from the middle, as straight RGBA.
pub(crate) fn cover(picture: &Picture, pixels: (usize, usize)) -> Picture {
    let (w, h) = (picture.size.0 as f32, picture.size.1 as f32);
    let (mw, mh) = (pixels.0.max(1) as f32, pixels.1.max(1) as f32);
    let k = (mw / w).max(mh / h);
    let (cw, ch) = (mw / k, mh / k);
    let from = [
        (w - cw) / 2.0,
        (h - ch) / 2.0,
        (w + cw) / 2.0,
        (h + ch) / 2.0,
    ];
    Picture {
        size: pixels,
        channels: 4,
        bytes: scale(picture, from, pixels),
    }
}

/// The part `from` of `picture`, its corners in its pixels, scaled to
/// `size` as straight RGBA, each pixel the average of those it covers,
/// which keeps a large picture's detail where picking one of them would
/// lose it. What lies outside the picture is clear.
pub(crate) fn scale(
    picture: &Picture,
    [x0, y0, x1, y1]: [f32; 4],
    size: (usize, usize),
) -> Vec<u8> {
    let (w, h) = picture.size;
    let channels = picture.channels;
    let (n, m) = (size.0.max(1), size.1.max(1));
    let (sx, sy) = ((x1 - x0) / n as f32, (y1 - y0) / m as f32);
    let (steps_x, steps_y) = (
        sx.abs().ceil().max(1.0) as usize,
        sy.abs().ceil().max(1.0) as usize,
    );
    let count = (steps_x * steps_y) as f32;
    let at = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * channels;
        let b = &picture.bytes[i..i + channels];
        let [r, g, bl, a] = match channels {
            4 => [b[0], b[1], b[2], b[3]],
            3 => [b[0], b[1], b[2], 255],
            2 => [b[0], b[0], b[0], b[1]],
            _ => [b[0], b[0], b[0], 255],
        };
        // Premultiplied, so that clear pixels lend the average no colour.
        let a = f32::from(a) / 255.0;
        [f32::from(r) * a, f32::from(g) * a, f32::from(bl) * a, a]
    };
    let mut out = vec![0u8; n * m * 4];
    for ty in 0..m {
        for tx in 0..n {
            let mut sum = [0.0f32; 4];
            for j in 0..steps_y {
                let y = (y0 + (ty as f32 + (j as f32 + 0.5) / steps_y as f32) * sy).floor();
                if y < 0.0 || y as usize >= h {
                    continue;
                }
                for i in 0..steps_x {
                    let x = (x0 + (tx as f32 + (i as f32 + 0.5) / steps_x as f32) * sx).floor();
                    if x < 0.0 || x as usize >= w {
                        continue;
                    }
                    for (s, v) in sum.iter_mut().zip(at(x as usize, y as usize)) {
                        *s += v;
                    }
                }
            }
            let a = sum[3] / count;
            if a > 0.0 {
                let o = (ty * n + tx) * 4;
                for (c, s) in out[o..o + 3].iter_mut().zip(sum) {
                    *c = (s / count / a).round().clamp(0.0, 255.0) as u8;
                }
                out[o + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    out
}

/// Clears straight RGBA `rgba`, `w` × `h` pixels, outside its corners
/// rounded `round` pixels, each pixel at a corner as far as the round
/// leaves it out: a [`renderer::Window`] cuts a bitmap by its straight sides
/// alone.
pub(crate) fn round_corners(rgba: &mut [u8], (w, h): (usize, usize), round: f32) {
    let r = round.min(w as f32 / 2.0).min(h as f32 / 2.0);
    if r <= 0.0 {
        return;
    }
    let reach = r.ceil() as usize;
    for y in (0..reach).chain(h.saturating_sub(reach).max(reach)..h) {
        for x in (0..reach).chain(w.saturating_sub(reach).max(reach)..w) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = px.clamp(r, w as f32 - r);
            let cy = py.clamp(r, h as f32 - r);
            let out = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r;
            let cover = (0.5 - out).clamp(0.0, 1.0);
            let a = &mut rgba[(y * w + x) * 4 + 3];
            *a = (f32::from(*a) * cover).round() as u8;
        }
    }
}

/// Whether the file at `path` is a GIF, by its first bytes.
pub(crate) fn is_gif(path: &Path) -> bool {
    let mut head = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok_and(|()| &head == b"GIF8")
}

/// The most bytes a GIF's canvas may take, about 3600 pixels square. The
/// GIF's header sets its size in two 16-bit numbers, which a broken file
/// may set as high as 65535 × 65535, 17 GB of canvas.
const GIF_CANVAS: usize = 50 << 20;

/// The GIF at `path` frame by frame as it shows, each the whole of it as
/// straight RGBA, with how long it shows in hundredths of a second, until
/// `each` wants no more: a frame draws over what the one before left, as
/// that one's disposal has it.
pub(crate) fn gif(path: &Path, mut each: impl FnMut(Picture, u16) -> bool) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(file).map_err(|e| e.to_string())?;
    let (w, h) = (usize::from(decoder.width()), usize::from(decoder.height()));
    if w * h * 4 > GIF_CANVAS {
        return Err(format!("the GIF is {w} × {h}, too large to read"));
    }
    let mut canvas = vec![0u8; w * h * 4];
    let mut any = false;
    while let Some(frame) = decoder.read_next_frame().map_err(|e| e.to_string())? {
        any = true;
        let before = (frame.dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        let (left, top) = (usize::from(frame.left), usize::from(frame.top));
        let (fw, fh) = (usize::from(frame.width), usize::from(frame.height));
        let inside = |x: usize, y: usize| {
            (left + x < w && top + y < h).then(|| ((top + y) * w + left + x) * 4)
        };
        for y in 0..fh {
            for x in 0..fw {
                let from = (y * fw + x) * 4;
                let pixel = &frame.buffer[from..from + 4];
                if let Some(to) = inside(x, y)
                    && pixel[3] > 0
                {
                    canvas[to..to + 4].copy_from_slice(pixel);
                }
            }
        }
        let shown = Picture {
            size: (w, h),
            channels: 4,
            bytes: canvas.clone(),
        };
        if !each(shown, frame.delay) {
            return Ok(());
        }
        match frame.dispose {
            gif::DisposalMethod::Background => {
                for y in 0..fh {
                    for x in 0..fw {
                        if let Some(to) = inside(x, y) {
                            canvas[to..to + 4].fill(0);
                        }
                    }
                }
            }
            gif::DisposalMethod::Previous => canvas = before.unwrap_or(canvas),
            _ => {}
        }
    }
    if any {
        Ok(())
    } else {
        Err("the GIF has no frame".into())
    }
}

/// The picture at `path` as it first shows: a JPEG's or a PNG's, or a
/// GIF's first frame.
pub(crate) fn first_frame(path: &Path) -> Result<Picture, String> {
    if !is_gif(path) {
        return decode(path);
    }
    let mut first = None;
    gif(path, |p, _| {
        first = Some(p);
        false
    })?;
    first.ok_or_else(|| "the GIF has no frame".into())
}
