//! A picture on the Kraken's screen: a still one or a GIF prepared at the
//! screen's size, and sent in liquidctl 1.16.0's bucket protocol, which
//! `kraken3.py` follows from `_send_data`: the Kraken keeps up to 16
//! pictures in buckets of its memory, which the HID reports set up and
//! switch between, while the picture itself goes in bulk over USB.

use std::fs::OpenOptions;
use std::io;
use std::path::Path;
use std::time::Duration;

use nusb::MaybeFuture;

use super::hid::{self, Hid, Report};
use crate::picture::{self, Picture};

/// The Kraken's memory for pictures, in KiB, liquidctl's
/// `_LCD_TOTAL_MEMORY`, which a GIF has to fit in.
pub(super) const MEMORY: usize = 24_320;
/// How many buckets the Kraken has.
const BUCKETS: u8 = 16;
/// The interface and the endpoint the pictures go to: interface 0 is of
/// the vendor's class, with no driver bound, beside the HID interface 1.
const INTERFACE: u8 = 0;
const ENDPOINT: u8 = 0x02;
/// How long one bulk transfer of a chunk may take before the send counts
/// as failed: 2 MiB at USB 2's 480 Mbit/s takes about 40 ms.
const TRANSFER: Duration = Duration::from_secs(5);

/// The device's bulk side, apart from the machine's in tests.
pub(crate) trait Bulk {
    /// One bulk transfer of `data`.
    fn send(&mut self, data: &[u8]) -> io::Result<()>;
}

/// The Kraken's USB node, `/dev/bus/usb/BBB/DDD`, through usbfs, with its
/// bulk endpoint claimed for one send.
pub(crate) struct Usb {
    endpoint: nusb::Endpoint<nusb::transfer::Bulk, nusb::transfer::Out>,
}

impl Usb {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let device = nusb::Device::from_fd(file.into()).wait()?;
        let interface = device.claim_interface(INTERFACE).wait()?;
        let endpoint = interface.endpoint(ENDPOINT)?;
        Ok(Usb { endpoint })
    }
}

impl Bulk for Usb {
    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        let buffer = nusb::transfer::Buffer::from(data.to_vec());
        let done = self.endpoint.transfer_blocking(buffer, TRANSFER);
        done.into_result().map(|_| ()).map_err(io::Error::from)
    }
}

/// What a picture becomes for the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Prepared {
    /// Its pixels as R, G, B and a 0, row by row.
    Still(Vec<u8>),
    /// A GIF file at the screen's size.
    Gif(Vec<u8>),
}

impl Prepared {
    fn bytes(&self) -> &[u8] {
        match self {
            Prepared::Still(b) | Prepared::Gif(b) => b,
        }
    }

    /// The first byte of the bulk header's info, liquidctl's `bulkInfo`.
    fn kind(&self) -> u8 {
        match self {
            Prepared::Still(_) => 0x02,
            Prepared::Gif(_) => 0x01,
        }
    }

    pub fn len(&self) -> usize {
        self.bytes().len()
    }
}

/// The picture at `path` for a screen `side` pixels square, turned
/// `turns` quarter turns clockwise, as the Kraken is mounted: cut to a
/// square from its middle, where liquidctl stretches it.
pub(super) fn prepare(path: &Path, side: usize, turns: u8) -> Result<Prepared, String> {
    if !picture::is_gif(path) {
        let p = picture::decode(path)?;
        let p = turn(&picture::cover(&p, (side, side)), turns);
        let mut bytes = p.bytes;
        over_black(&mut bytes, 0);
        return Ok(Prepared::Still(bytes));
    }
    let mut out = Vec::new();
    let mut encoder = {
        let side = side as u16;
        gif::Encoder::new(&mut out, side, side, &[]).map_err(|e| e.to_string())?
    };
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .map_err(|e| e.to_string())?;
    let mut failed = None;
    picture::gif(path, |frame, delay| {
        let p = turn(&picture::cover(&frame, (side, side)), turns);
        let mut rgba = p.bytes;
        over_black(&mut rgba, 255);
        // The quantiser's speed that the gif crate's documentation calls a
        // good compromise between speed and quality.
        let mut f = gif::Frame::from_rgba_speed(side as u16, side as u16, &mut rgba, 10);
        f.delay = delay;
        if let Err(e) = encoder.write_frame(&f) {
            failed = Some(e.to_string());
            return false;
        }
        true
    })?;
    drop(encoder);
    if let Some(e) = failed {
        return Err(e);
    }
    match too_large(out.len()) {
        Some(why) => Err(why),
        None => Ok(Prepared::Gif(out)),
    }
}

/// A still all black for a screen `side` pixels square, as [`prepare`]
/// makes one.
pub(super) fn black(side: usize) -> Prepared {
    Prepared::Still(vec![0; side * side * 4])
}

/// Why a GIF `len` bytes long doesn't fit, as liquidctl refuses one: from
/// [`MEMORY`] thousand bytes on, though the memory is counted in KiB.
fn too_large(len: usize) -> Option<String> {
    (len >= MEMORY * 1000).then(|| {
        format!(
            "at the screen's size it takes {:.1} MB, more than the Kraken's {:.1}",
            len as f32 / 1e6,
            MEMORY as f32 / 1e3
        )
    })
}

/// Straight RGBA `rgba` laid over black, with `alpha` for every pixel's
/// alpha. The screen keeps what it showed under whatever a picture leaves
/// clear, so that the last picture sent would show through a GIF's
/// transparent pixels: every frame sent is whole and opaque.
fn over_black(rgba: &mut [u8], alpha: u8) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        for c in &mut px[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
        px[3] = alpha;
    }
}

/// `p`, straight RGBA, turned `turns` quarter turns clockwise.
fn turn(p: &Picture, turns: u8) -> Picture {
    let (w, h) = p.size;
    let turns = turns % 4;
    let size = if turns.is_multiple_of(2) {
        (w, h)
    } else {
        (h, w)
    };
    let mut bytes = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (tx, ty) = match turns {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                3 => (y, w - 1 - x),
                _ => (x, y),
            };
            let (from, to) = ((y * w + x) * 4, (ty * size.0 + tx) * 4);
            bytes[to..to + 4].copy_from_slice(&p.bytes[from..from + 4]);
        }
    }
    Picture {
        size,
        channels: 4,
        bytes,
    }
}

// ── The buckets ──────────────────────────────────────────────────────────────

/// A bucket's report, `0x31 0x04`, with where in the memory it starts and
/// how much it takes, in KiB.
struct Bucket(Report);

impl Bucket {
    fn occupied(&self) -> bool {
        self.0[15..].iter().any(|&b| b != 0)
    }

    fn start(&self) -> usize {
        usize::from(u16::from_le_bytes([self.0[17], self.0[18]]))
    }

    fn size(&self) -> usize {
        usize::from(u16::from_le_bytes([self.0[19], self.0[20]]))
    }
}

/// Sends `p` to the Kraken through `hid` and `bulk`, `chunk` bytes a
/// transfer, telling `sent` how many bytes have gone, and has the screen
/// show it.
pub(super) fn send(
    hid: &mut impl Hid,
    bulk: &mut impl Bulk,
    p: &Prepared,
    chunk: usize,
    mut sent: impl FnMut(usize),
) -> io::Result<()> {
    hid::ask(hid, &[0x36, 0x03])?;
    let buckets = (0..BUCKETS)
        .map(|i| hid::ask(hid, &[0x30, 0x04, i]).map(Bucket))
        .collect::<io::Result<Vec<_>>>()?;
    let free = buckets.iter().position(|b| !b.occupied());
    let mut index = prepare_bucket(hid, free.unwrap_or(0) as u8, free.is_none())?;
    let data = p.bytes();
    let mut header = vec![
        0x12, 0xfa, 0x01, 0xe8, 0xab, 0xcd, 0xef, 0x98, 0x76, 0x54, 0x32, 0x10,
    ];
    header.extend([p.kind(), 0, 0, 0]);
    header.extend((data.len() as u32).to_le_bytes());
    let kib = (header.len() + data.len()).div_ceil(1024);
    let start = match memory(&buckets, usize::from(index), kib) {
        Some(start) => start,
        None => {
            clear(hid)?;
            index = 0;
            0
        }
    };
    let [s0, s1] = (start as u16).to_le_bytes();
    let [k0, k1] = (kib as u16).to_le_bytes();
    let set_up = hid::ask(hid, &[0x32, 0x01, index, index + 1, s0, s1, k0, k1, 0x01])?;
    if set_up[14] != 0x01 {
        return Err(io::Error::other(format!("bucket {index} wasn't set up")));
    }
    hid::ask(hid, &[0x36, 0x01, index])?;
    bulk.send(&header)?;
    let mut gone = 0;
    for piece in data.chunks(chunk) {
        bulk.send(piece)?;
        gone += piece.len();
        sent(gone);
    }
    // liquidctl switches without waiting, but the Kraken answers the end of
    // the transfer, and the screen switches only once the picture is in.
    hid::ask(hid, &[0x36, 0x02])?;
    let switched = hid::ask(hid, &[0x38, 0x01, 0x04, index])?;
    if switched[14] != 0x01 {
        return Err(io::Error::other(format!(
            "the screen didn't switch to bucket {index}"
        )));
    }
    Ok(())
}

/// Bucket `index` emptied for the picture, or the next that can be, as
/// liquidctl's `_prepare_bucket`: one that held a picture is emptied twice.
fn prepare_bucket(hid: &mut impl Hid, mut index: u8, mut filled: bool) -> io::Result<u8> {
    loop {
        if index >= BUCKETS {
            return Err(io::Error::other("no bucket could be emptied"));
        }
        if !delete(hid, index)? {
            (index, filled) = (index + 1, true);
        } else if filled {
            filled = false;
        } else {
            return Ok(index);
        }
    }
}

fn delete(hid: &mut impl Hid, index: u8) -> io::Result<bool> {
    hid.write(&hid::report(&[0x32, 0x02, index]))?;
    Ok(hid::reply(hid, [0x33, 0x02])?[14] == 0x01)
}

/// Shows the liquid and empties every bucket, for a picture that fits in
/// no free part of the memory.
fn clear(hid: &mut impl Hid) -> io::Result<()> {
    super::kraken::show_liquid(hid)?;
    for index in 0..BUCKETS {
        delete(hid, index)?;
    }
    Ok(())
}

/// Where in the memory bucket `index` of `buckets` can take `kib`, as
/// liquidctl's `_get_bucket_memory_offset` works it out: where the bucket
/// is, where it fits there and overlaps no other; past the last bucket,
/// where that stays within the memory; or before the first; none where all
/// of them have to be emptied.
fn memory(buckets: &[Bucket], index: usize, kib: usize) -> Option<usize> {
    let own = &buckets[index];
    let at = own.start();
    if kib <= own.size() {
        return Some(at);
    }
    let lowest = (buckets.iter().map(Bucket::start)).fold(at, usize::min);
    let highest = (buckets.iter().map(|b| b.start() + b.size())).fold(0, usize::max);
    // As liquidctl has it: any bucket that starts lower counts as in the
    // way.
    let in_the_way = buckets.iter().enumerate().any(|(i, b)| {
        let (start, end) = (b.start(), b.start() + b.size());
        (start > at && start < at + kib)
            || (start < at && end > start)
            || (start == at && i != index)
    });
    if !in_the_way {
        Some(at)
    } else if highest + kib < MEMORY {
        Some(highest)
    } else if kib < lowest {
        Some(0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::testing::{Folder, at, gif_of, near, png_of};
    use crate::widgets::nzxt::made_up::Device;

    const RED: [u8; 4] = [200, 40, 40, 255];
    const BLUE: [u8; 4] = [40, 80, 200, 255];
    const GREEN: [u8; 4] = [30, 160, 60, 255];
    const WHITE: [u8; 4] = [240, 240, 240, 255];

    /// `pixels`, `size` large, as a PNG in `folder`.
    fn png(folder: &Folder, size: (u32, u32), pixels: &[[u8; 4]]) -> PathBuf {
        let path = folder.path().join("still.png");
        std::fs::write(&path, png_of(size, png::ColorType::Rgba, 4, pixels)).unwrap();
        path
    }

    fn still(p: Prepared) -> Vec<u8> {
        match p {
            Prepared::Still(bytes) => bytes,
            Prepared::Gif(_) => panic!("a GIF"),
        }
    }

    /// Cut to a square from its middle, its colours laid over black, and
    /// a 0 in place of every pixel's alpha, as liquidctl sends one.
    #[test]
    fn a_picture_becomes_rgba_at_the_screen_s_size_with_alpha_zero() {
        let folder = Folder::new("nzxt-still");
        let wide = png(
            &folder,
            (4, 2),
            &[RED, RED, BLUE, BLUE, RED, RED, BLUE, BLUE],
        );
        let bytes = still(prepare(&wide, 2, 0).unwrap());
        let opaque = |[r, g, b, _]: [u8; 4]| [r, g, b, 0];
        assert_eq!(bytes, [RED, BLUE, RED, BLUE].map(opaque).concat());
        let clear = png(
            &folder,
            (2, 2),
            &[RED, [200, 100, 50, 128], BLUE, [9, 9, 9, 0]],
        );
        let bytes = still(prepare(&clear, 2, 0).unwrap());
        let want = [opaque(RED), [100, 50, 25, 0], opaque(BLUE), [0; 4]];
        assert_eq!(bytes, want.concat());
        let none = folder.path().join("none.png");
        assert!(prepare(&none, 2, 0).is_err());
    }

    /// A quarter turn clockwise at a time, as the Kraken is mounted.
    #[test]
    fn the_picture_turns_with_the_orientation() {
        let folder = Folder::new("nzxt-turn");
        let path = png(&folder, (2, 2), &[RED, BLUE, GREEN, WHITE]);
        let shown = |turns| {
            let bytes = still(prepare(&path, 2, turns).unwrap());
            [0, 1, 2, 3].map(|i| {
                let px = at(&bytes, 2, (i % 2, i / 2));
                [px[0], px[1], px[2]]
            })
        };
        let [r, b, g, w] = [RED, BLUE, GREEN, WHITE].map(|[r, g, b, _]| [r, g, b]);
        assert_eq!(shown(0), [r, b, g, w]);
        assert_eq!(shown(1), [g, r, w, b]);
        assert_eq!(shown(2), [w, g, b, r]);
        assert_eq!(shown(3), [b, w, r, g]);
        assert_eq!(shown(4), shown(0));
    }

    /// A GIF of three frames, 4 pixels square, red, blue and red again,
    /// with how long each shows, and a clear pixel at the top right of the
    /// first.
    fn three_frames(folder: &Folder) -> PathBuf {
        let path = folder.path().join("three.gif");
        let palette = [[200, 40, 40], [40, 80, 200], [0, 0, 0]];
        let mut first = vec![0; 16];
        first[3] = 2;
        let frames = [(first, 5), (vec![1; 16], 10), (vec![0; 16], 15)];
        std::fs::write(&path, gif_of((4, 4), &palette, Some(2), &frames)).unwrap();
        path
    }

    /// Each frame scaled to the screen with its delay, looping for ever.
    #[test]
    fn a_gif_is_encoded_again_at_the_screen_s_size_with_every_frame() {
        let folder = Folder::new("nzxt-gif");
        let Prepared::Gif(bytes) = prepare(&three_frames(&folder), 2, 1).unwrap() else {
            panic!("a still picture");
        };
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes.as_slice()).unwrap();
        assert_eq!((decoder.width(), decoder.height()), (2, 2));
        assert_eq!(decoder.repeat(), gif::Repeat::Infinite);
        let mut frames = Vec::new();
        while let Some(f) = decoder.read_next_frame().unwrap() {
            let first = f.buffer[..4].try_into().unwrap();
            frames.push((f.delay, (f.width, f.height), first));
        }
        assert_eq!(frames.len(), 3);
        for ((delay, size, px), (want, color)) in
            frames.into_iter().zip([(5, RED), (10, BLUE), (15, RED)])
        {
            assert_eq!((delay, size), (want, (2, 2)));
            assert!(near(px, color, 8), "{px:?} for {color:?}");
        }
    }

    /// The screen keeps what it showed under what a picture leaves clear:
    /// the last picture would show through the next GIF's clear pixels.
    #[test]
    fn a_gif_with_transparent_pixels_comes_out_opaque() {
        let folder = Folder::new("nzxt-gif-clear");
        let Prepared::Gif(bytes) = prepare(&three_frames(&folder), 4, 0).unwrap() else {
            panic!("a still picture");
        };
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes.as_slice()).unwrap();
        let first = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!(first.transparent, None);
        let pixels: Vec<[u8; 4]> = (first.buffer.chunks(4))
            .map(|p| p.try_into().unwrap())
            .collect();
        assert!(pixels.iter().all(|p| p[3] == 255), "{pixels:?}");
        assert!(near(pixels[3], [0, 0, 0, 255], 8), "{:?}", pixels[3]);
        assert!(near(pixels[0], RED, 8), "{:?}", pixels[0]);
    }

    /// From 24,320 thousand bytes on, as liquidctl refuses a GIF, though
    /// the memory is 24,320 KiB.
    #[test]
    fn a_gif_too_large_for_the_screen_is_refused() {
        assert_eq!(too_large(24_319_999), None);
        let why = too_large(24_320_000).expect("too large");
        assert_eq!(
            why,
            "at the screen's size it takes 24.3 MB, more than the Kraken's 24.3"
        );
        assert!(too_large(30_000_000).is_some());
    }

    /// A bulk side that keeps every transfer.
    #[derive(Default)]
    struct Kept(Vec<Vec<u8>>);

    impl Bulk for Kept {
        fn send(&mut self, data: &[u8]) -> io::Result<()> {
            self.0.push(data.to_vec());
            Ok(())
        }
    }

    /// The header the Kraken takes before a still picture `len` bytes long.
    fn header(len: u32) -> Vec<u8> {
        let magic = [
            0x12, 0xfa, 0x01, 0xe8, 0xab, 0xcd, 0xef, 0x98, 0x76, 0x54, 0x32, 0x10,
        ];
        [&magic[..], &[0x02, 0, 0, 0], &len.to_le_bytes()].concat()
    }

    /// Into the first empty bucket, emptied once more as liquidctl does,
    /// set up for the picture and its header in KiB; the transfer's end is
    /// waited for before the screen switches to it.
    #[test]
    fn a_send_queries_the_buckets_writes_the_header_and_the_chunks_and_switches() {
        let mut kraken = Device::kraken();
        kraken.chatter = 1;
        kraken.buckets[0] = Some((0, 300));
        let (mut bulk, mut sent) = (Kept::default(), Vec::new());
        let picture = Prepared::Still((0..10).collect());
        send(&mut kraken, &mut bulk, &picture, 4, |n| sent.push(n)).unwrap();
        let mut want = vec![[0x36, 0x03]];
        want.extend([[0x30, 0x04]; 16]);
        want.extend([
            [0x32, 0x02],
            [0x32, 0x01],
            [0x36, 0x01],
            [0x36, 0x02],
            [0x38, 0x01],
        ]);
        assert_eq!(kraken.requests(), want);
        assert_eq!(
            kraken.sent(&[0x32, 0x02])[0][2],
            1,
            "the first empty bucket"
        );
        assert_eq!(
            kraken.sent(&[0x32, 0x01])[0][..9],
            [0x32, 0x01, 1, 2, 44, 1, 1, 0, 0x01]
        );
        assert_eq!(kraken.sent(&[0x36, 0x01])[0][2], 1);
        assert_eq!(kraken.sent(&[0x38, 0x01])[0][..4], [0x38, 0x01, 0x04, 1]);
        assert_eq!(kraken.buckets[1], Some((300, 1)));
        let chunks: Vec<Vec<u8>> = vec![header(10), vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9]];
        assert_eq!(bulk.0, chunks);
        assert_eq!(sent, [4, 8, 10]);
    }

    /// With every bucket taken, the first is emptied, twice as liquidctl
    /// empties one that held a picture, and takes the new one where it was.
    #[test]
    fn a_full_screen_frees_a_bucket_first() {
        let mut kraken = Device::kraken();
        for (i, b) in kraken.buckets.iter_mut().enumerate() {
            *b = Some((i as u16 * 500, 500));
        }
        let picture = Prepared::Still(vec![7; 100]);
        send(&mut kraken, &mut Kept::default(), &picture, 64, |_| {}).unwrap();
        let emptied: Vec<u8> = kraken.sent(&[0x32, 0x02]).iter().map(|r| r[2]).collect();
        assert_eq!(emptied, [0, 0]);
        assert_eq!(
            kraken.sent(&[0x32, 0x01])[0][..9],
            [0x32, 0x01, 0, 1, 0, 0, 1, 0, 0x01]
        );
        assert_eq!(kraken.buckets[0], Some((0, 1)));
        assert_eq!(kraken.sent(&[0x38, 0x01])[0][..4], [0x38, 0x01, 0x04, 0]);
    }

    /// Where no part of the memory takes it, the screen shows the liquid
    /// and every bucket is emptied, and the picture goes to the first.
    #[test]
    fn a_picture_that_fits_nowhere_empties_every_bucket() {
        let mut kraken = Device::kraken();
        let each = (MEMORY / 16) as u16;
        for (i, b) in kraken.buckets.iter_mut().enumerate() {
            *b = Some((i as u16 * each, each));
        }
        let picture = Prepared::Still(vec![7; 2000 * 1024]);
        send(
            &mut kraken,
            &mut Kept::default(),
            &picture,
            2 * 1024 * 1024,
            |_| {},
        )
        .unwrap();
        assert_eq!(
            kraken.sent(&[0x38, 0x01])[0][..4],
            [0x38, 0x01, 0x02, 0x00],
            "the liquid"
        );
        let emptied: Vec<u8> = kraken.sent(&[0x32, 0x02]).iter().map(|r| r[2]).collect();
        assert_eq!(
            emptied,
            [[0, 0].as_slice(), &(0..16).collect::<Vec<u8>>()].concat()
        );
        let set_up = kraken.sent(&[0x32, 0x01])[0];
        assert_eq!(set_up[..6], [0x32, 0x01, 0, 1, 0, 0]);
        assert_eq!(u16::from_le_bytes([set_up[6], set_up[7]]), 2001);
    }

    /// Nothing goes in bulk before the HID reports have set a bucket up.
    #[test]
    fn a_kraken_that_answers_nothing_is_sent_nothing() {
        let mut kraken = Device::kraken();
        kraken.mute = true;
        let mut bulk = Kept::default();
        let picture = Prepared::Still(vec![1; 8]);
        assert!(send(&mut kraken, &mut bulk, &picture, 4, |_| {}).is_err());
        assert!(bulk.0.is_empty());
    }
}
