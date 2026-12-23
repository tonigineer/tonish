//! Hyprland's window looks from tonish's settings: the borders' width and
//! colours, the windows' rounding and the gaps between and round them, as
//! `hyprland` in the settings has them while `hyprland.apply` is on, so that
//! each profile has its own. With a frame, the rounding follows the frame's
//! inside corners instead.
//!
//! They are set as tonish runs, as the game mode sets its own, rather than
//! written into Hyprland's config: a change of the settings, a profile's
//! included, shows at once, without a reload. A reload of Hyprland's
//! settings sets its looks back to what its config says, and to the
//! borders' colours of tonish's own `tonish.lua`, so the looks are set
//! again after each.
//!
//! Hyprland's values are read before tonish first changes them, and written
//! back once `hyprland.apply` is off. As tonish ends they stay as they are,
//! so that a restart shows no change in between.
//!
//! While the game mode has an option off, the looks leave it off, and the
//! game mode puts the looks' value back as it ends ([`gamemode::rebase`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use renderer::Rgba;
use tracing::{debug, info, warn};

use crate::config::{HyprlandSettings, Paint};
use crate::frame::Frame;
use crate::gamemode::{self, Values};
use crate::hyprland::{self, Gradient, Value};
use crate::sync::{self, lock};
use crate::theme::Theme;

struct State {
    /// What the settings ask for, none while `hyprland.apply` is off.
    wanted: Values,
    /// The options tonish has set, with Hyprland's own values to put back.
    base: Values,
}

static STATE: Mutex<State> = Mutex::new(State {
    wanted: Vec::new(),
    base: Vec::new(),
});

/// Whether the log has said that no Hyprland takes the looks.
static TOLD: AtomicBool = AtomicBool::new(false);

/// What the settings `h` set of Hyprland's options, in Hyprland's logical
/// pixels, nothing while `hyprland.apply` is off. With `frame`, the frame
/// that shows, and `hyprland.follow_frame`, the windows' corners run
/// parallel to the frame's inside ones: its radius there, less the gap
/// round the windows and their border, which lies outside a window's box.
pub(crate) fn values(h: &HyprlandSettings, frame: Option<&Frame>, theme: &Theme) -> Values {
    if !h.apply {
        return Vec::new();
    }
    let whole = |v: f32| v.round() as i64;
    let rounding = match frame {
        Some(f) if h.follow_frame => {
            (f.inner_radius() * f.zoom - h.gaps_out - h.border_size).max(0.0)
        }
        _ => h.rounding,
    };
    let color =
        |paint: Paint, scheme: Rgba| Value::Gradient(Gradient::plain(paint.resolve(theme, scheme)));
    vec![
        ("general:border_size", Value::Int(whole(h.border_size))),
        ("decoration:rounding", Value::Int(whole(rounding))),
        ("general:gaps_in", Value::Gap([whole(h.gaps_in); 4])),
        ("general:gaps_out", Value::Gap([whole(h.gaps_out); 4])),
        (
            "general:col.active_border",
            color(h.active_border, theme.primary),
        ),
        (
            "general:col.inactive_border",
            color(h.inactive_border, theme.surface),
        ),
    ]
}

/// The looks the settings ask for, as [`values`] has them, which the shell
/// gives after every change of the settings, the frame or the colours.
/// Hyprland is asked only where they differ from those before.
pub(crate) fn configure(wanted: Values) {
    let mut s = lock(&STATE);
    if s.wanted == wanted {
        return;
    }
    s.wanted = wanted;
    drop(s);
    sync(false);
}

/// Hyprland read its settings again, which set its looks back to what its
/// config says: tonish's are set over them again, and what the config says
/// now is what goes back once `hyprland.apply` is off.
pub(crate) fn hyprland_reloaded() {
    let s = lock(&STATE);
    if s.wanted.is_empty() && s.base.is_empty() {
        return;
    }
    drop(s);
    sync(true);
}

/// On a thread, as Hyprland answers once it has laid the windows out
/// again. `again` is for a reload, after which every look is set, whatever
/// was set before.
fn sync(again: bool) {
    sync::spawn("windows hyprland", "Hyprland's window looks", move || {
        set_options(again);
    });
}

fn set_options(again: bool) {
    let _one = gamemode::syncing();
    let (wanted, mut base) = {
        let mut s = lock(&STATE);
        // Forgotten here rather than as the reload is heard of: a thread
        // that was setting the looks then would put back the values it
        // read before the reload as it ends, and they would go back to
        // Hyprland once `hyprland.apply` is off.
        if again {
            s.base.clear();
        }
        (s.wanted.clone(), s.base.clone())
    };
    let unread: Vec<&'static str> = (wanted.iter().map(|&(name, _)| name))
        .filter(|name| !base.iter().any(|(n, _)| n == name))
        .collect();
    if !unread.is_empty() {
        let now = match hyprland::options(&unread) {
            Ok(now) => now,
            Err(e) => {
                if !TOLD.swap(true, Ordering::Relaxed) {
                    debug!(error = %e, "Hyprland's window looks are left alone");
                }
                return;
            }
        };
        for (name, now) in unread.into_iter().zip(now) {
            // One Hyprland gave no value of stays as tonish set it once
            // `hyprland.apply` is off, for want of a value to put back.
            if let Some(now) = now {
                base.push((name, gamemode::beneath(name, now)));
            }
        }
    }
    let mut set = wanted.clone();
    base.retain(|&(name, value)| {
        let kept = wanted.iter().any(|&(n, _)| n == name);
        if !kept {
            set.push((name, value));
        }
        kept
    });
    let set = gamemode::rebase(set, &wanted);
    for (option, reply) in hyprland::configure(&set) {
        warn!(option = %option, reply = %reply, "Hyprland refused an option");
    }
    if !set.is_empty() {
        let options: Vec<&str> = set.iter().map(|&(n, _)| n).collect();
        info!(options = %options.join(" "), again, "Hyprland's window looks set");
    }
    lock(&STATE).base = base;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::gamemode::By;
    use crate::hyprland::{Answering, Desktop};
    use crate::testing::until;

    const ROSE: Rgba = Rgba {
        r: 0xd7,
        g: 0x82,
        b: 0x7e,
        a: 0xff,
    };

    const PAPER: Rgba = Rgba {
        r: 0xff,
        g: 0xfa,
        b: 0xf3,
        a: 0xff,
    };

    /// Hyprland's looks as the user's config sets them, a classic one, whose
    /// keywords the stand-in takes: none as the shipped settings have it.
    fn own() -> Values {
        vec![
            ("general:border_size", Value::Int(3)),
            ("decoration:rounding", Value::Int(8)),
            ("general:gaps_in", Value::Gap([5; 4])),
            ("general:gaps_out", Value::Gap([20; 4])),
            (
                "general:col.active_border",
                Value::Gradient(Gradient::plain(ROSE)),
            ),
            (
                "general:col.inactive_border",
                Value::Gradient(Gradient::plain(PAPER)),
            ),
        ]
    }

    fn hyprland() -> Answering {
        hyprland::stand_in(Desktop::sample());
        Answering::new(false, &own())
    }

    /// The shipped looks with `hyprland.apply` on, changed by `change`.
    fn looks(change: impl FnOnce(&mut HyprlandSettings)) -> HyprlandSettings {
        let mut h = Config::default().hyprland;
        h.apply = true;
        change(&mut h);
        h
    }

    /// What `h` sets without a frame, in the built-in colours.
    fn wanted(h: &HyprlandSettings) -> Values {
        values(h, None, &Theme::builtin())
    }

    /// Whether Hyprland has every one of `values`.
    fn has(hyprland: &Answering, values: &[(&'static str, Value)]) -> bool {
        (values.iter()).all(|&(name, value)| hyprland.option(name) == Some(value))
    }

    /// The requests that set options, which a classic config takes.
    fn batches(hyprland: &Answering) -> Vec<String> {
        (hyprland.asked().into_iter())
            .filter(|request| request.starts_with("[[BATCH]]"))
            .collect()
    }

    /// As long as a thread would take to ask.
    fn a_while() {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    /// The borders in the scheme's accent and its surface, as shipped. The
    /// same looks asked for again ask Hyprland nothing.
    #[test]
    fn apply_sets_every_window_look_in_one_request() {
        let hyprland = hyprland();
        let theme = Theme::builtin();
        let shipped = wanted(&looks(|_| {}));
        configure(shipped.clone());
        assert!(until(|| has(&hyprland, &shipped)));
        let rgba = |c: Rgba| format!("rgba({:02x}{:02x}{:02x}{:02x})", c.r, c.g, c.b, c.a);
        let batch = format!(
            "[[BATCH]]keyword general:border_size 2;keyword decoration:rounding 10;\
             keyword general:gaps_in 4 4 4 4;keyword general:gaps_out 10 10 10 10;\
             keyword general:col.active_border {} 0deg;\
             keyword general:col.inactive_border {} 0deg",
            rgba(theme.primary),
            rgba(theme.surface)
        );
        assert_eq!(batches(&hyprland), [batch]);
        let asked = hyprland.asked();
        configure(shipped);
        a_while();
        assert_eq!(hyprland.asked(), asked);
    }

    #[test]
    fn turning_apply_off_puts_hyprland_s_own_values_back() {
        let hyprland = hyprland();
        let shipped = wanted(&looks(|_| {}));
        configure(shipped.clone());
        assert!(until(|| has(&hyprland, &shipped)));
        let off = wanted(&Config::default().hyprland);
        assert_eq!(off, Vec::new(), "off, as shipped, sets nothing");
        configure(off);
        assert!(until(|| has(&hyprland, &own())));
        for (name, value) in own() {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
    }

    /// Outside Hyprland, and with `hyprland.apply` off as it was from the
    /// start.
    #[test]
    fn hyprland_is_asked_nothing_where_the_looks_are_not_tonish_s_to_set() {
        configure(wanted(&looks(|_| {})));
        a_while();
        let hyprland = hyprland();
        configure(Vec::new());
        hyprland_reloaded();
        a_while();
        assert_eq!(hyprland.asked(), Vec::<String>::new());
    }

    /// As after a reload of a config changed meanwhile, to a border of 5,
    /// which is what goes back to Hyprland from then on.
    #[test]
    fn a_reload_sets_the_looks_again() {
        let hyprland = hyprland();
        let shipped = wanted(&looks(|_| {}));
        configure(shipped.clone());
        assert!(until(|| has(&hyprland, &shipped)));
        for (name, value) in own() {
            hyprland.set(name, value);
        }
        hyprland.set("general:border_size", Value::Int(5));
        hyprland_reloaded();
        assert!(until(|| has(&hyprland, &shipped)));
        configure(Vec::new());
        let border = || hyprland.option("general:border_size");
        assert!(until(|| border() == Some(Value::Int(5))));
        let rounding = hyprland.option("decoration:rounding");
        assert_eq!(rounding, Some(Value::Int(8)));
    }

    /// The game mode's own stay off as the looks are set under it, and go
    /// to the looks' values as it ends rather than to Hyprland's own, which
    /// come back once `hyprland.apply` is off.
    #[test]
    fn while_the_game_mode_is_on_the_looks_become_its_base() {
        let hyprland = hyprland();
        gamemode::configure(&Config::default().gamemode);
        gamemode::set(true, By::User);
        let border = || hyprland.option("general:border_size");
        assert!(until(|| border() == Some(Value::Int(0))));
        let set = wanted(&looks(|h| h.border_size = 4.0));
        configure(set.clone());
        // The colours, which the game mode leaves alone.
        assert!(until(|| has(&hyprland, &set[4..])));
        let game = [
            ("general:border_size", Value::Int(0)),
            ("decoration:rounding", Value::Int(0)),
            ("general:gaps_in", Value::Gap([0; 4])),
            ("general:gaps_out", Value::Gap([0; 4])),
        ];
        for (name, value) in game {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
        gamemode::set(false, By::User);
        assert!(until(|| border() == Some(Value::Int(4))));
        for &(name, value) in &set {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
        configure(Vec::new());
        assert!(until(|| has(&hyprland, &own())));
    }

    /// In either order: the looks first, which the game mode then takes as
    /// Hyprland has them, and `hyprland.apply` off while a game runs,
    /// after which the game mode's own go back to Hyprland's.
    #[test]
    fn looks_let_go_of_during_a_game_go_back_to_hyprland_s_own_as_it_ends() {
        let hyprland = hyprland();
        let shipped = wanted(&looks(|_| {}));
        configure(shipped.clone());
        assert!(until(|| has(&hyprland, &shipped)));
        gamemode::configure(&Config::default().gamemode);
        gamemode::set(true, By::User);
        let border = || hyprland.option("general:border_size");
        assert!(until(|| border() == Some(Value::Int(0))));
        configure(Vec::new());
        assert!(until(|| has(&hyprland, &own()[4..])));
        assert_eq!(border(), Some(Value::Int(0)), "the game mode's still");
        gamemode::set(false, By::User);
        assert!(until(|| has(&hyprland, &own())));
    }

    fn rounding(h: &HyprlandSettings, frame: Option<&Frame>) -> Value {
        let all = values(h, frame, &Theme::builtin());
        let found = all.iter().find(|(name, _)| *name == "decoration:rounding");
        found.expect("a rounding among the looks").1
    }

    /// A frame 8 wide with a line of 2, whose inside corners curve with
    /// `inverse_radius` at the line's inside, at tonish's `scale`.
    fn frame(scale: f32, inverse_radius: f32) -> Frame {
        let shipped = Config::default();
        let c = Config {
            scale,
            border: 2.0,
            frame: crate::config::Frame {
                width: 8.0,
                inverse_radius,
                ..shipped.frame
            },
            ..shipped
        };
        Frame::new(&c, 1.0).expect("a frame 8 wide shows")
    }

    /// The frame's curve at its line's outside is 25, and a window's
    /// corner lies the gap of 10 and its border of 2 inside that. In
    /// Hyprland's pixels, of which tonish's scale makes more.
    #[test]
    fn with_a_frame_the_rounding_is_the_frame_s_less_the_gap_and_border() {
        let shipped = looks(|_| {});
        assert_eq!(rounding(&shipped, Some(&frame(1.0, 27.0))), Value::Int(13));
        assert_eq!(rounding(&shipped, Some(&frame(1.2, 27.0))), Value::Int(18));
        let wide = looks(|h| {
            h.gaps_out = 20.0;
            h.border_size = 4.0;
        });
        assert_eq!(rounding(&wide, Some(&frame(1.0, 27.0))), Value::Int(1));
        // A curve tighter than the gap leaves square corners.
        assert_eq!(rounding(&shipped, Some(&frame(1.0, 10.0))), Value::Int(0));
    }

    #[test]
    fn without_a_frame_the_rounding_is_the_setting_s() {
        let h = looks(|h| h.rounding = 17.0);
        assert_eq!(rounding(&h, None), Value::Int(17));
    }

    #[test]
    fn follow_frame_off_keeps_the_setting_s_rounding() {
        let h = looks(|h| {
            h.rounding = 17.0;
            h.follow_frame = false;
        });
        assert_eq!(rounding(&h, Some(&frame(1.0, 27.0))), Value::Int(17));
    }
}
