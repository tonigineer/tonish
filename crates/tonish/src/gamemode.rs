//! The game mode, which the widget on the bar, `tonish msg gamemode` and
//! the settings turn on and off. While it is on, it does what `gamemode` in
//! the settings says: power-profiles-daemon holds a mode for tonish, the
//! NZXT devices run an NZXT mode, Hyprland's looks named are off,
//! tonish's own motion plays faster or not at all, the user's commands run
//! as it turns on and off, and Do not disturb and staying awake are on,
//! which the shell turns on and off with it through their own messages.
//!
//! Hyprland's values are read before the game mode changes them and
//! written back as it ends, rather than Hyprland's settings run again with
//! a reload, which would run all of the user's config again for a few
//! values. A reload of Hyprland's settings while it is on, or `tonish msg
//! gamemode reapply` after the user's config set a look of its own, takes
//! what Hyprland has then as the value to put back, but for the game
//! mode's own values, and sets those again.
//!
//! A game GameMode runs turns it on, where `gamemode.games` says so, and
//! the end of the last game turns it off again, unless the user turned it
//! on. The shell hands on the games that GameMode's follower
//! (`gamemoded.rs`) heard of, and turns it on or off after the nudge, as it
//! does for the user, since Do not disturb is the shell's.
//!
//! A switch of the power mode by hand ends the daemon's every hold, after
//! which the game mode stays on for the rest: the user changed the mode
//! alone.
//!
//! It is kept in memory alone, so that tonish starts with it off, as
//! Hyprland's gamemode does.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard};

use tracing::{info, warn};

use crate::config::{Animation, Animations, GamemodeHyprland, GamemodeSettings, NzxtMode};
use crate::hyprland::{self, Value};
use crate::sync::{self, lock};
use crate::widgets::powermode::{self, Held, Mode};

/// What power-profiles-daemon's holds name the game mode's by, which the
/// power mode's panel shows: why, and who.
const REASON: &str = "Game mode";
const APP: &str = "tonish";

/// Who turned the game mode on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The user: from the bar, the settings, a message or a key.
    User,
    /// A game GameMode runs.
    Games,
}

impl By {
    /// As the log names it.
    fn name(self) -> &'static str {
        match self {
            By::User => "user",
            By::Games => "gamemode",
        }
    }
}

struct State {
    /// Who turned it on, none while it is off.
    on: Option<By>,
    /// The mode the daemon holds, with its hold. None while it is off,
    /// where the daemon refused the hold, and once it let the hold go.
    held: Option<(Mode, Held)>,
    /// The hold of a game mode turned off while GameMode had the CPU's
    /// governor at performance, let go once no game runs and the governor
    /// is back.
    parting: Option<Held>,
    /// How many switches the daemon had taken from tonish as the hold
    /// first parted, which an off again while it parts keeps, so that a
    /// switch made in between still counts: once the daemon has taken
    /// another, the NZXT devices follow the mode switched to rather than
    /// `back` ([`returning`]).
    parted_at: u32,
    /// The mode the daemon had as the game mode turned on without a hold
    /// of its own left, which it goes back to once they have all gone.
    back: Option<Mode>,
    /// The first monitor's settings, none before the shell first gave
    /// them.
    settings: Option<GamemodeSettings>,
    /// Hyprland's options the game mode has changed, with the values to
    /// put back.
    base: Values,
    /// Hyprland's window looks as tonish's settings have them
    /// ([`crate::windows`]), none where they set none: what the options
    /// among them go back to as the game mode ends, rather than to `base`.
    looks: Values,
    /// The options Hyprland refused the last time they were set.
    refused: Vec<String>,
    /// How many games GameMode runs, none before it was heard of or
    /// without it, and the names of their programs.
    games: Option<i32>,
    names: Vec<String>,
    /// What the games turned it to since the shell last asked.
    wanted: Option<bool>,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: None,
    held: None,
    parting: None,
    parted_at: 0,
    back: None,
    settings: None,
    base: Vec::new(),
    looks: Vec::new(),
    refused: Vec::new(),
    games: None,
    names: Vec::new(),
    wanted: None,
});
/// What the widget and the settings show of it changed since the shell
/// last asked.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Held while Hyprland's options are read and set, so that two threads
/// can't take turns between the reading and the setting.
static SYNCING: Mutex<()> = Mutex::new(());

pub(crate) fn on() -> bool {
    lock(&STATE).on.is_some()
}

/// Who turned it on, none while it is off.
pub(crate) fn by() -> Option<By> {
    lock(&STATE).on
}

/// The NZXT mode the devices run, none while it is off.
pub(crate) fn preset() -> Option<NzxtMode> {
    let s = lock(&STATE);
    s.on?;
    Some(s.settings.as_ref().map_or(NzxtMode::Full, |c| c.nzxt))
}

/// The mode the daemon goes back to, while the game mode is off and its
/// hold parts, until the power mode is switched. The daemon reports the
/// mode held until the hold goes, though the game mode is off, so the
/// NZXT devices follow this one instead. The governor leaves the daemon no
/// mode to switch to but performance, so after a switch its report is the
/// mode switched to, and the devices follow it again.
pub(crate) fn returning() -> Option<Mode> {
    let s = lock(&STATE);
    if s.on.is_some() || s.parting.is_none() || s.parted_at != powermode::switches() {
        return None;
    }
    s.back
}

/// Whether the hold of a game mode turned off waits for GameMode to put
/// the CPU's governor back, which only its signal tells.
pub(crate) fn parting() -> bool {
    lock(&STATE).parting.is_some()
}

/// `anim`, the springs a monitor's settings set, as tonish plays them:
/// as they are while the game mode is off, and as `gamemode.animations`
/// says while it is on, which is not at all, as shipped, before the shell
/// first gave the settings, as [`preset`] takes the shipped NZXT mode then.
pub(crate) fn animation(anim: Animation) -> Animation {
    let s = lock(&STATE);
    match s.settings.as_ref().map(|c| (c.animations, c.speed)) {
        _ if s.on.is_none() => anim,
        Some((Animations::AsSet, _)) => anim,
        Some((Animations::Faster, speed)) => anim.faster(speed),
        Some((Animations::Off, _)) | None => anim.still(),
    }
}

/// The options Hyprland refused the last time the game mode set them.
pub(crate) fn refused() -> Vec<String> {
    lock(&STATE).refused.clone()
}

/// The program of the game that keeps it on, while a game turned it on.
pub(crate) fn game() -> Option<String> {
    let s = lock(&STATE);
    (s.on == Some(By::Games)).then(|| s.names.first().cloned())?
}

/// Whether what the widget and the settings show of it changed since this
/// was last asked, which the shell asks after each nudge.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

fn change() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// GameMode runs `count` games, in the programs `names`, as heard at a
/// change of the count. The first turns the game mode on, where
/// `gamemode.games` says so and it is off; the end of the last turns it off
/// where a game turned it on. Only the first does, rather than any game
/// while it is off, so that one the user turned off during a game stays off
/// until the games end. The shell turns it, as [`wanted`] has it after the
/// nudge. A change of the count also lets a parted hold go, once no game
/// runs and the governor is back.
pub(crate) fn games(count: Option<i32>, names: Vec<String>) {
    let mut s = lock(&STATE);
    let (was, now) = (s.games.unwrap_or(0) > 0, count.unwrap_or(0) > 0);
    s.games = count;
    s.names = names;
    let follows = s.settings.as_ref().is_some_and(|c| c.games);
    if now && !was && follows && s.on.is_none() {
        s.wanted = Some(true);
    }
    if !now && s.on == Some(By::Games) {
        s.wanted = Some(false);
    }
    drop(s);
    let_go_parting();
    change();
}

/// GameMode signalled, which it does again once it has put the CPU's
/// governor back after the last game: the hold parted with goes then.
pub(crate) fn signalled() {
    let_go_parting();
}

/// Lets the hold of a game mode turned off at the performance governor go,
/// once no game runs and the governor no longer keeps the daemon from the
/// mode it goes back to.
fn let_go_parting() {
    let pins = powermode::governor_pins();
    let parting = {
        let mut s = lock(&STATE);
        if pins || s.games.unwrap_or(0) > 0 {
            return;
        }
        s.parting.take()
    };
    if let Some(h) = parting {
        h.release();
        change();
    }
}

/// What the games turned the game mode to since this was last asked.
pub(crate) fn wanted() -> Option<bool> {
    lock(&STATE).wanted.take()
}

/// GameMode runs `count` games, as the shell hands them on, and the game
/// mode turns as they want, as the shell turns it after the nudge, for the
/// tests that leave the shell out. Returns what [`set`] gave to wait for.
#[cfg(test)]
pub(crate) fn run_games(count: i32) -> Option<mpsc::Receiver<Result<(), String>>> {
    games(Some(count), vec!["Cyberpunk2077".into(); count as usize]);
    wanted().and_then(|on| set(on, By::Games))
}

/// The first monitor's settings, as the shell has them after every change.
/// Returns the settings before, where it is on and they changed, for the
/// shell to have what it does itself follow them. A new hold is asked for
/// at once, and Hyprland's options follow, while the daemon's release of
/// the hold at a switch by hand stands until the hold's setting changes.
pub(crate) fn configure(settings: &GamemodeSettings) -> Option<GamemodeSettings> {
    let mut s = lock(&STATE);
    if s.settings.as_ref() == Some(settings) {
        return None;
    }
    let before = s.settings.replace(settings.clone());
    s.on?;
    let before = before?;
    let rehold = before.power != settings.power;
    let let_go = s
        .held
        .take_if(|(mode, _)| rehold && Some(*mode) != settings.power);
    let holds = s.held.is_some();
    drop(s);
    if let Some((_, h)) = let_go {
        h.release();
    }
    if rehold {
        let held = settings.power.map_or("nothing", Mode::name);
        info!(held, "game mode hold changed");
    }
    if rehold
        && !holds
        && let Some(mode) = settings.power
    {
        let _ = hold(mode);
    }
    sync(false, None);
    Some(before)
}

/// Turns it on or off. Returns, where it asked the daemon, a receiver that
/// hears its answer: why the mode isn't held, where on asked for a hold,
/// or that a hold off let go has ended, so that a switch by hand straight
/// after it goes from the mode the daemon went back to. A hold that parts
/// gives nothing to wait for, since it goes only later. On while it is on
/// holds the mode again where the daemon let it go, and makes it the
/// user's where the user turns it on.
pub(crate) fn set(on: bool, by: By) -> Option<mpsc::Receiver<Result<(), String>>> {
    let mut s = lock(&STATE);
    let was = s.on;
    s.wanted = None;
    if !on {
        s.on = None;
        let mut held = s.held.take();
        // A release while GameMode has the CPU's governor at performance
        // leaves the daemon at performance after the game too, on the
        // drivers that refuse another mode under that governor: the daemon
        // can't write the mode it goes back to, and doesn't try again once
        // the governor is put back. The end of the last game finds it so
        // too: GameMode lowers its count before it puts the governor back
        // (`game_mode_context_unregister` in gamemoded 1.8.2), and a game
        // that quits with another reads the count at 0 in between. The hold
        // changes nothing until then, and goes once GameMode signals with
        // the governor back. On the other drivers it goes at once.
        let mut parted = None;
        if powermode::governor_pins()
            && let Some((_, h)) = held.take()
        {
            parted = s.parting.replace(h);
            if parted.is_none() {
                s.parted_at = powermode::switches();
            }
        }
        drop(s);
        // One left from an off earlier in the same game, on again since.
        if let Some(h) = parted {
            h.release();
        }
        let answer = held.map(|(_, h)| {
            let (tx, rx) = mpsc::channel();
            let released = h.release();
            sync::spawn("gamemode release", "letting the power mode go", move || {
                let _ = released.recv();
                let _ = tx.send(Ok(()));
            });
            rx
        });
        if was.is_some() {
            info!(by = by.name(), "game mode off");
            crate::widgets::nzxt::end_pick();
            sync(false, Some(false));
        }
        change();
        return answer;
    }
    let by = match was {
        Some(By::Games) if by == By::User => By::User,
        Some(was) => was,
        None => by,
    };
    s.on = Some(by);
    let power = s
        .settings
        .as_ref()
        .map_or(Some(Mode::Performance), |c| c.power);
    let holds = s.held.is_some();
    // Not while a hold parts, which the daemon reports instead.
    if !holds && s.parting.is_none() {
        s.back = powermode::active();
    }
    drop(s);
    if was.is_none() {
        crate::widgets::nzxt::end_pick();
        sync(false, Some(true));
    }
    change();
    if was.is_none() {
        let held = power.map_or("nothing", Mode::name);
        info!(by = by.name(), held, hyprland = %looks_off(), "game mode on");
    }
    match power {
        Some(mode) if !holds => Some(hold(mode)),
        _ => None,
    }
}

/// Ends it as tonish ends, or restarts into a new build, which starts with
/// it off. Without this, Hyprland's looks stay off, and the next game mode
/// reads them as the values to put back, so that its end changes nothing.
/// Hyprland's values are written here rather than on a thread, which the
/// process would end before it wrote them. The daemon lets the mode go by
/// itself as tonish's connection to the bus closes.
pub fn end() {
    if lock(&STATE).on.take().is_none() {
        return;
    }
    info!("game mode off as tonish ends");
    if hyprland::present() {
        set_options(false);
    }
    run_command(false);
}

/// Through [`crate::desktop::command`], as the launcher's commands are,
/// since a command that outlives the game mode, such as one that starts a
/// program, is the user's rather than tonish's.
fn run_command(on: bool) {
    let line = {
        let s = lock(&STATE);
        let Some(c) = s.settings.as_ref() else {
            return;
        };
        if on {
            c.on_command.clone()
        } else {
            c.off_command.clone()
        }
    };
    if line.trim().is_empty() {
        return;
    }
    if let Err(e) = crate::desktop::start(&mut crate::desktop::command("sh", &line)) {
        warn!(command = %line, on, "cannot start the game mode's command: {e}");
    }
}

/// Hyprland read its settings again, which set its looks back to what its
/// config says: the game mode's are set over them again, where it is on.
pub(crate) fn hyprland_reloaded() {
    if on() {
        sync(true, None);
    }
}

/// Reads Hyprland's options again and sets the game mode's over them, for
/// a change of its looks that Hyprland tells nothing of. Returns whether
/// the game mode is on.
pub(crate) fn reapply() -> bool {
    let on = on();
    if on {
        sync(true, None);
    }
    on
}

/// Holds `mode` on a thread, which keeps the hold only if the game mode is
/// still on without one by the time the daemon answered: one turned off,
/// or on again, meanwhile has let it go, or holds its own. The receiver
/// hears why it isn't held, where it isn't. "game mode on" is logged as it
/// turns on rather than here, after the answer, which may come after an
/// off that followed at once.
fn hold(mode: Mode) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    sync::spawn("gamemode hold", "holding the power mode", move || {
        let held = powermode::hold(mode, REASON, APP, released);
        let answer = held.as_ref().map(drop).map_err(Clone::clone);
        match held {
            Ok(h) => {
                let mut s = lock(&STATE);
                if s.on.is_some() && s.held.is_none() {
                    s.held = Some((mode, h));
                } else {
                    drop(s);
                    h.release();
                }
            }
            Err(e) => warn!(
                mode = mode.name(),
                "cannot hold the game mode's power mode: {e}"
            ),
        }
        let _ = tx.send(answer);
    });
    rx
}

/// The daemon let the hold `cookie` go. A hold the game mode let go itself
/// is told of too, by then no longer kept.
fn released(cookie: u32) {
    let mut s = lock(&STATE);
    if s.held.as_ref().is_none_or(|(_, h)| h.cookie != cookie) {
        return;
    }
    let held = s.held.take();
    drop(s);
    info!("game mode hold released by power-profiles-daemon");
    if let Some((_, h)) = held {
        h.close();
    }
}

// ── Hyprland ─────────────────────────────────────────────────────────────────

/// Hyprland's options, as `name:inner` names them, each with a value.
pub(crate) type Values = Vec<(&'static str, Value)>;

/// For [`crate::windows`] to hold while it reads and sets Hyprland's
/// options, as the game mode holds it for its own: both set the gaps, the
/// borders and the rounding.
pub(crate) fn syncing() -> MutexGuard<'static, ()> {
    lock(&SYNCING)
}

/// The options the game mode has off now, with its values.
fn held(s: &State) -> Values {
    match (s.on, &s.settings) {
        (Some(_), Some(c)) => changes(&c.hyprland),
        _ => Vec::new(),
    }
}

/// What option `name` has beneath the game mode, where Hyprland has `now`:
/// the value the game mode puts back, where `now` is the game mode's own,
/// and `now` everywhere else.
pub(crate) fn beneath(name: &str, now: Value) -> Value {
    let s = lock(&STATE);
    let own = held(&s).iter().any(|&(n, v)| n == name && v.same(now));
    let kept = s.base.iter().find(|(n, _)| *n == name);
    match kept {
        Some(&(_, kept)) if own => kept,
        _ => now,
    }
}

/// The window looks are `looks` from here on, and `set` is what they set
/// for it: their own, and Hyprland's for an option they let go of. Returns
/// `set` without the options the game mode has off, which stay off, and go
/// back to the looks' value as it ends, or to the one let go of here.
pub(crate) fn rebase(set: Values, looks: &[(&'static str, Value)]) -> Values {
    let mut s = lock(&STATE);
    s.looks = looks.to_vec();
    let held = held(&s);
    let (off, free): (Values, Values) =
        (set.into_iter()).partition(|&(name, _)| held.iter().any(|&(n, _)| n == name));
    for (name, value) in off {
        let let_go = !looks.iter().any(|&(n, _)| n == name);
        if let_go && let Some(b) = s.base.iter_mut().find(|(n, _)| *n == name) {
            b.1 = value;
        }
    }
    free
}

/// What each of Hyprland's looks the game mode turns off sets. Not the
/// windows' opacity, which a game mode would set to 1, as Hyprland's own
/// settings already have it.
fn changes(h: &GamemodeHyprland) -> Values {
    let off = Value::Bool(false);
    let none = Value::Gap([0; 4]);
    let mut all = Vec::new();
    if h.animations {
        all.extend([
            ("animations:enabled", off),
            ("misc:animate_mouse_windowdragging", off),
            ("misc:animate_manual_resizes", off),
        ]);
    }
    if h.gaps {
        all.extend([("general:gaps_in", none), ("general:gaps_out", none)]);
    }
    if h.borders {
        all.push(("general:border_size", Value::Int(0)));
    }
    if h.rounding {
        all.push(("decoration:rounding", Value::Int(0)));
    }
    if h.shadows {
        all.push(("decoration:shadow:enabled", off));
    }
    if h.blur {
        all.push(("decoration:blur:enabled", off));
    }
    all
}

/// The looks the settings turn off, by their settings' names, for the
/// log; none outside Hyprland, where nothing changes.
fn looks_off() -> String {
    if !hyprland::present() {
        return String::new();
    }
    let s = lock(&STATE);
    let Some(h) = s.settings.as_ref().map(|c| c.hyprland) else {
        return String::new();
    };
    let named = [
        (h.animations, "animations"),
        (h.gaps, "gaps"),
        (h.borders, "borders"),
        (h.rounding, "rounding"),
        (h.shadows, "shadows"),
        (h.blur, "blur"),
    ];
    let on: Vec<&str> = named
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, n)| *n)
        .collect();
    on.join(" ")
}

/// What Hyprland is to be set to, and the values to put back from then
/// on: the game mode's `wanted` values, and the `base` kept so far, with
/// what Hyprland has `now` for each wanted, none where unread. An option no
/// longer wanted goes back to its base. A value Hyprland has that isn't the
/// game mode's own is Hyprland's own, from its config, and becomes the
/// base; one that is the game mode's own keeps the base it has, as after a
/// reload that left it so.
fn plan(
    wanted: &[(&'static str, Value)],
    mut base: Values,
    now: &[Option<Value>],
) -> (Values, Values) {
    let mut set = Vec::new();
    base.retain(|&(name, value)| {
        let kept = wanted.iter().any(|&(n, _)| n == name);
        if !kept {
            set.push((name, value));
        }
        kept
    });
    for (&(name, game), &now) in wanted.iter().zip(now) {
        let Some(now) = now else {
            continue;
        };
        let kept = base.iter().position(|&(n, _)| n == name);
        if now.same(game) {
            if kept.is_none() {
                base.push((name, now));
            }
            continue;
        }
        match kept {
            Some(i) => base[i].1 = now,
            None => base.push((name, now)),
        }
        set.push((name, game));
    }
    (set, base)
}

/// Has Hyprland's options follow the game mode, on a thread, as Hyprland
/// answers once it has laid the windows out again: the game mode's values
/// while it is on, and the base everywhere else. `again` is for a reload or
/// `reapply`, which the log tells of where it set anything.
///
/// `command` is the user's command for on or off, which runs only once the
/// options are set: a command that reads them, as a Hyprland config's
/// window rules do, would otherwise read the values from before.
fn sync(again: bool, command: Option<bool>) {
    if !hyprland::present() {
        if let Some(on) = command {
            run_command(on);
        }
        return;
    }
    sync::spawn("gamemode hyprland", "Hyprland's options", move || {
        set_options(again);
        if let Some(on) = command {
            run_command(on);
        }
    });
}

fn set_options(again: bool) {
    let _one = lock(&SYNCING);
    let (wanted, base, looks) = {
        let s = lock(&STATE);
        (held(&s), s.base.clone(), s.looks.clone())
    };
    let names: Vec<&str> = wanted.iter().map(|&(n, _)| n).collect();
    let now = match hyprland::options(&names) {
        Ok(now) => now,
        Err(e) => {
            warn!("cannot read Hyprland's options for the game mode: {e}");
            return;
        }
    };
    let (mut set, base) = plan(&wanted, base, &now);
    // An option put back that the window looks set goes back to their
    // value, which may have changed while the game mode had it off.
    for (name, value) in &mut set {
        let put_back = !wanted.iter().any(|(n, _)| n == name);
        if put_back && let Some(&(_, look)) = looks.iter().find(|(n, _)| n == name) {
            *value = look;
        }
    }
    let refused = hyprland::configure(&set);
    for (option, reply) in &refused {
        warn!(option = %option, reply = %reply, "Hyprland refused an option");
    }
    if again && !set.is_empty() {
        let options: Vec<&str> = set.iter().map(|&(n, _)| n).collect();
        info!(options = %options.join(" "), "game mode values reapplied");
    }
    let refused: Vec<String> = refused.into_iter().map(|(option, _)| option).collect();
    let mut s = lock(&STATE);
    s.base = base;
    if s.refused != refused {
        s.refused = refused;
        drop(s);
        change();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::hyprland::{Answering, Desktop};
    use crate::testing::{Folder, until};

    /// Hyprland's options as the user's config sets them, a classic one,
    /// whose keywords the stand-in takes.
    const HYPRLAND: [(&str, Value); 9] = [
        ("animations:enabled", Value::Bool(true)),
        ("misc:animate_mouse_windowdragging", Value::Bool(true)),
        ("misc:animate_manual_resizes", Value::Bool(true)),
        ("general:gaps_in", Value::Gap([4; 4])),
        ("general:gaps_out", Value::Gap([10; 4])),
        ("general:border_size", Value::Int(2)),
        ("decoration:rounding", Value::Int(10)),
        ("decoration:shadow:enabled", Value::Bool(true)),
        ("decoration:blur:enabled", Value::Bool(true)),
    ];

    fn hyprland() -> Answering {
        hyprland::stand_in(Desktop::sample());
        Answering::new(false, &HYPRLAND)
    }

    /// The shipped settings, changed by `change`.
    fn settings(change: impl FnOnce(&mut GamemodeSettings)) -> GamemodeSettings {
        let mut settings = Config::default().gamemode;
        change(&mut settings);
        settings
    }

    #[test]
    fn on_sets_the_chosen_hyprland_values_and_off_puts_the_base_back() {
        let hyprland = hyprland();
        configure(&settings(|s| s.hyprland.rounding = false));
        set(true, By::User);
        let blur = || hyprland.option("decoration:blur:enabled");
        assert!(until(|| blur() == Some(Value::Bool(false))));
        let off = Value::Bool(false);
        let game = [
            ("animations:enabled", off),
            ("misc:animate_mouse_windowdragging", off),
            ("misc:animate_manual_resizes", off),
            ("general:gaps_in", Value::Gap([0; 4])),
            ("general:gaps_out", Value::Gap([0; 4])),
            ("general:border_size", Value::Int(0)),
            ("decoration:rounding", Value::Int(10)),
            ("decoration:shadow:enabled", off),
            ("decoration:blur:enabled", off),
        ];
        for (name, value) in game {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
        set(false, By::User);
        assert!(until(|| blur() == Some(Value::Bool(true))));
        for (name, value) in HYPRLAND {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
    }

    /// As tonish quits, or restarts into a new build, which starts with it
    /// off and nothing kept: Hyprland's looks are back before `end`
    /// returns, as the process may end straight after it, so that the next
    /// game mode puts back the user's values rather than its own.
    #[test]
    fn ending_tonish_puts_hyprland_s_looks_back() {
        let hyprland = hyprland();
        configure(&settings(|_| {}));
        set(true, By::User);
        let blur = || hyprland.option("decoration:blur:enabled");
        assert!(until(|| blur() == Some(Value::Bool(false))));
        end();
        assert!(!on());
        for (name, value) in HYPRLAND {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
        lock(&STATE).base.clear();
        set(true, By::User);
        assert!(until(|| blur() == Some(Value::Bool(false))));
        set(false, By::User);
        assert!(until(|| blur() == Some(Value::Bool(true))));
        for (name, value) in HYPRLAND {
            assert_eq!(hyprland.option(name), Some(value), "{name}");
        }
    }

    /// As after a reload of a config changed meanwhile: a border of 3, and
    /// gaps out of 0, which are the game mode's own and keep the 10 from
    /// before.
    #[test]
    fn a_reload_takes_new_base_values_but_not_the_game_mode_s_own() {
        let hyprland = hyprland();
        configure(&settings(|_| {}));
        set(true, By::User);
        let rounding = || hyprland.option("decoration:rounding");
        assert!(until(|| rounding() == Some(Value::Int(0))));
        for (name, value) in HYPRLAND {
            hyprland.set(name, value);
        }
        hyprland.set("general:border_size", Value::Int(3));
        hyprland.set("general:gaps_out", Value::Gap([0; 4]));
        hyprland_reloaded();
        assert!(until(|| rounding() == Some(Value::Int(0))));
        let border = hyprland.option("general:border_size");
        assert_eq!(border, Some(Value::Int(0)));
        set(false, By::User);
        assert!(until(|| rounding() == Some(Value::Int(10))));
        assert_eq!(hyprland.option("general:border_size"), Some(Value::Int(3)));
        let gaps = hyprland.option("general:gaps_out");
        assert_eq!(gaps, Some(Value::Gap([10; 4])));
    }

    /// Outside Hyprland, as `present` tells it, and where no look is chosen.
    /// Each waits for what a thread would ask while the game mode is on.
    #[test]
    fn hyprland_is_asked_nothing_where_the_game_mode_changes_nothing_of_it() {
        let hyprland = Answering::new(false, &HYPRLAND);
        let a_while = || std::thread::sleep(std::time::Duration::from_millis(100));
        configure(&settings(|_| {}));
        set(true, By::User);
        a_while();
        assert_eq!(hyprland.asked(), Vec::<String>::new(), "outside Hyprland");
        set(false, By::User);
        hyprland::stand_in(Desktop::sample());
        let none = GamemodeHyprland {
            animations: false,
            gaps: false,
            borders: false,
            rounding: false,
            shadows: false,
            blur: false,
        };
        configure(&settings(|s| s.hyprland = none));
        set(true, By::User);
        a_while();
        assert_eq!(hyprland.asked(), Vec::<String>::new(), "no look chosen");
    }

    /// As after any off, so that what the user's commands set goes too.
    #[test]
    fn ending_tonish_runs_the_off_command() {
        let folder = Folder::new("gamemode-end");
        let ran = folder.path().join("off");
        let command = format!("touch {}", ran.display());
        configure(&settings(|s| s.off_command = command));
        set(true, By::User);
        end();
        assert!(!on());
        assert!(until(|| ran.exists()));
    }

    #[test]
    fn without_a_hold_chosen_nothing_is_held() {
        configure(&settings(|s| s.power = None));
        assert!(set(true, By::User).is_none());
        set(false, By::User);
        configure(&settings(|_| {}));
        let asked = set(true, By::User).expect("a hold asked for");
        let answer = asked.recv().unwrap();
        assert_eq!(answer, Err("the tests reach no system bus".into()));
    }

    #[test]
    fn a_game_turns_it_on_and_its_end_off() {
        configure(&settings(|_| {}));
        run_games(1);
        assert_eq!(by(), Some(By::Games));
        assert_eq!(super::game(), Some("Cyberpunk2077".into()));
        run_games(2);
        run_games(1);
        assert_eq!(by(), Some(By::Games), "while one still runs");
        run_games(0);
        assert_eq!(by(), None);
        assert_eq!(super::game(), None);
    }

    /// Before the game, or while it runs.
    #[test]
    fn a_game_ending_leaves_it_on_where_the_user_turned_it_on() {
        configure(&settings(|_| {}));
        set(true, By::User);
        run_games(1);
        run_games(0);
        assert_eq!(by(), Some(By::User));
        set(false, By::User);
        run_games(1);
        set(true, By::User);
        assert_eq!(by(), Some(By::User));
        run_games(0);
        assert_eq!(by(), Some(By::User));
    }

    #[test]
    fn turned_off_during_a_game_it_stays_off_until_the_game_ends() {
        configure(&settings(|_| {}));
        run_games(1);
        set(false, By::User);
        run_games(2);
        run_games(1);
        assert_eq!(by(), None);
        run_games(0);
        run_games(1);
        assert_eq!(by(), Some(By::Games));
    }

    #[test]
    fn without_games_set_a_game_changes_nothing() {
        configure(&settings(|s| s.games = false));
        run_games(1);
        assert_eq!(by(), None);
        set(true, By::User);
        run_games(0);
        assert_eq!(by(), Some(By::User));
    }

    // ── The hold's end ───────────────────────────────────────────────────────

    /// The daemon at balanced, holding what it is asked to, and GameMode's
    /// governor at performance on intel_pstate, which leaves the daemon no
    /// other mode.
    fn holding_during_a_game() {
        powermode::stand_in();
        powermode::stand_in_holds();
        powermode::stand_in_game();
        configure(&settings(|_| {}));
    }

    /// Two games quitting together, as Steam's `gamemoderun` runs
    /// `/usr/bin/env` beside the game: the count reads 0 while GameMode
    /// still has the governor at performance, and its next signal comes
    /// once it has put the governor back.
    #[test]
    fn the_hold_outlasts_the_governor_the_games_leave_at_performance() {
        holding_during_a_game();
        let asked = run_games(2).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        run_games(0);
        assert_eq!(by(), None);
        assert!(powermode::released().is_empty(), "at the count of 0");
        powermode::stand_in_governor_back();
        signalled();
        assert_eq!(powermode::released(), vec![7]);
    }

    /// Off by the user, and off again, as a key bound to `gamemode off`
    /// does: the hold waits through the games' end, until GameMode has put
    /// the governor back.
    #[test]
    fn turned_off_during_a_game_its_hold_goes_once_the_governor_is_back() {
        holding_during_a_game();
        let asked = run_games(1).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        assert!(set(false, By::User).is_none(), "no release to wait for");
        assert!(powermode::released().is_empty(), "off");
        set(false, By::User);
        assert!(powermode::released().is_empty(), "off again");
        run_games(0);
        assert!(powermode::released().is_empty(), "the games' end");
        powermode::stand_in_governor_back();
        signalled();
        assert_eq!(powermode::released(), vec![7]);
    }

    /// Where the governor leaves the daemon every mode, as GameMode's
    /// powersave does.
    #[test]
    fn off_without_the_performance_governor_lets_the_hold_go_at_once() {
        holding_during_a_game();
        powermode::stand_in_governor_back();
        let asked = set(true, By::User).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        let let_go = set(false, By::User).expect("a release to wait for");
        assert_eq!(let_go.recv().unwrap(), Ok(()));
        assert_eq!(powermode::released(), vec![7]);
    }

    /// Has the NZXT thread follow `powermode.nzxt` with balanced running
    /// quiet and performance normal, rather than each the mode in its own
    /// place, so that a test shows the choices at work.
    fn nzxt_named_apart() {
        use crate::config::PowerModeNzxt;
        use crate::widgets::nzxt;
        nzxt::follow(nzxt::Want::Presets(Box::new(nzxt::Follow {
            nzxt: Config::default().nzxt,
            modes: PowerModeNzxt {
                balanced: NzxtMode::Quiet,
                performance: NzxtMode::Normal,
                ..PowerModeNzxt::OWN
            },
        })));
    }

    /// Either way, which says what the cooler runs: a mode picked on the
    /// NZXT panel or by a message before would otherwise outlive it, which
    /// nothing on screen would explain.
    #[test]
    fn the_game_mode_turning_on_or_off_ends_a_pick() {
        use crate::widgets::nzxt;
        powermode::stand_in();
        configure(&settings(|s| s.power = None));
        nzxt::run_alone(NzxtMode::Quiet);
        assert_eq!(nzxt::alone(), Some(NzxtMode::Quiet));
        set(true, By::User);
        assert_eq!(nzxt::alone(), None, "on");
        let runs = || nzxt::running().map(|r| (r.mode, r.by));
        assert_eq!(runs(), Some((NzxtMode::Full, nzxt::By::GameMode)));
        nzxt::run_alone(NzxtMode::Quiet);
        set(false, By::User);
        assert_eq!(nzxt::alone(), None, "off");
        assert_eq!(runs(), Some((NzxtMode::Normal, nzxt::By::PowerMode)));
        nzxt::run_alone(NzxtMode::Full);
        set(false, By::User);
        assert_eq!(nzxt::alone(), Some(NzxtMode::Full), "off again");
    }

    /// Off by a key during a game, and on and off again, while the hold
    /// parts until GameMode puts the governor back: the daemon keeps
    /// performance then, whatever it goes back to, and the NZXT runs what
    /// the mode it goes back to names. Once the hold goes, the shell is
    /// told, for the NZXT reader to look again.
    #[test]
    fn turned_off_during_a_game_the_nzxt_follows_the_mode_the_daemon_goes_back_to() {
        use crate::widgets::nzxt;
        holding_during_a_game();
        nzxt_named_apart();
        let asked = run_games(1).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        assert!(powermode::ask(Mode::Performance), "the daemon at the hold");
        let runs = || nzxt::running().map(|r| (r.mode, r.by));
        let back = Some((NzxtMode::Quiet, nzxt::By::PowerMode));
        set(false, By::User);
        assert_eq!(powermode::active(), Some(Mode::Performance));
        assert_eq!(runs(), back, "off");
        let asked = set(true, By::User).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        set(false, By::User);
        assert_eq!(runs(), back, "off again");
        run_games(0);
        assert_eq!(runs(), back, "the games' end");
        changed();
        powermode::stand_in_governor_back();
        signalled();
        assert!(changed(), "the shell told");
        assert_eq!(returning(), None);
    }

    /// Off during a game, the NZXT runs the mode the daemon goes back to
    /// while the hold parts, until the power mode switches: then the mode
    /// switched to, as `nzxt performance` asks, which the daemon takes
    /// under the governor. An on and off again in the same game keeps it,
    /// as the switch came after the hold first parted.
    #[test]
    fn a_switch_while_the_hold_parts_has_the_nzxt_follow_the_mode_set() {
        use crate::widgets::nzxt;
        holding_during_a_game();
        nzxt_named_apart();
        let asked = run_games(1).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        assert!(powermode::ask(Mode::Performance), "the daemon at the hold");
        let runs = || nzxt::running().map(|r| (r.mode, r.by));
        set(false, By::User);
        assert_eq!(runs(), Some((NzxtMode::Quiet, nzxt::By::PowerMode)), "off");
        let timeout = std::time::Duration::from_secs(1);
        let answer = powermode::switch(Some(Mode::Performance), timeout);
        assert_eq!(answer, Ok(Mode::Performance));
        let switched = Some((NzxtMode::Normal, nzxt::By::PowerMode));
        assert_eq!(runs(), switched, "switched");
        let asked = set(true, By::User).expect("a hold asked for");
        assert_eq!(asked.recv().unwrap(), Ok(()));
        set(false, By::User);
        assert_eq!(runs(), switched, "off again");
    }
}
