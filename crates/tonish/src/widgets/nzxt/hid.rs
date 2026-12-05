//! What the Kraken and the RGB Controller share: reports of 64 bytes each
//! way through a hidraw node, apart from any node in tests, and the replies
//! found among the status reports the Kraken keeps sending.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};

/// A report's length, both ways, liquidctl's `_READ_LENGTH` and
/// `_WRITE_LENGTH`.
pub(super) const REPORT: usize = 64;
/// How many reports are read for a reply before it counts as never
/// coming, liquidctl's `_MAX_READ_ATTEMPTS`: the Kraken sends its status
/// twice a second between them.
pub(super) const READS: usize = 12;
/// How long a read waits for the next report, which a Kraken sends twice a
/// second while the kernel's driver asks for its status.
pub(super) const WAIT: Duration = Duration::from_secs(1);

pub(super) type Report = [u8; REPORT];

/// A device that takes reports and sends them, apart from the machine's in
/// tests.
pub(crate) trait Hid {
    fn write(&mut self, report: &Report) -> io::Result<()>;
    /// The next report the device sends, none within `wait`.
    fn read(&mut self, wait: Duration) -> io::Result<Option<Report>>;
}

/// A hidraw node, open for one job. A node opened afresh holds none of the
/// reports the device sent before, which liquidctl clears by hand.
pub(crate) struct Hidraw(File);

impl Hidraw {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Hidraw(file))
    }
}

impl Hid for Hidraw {
    fn write(&mut self, report: &Report) -> io::Result<()> {
        let written = self.0.write(report)?;
        if written < report.len() {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "short write"));
        }
        Ok(())
    }

    fn read(&mut self, wait: Duration) -> io::Result<Option<Report>> {
        let timeout = Timespec::try_from(wait).map_err(io::Error::other)?;
        let mut fds = [PollFd::new(&self.0, PollFlags::IN)];
        if poll(&mut fds, Some(&timeout))? == 0 {
            return Ok(None);
        }
        // hidraw gives one report a read, which may be shorter than
        // `REPORT`, its rest left zero; none at all is a device gone.
        let mut report = [0; REPORT];
        if self.0.read(&mut report)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(Some(report))
    }
}

/// `bytes`, the report's number first, filled out with zeros.
pub(super) fn report(bytes: &[u8]) -> Report {
    let mut r = [0; REPORT];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

/// Writes `request` and reads up to its reply, whose number is one past
/// the request's and whose second byte is the same, as for every report the
/// Kraken answers.
pub(super) fn ask(hid: &mut impl Hid, request: &[u8]) -> io::Result<Report> {
    hid.write(&report(request))?;
    reply(hid, [request[0] + 1, request[1]])
}

/// The first report that starts with `prefix`, past the status reports,
/// within [`READS`] reads, giving up at once after a read that waited
/// [`WAIT`] for nothing.
pub(super) fn reply(hid: &mut impl Hid, prefix: [u8; 2]) -> io::Result<Report> {
    for _ in 0..READS {
        match hid.read(WAIT)? {
            Some(r) if r[..2] == prefix => return Ok(r),
            Some(_) => {}
            None => break,
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        format!("no reply {:02x} {:02x}", prefix[0], prefix[1]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::nzxt::made_up::Device;

    /// The Kraken sends its status twice a second while the kernel's driver
    /// asks for it, before and between its answers.
    #[test]
    fn replies_are_found_past_the_status_reports() {
        let mut kraken = Device::kraken();
        kraken.chatter = 3;
        let r = ask(&mut kraken, &[0x30, 0x01]).unwrap();
        assert_eq!(r[..2], [0x31, 0x01]);
        assert_eq!(kraken.reads, 4);
        assert_eq!(kraken.requests(), [[0x30, 0x01]]);
    }

    #[test]
    fn a_reply_that_never_comes_gives_up_after_twelve_reads() {
        let mut kraken = Device::kraken();
        kraken.mute = true;
        let e = ask(&mut kraken, &[0x30, 0x01]).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        assert_eq!(e.to_string(), "no reply 31 01");
        assert_eq!(kraken.reads, READS);
    }

    /// A device that sends nothing more is waited for no longer.
    #[test]
    fn a_device_that_sends_nothing_gives_up_at_once() {
        let mut rgb = Device::rgb();
        let e = reply(&mut rgb, [0x11, 0x01]).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        assert_eq!(rgb.reads, 1);
    }

    #[test]
    fn a_report_is_its_bytes_filled_out_with_zeros() {
        let r = report(&[0x30, 0x02, 0x01]);
        assert_eq!(r.len(), REPORT);
        assert_eq!(r[..4], [0x30, 0x02, 0x01, 0x00]);
        assert!(r[3..].iter().all(|&b| b == 0));
    }
}
