//! The NZXT devices tonish knows, by their USB product ids, as liquidctl
//! 1.16.0 lists them in `kraken3.py` and `smart_device.py`: what each is
//! called, and for a Kraken, its curves' channels and its screen.

/// NZXT's USB vendor id.
pub(super) const VENDOR: u16 = 0x1e71;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Kraken(Kraken),
    /// An RGB Controller, whose three channels show the same lighting.
    Rgb,
}

/// A Kraken: its curves' channel ids, which the 2023 models changed from
/// the Z's, and its screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kraken {
    pub pump: [u8; 3],
    pub fan: [u8; 3],
    /// The screen's side in pixels, which is square.
    pub side: usize,
    /// How much of a picture one bulk transfer carries, as liquidctl's
    /// `bulk_buffer_size`: liquidctl's notes have these devices lock up when
    /// sent more at once.
    pub chunk: usize,
}

/// The Kraken 2023 whose firmware 2 takes pictures in another protocol,
/// which no device here could test: liquidctl's issue #631.
pub(crate) const KRAKEN_2023: u16 = 0x300e;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Model {
    pub product: u16,
    pub name: &'static str,
    pub kind: Kind,
}

/// The Z's channels, liquidctl's `_SPEED_CHANNELS_KRAKENZ`, and the 2023
/// models', `_SPEED_CHANNELS_KRAKEN2023`.
const Z: ([u8; 3], [u8; 3]) = ([1, 0, 0], [2, 0, 0]);
const CHANNELS_2023: ([u8; 3], [u8; 3]) = ([1, 1, 0], [2, 1, 1]);
const MIB_2: usize = 2 * 1024 * 1024;

const fn kraken((pump, fan): ([u8; 3], [u8; 3]), side: usize, chunk: usize) -> Kind {
    Kind::Kraken(Kraken {
        pump,
        fan,
        side,
        chunk,
    })
}

/// The Krakens with a screen, and the RGB Controllers. The X, without a
/// screen or a fan header, isn't among them.
pub(super) const MODELS: [Model; 7] = [
    Model {
        product: 0x3008,
        name: "Kraken Z",
        kind: kraken(Z, 320, 512),
    },
    Model {
        product: 0x300c,
        name: "Kraken 2023 Elite",
        kind: kraken(CHANNELS_2023, 640, MIB_2),
    },
    Model {
        product: 0x300e,
        name: "Kraken 2023",
        kind: kraken(CHANNELS_2023, 240, MIB_2),
    },
    Model {
        product: 0x3012,
        name: "Kraken 2024 Elite RGB",
        kind: kraken(CHANNELS_2023, 640, MIB_2),
    },
    Model {
        product: 0x3014,
        name: "Kraken 2024 Plus",
        kind: kraken(CHANNELS_2023, 240, MIB_2),
    },
    Model {
        product: 0x2012,
        name: "RGB Controller",
        kind: Kind::Rgb,
    },
    Model {
        product: 0x2021,
        name: "RGB Controller",
        kind: Kind::Rgb,
    },
];

pub(super) fn model(vendor: u16, product: u16) -> Option<Model> {
    (vendor == VENDOR)
        .then(|| MODELS.into_iter().find(|m| m.product == product))
        .flatten()
}
