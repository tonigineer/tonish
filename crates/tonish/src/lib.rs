//! The shell: what tonish shows, and how it is set up and controlled. It
//! implements the engine's [`App`](engine::App) and never touches Wayland
//! itself, so that all of it can be tested in plain processes; `main.rs`
//! only reads the command line and hands over.

pub mod about;
pub mod args;
mod bus;
pub mod changes;
pub mod children;
mod chooser;
mod clipboard;
pub mod config;
mod desktop;
pub mod fonts;
pub mod frame;
pub mod gamemode;
mod gamemoded;
pub mod hang;
pub mod hud;
pub mod hyprland;
pub mod icons;
pub mod ipc;
mod landing;
pub mod liquid;
pub mod logging;
mod logind;
pub mod looks;
pub mod motion;
pub mod panel;
mod picture;
pub mod profiles;
pub mod restart;
pub mod settings;
pub mod shell;
mod sync;
#[cfg(test)]
pub(crate) mod testing;
pub mod theme;
pub mod track;
mod typing;
mod units;
mod uri;
mod wallpaper;
pub mod widgets;
mod windows;
mod xdg;
