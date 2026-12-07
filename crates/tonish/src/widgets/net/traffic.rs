//! The figures the widget shows, gathered off the drawing thread: one
//! thread reads the interfaces' counters, another runs `ping`, from when a
//! bar first holds the widget, and every bar's widget shows what they
//! gather. What they follow, the shell sets as the bars are made, so that
//! a change takes at once without starting them again; with no bar holding
//! the widget, they rest, and nothing is pinged.
//!
//! The counters are the cards', summed over the interfaces with a device
//! behind them, as pleama's `bin/netdev` sums them: that leaves out
//! loopback, Docker's veths and bridges, and VPN tunnels, whose bytes cross
//! a card again. The settings can count others instead, which the panel's
//! list of adapters picks.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use tracing::{debug, warn};

use crate::children;
use crate::sync::{self, lock};

use super::adapters::{self, Details, Interface, Kind};
use crate::config;
use crate::widgets::graph::{self, End};

/// The seconds kept, as many as the panel's graph zooms out to: an hour,
/// as the system's keep, so that the graphs zoom out alike.
pub(super) const KEPT: usize = 3600;
/// The pings kept for the share of them lost.
const PINGS: usize = 60;
/// How long the details of the interfaces stay fresh while their list is
/// open: `ip` is a process to start.
const DETAILS: Duration = Duration::from_secs(2);
/// How long `ping` waits for an answer, and how long the thread waits
/// before it starts one again after it ended by itself, as it does without
/// a network.
const WAIT: &str = "2";
const AGAIN: Duration = Duration::from_secs(10);

/// What the threads follow: the milliseconds between two readings, and
/// the interfaces to count, none for every card.
static SAMPLE_MS: AtomicU64 = AtomicU64::new(500);
static ADAPTERS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Whether to count, and the host to ping and every how many seconds, or
/// none, which the threads wait on while there is nothing to do.
static FOLLOWED: Mutex<Followed> = Mutex::new(Followed {
    counting: false,
    ping: None,
});
static WAKE: Condvar = Condvar::new();
/// Whether it was said that `ping` doesn't run, which is said once rather
/// than at every try.
static NO_PING: AtomicBool = AtomicBool::new(false);

struct Followed {
    counting: bool,
    ping: Option<(String, f32)>,
}

/// Has the threads follow `net`, starting them the first time, or rest,
/// for none.
pub(super) fn follow(net: Option<&config::Net>) {
    let Some(net) = net else {
        let mut f = lock(&FOLLOWED);
        f.counting = false;
        f.ping = None;
        return;
    };
    *lock(&ADAPTERS) = net.adapters.clone();
    SAMPLE_MS.store((net.sample * 1000.0).round() as u64, Ordering::Relaxed);
    {
        let mut f = lock(&FOLLOWED);
        f.counting = true;
        f.ping = net.ping.then(|| (net.ping_host.clone(), net.ping_every));
    }
    WAKE.notify_all();
    state();
}

fn wanted() -> Option<(String, f32)> {
    lock(&FOLLOWED).ping.clone()
}

/// What the counters and `ping` came to so far.
#[derive(Debug, Default)]
struct Traffic {
    /// The last reading, and the one that opened the second now running.
    last: Option<(Instant, u64, u64)>,
    second: Option<(Instant, u64, u64)>,
    /// Bytes a second up and down since the reading before.
    up: f32,
    down: f32,
    /// Bytes a second over each second, down and up, oldest first.
    seconds: VecDeque<(f32, f32)>,
    /// The seconds counted into `seconds` since the thread started, those
    /// it let go of too.
    taken: u64,
    /// Bytes since boot, down and up.
    totals: (u64, u64),
    /// Every interface, and while the list of them is open, the details
    /// of each, and when they were read.
    every: Vec<Interface>,
    details: HashMap<String, Details>,
    details_at: Option<Instant>,
    /// The last answer's time, `None` for one that didn't come, and of the
    /// pings kept, which were answered.
    ping: Option<Option<f32>>,
    answers: VecDeque<bool>,
    /// When the last ping was answered or given up on, which a signal's
    /// bars sweep or blink from.
    answered_at: Option<Instant>,
}

/// What the widget draws: the figures at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reading {
    /// The seconds asked for and the one sliding out, oldest first, down
    /// and up, `None` for those before the first reading.
    pub(crate) seconds: Vec<Option<(f32, f32)>>,
    /// How far into the second now running, from 0 to 1, which the
    /// columns scroll by.
    pub(crate) shift: f32,
    /// The seconds counted since the thread started, the newest the last
    /// of `seconds` but in a window of the past, which a graph puts each
    /// second in its column by.
    pub(crate) taken: u64,
    pub(crate) up: f32,
    pub(crate) down: f32,
    pub(crate) totals: (u64, u64),
    pub(crate) ping: Option<Option<f32>>,
    /// How many seconds before the reading the last ping was answered or
    /// given up on.
    pub(crate) answered: Option<f32>,
    /// Of the pings kept, how many were sent and how many went unanswered.
    pub(crate) asked: usize,
    pub(crate) lost: usize,
    pub(crate) every: Vec<Interface>,
    pub(crate) details: HashMap<String, Details>,
}

impl Reading {
    /// Made-up figures for the tests, `t` seconds in: traffic that swells
    /// and ebbs, scrolling a second a second, with the last `n` seconds,
    /// and with `ping`, a ping that comes round from quick through slow to
    /// lost.
    #[cfg(test)]
    pub(crate) fn example(n: usize, t: f32, ping: bool) -> Reading {
        let now = t.floor() as i64;
        // Download in bursts, upload a steadier trickle, never quite still.
        let at = |i: i64| {
            let f = i as f32;
            let down = 2.0e6 * (0.5 + 0.5 * (f * 0.7).sin()).powi(3) + 300.0;
            let up = 9.0e4 * (0.5 + 0.5 * (f * 1.3).cos()).powi(2) + 600.0;
            (down, up)
        };
        let seconds = (0..=n as i64)
            .map(|k| Some(at(now - n as i64 + k)))
            .collect();
        let (down, up) = at(now);
        let pings = [Some(9.0), Some(28.0), Some(64.0), Some(140.0), None];
        let ping = ping.then(|| {
            let k = (t / 1.2).floor() as usize % pings.len();
            pings[k].map(|ms| ms * (1.0 + 0.1 * (t * 6.0).sin()))
        });
        Reading {
            seconds,
            shift: t.fract(),
            taken: now.max(0) as u64 + 1,
            up: up * (1.0 + 0.2 * (t * 5.0).sin()),
            down: down * (1.0 + 0.2 * (t * 4.0).cos()),
            totals: (14_600_000_000, 1_200_000_000),
            ping,
            asked: 40,
            lost: 1,
            every: vec![Interface {
                name: "eno1".into(),
                kind: Kind::Wired,
                up: true,
                rx: 14_600_000_000,
                tx: 1_200_000_000,
            }],
            ..Reading::default()
        }
    }

    /// The interfaces counted that are up, by name.
    pub(super) fn counted_up(&self, adapters: &[String]) -> Vec<&Interface> {
        (self.every.iter())
            .filter(|i| i.up && adapters::counted(adapters, i))
            .collect()
    }
}

impl Traffic {
    fn feed(&mut self, now: Instant, rx: u64, tx: u64) {
        if let Some((at, last_rx, last_tx)) = self.last {
            let s = now.duration_since(at).as_secs_f32();
            if s > 0.0 {
                // A card that comes back can make a counter start over.
                self.down = rx.saturating_sub(last_rx) as f32 / s;
                self.up = tx.saturating_sub(last_tx) as f32 / s;
            }
        }
        self.last = Some((now, rx, tx));
        self.totals = (rx, tx);
        match self.second {
            None => self.second = Some((now, rx, tx)),
            Some((at, srx, stx)) if now.duration_since(at) >= Duration::from_secs(1) => {
                let s = now.duration_since(at).as_secs_f32();
                let down = rx.saturating_sub(srx) as f32 / s;
                let up = tx.saturating_sub(stx) as f32 / s;
                if self.seconds.len() == KEPT {
                    self.seconds.pop_front();
                }
                self.seconds.push_back((down, up));
                self.taken += 1;
                self.second = Some((now, rx, tx));
            }
            Some(_) => {}
        }
    }

    /// Other interfaces count other bytes: a rate from the sums before
    /// would be a leap.
    fn recount(&mut self) {
        self.last = None;
        self.second = None;
    }

    fn answered(&mut self, ms: Option<f32>) {
        self.ping = Some(ms);
        self.answered_at = Some(Instant::now());
        if self.answers.len() == PINGS {
            self.answers.pop_front();
        }
        self.answers.push_back(ms.is_some());
    }

    /// With the `n` seconds that end at `end` and the one before.
    fn reading(&self, n: usize, end: End, now: Instant) -> Reading {
        let seconds = graph::window(&self.seconds, self.taken, n + 1, end.of(self.taken));
        let shift = self.second.map_or(1.0, |(at, ..)| {
            now.duration_since(at).as_secs_f32().clamp(0.0, 1.0)
        });
        Reading {
            seconds,
            shift,
            taken: self.taken,
            up: self.up,
            down: self.down,
            totals: self.totals,
            ping: self.ping,
            answered: (self.answered_at).map(|at| now.saturating_duration_since(at).as_secs_f32()),
            asked: self.answers.len(),
            lost: self.answers.iter().filter(|a| !**a).count(),
            every: self.every.clone(),
            details: if adapters::is_open() {
                self.details.clone()
            } else {
                HashMap::new()
            },
        }
    }
}

/// The figures now, with the last `n` seconds.
pub(super) fn reading(n: usize) -> Reading {
    reading_to(n, End::Behind(0))
}

/// The figures now, with the `n` seconds that end at `end`.
pub(super) fn reading_to(n: usize, end: End) -> Reading {
    lock(state()).reading(n, end, Instant::now())
}

/// The last ping, while the traffic pings, or `None` while it doesn't,
/// without starting the threads for a widget nothing wants.
pub(super) fn last_ping() -> Option<Option<Option<f32>>> {
    lock(&FOLLOWED).ping.as_ref()?;
    Some(lock(state()).ping)
}

/// When the last ping was answered or given up on, if one was.
pub(super) fn answered_at() -> Option<Instant> {
    lock(state()).answered_at
}

/// Has a ping answered in `ms`, or given up on for `None`, now.
#[cfg(test)]
pub(super) fn pinged(ms: Option<f32>) {
    lock(state()).answered(ms);
}

/// Every interface there is, as last read.
pub(super) fn interfaces() -> Vec<Interface> {
    lock(state()).every.clone()
}

fn state() -> &'static Mutex<Traffic> {
    static TRAFFIC: OnceLock<Mutex<Traffic>> = OnceLock::new();
    let mut started = false;
    let state = TRAFFIC.get_or_init(|| {
        started = true;
        Mutex::new(Traffic::default())
    });
    if started {
        sync::spawn("net counters", "the traffic's rates", move || count(state));
        sync::spawn("net ping", "the traffic's ping", move || pinging(state));
    }
    state
}

fn count(state: &Mutex<Traffic>) {
    let mut counting = Vec::new();
    loop {
        {
            let mut f = lock(&FOLLOWED);
            while !f.counting {
                f = sync::wait(&WAKE, f, None);
            }
        }
        let adapters = lock(&ADAPTERS).clone();
        if let Ok(dev) = std::fs::read_to_string("/proc/net/dev") {
            let (rx, tx, every) = sum(&dev, &adapters, look);
            let mut t = lock(state);
            if adapters != counting {
                t.recount();
                counting = adapters;
            }
            t.feed(Instant::now(), rx, tx);
            t.every = every;
            let stale = (t.details_at).is_none_or(|at| at.elapsed() >= DETAILS);
            if adapters::is_open() && stale {
                // `ip` runs outside the lock, which every draw takes.
                drop(t);
                let details = adapters::details();
                let mut t = lock(state);
                t.details = details;
                t.details_at = Some(Instant::now());
            }
        }
        thread::sleep(Duration::from_millis(SAMPLE_MS.load(Ordering::Relaxed)));
    }
}

/// What sysfs says of interface `name`: its kind, and whether it is up.
pub(super) fn look(name: &str) -> (Kind, bool) {
    let state = std::fs::read_to_string(format!("/sys/class/net/{name}/operstate"));
    // Loopback says "unknown", as do tunnels while they carry traffic.
    let up = state.is_ok_and(|s| matches!(s.trim(), "up" | "unknown"));
    (Kind::of(name), up)
}

/// The counters in `dev`, as `/proc/net/dev` lists them, of the interfaces
/// `adapters` count, summed: bytes received and sent since boot; and every
/// interface, which `look` tells the kind of and whether it is up.
pub(super) fn sum(
    dev: &str,
    adapters: &[String],
    look: impl Fn(&str) -> (Kind, bool),
) -> (u64, u64, Vec<Interface>) {
    let (mut rx, mut tx, mut every) = (0, 0, Vec::new());
    // Two lines of headings, then one an interface.
    for line in dev.lines().skip(2) {
        let Some((name, fields)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let f: Vec<u64> = (fields.split_whitespace())
            .filter_map(|v| v.parse().ok())
            .collect();
        let (kind, up) = look(name);
        // Received bytes are the first field, and sent ones the ninth.
        let interface = Interface {
            name: name.to_owned(),
            kind,
            up,
            rx: f.first().copied().unwrap_or(0),
            tx: f.get(8).copied().unwrap_or(0),
        };
        if adapters::counted(adapters, &interface) {
            rx += interface.rx;
            tx += interface.tx;
        }
        every.push(interface);
    }
    (rx, tx, every)
}

fn pinging(state: &Mutex<Traffic>) {
    loop {
        match wanted() {
            Some(want) => {
                if ping(state, &want) {
                    thread::sleep(AGAIN);
                }
            }
            None => {
                lock(state).ping = None;
                let mut f = lock(&FOLLOWED);
                while f.ping.is_none() {
                    f = sync::wait(&WAKE, f, None);
                }
            }
        }
    }
}

/// Runs `ping` for `want`, a host and every how many seconds, each answer,
/// or a request it gives up on, into `state`, until the settings want
/// another, which returns false, or it ends by itself, which returns true.
fn ping(state: &Mutex<Traffic>, want: &(String, f32)) -> bool {
    let (host, every) = want;
    // `-O` reports a request that goes unanswered, which a lost ping is.
    let child = children::spawn(
        Command::new("ping")
            .args(["-n", "-O", "-i", &every.to_string(), "-W", WAIT, host])
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    );
    let child = match child {
        Ok(child) => child,
        Err(e) => {
            if !NO_PING.swap(true, Ordering::Relaxed) {
                warn!("the traffic shows no ping without ping: {e}");
            }
            return true;
        }
    };
    debug!(host = %host, every, "pinging");
    let Some(out) = child.stdout() else {
        return true;
    };
    let mut heard = false;
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        if let Some(ms) = answer(&line) {
            heard = true;
            lock(state).answered(ms);
        }
        // A line comes at least as often as it pings, so that a change in
        // the settings is seen that soon.
        if wanted().as_ref() != Some(want) {
            drop(child);
            let mut t = lock(state);
            t.ping = None;
            t.answers.clear();
            return false;
        }
    }
    // A ping that ends before it said anything takes none of its options,
    // as busybox's lacks -O, or none of the host.
    if !heard && !NO_PING.swap(true, Ordering::Relaxed) {
        warn!(host = %host, "the traffic shows no ping: ping ended without an answer");
    }
    true
}

/// What a line of `ping`'s says: an answer in milliseconds, a request
/// unanswered, or nothing of either.
fn answer(line: &str) -> Option<Option<f32>> {
    if let Some(at) = line.find("time=") {
        let ms = line[at + 5..].split_whitespace().next().unwrap_or("");
        ms.parse::<f32>().ok().map(Some)
    } else if line.contains("no answer yet") {
        Some(None)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: &str = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo:  500       5    0    0    0     0          0         0      500       5    0    0    0     0       0          0
  eno2: 1000      10    0    0    0     0          0         0      200       2    0    0    0     0       0          0
 wlan0: 3000      30    0    0    0     0          0         0      400       4    0    0    0     0       0          0
vethab12: 70     1    0    0    0     0          0         0       80       1    0    0    0     0       0          0
";

    fn look(name: &str) -> (Kind, bool) {
        let kind = match name {
            "lo" => Kind::Loopback,
            "eno2" => Kind::Wired,
            "wlan0" => Kind::Wireless,
            _ => Kind::Container,
        };
        (kind, name != "wlan0")
    }

    #[test]
    fn every_card_is_counted_unless_the_settings_name_the_adapters() {
        let (rx, tx, every) = sum(DEV, &[], look);
        assert_eq!((rx, tx), (4000, 600), "eno2 and wlan0, up or not");
        assert_eq!(every.len(), 4);
        let named = ["eno2".to_owned(), "containers".to_owned()];
        assert_eq!(sum(DEV, &named, look).0, 1070);
    }

    #[test]
    fn a_rate_is_bytes_over_the_seconds_since_the_reading_before() {
        let mut t = Traffic::default();
        let start = Instant::now();
        t.feed(start, 1000, 100);
        t.feed(start + Duration::from_millis(500), 2000, 300);
        assert_eq!((t.down, t.up), (2000.0, 400.0));
        assert!(t.seconds.is_empty(), "no whole second yet");
        t.feed(start + Duration::from_secs(1), 3000, 400);
        assert_eq!(t.seconds, [(2000.0, 300.0)]);
        // A counter that starts over gives no rate below none.
        t.feed(start + Duration::from_millis(1500), 10, 10);
        assert_eq!((t.down, t.up), (0.0, 0.0));
    }

    #[test]
    fn a_reading_pads_the_seconds_before_the_first_and_scrolls_by_the_second_now_running() {
        let mut t = Traffic::default();
        let start = Instant::now();
        for k in 0..4u64 {
            t.feed(start + Duration::from_secs(k), 1000 * k, 0);
        }
        let r = t.reading(5, End::Behind(0), start + Duration::from_millis(3250));
        assert_eq!(r.seconds.len(), 6);
        assert_eq!(&r.seconds[..3], &[None, None, None]);
        assert_eq!(r.seconds[5], Some((1000.0, 0.0)));
        assert_eq!(r.shift, 0.25);
        let r = t.reading(1, End::Behind(0), start + Duration::from_secs(9));
        assert_eq!((r.seconds.len(), r.shift), (2, 1.0));
    }

    /// Those let go of too, so that a graph's columns keep their seconds,
    /// and only whole seconds.
    #[test]
    fn each_second_counts_toward_taken() {
        let mut t = Traffic::default();
        let start = Instant::now();
        let at = |k: u64| start + Duration::from_secs(k);
        for k in 0..=KEPT as u64 + 5 {
            t.feed(at(k), 1000 * k, 0);
        }
        t.feed(at(KEPT as u64 + 5) + Duration::from_millis(500), 0, 0);
        assert_eq!(t.seconds.len(), KEPT);
        assert_eq!(t.taken, KEPT as u64 + 5);
        assert_eq!(
            t.reading(60, End::Behind(0), at(KEPT as u64 + 6)).taken,
            t.taken
        );
    }

    /// So that its graph zooms out as far as the system's does at a
    /// reading a second: the hour before the newest second, and nothing
    /// before it.
    #[test]
    fn the_traffic_keeps_an_hour_of_seconds() {
        let mut t = Traffic::default();
        let start = Instant::now();
        let hour = 3600;
        for k in 0..=hour + 10 {
            t.feed(start + Duration::from_secs(k), 1000 * k, 0);
        }
        let r = t.reading(
            hour as usize,
            End::Behind(0),
            start + Duration::from_secs(hour + 10),
        );
        assert_eq!(r.seconds.len(), hour as usize + 1);
        assert_eq!(r.seconds[0], None);
        assert!(r.seconds[1..].iter().all(Option::is_some));
    }

    #[test]
    fn an_answer_or_a_loss_marks_its_time() {
        for ms in [Some(12.0), None] {
            let mut t = Traffic::default();
            assert_eq!(
                t.reading(1, End::Behind(0), Instant::now()).answered,
                None,
                "before any"
            );
            t.answered(ms);
            let at = t.answered_at.expect("marked");
            let r = t.reading(1, End::Behind(0), at + Duration::from_millis(250));
            assert_eq!((r.ping, r.answered), (Some(ms), Some(0.25)), "{ms:?}");
        }
    }

    #[test]
    fn a_reading_counts_the_pings_lost_of_those_kept() {
        let mut t = Traffic::default();
        for k in 0..PINGS + 10 {
            t.answered((k % 4 != 0).then_some(12.0));
        }
        let r = t.reading(1, End::Behind(0), Instant::now());
        assert_eq!((r.asked, r.lost), (PINGS, PINGS / 4));
        assert_eq!(r.ping, Some(Some(12.0)));
    }

    /// How often this process's thread `name` has slept and woken, by its
    /// voluntary context switches, or `None` while there is no such thread.
    fn wakes(name: &str) -> Option<u64> {
        for task in std::fs::read_dir("/proc/self/task").ok()? {
            let dir = task.ok()?.path();
            let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
            if comm.trim_end() == name {
                let status = std::fs::read_to_string(dir.join("status")).ok()?;
                return (status.lines())
                    .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"))
                    .and_then(|v| v.trim().parse().ok());
            }
        }
        None
    }

    #[test]
    fn the_traffic_s_threads_wait_without_waking() {
        follow(None);
        state();
        let threads = ["net counters", "net ping"];
        let all = || threads.map(wakes);
        assert!(crate::testing::until(|| all().iter().all(Option::is_some)));
        // Into their waits.
        thread::sleep(Duration::from_millis(100));
        let before = all();
        thread::sleep(Duration::from_millis(1200));
        assert_eq!(all(), before, "{threads:?}");
        let mut net = crate::config::Config::default().net;
        net.ping = false;
        follow(Some(&net));
        assert!(crate::testing::until(|| wakes(threads[0]) > before[0]));
    }

    #[test]
    fn ping_s_lines_say_an_answer_a_loss_or_nothing() {
        let line = "64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=13.4 ms";
        assert_eq!(answer(line), Some(Some(13.4)));
        assert_eq!(answer("no answer yet for icmp_seq=2"), Some(None));
        assert_eq!(answer("PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data."), None);
    }
}
