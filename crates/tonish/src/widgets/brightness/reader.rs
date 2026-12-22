//! The monitors' brightness, on a thread of its own: how each monitor is
//! reached, its I²C bus or the laptop's backlight, found again whenever
//! the monitors change, and each one's level, read once found and again
//! when asked. The thread starts the first time anything wants it, and
//! waits between jobs with no bus open, as nothing polls the monitors: a
//! change made with a monitor's own buttons shows at the next read.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use super::backlight::{self, Backlight, Logind, SystemLogind};
use super::ddc::{self, BRIGHTNESS, Bus, I2c};
use super::find;
use crate::sync::{self, lock, wait};
use crate::units::percent;

/// A monitor the shell has, by its connector's name, with its level.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Monitor {
    /// As Wayland and sysfs name it: `DP-1`.
    pub name: String,
    /// As the EDID names it, or empty.
    pub model: String,
    pub level: Result<Level, Why>,
}

/// A level as the monitor or the backlight counts it: where it is, the
/// most it goes to, and the least tonish turns it to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Level {
    pub current: u32,
    pub most: u32,
    pub least: u32,
}

impl Level {
    /// Where it is as a share of the most, from 0 to 1.
    pub fn share(self) -> f32 {
        self.current as f32 / self.most.max(1) as f32
    }

    /// The level `share` of the most is, no lower than the least.
    pub fn at(self, share: f32) -> u32 {
        let level = (share.clamp(0.0, 1.0) * self.most as f32).round() as u32;
        level.clamp(self.least, self.most)
    }
}

/// Why a monitor has no level tonish can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// How it is reached is yet to be found.
    Finding,
    /// No bus answers for it, or it answers no DDC/CI.
    NoDdc,
    /// Its bus refuses tonish.
    NoAccess,
    /// There are no buses to try, as i2c-dev makes them.
    NoI2cDev,
    /// Its backlight is set through logind, which doesn't answer.
    NoLogind,
}

/// How a monitor with a level is reached: on the I²C bus of this number,
/// or through the backlight of this name.
#[derive(Clone, Debug, PartialEq)]
enum Reach {
    Ddc(u32),
    Backlight(String),
}

impl Monitor {
    fn finding(name: &str) -> Self {
        Monitor {
            name: name.to_owned(),
            model: String::new(),
            level: Err(Why::Finding),
        }
    }
}

/// The shell's monitors, in the order of their names.
static STATE: Mutex<Vec<Monitor>> = Mutex::new(Vec::new());
/// Told whenever a job has changed the state, for a message waiting for
/// the monitors to be found.
static ANSWERED: Condvar = Condvar::new();
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the widget is wanted, on a bar or by a card that shows its
/// panel, as the last follow said.
static HELD: AtomicBool = AtomicBool::new(false);
/// Where each monitor tonish set since the shell last asked was before the
/// first of those sets. The shell keeps no level of a monitor before its
/// first reading, so without this a set that comes with it, as a message
/// that starts the thread does, would look like a first reading.
static SET_FROM: Mutex<Vec<(String, f32)>> = Mutex::new(Vec::new());
static START: Once = Once::new();
static JOBS: Mutex<Jobs> = Mutex::new(Jobs {
    names: Vec::new(),
    find: false,
    read: false,
    set: Vec::new(),
});
static WAKE: Condvar = Condvar::new();

/// What the thread is asked to do: find the buses of the monitors
/// `names`, which reads every level too; set the levels in `set`; or read
/// every level again.
struct Jobs {
    names: Vec<String>,
    find: bool,
    read: bool,
    /// The latest level asked for each monitor and not yet set, which a
    /// drag replaces many times while one set runs: only the latest is
    /// set.
    set: Vec<(String, u32)>,
}

impl Jobs {
    /// Setting before reading, so that a read never brings back the level
    /// a set is about to change.
    fn take(&mut self) -> Option<Job> {
        if std::mem::take(&mut self.find) {
            return Some(Job::Find(self.names.clone()));
        }
        if !self.set.is_empty() {
            return Some(Job::Set(std::mem::take(&mut self.set)));
        }
        std::mem::take(&mut self.read).then_some(Job::Read)
    }

    fn ask_set(&mut self, name: &str, value: u32) {
        self.set.retain(|(n, _)| n != name);
        self.set.push((name.to_owned(), value));
    }
}

/// Has the thread follow the monitors `names`, and starts it if `held`, as
/// while a bar holds the widget or a card shows its panel. Without that,
/// it starts on the first message that needs it.
pub(crate) fn follow(held: bool, mut names: Vec<String>) {
    names.sort();
    let mut jobs = lock(&JOBS);
    if jobs.names != names {
        let mut state = lock(&STATE);
        // A monitor kept keeps its level until it is found again, so that
        // a monitor coming or going blinks nothing on the others' rows.
        *state = (names.iter())
            .map(|n| {
                let kept = state.iter().find(|m| m.name == *n);
                kept.cloned().unwrap_or_else(|| Monitor::finding(n))
            })
            .collect();
        drop(state);
        jobs.names = names;
        jobs.find = true;
        WAKE.notify_one();
    }
    drop(jobs);
    HELD.store(held, Ordering::Relaxed);
    if held {
        start();
    }
}

/// Starts the thread, for a message that needs the levels.
pub(crate) fn want() {
    start();
}

/// Reads every level again, as the panel opens, so that a change made with
/// a monitor's own buttons shows.
pub(crate) fn ask() {
    lock(&JOBS).read = true;
    WAKE.notify_one();
    start();
}

/// Sets monitor `name` to `share` of its most, or to its least where that
/// is higher: in the state at once, so that its slider and its figures
/// follow the pointer, and on the monitor once the thread gets to it,
/// which trails a drag by a step or so.
pub(crate) fn set(name: &str, share: f32) {
    let value = {
        let mut state = lock(&STATE);
        let Some(Ok(level)) = (state.iter_mut())
            .find(|m| m.name == name)
            .map(|m| m.level.as_mut())
        else {
            return;
        };
        let value = level.at(share);
        // A held slider asks at every frame, each of which this would
        // otherwise draw and set again.
        if value == level.current {
            return;
        }
        let mut from = lock(&SET_FROM);
        if !from.iter().any(|(n, _)| n == name) {
            from.push((name.to_owned(), level.share()));
        }
        drop(from);
        level.current = value;
        value
    };
    tell();
    lock(&JOBS).ask_set(name, value);
    WAKE.notify_one();
}

/// Turns monitor `name` `by` a share of its most from where it is, as a
/// wheel's notch or a key does, landing on whole steps so that it shows
/// round figures. False where the monitor has no level to turn.
pub(crate) fn step(name: &str, by: f32) -> bool {
    let level = (lock(&STATE).iter())
        .find(|m| m.name == name)
        .and_then(|m| m.level.ok());
    let Some(level) = level else {
        return false;
    };
    let to = ((level.share() + by) / by.abs()).round() * by.abs();
    set(name, to);
    true
}

/// The monitors as last read.
pub(crate) fn monitors() -> Vec<Monitor> {
    lock(&STATE).clone()
}

/// Where each monitor tonish set since this was last asked was before it
/// set it, as a share of its most.
pub(crate) fn set_from() -> Vec<(String, f32)> {
    std::mem::take(&mut lock(&SET_FROM))
}

/// Whether the levels changed since this was last asked, which the shell
/// asks after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Waits for every monitor to be found, for at most `timeout`, as a message
/// does that started the thread itself. Without the thread, as in tests,
/// nothing would answer.
pub(crate) fn wait_found(timeout: Duration) {
    if !START.is_completed() {
        return;
    }
    let until = Instant::now() + timeout;
    let mut state = lock(&STATE);
    while state.iter().any(|m| m.level == Err(Why::Finding)) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        state = wait(&ANSWERED, state, Some(left));
    }
}

/// What `tonish msg brightness` prints: each monitor's level, such as
/// `DP-1 80% DP-3 none`.
pub(crate) fn show(monitors: &[Monitor]) -> String {
    let each = monitors.iter().map(|m| {
        let level = m
            .level
            .map_or_else(|_| "none".into(), |l| percent(l.share()));
        format!("{} {level}", m.name)
    });
    each.collect::<Vec<_>>().join(" ")
}

/// Monitors `levels` as though the thread had found them, each at its
/// level of 100, or without DDC/CI, for the tests, whose thread reads
/// nothing.
#[cfg(test)]
pub(crate) fn stand_in(levels: &[(&str, Option<u32>)]) {
    let mut state = lock(&STATE);
    for &(name, current) in levels {
        let level = (current.map(|current| Level {
            current,
            most: 100,
            least: 0,
        }))
        .ok_or(Why::NoDdc);
        match state.iter_mut().find(|m| m.name == name) {
            Some(m) => m.level = level,
            None => state.push(Monitor {
                level,
                ..Monitor::finding(name)
            }),
        }
    }
    state.sort_by(|a, b| a.name.cmp(&b.name));
    drop(state);
    tell();
}

/// Whether a read of every level was asked for since this was last asked,
/// for the tests.
#[cfg(test)]
pub(crate) fn read_asked() -> bool {
    std::mem::take(&mut lock(&JOBS).read)
}

fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    ANSWERED.notify_all();
    engine::nudge();
}

// ── The thread ───────────────────────────────────────────────────────────────

enum Job {
    Find(Vec<String>),
    Set(Vec<(String, u32)>),
    Read,
}

/// Tests read nothing of the machine's buses. A check at run time rather
/// than another `start` for them, which would leave the rest unused in
/// their build.
fn start() {
    if cfg!(test) {
        return;
    }
    START.call_once(|| sync::spawn("brightness", "the monitors' brightness", work));
}

fn work() {
    let root = Path::new("/");
    let open = |n: u32| I2c::open(&root.join(format!("dev/i2c-{n}")));
    let mut reach = HashMap::new();
    let mut warned = Warned::default();
    loop {
        let job = {
            let mut jobs = lock(&JOBS);
            loop {
                match jobs.take() {
                    Some(job) => break job,
                    None => jobs = wait(&WAKE, jobs, None),
                }
            }
        };
        // A job's own connection to logind, which none keeps at rest.
        let logind = &mut SystemLogind::default();
        let found = match job {
            Job::Find(names) => {
                let (found, on) = find(root, &names, (open, logind), &mut warned);
                reach = on;
                let backlight = (reach.values())
                    .filter(|r| matches!(r, Reach::Backlight(_)))
                    .count();
                let ddc = reach.len() - backlight;
                info!(ddc, backlight, "found the monitors' brightness");
                found
            }
            Job::Set(sets) => {
                set_each(&sets, &reach, (open, logind));
                continue;
            }
            Job::Read => read(root, &reach, open),
        };
        answer(found);
    }
}

/// Puts the monitors a find or a read brought in the state, all but those
/// with a level asked for meanwhile, which the monitor is about to take.
fn answer(found: Vec<Monitor>) {
    let asked: Vec<_> = (lock(&JOBS).set.iter()).map(|(n, _)| n.clone()).collect();
    let mut state = lock(&STATE);
    for m in found.into_iter().filter(|m| !asked.contains(&m.name)) {
        if let Some(row) = state.iter_mut().find(|row| row.name == m.name) {
            *row = m;
        }
    }
    drop(state);
    tell();
}

/// What has been warned of once already, which a find that meets it
/// again leaves out of the log.
#[derive(Default)]
struct Warned {
    no_i2c_dev: bool,
    no_access: bool,
    no_logind: bool,
}

/// Each of the monitors `names` under `root`, with its level or why it has
/// none, and how each with a level is reached, with `open` opening a bus by
/// its number. The built-in screen goes by its backlight where there is
/// one, which only logind sets.
fn find<B: Bus>(
    root: &Path,
    names: &[String],
    (mut open, logind): (impl FnMut(u32) -> io::Result<B>, &mut impl Logind),
    warned: &mut Warned,
) -> (Vec<Monitor>, HashMap<String, Reach>) {
    // The first refusal's text, for the log.
    let mut denied = None;
    let mut open = |n| {
        let bus = open(n);
        if let Err(e) = &bus
            && e.kind() == io::ErrorKind::PermissionDenied
        {
            denied.get_or_insert_with(|| e.to_string());
        }
        bus
    };
    let lit = lit(root, names, logind, warned);
    // A built-in screen's bus is left alone where its backlight sets it.
    let connectors = find::connectors(root);
    let wanted: Vec<_> = (connectors.iter())
        .filter(|c| names.contains(&c.name) && lit.as_ref().is_none_or(|(n, _)| *n != c.name))
        .cloned()
        .collect();
    let on = find::buses(root, &wanted, &mut open);
    let mut reach = HashMap::new();
    let monitors = (names.iter())
        .map(|name| {
            let found = match (&lit, on.get(name)) {
                (Some((lit, b)), _) if lit == name => {
                    (b.clone()).map(|b| (b.level, Reach::Backlight(b.name)))
                }
                (_, Some(&Ok(n))) => level(n, &mut open).map(|l| (l, Reach::Ddc(n))),
                (_, Some(&Err(why))) => Err(why),
                (_, None) => Err(Why::NoDdc),
            };
            let level = found.map(|(level, how)| {
                reach.insert(name.clone(), how);
                level
            });
            if level == Err(Why::NoDdc) {
                debug!(monitor = %name, "no DDC/CI on the monitor");
            }
            let connector = connectors.iter().find(|c| c.name == *name);
            Monitor {
                name: name.clone(),
                model: (connector.and_then(|c| ddc::model(&c.edid))).unwrap_or_default(),
                level,
            }
        })
        .collect::<Vec<_>>();
    let lacking = |why| monitors.iter().any(|m| m.level == Err(why));
    if lacking(Why::NoI2cDev) && !std::mem::replace(&mut warned.no_i2c_dev, true) {
        warn!("cannot reach the monitors over I²C, i2c-dev isn't loaded");
    }
    if lacking(Why::NoAccess) && !std::mem::replace(&mut warned.no_access, true) {
        let e = denied.unwrap_or_default();
        warn!(
            "no access to the monitors' I²C buses, which ddcutil's udev rule or the i2c group gives: {e}"
        );
    }
    (monitors, reach)
}

/// The built-in screen among the monitors `names` and the backlight under
/// `root` that goes with it, or why tonish can't set that: only logind
/// does.
fn lit<'n>(
    root: &Path,
    names: &'n [String],
    logind: &mut impl Logind,
    warned: &mut Warned,
) -> Option<(&'n str, Result<Backlight, Why>)> {
    let name = backlight::built_in(names)?;
    let b = backlight::find(root)?;
    if let Err(e) = logind.reach() {
        if !std::mem::replace(&mut warned.no_logind, true) {
            warn!(backlight = %b.name, "cannot set the backlight through logind: {e}");
        }
        return Some((name, Err(Why::NoLogind)));
    }
    Some((name, Ok(b)))
}

/// The level of each monitor in `reach` again, under `root`.
fn read<B: Bus>(
    root: &Path,
    reach: &HashMap<String, Reach>,
    mut open: impl FnMut(u32) -> io::Result<B>,
) -> Vec<Monitor> {
    let state = monitors();
    (reach.iter())
        .filter_map(|(name, how)| {
            let row = state.iter().find(|m| m.name == *name)?;
            let level = match how {
                Reach::Ddc(n) => level(*n, &mut open),
                Reach::Backlight(b) => backlight::level(root, b).ok_or(Why::NoDdc),
            };
            Some(Monitor {
                level,
                ..row.clone()
            })
        })
        .collect()
}

/// Sets each of `sets`, the latest level asked for each monitor, on the
/// monitor's bus or its backlight. One that fails keeps the level asked
/// for in the state, which the next read corrects.
fn set_each<B: Bus>(
    sets: &[(String, u32)],
    reach: &HashMap<String, Reach>,
    (mut open, logind): (impl FnMut(u32) -> io::Result<B>, &mut impl Logind),
) {
    for (name, level) in sets {
        let t = Instant::now();
        match reach.get(name) {
            Some(Reach::Ddc(n)) => {
                match open(*n).and_then(|mut bus| ddc::set(&mut bus, BRIGHTNESS, *level)) {
                    Ok(()) => {}
                    Err(e) => {
                        warn!(monitor = %name, "cannot set the brightness: {e}");
                        continue;
                    }
                }
            }
            Some(Reach::Backlight(b)) => {
                if let Err(e) = logind.set(b, *level) {
                    warn!(backlight = %b, "cannot set the backlight through logind: {e}");
                    continue;
                }
            }
            None => continue,
        }
        let ms = t.elapsed().as_millis();
        debug!(monitor = %name, level, ms, "brightness set");
    }
}

/// The brightness of the monitor on bus `n`. A monitor that gives a most
/// of 0 has no level to set either.
fn level<B: Bus>(n: u32, open: &mut impl FnMut(u32) -> io::Result<B>) -> Result<Level, Why> {
    let mut bus = open(n).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => Why::NoAccess,
        _ => Why::NoDdc,
    })?;
    match ddc::get(&mut bus, BRIGHTNESS) {
        Ok(Some(level)) if level.most > 0 => Ok(level),
        Ok(_) => Err(Why::NoDdc),
        Err(e) => {
            debug!(bus = n, "no reply to the brightness: {e}");
            Err(Why::NoDdc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::made_up::{self, Buses, GPU, Machine, MadeUpLogind, Screen, percent};
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&n| n.to_owned()).collect()
    }

    /// Each of `found` by its name, its model and its level.
    fn levels(found: &[Monitor]) -> Vec<(&str, &str, Result<Level, Why>)> {
        (found.iter())
            .map(|m| (m.name.as_str(), m.model.as_str(), m.level))
            .collect()
    }

    fn on(level: Option<Level>, edid: [u8; 128]) -> Screen {
        Screen {
            edid: Some(edid),
            level,
            ..Screen::default()
        }
    }

    /// Beside one that answers: one whose bus answers no DDC/CI, one that
    /// says it has no brightness, and one with no connector at all, as
    /// sway's headless monitors have none.
    #[test]
    fn a_monitor_without_ddc_ci_says_so() {
        let machine = Machine::new("no-ddc");
        let edids = ["PG27UQR", "XG27UQR", "VG27AQ"].map(|m| made_up::edid(m, 1));
        for (name, edid) in ["DP-1", "DP-2", "DP-3"].iter().zip(&edids) {
            machine.connector(name, Some(edid), None);
        }
        for n in [7, 8, 10] {
            machine.bus(GPU, n);
        }
        let unsupported = Screen {
            unsupported: true,
            ..on(Some(percent(0)), edids[2])
        };
        let buses = Buses::with([
            (7, on(None, edids[0])),
            (8, on(Some(percent(80)), edids[1])),
            (10, unsupported),
        ]);
        let shell = names(&["DP-1", "DP-2", "DP-3", "HEADLESS-1"]);
        let logind = &mut MadeUpLogind::default();
        let found = find(
            machine.root(),
            &shell,
            (buses.open(), logind),
            &mut Warned::default(),
        );
        assert_eq!(
            levels(&found.0),
            [
                ("DP-1", "PG27UQR", Err(Why::NoDdc)),
                ("DP-2", "XG27UQR", Ok(percent(80))),
                ("DP-3", "VG27AQ", Err(Why::NoDdc)),
                ("HEADLESS-1", "", Err(Why::NoDdc)),
            ]
        );
        assert_eq!(found.1, HashMap::from([("DP-2".to_owned(), Reach::Ddc(8))]));
    }

    /// Whether the bus was found by its link or by its EDID, and without
    /// i2c-dev, whose buses there are then none to try.
    #[test]
    fn without_access_to_the_buses_every_monitor_says_why() {
        let machine = Machine::new("no-access");
        let edid = made_up::edid("PG27UQR", 1);
        machine.connector("DP-1", Some(&edid), None);
        machine.connector("DP-3", Some(&edid), Some(10));
        machine.bus(GPU, 7);
        machine.bus(GPU, 10);
        let shell = names(&["DP-1", "DP-3"]);
        let logind = &mut MadeUpLogind::default();
        let refusing = Buses::refusing();
        let (found, _) = find(
            machine.root(),
            &shell,
            (refusing.open(), logind),
            &mut Warned::default(),
        );
        assert!(
            found.iter().all(|m| m.level == Err(Why::NoAccess)),
            "{found:?}"
        );
        let bare = Machine::new("no-i2c-dev");
        bare.connector("DP-1", Some(&edid), None);
        bare.connector("DP-3", Some(&edid), Some(10));
        let buses = Buses::default();
        let (found, _) = find(
            bare.root(),
            &shell,
            (buses.open(), logind),
            &mut Warned::default(),
        );
        assert!(
            found.iter().all(|m| m.level == Err(Why::NoI2cDev)),
            "{found:?}"
        );
        assert!(buses.opened.borrow().is_empty());
    }

    /// However the shell lists them, and as the levels come in any order.
    #[test]
    fn the_levels_print_in_the_order_of_the_monitors_names() {
        follow(false, names(&["HDMI-A-1", "DP-3", "DP-1"]));
        let finding = show(&monitors());
        assert_eq!(finding, "DP-1 none DP-3 none HDMI-A-1 none");
        let monitor = |name, level| Monitor {
            level,
            ..Monitor::finding(name)
        };
        answer(vec![
            monitor("DP-3", Ok(percent(65))),
            monitor("HDMI-A-1", Err(Why::NoDdc)),
            monitor("DP-1", Ok(percent(80))),
        ]);
        assert_eq!(show(&monitors()), "DP-1 80% DP-3 65% HDMI-A-1 none");
    }

    /// A drag asks at every frame, much faster than a monitor takes a set:
    /// of what is asked while one set runs, only the latest for each
    /// monitor is set after it, once.
    #[test]
    fn a_set_asked_while_one_runs_sets_only_the_latest() {
        stand_in(&[("DP-1", Some(50)), ("DP-3", Some(50))]);
        for share in [0.6, 0.7, 0.8] {
            set("DP-1", share);
        }
        set("DP-3", 0.2);
        let Some(Job::Set(sets)) = lock(&JOBS).take() else {
            panic!("a set to do");
        };
        assert_eq!(sets, [("DP-1".to_owned(), 80), ("DP-3".to_owned(), 20)]);
        let edid = made_up::edid("PG27UQR", 1);
        let buses = Buses::with([7, 10].map(|n| (n, on(Some(percent(50)), edid))));
        let reach = HashMap::from([
            ("DP-1".to_owned(), Reach::Ddc(7)),
            ("DP-3".to_owned(), Reach::Ddc(10)),
        ]);
        set_each(&sets, &reach, (buses.open(), &mut MadeUpLogind::default()));
        assert_eq!((buses.sets(7), buses.sets(10)), (vec![80], vec![20]));
        assert!(lock(&JOBS).take().is_none(), "nothing more to do");
    }

    /// The nearest whole step to a step on, as the sound's wheel turns,
    /// so that a figure turned by the wheel or a key reads round; and never
    /// past either end, nor below a backlight's least.
    #[test]
    fn a_step_lands_on_whole_steps_within_the_monitor_s_range() {
        let after = |level: Level, by| {
            *lock(&STATE) = vec![Monitor {
                level: Ok(level),
                ..Monitor::finding("DP-1")
            }];
            assert!(step("DP-1", by));
            monitors()[0].level.unwrap().current
        };
        for (from, by, to) in [
            (83, 0.05, 90),
            (83, -0.05, 80),
            (85, 0.05, 90),
            (98, 0.05, 100),
            (100, 0.05, 100),
            (2, -0.05, 0),
            (50, 0.1, 60),
        ] {
            assert_eq!(after(percent(from), by), to, "{from} by {by}");
        }
        let backlight = |current| Level {
            current,
            most: 255,
            least: 3,
        };
        assert_eq!(after(backlight(128), 0.05), 140, "55 % of 255");
        assert_eq!(after(backlight(10), -0.05), 3, "its least");
        stand_in(&[("HEADLESS-1", None)]);
        assert!(!step("HEADLESS-1", 0.05), "no level to turn");
    }

    /// The slider stays where it was let go rather than jump back, and the
    /// next read puts it where the monitor is.
    #[test]
    fn a_failed_set_keeps_the_level_asked_for_until_the_next_read() {
        let machine = Machine::new("failed-set");
        stand_in(&[("DP-1", Some(50))]);
        set("DP-1", 0.8);
        let edid = made_up::edid("PG27UQR", 1);
        let broken = Screen {
            broken: true,
            ..on(Some(percent(50)), edid)
        };
        let buses = Buses::with([(7, broken)]);
        let reach = HashMap::from([("DP-1".to_owned(), Reach::Ddc(7))]);
        let Some(Job::Set(sets)) = lock(&JOBS).take() else {
            panic!("a set to do");
        };
        set_each(&sets, &reach, (buses.open(), &mut MadeUpLogind::default()));
        assert!(buses.sets(7).is_empty());
        assert_eq!(show(&monitors()), "DP-1 80%");
        let working = Buses::with([(7, on(Some(percent(50)), edid))]);
        answer(read(machine.root(), &reach, working.open()));
        assert_eq!(show(&monitors()), "DP-1 50%");
    }

    /// Its bus is left alone, since the backlight is what sets its
    /// brightness; and without logind, which alone sets a backlight for
    /// a user, it says so.
    #[test]
    fn the_built_in_screen_goes_by_its_backlight_through_logind() {
        let machine = Machine::new("laptop");
        let edid = made_up::edid("LQ156M1", 1);
        machine.connector("eDP-1", Some(&edid), Some(2));
        machine.bus(GPU, 2);
        machine.backlight("intel_backlight", "raw", 600, 1200);
        let shell = names(&["eDP-1"]);
        let buses = Buses::default();
        let logind = &mut MadeUpLogind::default();
        let (found, reach) = find(
            machine.root(),
            &shell,
            (buses.open(), logind),
            &mut Warned::default(),
        );
        let level = Level {
            current: 600,
            most: 1200,
            least: 12,
        };
        assert_eq!(levels(&found), [("eDP-1", "LQ156M1", Ok(level))]);
        let sets = [("eDP-1".to_owned(), 300)];
        set_each(&sets, &reach, (buses.open(), logind));
        assert_eq!(logind.sets, [("intel_backlight".to_owned(), 300)]);
        assert!(buses.opened.borrow().is_empty(), "its bus left alone");
        let gone = &mut MadeUpLogind {
            gone: true,
            ..MadeUpLogind::default()
        };
        let (found, _) = find(
            machine.root(),
            &shell,
            (buses.open(), gone),
            &mut Warned::default(),
        );
        assert_eq!(found[0].level, Err(Why::NoLogind));
    }
}
