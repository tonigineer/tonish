//! The RGB Controller's reports, apart from any device, as liquidctl
//! 1.16.0's `Nzxt2023RgbController` in `smart_device.py` writes them: one
//! report sets an effect on every channel at once.

use renderer::Rgba;

use super::hid::{self, Hid, Report};
use crate::config::{NzxtEffect, NzxtSpeed};

/// Every channel of the three, liquidctl's `sync`.
const EVERY: u8 = 0b111;

/// The device's mode for `effect`, and the byte its footer takes with it,
/// liquidctl's `_COLOR_MODES`, by liquidctl's name: `covering-marquee` for
/// Wave, `rainbow-flow` for Rainbow and `starry-night` for Stars. Not
/// `spectrum-wave`, a second rainbow that ignores the colours; and the
/// controller's table has none of HUE 2's `marquee-*`, so the covering
/// marquee is its one mode that moves the chosen colours along the strips.
fn mode(effect: NzxtEffect) -> (u8, u8) {
    match effect {
        NzxtEffect::Off | NzxtEffect::Fixed => (0x00, 0x00),
        NzxtEffect::Breathing => (0x07, 0x08),
        NzxtEffect::Fading => (0x01, 0x08),
        NzxtEffect::Pulse => (0x06, 0x08),
        NzxtEffect::Wave => (0x04, 0x00),
        NzxtEffect::Rainbow => (0x0b, 0x00),
        NzxtEffect::Candle => (0x08, 0x00),
        NzxtEffect::Stars => (0x09, 0x00),
    }
}

/// The two bytes of `effect`'s timing at `speed`, liquidctl's
/// `_SPEED_VALUES`: slowest to fastest, each effect on its own scale.
/// Wave's are under `cover-marquee` there, which liquidctl's own lookup by
/// the mode's name `covering-marquee` misses, so that liquidctl 1.16.0
/// can't set the mode on this controller at all.
fn timing(effect: NzxtEffect, speed: NzxtSpeed) -> [u8; 2] {
    let steps: [[u8; 2]; 5] = match effect {
        NzxtEffect::Off => [[0x00, 0x00]; 5],
        NzxtEffect::Fixed | NzxtEffect::Candle => [[0x32, 0x00]; 5],
        NzxtEffect::Breathing => [[0x28, 0], [0x1e, 0], [0x14, 0], [0x0a, 0], [0x04, 0]],
        NzxtEffect::Fading => [[0x50, 0], [0x3c, 0], [0x28, 0], [0x14, 0], [0x0a, 0]],
        NzxtEffect::Pulse | NzxtEffect::Stars => {
            [[0x19, 0], [0x14, 0], [0x0f, 0], [0x07, 0], [0x04, 0]]
        }
        NzxtEffect::Wave | NzxtEffect::Rainbow => {
            [[0x5e, 1], [0x2c, 1], [0xfa, 0], [0x96, 0], [0x50, 0]]
        }
    };
    steps[speed as usize]
}

/// The report that sets every channel to `effect` in `colors` at `speed`:
/// as many of the colours as the effect takes, or one black for an effect
/// that takes none, each green first, as the device takes them.
pub(super) fn effect(effect: NzxtEffect, colors: &[Rgba], speed: NzxtSpeed) -> Report {
    let (mode, related) = mode(effect);
    let taken: Vec<Rgba> = match effect.colors() {
        0 => vec![Rgba::from_rgb(0, 0, 0, 1.0)],
        most => colors.iter().copied().take(most).collect(),
    };
    let [slow, fast] = timing(effect, speed);
    let mut bytes = vec![0x2a, 0x04, EVERY, EVERY, mode, slow, fast];
    bytes.extend(taken.iter().flat_map(|c| [c.g, c.r, c.b]));
    let mut r = hid::report(&bytes);
    // The footer ends the report, whatever the colours leave between.
    let count = taken.len() as u8;
    let footer = [0x00, count, related, 0x08, 0x03, 0, 0, 0, 0];
    r[hid::REPORT - footer.len()..].copy_from_slice(&footer);
    r
}

/// What liquidctl's `initialize` asks the controller for, its firmware and
/// its accessories, which liquidctl's documentation has run at every boot
/// and resume. The answers tell tonish nothing it needs, and come in any
/// order.
pub(super) fn initialize(hid: &mut impl Hid) -> std::io::Result<()> {
    hid.write(&hid::report(&[0x10, 0x01]))?;
    hid.write(&hid::report(&[0x20, 0x03]))?;
    let mut waiting = vec![[0x11, 0x01], [0x21, 0x03]];
    for _ in 0..hid::READS {
        let Some(r) = hid.read(hid::WAIT)? else {
            break;
        };
        waiting.retain(|prefix| r[..2] != *prefix);
        if waiting.is_empty() {
            return Ok(());
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "no reply to the controller's initialisation",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::nzxt::made_up::Device;

    const RED: Rgba = Rgba {
        r: 0xe0,
        g: 0x36,
        b: 0x2c,
        a: 255,
    };
    const AMBER: Rgba = Rgba {
        r: 0xff,
        g: 0x9f,
        b: 0x1c,
        a: 255,
    };

    /// A report as liquidctl 1.16.0 writes it: `head` from its start and
    /// `footer` at its end, in hex, zeros between.
    fn liquidctl(head: &str, footer: &str) -> Report {
        let bytes = |text: &str| -> Vec<u8> {
            (text.split_whitespace())
                .map(|b| u8::from_str_radix(b, 16).unwrap())
                .collect()
        };
        let (head, footer) = (bytes(head), bytes(footer));
        let mut r = [0; hid::REPORT];
        r[..head.len()].copy_from_slice(&head);
        r[hid::REPORT - footer.len()..].copy_from_slice(&footer);
        r
    }

    #[test]
    fn fixed_sends_one_colour_to_every_channel() {
        let r = effect(NzxtEffect::Fixed, &[RED, AMBER], NzxtSpeed::Normal);
        let want = liquidctl(
            "2a 04 07 07 00 32 00 36 e0 2c",
            "00 01 00 08 03 00 00 00 00",
        );
        assert_eq!(r, want);
    }

    /// Each effect's mode, how many colours it takes of the two given and
    /// its footer's byte; one black for an effect that makes its own.
    #[test]
    fn each_effect_takes_its_bytes_and_colour_count() {
        for (effect, mode, count, related) in [
            (NzxtEffect::Off, 0x00, 1, 0x00),
            (NzxtEffect::Fixed, 0x00, 1, 0x00),
            (NzxtEffect::Breathing, 0x07, 2, 0x08),
            (NzxtEffect::Fading, 0x01, 2, 0x08),
            (NzxtEffect::Pulse, 0x06, 1, 0x08),
            (NzxtEffect::Wave, 0x04, 2, 0x00),
            (NzxtEffect::Rainbow, 0x0b, 1, 0x00),
            (NzxtEffect::Candle, 0x08, 1, 0x00),
            (NzxtEffect::Stars, 0x09, 1, 0x00),
        ] {
            let r = self::effect(effect, &[RED, AMBER], NzxtSpeed::Normal);
            assert_eq!(r[..5], [0x2a, 0x04, EVERY, EVERY, mode], "{effect:?}");
            assert_eq!(r[hid::REPORT - 9..hid::REPORT - 6], [0, count, related]);
            let black = effect.colors() == 0;
            let first = if black { [0, 0, 0] } else { [0x36, 0xe0, 0x2c] };
            assert_eq!(r[7..10], first, "{effect:?}");
            let second = if count == 2 {
                [0x9f, 0xff, 0x1c]
            } else {
                [0; 3]
            };
            assert_eq!(r[10..13], second, "{effect:?}");
        }
    }

    #[test]
    fn the_speed_takes_the_effect_s_own_values() {
        let timing = |effect, speed| {
            let r = self::effect(effect, &[RED], speed);
            [r[5], r[6]]
        };
        let breathing = NzxtSpeed::ALL.map(|s| timing(NzxtEffect::Breathing, s));
        assert_eq!(
            breathing,
            [[0x28, 0], [0x1e, 0], [0x14, 0], [0x0a, 0], [0x04, 0]]
        );
        let rainbow = NzxtSpeed::ALL.map(|s| timing(NzxtEffect::Rainbow, s));
        assert_eq!(
            rainbow,
            [[0x5e, 1], [0x2c, 1], [0xfa, 0], [0x96, 0], [0x50, 0]]
        );
        for speed in NzxtSpeed::ALL {
            assert_eq!(timing(NzxtEffect::Fixed, speed), [0x32, 0]);
            assert_eq!(timing(NzxtEffect::Off, speed), [0, 0]);
        }
    }

    /// Every effect's report against liquidctl 1.16.0's for the same
    /// colours and speed, its output pasted: Wave as its
    /// `covering-marquee`, whose speeds liquidctl keeps under
    /// `cover-marquee`, and which moves both colours along the strips,
    /// where its `spectrum-wave` would ignore them.
    #[test]
    fn wave_moves_the_chosen_colours_as_liquidctl_s_covering_marquee() {
        let one = "00 01 00 08 03 00 00 00 00";
        for (effect, speed, head, footer) in [
            (
                NzxtEffect::Wave,
                NzxtSpeed::Slowest,
                "2a 04 07 07 04 5e 01 36 e0 2c 9f ff 1c",
                "00 02 00 08 03 00 00 00 00",
            ),
            (
                NzxtEffect::Wave,
                NzxtSpeed::Faster,
                "2a 04 07 07 04 96 00 36 e0 2c 9f ff 1c",
                "00 02 00 08 03 00 00 00 00",
            ),
            (
                NzxtEffect::Off,
                NzxtSpeed::Faster,
                "2a 04 07 07 00 00 00 00 00 00",
                one,
            ),
            (
                NzxtEffect::Fixed,
                NzxtSpeed::Faster,
                "2a 04 07 07 00 32 00 36 e0 2c",
                one,
            ),
            (
                NzxtEffect::Breathing,
                NzxtSpeed::Faster,
                "2a 04 07 07 07 0a 00 36 e0 2c 9f ff 1c",
                "00 02 08 08 03 00 00 00 00",
            ),
            (
                NzxtEffect::Fading,
                NzxtSpeed::Slowest,
                "2a 04 07 07 01 50 00 36 e0 2c 9f ff 1c",
                "00 02 08 08 03 00 00 00 00",
            ),
            (
                NzxtEffect::Pulse,
                NzxtSpeed::Faster,
                "2a 04 07 07 06 07 00 36 e0 2c",
                "00 01 08 08 03 00 00 00 00",
            ),
            (
                NzxtEffect::Rainbow,
                NzxtSpeed::Faster,
                "2a 04 07 07 0b 96 00 00 00 00",
                one,
            ),
            (
                NzxtEffect::Candle,
                NzxtSpeed::Slowest,
                "2a 04 07 07 08 32 00 36 e0 2c",
                one,
            ),
            (
                NzxtEffect::Stars,
                NzxtSpeed::Faster,
                "2a 04 07 07 09 07 00 36 e0 2c",
                one,
            ),
        ] {
            let r = self::effect(effect, &[RED, AMBER], speed);
            assert_eq!(r, liquidctl(head, footer), "{effect:?} {speed:?}");
        }
    }

    /// Its firmware's and its accessories' answers, in either order, with
    /// status reports between them.
    #[test]
    fn the_controller_is_asked_for_its_firmware_and_accessories() {
        let mut rgb = Device::rgb();
        rgb.chatter = 2;
        initialize(&mut rgb).unwrap();
        assert_eq!(rgb.requests(), [[0x10, 0x01], [0x20, 0x03]]);
        let mut silent = Device::rgb();
        silent.mute = true;
        assert!(initialize(&mut silent).is_err());
        assert_eq!(silent.reads, hid::READS);
    }
}
