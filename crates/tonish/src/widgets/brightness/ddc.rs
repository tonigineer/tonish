//! DDC/CI, the monitor's side of its I²C bus, apart from any bus: the
//! frames that ask a monitor for a VCP code's value and set it, the reply
//! they get, and the monitor's name from its EDID, which the same bus
//! carries at another address.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::time::{Duration, Instant};

use super::reader::Level;

/// Where on the bus the monitor takes DDC/CI, and where its EDID is.
pub(super) const DDC: u16 = 0x37;
pub(super) const EDID: u16 = 0x50;
/// The VCP code of the brightness, which MCCS calls luminance.
pub(super) const BRIGHTNESS: u8 = 0x10;
/// How many times a request is sent before the monitor counts as not
/// answering it.
const TRIES: usize = 3;
/// The host's address in a request, and its address for the checksum of a
/// reply, which DDC/CI calls the virtual host address.
const HOST: u8 = 0x51;
const VIRTUAL_HOST: u8 = 0x50;
/// The opcodes of Get VCP, its reply, and Set VCP.
pub(super) const GET: u8 = 0x01;
pub(super) const GOT: u8 = 0x02;
pub(super) const SET: u8 = 0x03;
/// Get VCP's reply, whole: the monitor's address, the length, eight bytes
/// of payload and the checksum.
const REPLY: usize = 11;
/// `I2C_SLAVE` in `linux/i2c-dev.h`, which takes the address as an
/// integer.
const I2C_SLAVE: rustix::ioctl::Opcode = 0x0703;
/// The waits DDC/CI asks for: from a request to reading its reply, and
/// from any transfer to the next request. Shorter ones may work on one
/// monitor and lose replies on the next; these are the ddc crate's,
/// `DELAY_RESPONSE_MS` and `DELAY_COMMAND_MS`.
const RESPONSE: Duration = Duration::from_millis(40);
const COMMAND: Duration = Duration::from_millis(50);

/// An I²C bus, which a monitor is read and set over, apart from the
/// machine's in tests.
pub(super) trait Bus {
    /// One write to the device at `address`.
    fn write(&mut self, address: u16, bytes: &[u8]) -> io::Result<()>;
    /// One read from the device at `address`, as long as `into`.
    fn read(&mut self, address: u16, into: &mut [u8]) -> io::Result<()>;
}

/// A bus of the machine's, `/dev/i2c-N`, which i2c-dev makes, open only
/// for one job. It closes no sooner than the monitor takes its next
/// request, so that the next job's first request, on the bus opened again,
/// waits as long as DDC/CI asks too.
pub(super) struct I2c {
    file: File,
    /// The address the file talks to now.
    address: Option<u16>,
    /// The soonest the monitor takes its next request, and its reply can
    /// be read, once a request has gone to it. The EDID's address needs no
    /// waits.
    request_at: Option<Instant>,
    reply_at: Option<Instant>,
}

impl I2c {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(I2c {
            file,
            address: None,
            request_at: None,
            reply_at: None,
        })
    }

    fn talk_to(&mut self, address: u16) -> io::Result<()> {
        if self.address == Some(address) {
            return Ok(());
        }
        // SAFETY: I2C_SLAVE takes the device's address as an integer, as
        // `linux/i2c-dev.h` defines it, and a 7-bit address is in its
        // range; the file is open for as long as the call.
        unsafe {
            let ioctl = rustix::ioctl::IntegerSetter::<I2C_SLAVE>::new_usize(address.into());
            rustix::ioctl::ioctl(self.file.as_fd(), ioctl)?;
        }
        self.address = Some(address);
        Ok(())
    }
}

impl Bus for I2c {
    fn write(&mut self, address: u16, bytes: &[u8]) -> io::Result<()> {
        self.talk_to(address)?;
        if address == DDC {
            wait_until(self.request_at);
        }
        let written = self.file.write(bytes)?;
        if written < bytes.len() {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "short write"));
        }
        if address == DDC {
            let now = Instant::now();
            (self.request_at, self.reply_at) = (Some(now + COMMAND), Some(now + RESPONSE));
        }
        Ok(())
    }

    fn read(&mut self, address: u16, into: &mut [u8]) -> io::Result<()> {
        self.talk_to(address)?;
        if address == DDC {
            wait_until(self.reply_at);
        }
        self.file.read_exact(into)?;
        if address == DDC {
            self.request_at = Some(Instant::now() + COMMAND);
        }
        Ok(())
    }
}

impl Drop for I2c {
    fn drop(&mut self) {
        wait_until(self.request_at);
    }
}

fn wait_until(at: Option<Instant>) {
    let left = at.map_or(Duration::ZERO, |at| {
        at.saturating_duration_since(Instant::now())
    });
    if !left.is_zero() {
        std::thread::sleep(left);
    }
}

// ── Frames ───────────────────────────────────────────────────────────────────

/// What a reply is, when it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reply {
    Level(Level),
    /// The monitor speaks DDC/CI, but has no such code.
    Unsupported,
}

/// A request with `payload`: the host's address, the length with its high
/// bit set, the payload, and a checksum over all of it that starts from
/// the monitor's address as it is written, `0x6E`.
fn request(payload: &[u8]) -> Vec<u8> {
    let length = u8::try_from(payload.len()).expect("a request is a few bytes long");
    let mut frame = vec![HOST, 0x80 | length];
    frame.extend_from_slice(payload);
    frame.push(checksum((DDC << 1) as u8, &frame));
    frame
}

pub(super) fn get_request(code: u8) -> Vec<u8> {
    request(&[GET, code])
}

pub(super) fn set_request(code: u8, value: u16) -> Vec<u8> {
    let [high, low] = value.to_be_bytes();
    request(&[SET, code, high, low])
}

fn checksum(seed: u8, bytes: &[u8]) -> u8 {
    bytes.iter().fold(seed, |sum, b| sum ^ b)
}

/// Get VCP's reply for `code`, or why it is none. The checksum covers the
/// monitor's address as well, with the virtual host's in place of the
/// destination. A monitor with nothing to say yet sends the null message,
/// a length of 0, which is no reply either.
pub(super) fn reply(bytes: &[u8; REPLY], code: u8) -> Result<Reply, String> {
    let length = usize::from(bytes[1] & 0x7f);
    if bytes[1] & 0x80 == 0 {
        return Err(format!(
            "a reply's length {:#04x} lacks its high bit",
            bytes[1]
        ));
    }
    if length == 0 {
        return Err("the monitor sent the null message".into());
    }
    if length != REPLY - 3 {
        return Err(format!("a reply {length} bytes long"));
    }
    if checksum(VIRTUAL_HOST, bytes) != 0 {
        return Err("a reply's checksum is wrong".into());
    }
    let payload = &bytes[2..REPLY - 1];
    if payload[0] != GOT || payload[2] != code {
        return Err(format!(
            "a reply to {:#04x} for {:#04x}",
            payload[0], payload[2]
        ));
    }
    if payload[1] != 0 {
        return Ok(Reply::Unsupported);
    }
    let (most, current) = (
        u16::from_be_bytes([payload[4], payload[5]]),
        u16::from_be_bytes([payload[6], payload[7]]),
    );
    Ok(Reply::Level(Level {
        current: current.into(),
        most: most.into(),
        least: 0,
    }))
}

// ── Asking ───────────────────────────────────────────────────────────────────

/// The value of `code`, or none where the monitor has no such code. A
/// reply that comes garbled or not at all is asked for again, since
/// monitors drop the odd one, which ddcutil retries too.
pub(super) fn get(bus: &mut impl Bus, code: u8) -> Result<Option<Level>, String> {
    let mut error = String::new();
    for _ in 0..TRIES {
        let mut bytes = [0; REPLY];
        let answer = (bus.write(DDC, &get_request(code)))
            .and_then(|()| bus.read(DDC, &mut bytes))
            .map_err(|e| e.to_string())
            .and_then(|()| reply(&bytes, code));
        match answer {
            Ok(Reply::Level(level)) => return Ok(Some(level)),
            Ok(Reply::Unsupported) => return Ok(None),
            Err(e) => error = e,
        }
    }
    Err(error)
}

/// Sets `code` to `value`, which a monitor's most, two bytes, bounds.
/// Set VCP has no reply to check it by.
pub(super) fn set(bus: &mut impl Bus, code: u8, value: u32) -> io::Result<()> {
    let value = u16::try_from(value).unwrap_or(u16::MAX);
    bus.write(DDC, &set_request(code, value))
}

/// The base block of the EDID, which starts at offset 0.
pub(super) fn edid(bus: &mut impl Bus) -> io::Result<[u8; 128]> {
    let mut block = [0; 128];
    bus.write(EDID, &[0])?;
    bus.read(EDID, &mut block)?;
    Ok(block)
}

/// The monitor's name in the EDID's base block: the 18-byte descriptor
/// tagged `0xFC`, up to 13 letters ended by a line feed.
pub(super) fn model(edid: &[u8]) -> Option<String> {
    let base = edid.get(..128)?;
    let descriptors = base[54..126].as_chunks::<18>().0;
    let name = (descriptors.iter()).find(|d| d[..3] == [0, 0, 0] && d[3] == 0xfc)?;
    let text = &name[5..];
    let end = text.iter().position(|&b| b == b'\n').unwrap_or(text.len());
    let name = String::from_utf8_lossy(&text[..end]).trim().to_owned();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::super::made_up::{self, Buses, Screen, percent};
    use super::*;

    /// As measured on a PG27UQR: the request `51 82 01 10 ac` brought the
    /// reply `6e 88 02 00 10 00 00 64 00 64 a4`, 100 of 100.
    const MEASURED: [u8; REPLY] = [
        0x6e, 0x88, 0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x64, 0xa4,
    ];

    #[test]
    fn a_get_request_is_framed_as_the_monitor_takes_it() {
        assert_eq!(get_request(BRIGHTNESS), [0x51, 0x82, 0x01, 0x10, 0xac]);
    }

    /// The high byte first, and the checksum over both.
    #[test]
    fn a_set_request_carries_the_level_in_two_bytes() {
        assert_eq!(
            set_request(BRIGHTNESS, 300),
            [0x51, 0x84, 0x03, 0x10, 0x01, 0x2c, 0x85]
        );
        assert_eq!(
            set_request(BRIGHTNESS, 80),
            [0x51, 0x84, 0x03, 0x10, 0x00, 0x50, 0xf8]
        );
    }

    #[test]
    fn a_reply_gives_the_current_and_the_most_level() {
        assert_eq!(reply(&MEASURED, BRIGHTNESS), Ok(Reply::Level(percent(100))));
        let lower = made_up::reply(BRIGHTNESS, percent(35), false);
        assert_eq!(reply(&lower, BRIGHTNESS), Ok(Reply::Level(percent(35))));
        let level = Level {
            current: 150,
            most: 300,
            least: 0,
        };
        let wide = made_up::reply(BRIGHTNESS, level, false);
        assert_eq!(wide[6..10], [0x01, 0x2c, 0x00, 0x96]);
        assert_eq!(reply(&wide, BRIGHTNESS), Ok(Reply::Level(level)));
    }

    /// Neither is the monitor's level, which a garbled byte or a monitor
    /// with nothing to say yet would otherwise set the slider to.
    #[test]
    fn a_reply_with_a_bad_checksum_or_the_null_message_is_refused() {
        let mut garbled = MEASURED;
        garbled[9] = 0x32;
        assert!(reply(&garbled, BRIGHTNESS).is_err());
        let mut null = [0; REPLY];
        null[..3].copy_from_slice(&[0x6e, 0x80, 0xbe]);
        assert!(reply(&null, BRIGHTNESS).is_err());
        let mut other = MEASURED;
        (other[4], other[10]) = (0x12, other[10] ^ 0x10 ^ 0x12);
        assert!(reply(&other, BRIGHTNESS).is_err(), "for another code");
    }

    /// A monitor that says it has no brightness is asked once, and has
    /// none; one that garbles every reply is an error, which the reader
    /// logs.
    #[test]
    fn an_unsupported_code_is_told_apart_from_a_garbled_reply() {
        let unsupported = made_up::reply(BRIGHTNESS, percent(0), true);
        assert_eq!(reply(&unsupported, BRIGHTNESS), Ok(Reply::Unsupported));
        let screen = |unsupported, garbled| Screen {
            level: Some(percent(50)),
            unsupported,
            garbled,
            ..Screen::default()
        };
        let buses = Buses::with([(7, screen(true, 0)), (8, screen(false, usize::MAX))]);
        let mut open = buses.open();
        assert_eq!(get(&mut open(7).unwrap(), BRIGHTNESS), Ok(None));
        assert!(get(&mut open(8).unwrap(), BRIGHTNESS).is_err());
        assert_eq!((buses.requests(7), buses.requests(8)), (1, TRIES));
    }

    #[test]
    fn a_garbled_reply_is_asked_again_three_times_at_most() {
        let screen = |garbled| Screen {
            level: Some(percent(70)),
            garbled,
            ..Screen::default()
        };
        let buses = Buses::with([(7, screen(2)), (8, screen(3))]);
        let mut open = buses.open();
        assert_eq!(
            get(&mut open(7).unwrap(), BRIGHTNESS),
            Ok(Some(percent(70)))
        );
        assert!(get(&mut open(8).unwrap(), BRIGHTNESS).is_err());
        assert_eq!((buses.requests(7), buses.requests(8)), (3, 3));
    }

    /// Up to its line feed, with the spaces after it left out, and none
    /// where no descriptor names the monitor.
    #[test]
    fn the_edid_s_monitor_name_comes_from_its_name_descriptor() {
        assert_eq!(
            model(&made_up::edid("PG27UQR", 1)).as_deref(),
            Some("PG27UQR")
        );
        let full = made_up::edid("ROG XG27UQR12", 1);
        assert_eq!(model(&full).as_deref(), Some("ROG XG27UQR12"));
        let mut unnamed = made_up::edid("PG27UQR", 1);
        unnamed[93] = 0xfe;
        assert_eq!(model(&unnamed), None);
        assert_eq!(model(&[]), None, "no EDID");
    }
}
