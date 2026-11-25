//! The GPU's power limit, read and set with nvidia-smi: the limit, the least
//! and the most it may be, and its default, and how tonish may run
//! nvidia-smi as root, which setting it takes.
//!
//! Each runs on a thread of its own, as nvidia-smi takes a tenth of a second
//! and more, and sudo or pkexec as long as it takes to answer them. The
//! panel offers the limit only where all of it is known.
//!
//! Tests read made-up limits, which `pretend` gives, and run nothing but
//! the program it names: a test of the panel would otherwise read this
//! machine's GPU, and one of setting it set it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::children;
use crate::sync::{self, lock};

/// How long what was read serves before it is read again, while the panel
/// shows it: another program may set the limit too.
const FRESH: Duration = Duration::from_secs(10);
/// How long the outcome of setting it stays told.
const TOLD: Duration = Duration::from_secs(6);

/// The limit in watts, the least and the most it may be, and its default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Limits {
    pub limit: f32,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

impl Limits {
    /// The most tonish sets: a tenth over the default, short of what the
    /// driver lets a card draw, past which its cooling and its power
    /// connector are pushed beyond what it was sold with.
    pub fn cap(&self) -> f32 {
        (self.default * 1.1).min(self.max).max(self.min)
    }
}

/// How nvidia-smi runs as root. Tests run it as root alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, allow(dead_code))]
enum Via {
    /// Itself, tonish running as root.
    Root,
    /// sudo, without a password, as a rule in sudoers allows.
    Sudo,
    /// pkexec, which a polkit agent asks the password for.
    Pkexec,
}

/// What the panel shows of the limit.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum State {
    /// Not read yet.
    Reading,
    /// Not to be set, and why.
    Off(String),
    Ready {
        limits: Limits,
        /// The limit being set, while it is.
        setting: Option<f32>,
        /// How the last setting ended, for a while.
        told: Option<Result<f32, String>>,
    },
}

/// What is known of one GPU's limit, and where it is being set.
type Read = Result<(Limits, Via, PathBuf), String>;

#[derive(Default)]
struct Kept {
    read: Option<Read>,
    asked: Option<Instant>,
    setting: Option<f32>,
    told: Option<(Instant, Result<f32, String>)>,
}

/// By the GPU's number.
static KEPT: Mutex<BTreeMap<usize, Kept>> = Mutex::new(BTreeMap::new());

/// Which way a limit lies from its default, a watt or more away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shift {
    Under,
    Over,
}

/// Which way GPU number `device`'s limit lies from its default, as last
/// read, or `None` at its default. The bar asks at every draw, so it reads
/// again only once a minute, rather than as often as the panel does.
pub(super) fn shift(device: usize) -> Option<Shift> {
    let mut kept = lock(&KEPT);
    let k = kept.entry(device).or_default();
    let stale = Duration::from_secs(60);
    if k.setting.is_none() && k.asked.is_none_or(|t| t.elapsed() > stale) {
        k.asked = Some(Instant::now());
        sync::spawn("power", "the GPU's power limit", move || {
            let read = read(device);
            lock(&KEPT).entry(device).or_default().read = Some(read);
        });
    }
    match &k.read {
        Some(Ok((l, ..))) if l.limit <= l.default - 1.0 => Some(Shift::Under),
        Some(Ok((l, ..))) if l.limit >= l.default + 1.0 => Some(Shift::Over),
        _ => None,
    }
}

/// The limit of GPU number `device` as last read, reading it again where it
/// is older than [`FRESH`].
pub(super) fn state(device: usize) -> State {
    let mut kept = lock(&KEPT);
    let k = kept.entry(device).or_default();
    if k.setting.is_none() && k.asked.is_none_or(|t| t.elapsed() > FRESH) {
        k.asked = Some(Instant::now());
        sync::spawn("power", "the GPU's power limit", move || {
            let read = read(device);
            lock(&KEPT).entry(device).or_default().read = Some(read);
        });
    }
    let told = (k.told.as_ref())
        .filter(|(t, _)| t.elapsed() < TOLD)
        .map(|(_, r)| r.clone());
    match &k.read {
        None => State::Reading,
        Some(Err(why)) => State::Off(why.clone()),
        Some(Ok((limits, ..))) => State::Ready {
            limits: *limits,
            setting: k.setting,
            told,
        },
    }
}

/// Sets GPU number `device`'s limit to `watts`, once, on a thread of its
/// own, and reads it again after.
pub(super) fn set(device: usize, watts: f32) {
    let mut kept = lock(&KEPT);
    let Some(k) = kept.get_mut(&device).filter(|k| k.setting.is_none()) else {
        return;
    };
    let Some(Ok((limits, via, smi))) = k.read.clone() else {
        return;
    };
    let watts = watts.clamp(limits.min, limits.cap());
    k.setting = Some(watts);
    sync::spawn("power", "setting the GPU's power limit", move || {
        let done = run(via, &smi, device, watts);
        match &done {
            Ok(()) => info!(device, watts, "power limit set"),
            Err(e) => warn!(device, watts, "the power limit is as it was: {e}"),
        }
        let read = read(device);
        let mut kept = lock(&KEPT);
        let k = kept.entry(device).or_default();
        k.setting = None;
        k.read = Some(read);
        k.asked = Some(Instant::now());
        k.told = Some((Instant::now(), done.map(|()| watts)));
    });
}

fn run(via: Via, smi: &Path, device: usize, watts: f32) -> Result<(), String> {
    let args = [
        "-i".to_owned(),
        device.to_string(),
        "-pl".to_owned(),
        format!("{watts:.0}"),
    ];
    let mut command = match via {
        Via::Root => Command::new(smi),
        #[cfg(test)]
        Via::Sudo | Via::Pkexec => return Err("not run in tests".into()),
        #[cfg(not(test))]
        Via::Sudo => {
            let mut c = Command::new("sudo");
            c.arg("-n").arg(smi);
            c
        }
        #[cfg(not(test))]
        Via::Pkexec => {
            let mut c = Command::new("pkexec");
            c.arg(smi);
            c
        }
    };
    let out = children::output(command.args(args)).map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    // What sudo, pkexec or nvidia-smi said of it, which nvidia-smi says on
    // its output rather than its errors.
    let said = [&out.stderr, &out.stdout]
        .into_iter()
        .flat_map(|o| {
            String::from_utf8_lossy(o)
                .lines()
                .map(|l| l.trim().to_owned())
                .collect::<Vec<_>>()
        })
        .find(|l| !l.is_empty());
    Err(said.unwrap_or_else(|| out.status.to_string()))
}

/// The limits of GPU number `device`, how nvidia-smi may run as root, and
/// where it is, or why it may not be set here.
#[cfg(not(test))]
fn read(device: usize) -> Read {
    let smi = on_path("nvidia-smi").ok_or("nvidia-smi is not installed")?;
    let out = children::output(Command::new(&smi).args([
        "-i",
        &device.to_string(),
        "--query-gpu=power.limit,power.min_limit,power.max_limit,power.default_limit",
        "--format=csv,noheader,nounits",
    ]))
    .map_err(|e| format!("nvidia-smi does not run: {e}"))?;
    let limits = (out.status.success())
        .then(|| limits(&String::from_utf8_lossy(&out.stdout)))
        .flatten()
        .ok_or("nvidia-smi gives no power limits for this GPU")?;
    let via = via(&smi).ok_or("setting it takes sudo without a password, or a polkit agent")?;
    Ok((limits, via, smi))
}

/// The four limits in nvidia-smi's line, all of them, or none where one is
/// missing, as "[N/A]" is.
fn limits(line: &str) -> Option<Limits> {
    let v: Vec<f32> = (line.trim().split(','))
        .map(|f| f.trim().parse().ok())
        .collect::<Option<_>>()?;
    let &[limit, min, max, default] = v.as_slice() else {
        return None;
    };
    (min < max).then_some(Limits {
        limit,
        min,
        max,
        default,
    })
}

/// How nvidia-smi at `smi` may run as root: itself where tonish runs as
/// root, with sudo where a rule lets it without a password, which `sudo -n
/// -l` tells without running it, or with pkexec where an agent runs to ask
/// for the password.
#[cfg(not(test))]
fn via(smi: &Path) -> Option<Via> {
    if root() {
        return Some(Via::Root);
    }
    let sudo = children::output(Command::new("sudo").args(["-n", "-l"]).arg(smi))
        .is_ok_and(|o| o.status.success());
    if sudo {
        return Some(Via::Sudo);
    }
    (on_path("pkexec").is_some() && polkit_agent()).then_some(Via::Pkexec)
}

/// Whether tonish runs as root, by its effective user, the second of the
/// four its status lists.
#[cfg(not(test))]
fn root() -> bool {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    (status.lines())
        .find_map(|l| l.strip_prefix("Uid:"))
        .and_then(|ids| ids.split_whitespace().nth(1))
        == Some("0")
}

/// Whether a polkit agent runs, by the names the common ones have, as the
/// kernel cuts them short.
#[cfg(not(test))]
fn polkit_agent() -> bool {
    let agents = [
        "polkit-gnome-au",
        "hyprpolkitagent",
        "polkit-kde-auth",
        "lxpolkit",
        "polkit-mate-aut",
        "xfce-polkit",
        "lxqt-policykit-",
        "soteria",
    ];
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return false;
    };
    (procs.flatten()).any(|p| {
        std::fs::read_to_string(p.path().join("comm")).is_ok_and(|c| agents.contains(&c.trim()))
    })
}

#[cfg(not(test))]
fn on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

/// The limits a test gives GPU number `device`, which nvidia-smi at `smi`
/// sets, as run by tonish as root.
#[cfg(test)]
static PRETEND: Mutex<BTreeMap<usize, Read>> = Mutex::new(BTreeMap::new());

#[cfg(test)]
pub(super) fn pretend(device: usize, limits: Limits, smi: &Path) {
    lock(&PRETEND).insert(device, Ok((limits, Via::Root, smi.to_owned())));
}

#[cfg(test)]
fn read(device: usize) -> Read {
    (lock(&PRETEND).get(&device).cloned()).unwrap_or_else(|| Err("not read in tests".into()))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::testing::{Folder, until};

    #[test]
    fn nvidia_smi_s_line_gives_all_four_limits_or_none() {
        let limits = Limits {
            limit: 500.0,
            min: 150.0,
            max: 600.0,
            default: 500.0,
        };
        assert_eq!(
            super::limits("500.00, 150.00, 600.00, 500.00\n"),
            Some(limits)
        );
        assert_eq!(super::limits("[N/A], 150.00, 600.00, 500.00"), None);
        assert_eq!(super::limits("500.00, 150.00, 600.00"), None);
        assert_eq!(super::limits("500.00, 600.00, 150.00, 500.00"), None);
    }

    #[test]
    fn tonish_sets_a_tenth_over_the_default_at_most() {
        let at = |default, max| Limits {
            limit: default,
            min: 150.0,
            max,
            default,
        };
        assert_eq!(at(500.0, 600.0).cap(), 550.0);
        assert_eq!(at(500.0, 520.0).cap(), 520.0, "never past the most");
    }

    /// Waits for GPU number `device`'s state to be ready, without one set.
    pub(in crate::widgets::stats) fn ready(device: usize) -> State {
        for _ in 0..200 {
            let s = state(device);
            if matches!(s, State::Ready { setting: None, .. }) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{:?}", state(device));
    }

    /// A stand-in for nvidia-smi in `folder`, which writes what it is
    /// given to `args`.
    pub(in crate::widgets::stats) fn smi(folder: &Folder) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let smi = folder.path().join("nvidia-smi");
        let args = folder.path().join("args");
        std::fs::write(
            &smi,
            format!("#!/bin/sh\necho \"$@\" >> {}\n", args.display()),
        )
        .unwrap();
        std::fs::set_permissions(&smi, std::fs::Permissions::from_mode(0o755)).unwrap();
        smi
    }

    #[test]
    fn setting_runs_nvidia_smi_once_within_the_cap_and_tells_how_it_ended() {
        let folder = Folder::new("power-set");
        let smi = smi(&folder);
        let limits = Limits {
            limit: 500.0,
            min: 150.0,
            max: 600.0,
            default: 500.0,
        };
        pretend(91, limits, &smi);
        ready(91);
        set(91, 700.0);
        let State::Ready { told, .. } = ready(91) else {
            unreachable!();
        };
        assert_eq!(told, Some(Ok(550.0)), "held to the cap");
        let args = std::fs::read_to_string(folder.path().join("args")).unwrap();
        assert_eq!(args, "-i 91 -pl 550\n", "once");
    }

    /// Which way the bar sees GPU number `device`'s limit lie, once read, at
    /// `limit` watts of a default of 500.
    fn shifted(device: usize, limit: f32) -> Option<Shift> {
        let limits = Limits {
            limit,
            min: 150.0,
            max: 600.0,
            default: 500.0,
        };
        pretend(device, limits, Path::new("nvidia-smi"));
        shift(device);
        let read = || lock(&KEPT).get(&device).is_some_and(|k| k.read.is_some());
        assert!(until(read), "{device} read");
        shift(device)
    }

    #[test]
    fn a_limit_under_its_default_shifts_under_and_over_it_over() {
        assert_eq!(shifted(94, 499.0), Some(Shift::Under));
        assert_eq!(shifted(95, 350.0), Some(Shift::Under));
        assert_eq!(shifted(96, 501.0), Some(Shift::Over));
        assert_eq!(shifted(97, 550.0), Some(Shift::Over));
    }

    #[test]
    fn within_a_watt_of_the_default_there_is_no_shift() {
        for (device, limit) in [(98, 500.0), (99, 499.5), (100, 500.5)] {
            assert_eq!(shifted(device, limit), None, "{limit}");
        }
    }

    #[test]
    fn without_limits_it_is_off_and_tells_why() {
        for _ in 0..200 {
            if let State::Off(why) = state(93) {
                assert_eq!(why, "not read in tests");
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{:?}", state(93));
    }
}
