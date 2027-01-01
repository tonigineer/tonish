//! The bar's widgets in the settings: each widget's part of its area, a
//! module here, which starts with Part of the Bar, the row that moves the
//! widget from where its settings are. The Bar area's editor, which holds
//! every widget at once, is `arrange/`.

pub(super) mod battery;
pub(super) mod bluetooth;
pub(super) mod brightness;
pub(super) mod clock;
pub(super) mod gamemode;
pub(super) mod launcher;
pub(super) mod layout;
mod look;
pub(super) mod net;
pub(super) mod network;
pub(super) mod notifications;
pub(super) mod nzxt;
pub(super) mod os;
pub(super) mod player;
pub(super) mod power;
pub(super) mod powermode;
pub(super) mod sound;
pub(super) mod spacer;
pub(super) mod stats;
pub(super) mod tray;
pub(super) mod updates;
pub(super) mod video;
pub(super) mod workspaces;
