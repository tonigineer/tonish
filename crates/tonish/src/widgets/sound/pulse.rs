//! The sound server as pactl tells it: the outputs and inputs, their
//! volumes, and which of each the system uses. pactl speaks to PipeWire
//! through pipewire-pulse as it does to PulseAudio, and `pactl subscribe`
//! says when anything changes, so a thread follows it and reads everything
//! again after each burst of changes, rather than tonish asking on a timer.
//!
//! What tonish sets, it shows at once, before the server answers, so that
//! a slider follows the hand; the server's own word follows.

use std::collections::BTreeMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;
use tracing::{debug, info, warn};

use crate::children::{self, Follower, Kept};
use crate::sync::{self, lock};

/// What a device is, for its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Speaker,
    Headphones,
    /// A monitor's speakers, through HDMI or DisplayPort.
    Display,
    Mic,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    /// The server's name for it, which pactl takes, and its number.
    pub name: String,
    pub index: u32,
    pub label: String,
    /// 1 at full volume, past it where something raised it so: the
    /// server's own in what the reader keeps, and a share of the device's
    /// ceiling in what [`audio`] gives.
    pub volume: f32,
    pub muted: bool,
    pub kind: Kind,
}

/// An app playing sound, with its own volume.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stream {
    /// The server's number for it, which pactl takes.
    pub index: u32,
    pub app: String,
    /// What it plays, such as a video's title, where it says.
    pub title: String,
    /// As a desktop file names it, or empty where none was found.
    pub icon: String,
    pub volume: f32,
    pub muted: bool,
    /// Paused, as a video is, which plays nothing.
    pub corked: bool,
}

/// An app recording from an input, such as a call's microphone.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Recording {
    pub app: String,
    pub icon: String,
    /// Muted itself, or recording from an input that is.
    pub muted: bool,
    pub corked: bool,
}

/// What an app does with sound now, as the bar shows it on its face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
    /// It records from the microphone.
    Hears,
    /// It records, but the microphone or its recording is muted.
    Muted,
    Plays,
}

/// An app in use, one face on the bar however many streams it has.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Face {
    pub app: String,
    pub icon: String,
    pub doing: Use,
}

/// Whose volume: the output's in use, the input's, or an app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Output,
    Input,
    Stream(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Audio {
    pub outputs: Vec<Device>,
    pub inputs: Vec<Device>,
    pub streams: Vec<Stream>,
    pub recordings: Vec<Recording>,
    /// The names of the output and the input in use.
    pub output: String,
    pub input: String,
}

impl Audio {
    pub fn device(&self, output: bool) -> Option<&Device> {
        let (list, name) = self.side(output);
        list.iter().find(|d| d.name == name)
    }

    pub fn side(&self, output: bool) -> (&[Device], &str) {
        if output {
            (&self.outputs, &self.output)
        } else {
            (&self.inputs, &self.input)
        }
    }

    /// What `t` names, by its name for pactl, its volume and whether it is
    /// muted, to change.
    fn level_mut(&mut self, t: Target) -> Option<(String, &mut f32, &mut bool)> {
        fn device<'a>(
            list: &'a mut [Device],
            name: &str,
        ) -> Option<(String, &'a mut f32, &'a mut bool)> {
            (list.iter_mut().find(|d| d.name == name))
                .map(|d| (d.name.clone(), &mut d.volume, &mut d.muted))
        }
        match t {
            Target::Output => device(&mut self.outputs, &self.output),
            Target::Input => device(&mut self.inputs, &self.input),
            Target::Stream(i) => (self.streams.iter_mut().find(|s| s.index == i))
                .map(|s| (i.to_string(), &mut s.volume, &mut s.muted)),
        }
    }

    /// Its devices' volumes as shares of their `ceilings`.
    fn under(mut self, ceilings: &BTreeMap<String, f32>) -> Self {
        for d in self.outputs.iter_mut().chain(&mut self.inputs) {
            if let Some(ceiling) = ceilings.get(&d.name) {
                d.volume /= ceiling;
            }
        }
        self
    }

    pub fn level(&self, t: Target) -> Option<(f32, bool)> {
        match t {
            Target::Output => self.device(true).map(|d| (d.volume, d.muted)),
            Target::Input => self.device(false).map(|d| (d.volume, d.muted)),
            Target::Stream(i) => {
                (self.streams.iter().find(|s| s.index == i)).map(|s| (s.volume, s.muted))
            }
        }
    }
}

impl Target {
    /// pactl's commands to set its volume and to mute it.
    fn commands(self) -> (&'static str, &'static str) {
        match self {
            Target::Output => ("set-sink-volume", "set-sink-mute"),
            Target::Input => ("set-source-volume", "set-source-mute"),
            Target::Stream(_) => ("set-sink-input-volume", "set-sink-input-mute"),
        }
    }
}

/// How much of the sound tonish follows, the most of what the widget and
/// the indicator ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Want {
    Nothing,
    /// The devices' volumes, for the indicator.
    Volumes,
    /// What each app plays too, for the faces on the bar, which takes a
    /// `parec` for every stream.
    Levels,
}

/// None until first read; then what was read, or why nothing could be.
static AUDIO: Mutex<Option<Result<Audio, String>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
static FOLLOWER: Follower = Follower::new();
/// Whether the streams' levels are wanted, which only the faces on the bar
/// show.
static LEVELS: AtomicBool = AtomicBool::new(false);

/// Each device's ceiling, by its name, as a share of its own full volume:
/// the volume tonish shows and sets as full.
static CEILINGS: Mutex<BTreeMap<String, f32>> = Mutex::new(BTreeMap::new());

/// The sound as last read, each device's volume a share of its ceiling.
/// The ceilings convert here and in [`set_volume`] alone, which every
/// figure, meter and step in tonish goes through, so that none of them can
/// show a volume another doesn't.
pub(super) fn audio() -> Option<Result<Audio, String>> {
    let audio = lock(&AUDIO).clone()?;
    Some(audio.map(|a| a.under(&lock(&CEILINGS))))
}

/// The ceilings as the settings have them, in per cent of each device's
/// own full volume, by its name.
pub(crate) fn ceilings(percent: &BTreeMap<String, f32>) {
    let shares = (percent.iter()).map(|(name, p)| (name.clone(), p / 100.0));
    *lock(&CEILINGS) = shares.collect();
}

/// Device `name`'s ceiling, a share of its own full volume: 1 without one.
pub(super) fn ceiling(name: &str) -> f32 {
    lock(&CEILINGS).get(name).copied().unwrap_or(1.0)
}

/// Device `d`'s volume, as [`audio`] gives it, in per cent of its own full
/// volume: the ceiling that makes its volume now tonish's 100 %, within
/// the ceilings' range of 1 to 100, to a tenth.
pub(super) fn own_percent(d: &Device) -> f32 {
    let percent = d.volume * ceiling(&d.name) * 100.0;
    ((percent * 10.0).round() / 10.0).clamp(1.0, 100.0)
}

/// Follows the sound as far as `want` asks, from the first time anything
/// is wanted. While nothing is, `pactl subscribe` and the meters stop, and
/// the thread rests.
pub(crate) fn follow(want: Want) {
    let levels = want == Want::Levels;
    let had = LEVELS.swap(levels, Ordering::Relaxed);
    let woken = FOLLOWER.want(want != Want::Nothing);
    if woken {
        START.call_once(start);
    }
    // A reader that runs already meters at its next read, which may be
    // long in coming: the meters start or stop now.
    if woken || levels == had {
        return;
    }
    if levels {
        if let Some(Ok(a)) = audio() {
            meter(&a.streams);
        }
    } else {
        stop_meters();
    }
}

/// How much of the sound is followed now, for the tests.
#[cfg(test)]
pub(crate) fn wanted() -> Want {
    match (FOLLOWER.wanted(), LEVELS.load(Ordering::Relaxed)) {
        (false, _) => Want::Nothing,
        (true, false) => Want::Volumes,
        (true, true) => Want::Levels,
    }
}

/// The streams to meter: none while their levels are not wanted.
fn metered(streams: &[Stream]) -> &[Stream] {
    if LEVELS.load(Ordering::Relaxed) {
        streams
    } else {
        &[]
    }
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again and to tell whether a level
/// changed.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

fn tell() {
    let faces = match lock(&AUDIO).as_ref() {
        Some(Ok(a)) => faces_of(a),
        _ => Vec::new(),
    };
    *lock(&FACES) = faces;
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// The faces as the sound was last read, which the bar asks for at every
/// layout, so kept rather than worked out from the whole sound each time.
static FACES: Mutex<Vec<Face>> = Mutex::new(Vec::new());

pub(super) fn faces() -> Vec<Face> {
    lock(&FACES).clone()
}

/// The apps that hear the microphone, first, then those that play, one
/// face each, leaving out what is paused.
pub(super) fn faces_of(a: &Audio) -> Vec<Face> {
    let mut faces: Vec<Face> = Vec::new();
    let mut add = |app: &str, icon: &str, doing: Use| {
        let same = |f: &Face| {
            if icon.is_empty() {
                f.app == app
            } else {
                f.icon == icon
            }
        };
        match faces.iter_mut().find(|f| same(f)) {
            // Hearing tells more than playing, and live more than muted.
            Some(f) => {
                let rank = |u: Use| match u {
                    Use::Hears => 2,
                    Use::Muted => 1,
                    Use::Plays => 0,
                };
                if rank(doing) > rank(f.doing) {
                    f.doing = doing;
                }
            }
            None => faces.push(Face {
                app: app.to_owned(),
                icon: icon.to_owned(),
                doing,
            }),
        }
    };
    for r in a.recordings.iter().filter(|r| !r.corked) {
        add(
            &r.app,
            &r.icon,
            if r.muted { Use::Muted } else { Use::Hears },
        );
    }
    for s in a.streams.iter().filter(|s| !s.corked && heard(s.index)) {
        add(&s.app, &s.icon, Use::Plays);
    }
    faces.sort_by_key(|f| f.doing == Use::Plays);
    faces
}

/// Tests draw the widget without a sound server of the machine's. A check
/// at run time rather than another `start` for them, which would leave the
/// rest unused in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("sound", "following the sound", || {
        // Once for each stretch of failures: the read is tried again every
        // ten seconds, and without a sound server, which the indicator
        // follows from the start, the warning would come as often for as
        // long as tonish runs.
        let mut warned = false;
        loop {
            FOLLOWER.wait();
            match read() {
                Ok(a) => {
                    warned = false;
                    info!(
                        outputs = a.outputs.len(),
                        inputs = a.inputs.len(),
                        output = %a.output,
                        "sound found"
                    );
                    meter(metered(&a.streams));
                    *lock(&AUDIO) = Some(Ok(a));
                    tell();
                }
                Err(e) => {
                    if warned {
                        debug!("cannot read the sound: {e}");
                    } else {
                        warn!("cannot read the sound: {e}");
                    }
                    warned = true;
                    *lock(&AUDIO) = Some(Err(e));
                    tell();
                    std::thread::sleep(Duration::from_secs(10));
                    continue;
                }
            }
            subscribe();
            if FOLLOWER.wanted() {
                // pactl ended, as when the server restarts: start again
                // soon.
                std::thread::sleep(Duration::from_secs(1));
            } else {
                // The meters rest too, until a read once the sound is
                // followed again starts them, where the faces want them.
                meter(&[]);
            }
        }
    });
}

/// Reads everything again after each burst of changes, until `pactl
/// subscribe` ends, or stops once nothing follows the sound.
fn subscribe() {
    let (send, events) = mpsc::channel();
    // The lines on a thread of their own, so that this one reads the sound
    // once for a whole burst of them.
    sync::spawn("sound events", "the sound's events", move || {
        let mut subscribe = Command::new("pactl");
        subscribe.arg("subscribe").stderr(Stdio::null());
        let ran = FOLLOWER.run(&mut subscribe, |line| {
            // The devices, which are in use, and the apps playing; not the
            // clients, modules and recordings.
            if [
                " on sink #",
                " on source #",
                " on server",
                " on sink-input #",
                " on source-output #",
            ]
            .iter()
            .any(|s| line.contains(s))
            {
                let _ = send.send(Ok(()));
            }
        });
        if let Err(e) = ran {
            let _ = send.send(Err(e));
        }
    });
    while let Ok(event) = events.recv() {
        if let Err(e) = event {
            warn!("cannot follow the sound: {e}");
            std::thread::sleep(Duration::from_secs(10));
            return;
        }
        while let Ok(Ok(())) = events.recv_timeout(Duration::from_millis(40)) {}
        match read() {
            Ok(a) => {
                debug!(output = %a.output, input = %a.input, "sound changed");
                meter(metered(&a.streams));
                *lock(&AUDIO) = Some(Ok(a));
            }
            Err(e) => *lock(&AUDIO) = Some(Err(e)),
        }
        tell();
    }
}

fn pactl(args: &[&str]) -> Result<String, String> {
    // The tests' sound is a stand-in, and the machine's own server is the
    // user's, whose volumes no test may change.
    if cfg!(test) {
        return Ok(String::new());
    }
    let out = children::output(Command::new("pactl").args(args))
        .map_err(|e| format!("cannot run pactl: {e}"))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        // The first line says why. The PulseAudio library's own word on it
        // follows on another, which would stand bare in the log.
        let why = text.trim().lines().next().unwrap_or_default();
        return Err(format!("pactl {} failed: {why}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read() -> Result<Audio, String> {
    let info: Value = serde_json::from_str(&pactl(&["-f", "json", "info"])?)
        .map_err(|e| format!("pactl's info: {e}"))?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut audio = Audio {
        outputs: devices(&pactl(&["-f", "json", "list", "sinks"])?, false)?,
        inputs: devices(&pactl(&["-f", "json", "list", "sources"])?, true)?,
        streams: streams(&pactl(&["-f", "json", "list", "sink-inputs"])?)?,
        recordings: Vec::new(),
        output: text(&info["default_sink_name"]),
        input: text(&info["default_source_name"]),
    };
    let json = pactl(&["-f", "json", "list", "source-outputs"])?;
    audio.recordings = recordings(&json, &audio.inputs)?;
    Ok(audio)
}

/// The devices in pactl's JSON list of sinks, or of sources where
/// `inputs`, without the sources that only hear what a sink plays.
pub(super) fn devices(json: &str, inputs: bool) -> Result<Vec<Device>, String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("pactl's list: {e}"))?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    Ok(list
        .iter()
        .filter(|d| !(inputs && d["properties"]["device.class"] == "monitor"))
        .map(|d| {
            let p = &d["properties"];
            let name = text(&d["name"]);
            let description = text(&d["description"]);
            let (label, kind) = if inputs {
                (
                    trimmed(&description, &text(&p["device.profile.description"])),
                    Kind::Mic,
                )
            } else {
                look(d, &description)
            };
            Device {
                name,
                index: d["index"].as_u64().unwrap_or(u64::MAX) as u32,
                label,
                volume: volume(&d["volume"]),
                muted: d["mute"].as_bool().unwrap_or(false),
                kind,
            }
        })
        .collect())
}

/// The apps playing, in pactl's JSON list of sink inputs.
pub(super) fn streams(json: &str) -> Result<Vec<Stream>, String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("pactl's list: {e}"))?;
    let apps = crate::widgets::launcher::apps::all();
    Ok(list
        .iter()
        .filter_map(|d| {
            let (app, icon) = identify(&d["properties"], &apps);
            let title = d["properties"]["media.name"].as_str().unwrap_or_default();
            Some(Stream {
                index: d["index"].as_u64()? as u32,
                icon,
                title: if title == app {
                    String::new()
                } else {
                    title.to_owned()
                },
                app,
                volume: volume(&d["volume"]),
                muted: d["mute"].as_bool().unwrap_or(false),
                corked: d["corked"].as_bool().unwrap_or(false),
            })
        })
        .collect())
}

/// The apps recording from `inputs`, in pactl's JSON list of source
/// outputs: not from a sink's monitor, which hears what plays rather than
/// the microphone, nor pavucontrol's meters.
pub(super) fn recordings(json: &str, inputs: &[Device]) -> Result<Vec<Recording>, String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("pactl's list: {e}"))?;
    let apps = crate::widgets::launcher::apps::all();
    Ok(list
        .iter()
        .filter_map(|d| {
            let p = &d["properties"];
            let source = d["source"].as_u64()? as u32;
            let input = inputs.iter().find(|i| i.index == source)?;
            if p["application.id"] == "org.PulseAudio.pavucontrol"
                || p["media.name"] == "Peak detect"
            {
                return None;
            }
            let (app, icon) = identify(p, &apps);
            Some(Recording {
                app,
                icon,
                muted: input.muted || d["mute"].as_bool().unwrap_or(false),
                corked: d["corked"].as_bool().unwrap_or(false),
            })
        })
        .collect())
}

/// What a stream's app is called, and its icon. A stream names its app as
/// the app likes, which for a browser's call or an Electron app is often
/// its engine's name, such as "WEBRTC VoiceEngine": the desktop file that
/// runs it says better, found by the program, by the name, or by the
/// program's command line, which for an Electron app holds the app's own
/// folder.
fn identify(p: &Value, apps: &[crate::widgets::launcher::apps::App]) -> (String, String) {
    let get = |key: &str| p[key].as_str().unwrap_or_default().to_owned();
    let binary = get("application.process.binary").to_lowercase();
    let named = [
        get("application.name"),
        get("application.process.binary"),
        get("node.name"),
    ]
    .into_iter()
    .find(|s| !s.is_empty())
    .unwrap_or_else(|| "App".into());
    let program = |exec: &str| {
        let first = exec.split_whitespace().next().unwrap_or_default();
        (std::path::Path::new(first).file_name())
            .and_then(|f| f.to_str())
            .unwrap_or_default()
            .to_lowercase()
    };
    let cmdline = (p["application.process.id"].as_str())
        .and_then(|pid| std::fs::read(format!("/proc/{pid}/cmdline")).ok())
        .map(|b| {
            String::from_utf8_lossy(&b)
                .to_lowercase()
                .replace('\0', " ")
        })
        .unwrap_or_default();
    let in_cmdline = |a: &&crate::widgets::launcher::apps::App| {
        let word = program(&a.exec);
        word.len() > 2
            && !matches!(word.as_str(), "env" | "sh" | "bash" | "flatpak")
            && (cmdline.contains(&format!("/{word}/")) || cmdline.contains(&format!("/{word}.")))
    };
    let found = (apps.iter())
        .find(|a| !binary.is_empty() && program(&a.exec) == binary)
        .or_else(|| apps.iter().find(|a| a.name.eq_ignore_ascii_case(&named)))
        .or_else(|| apps.iter().find(in_cmdline));
    let icon = get("application.icon_name");
    match found {
        Some(a) => {
            let generic =
                named.contains("WEBRTC") || named == "Chromium" || named.to_lowercase() == binary;
            let name = if generic { a.name.clone() } else { named };
            (
                name,
                if icon.is_empty() {
                    a.icon.clone()
                } else {
                    icon
                },
            )
        }
        None => (named, if icon.is_empty() { binary } else { icon }),
    }
}

/// A volume at full, in the server's own steps, as pactl writes a channel's
/// and takes a whole number.
const FULL: f32 = 65536.0;

/// The mean of a volume's channels, 1 at full.
fn volume(v: &Value) -> f32 {
    let channels: Vec<f32> = (v.as_object().into_iter())
        .flat_map(|o| o.values())
        .filter_map(|c| c["value"].as_f64())
        .map(|v| v as f32 / FULL)
        .collect();
    channels.iter().sum::<f32>() / channels.len().max(1) as f32
}

/// What an output is called, and what it is. A monitor's audio goes by the
/// monitor's name, which the card's driver reads from it, rather than by
/// the graphics card's sound controller, which every one of them shares.
fn look(d: &Value, description: &str) -> (String, Kind) {
    let p = &d["properties"];
    let get = |key: &str| p[key].as_str().unwrap_or_default();
    let (nick, card) = (get("node.nick"), get("alsa.card_name"));
    let port = d["active_port"].as_str().unwrap_or_default().to_lowercase();
    let display = card.contains("HDMI")
        || card.starts_with("HDA NVidia")
        || card.starts_with("HDA ATI")
        || nick.starts_with("HDMI")
        || nick.starts_with("DisplayPort")
        || port.contains("hdmi");
    if display {
        let label = if nick.is_empty() { description } else { nick };
        return (label.to_owned(), Kind::Display);
    }
    let lower = description.to_lowercase();
    let form = get("device.form_factor");
    let headphones = port.contains("headphone")
        || port.contains("headset")
        || matches!(form, "headset" | "headphone")
        || lower.contains("headset")
        || lower.contains("headphone");
    let kind = if headphones {
        Kind::Headphones
    } else {
        Kind::Speaker
    };
    (
        trimmed(description, get("device.profile.description")),
        kind,
    )
}

/// `description` without the profile it ends in, such as "Analog Stereo",
/// which says nothing to tell two devices apart.
fn trimmed(description: &str, profile: &str) -> String {
    (description.strip_suffix(profile))
        .filter(|_| !profile.is_empty())
        .map_or(description, str::trim_end)
        .to_owned()
}

/// Speakers at volume `output` and a microphone at `input`, both in use and
/// neither muted: a sound made up for the settings' previews, which then
/// look the same on every machine, with a sound server or without.
pub(super) fn example(output: f32, input: f32) -> Audio {
    Audio {
        outputs: vec![device("speakers", 1, "Speakers", output, Kind::Speaker)],
        inputs: vec![device("microphone", 3, "Microphone", input, Kind::Mic)],
        streams: Vec::new(),
        recordings: Vec::new(),
        output: "speakers".into(),
        input: "microphone".into(),
    }
}

fn device(name: &str, index: u32, label: &str, volume: f32, kind: Kind) -> Device {
    Device {
        name: name.into(),
        index,
        label: label.into(),
        volume,
        muted: false,
        kind,
    }
}

/// For the tests: speakers and headphones, the speakers in use, and a
/// microphone.
#[cfg(test)]
pub(super) fn sample() -> Audio {
    let mut a = example(0.62, 0.8);
    (a.outputs).push(device("headphones", 2, "Headphones", 0.4, Kind::Headphones));
    a
}

/// The sample's sound as though the reader had read it, its output's
/// volume and mute as `output` gives them and its input's as `input`, for
/// the tests, whose reader reads nothing.
#[cfg(test)]
pub(crate) fn stand_in(output: (f32, bool), input: (f32, bool)) {
    let mut a = sample();
    for (d, (volume, muted)) in [(&mut a.outputs[0], output), (&mut a.inputs[0], input)] {
        (d.volume, d.muted) = (volume, muted);
    }
    *lock(&AUDIO) = Some(Ok(a));
    tell();
}

/// The sample's sound with `apps` recording from its microphone, each
/// without an icon, as though the reader had read it, for the tests.
#[cfg(test)]
pub(crate) fn hearing(apps: &[&str]) {
    let mut a = sample();
    a.recordings = (apps.iter())
        .map(|app| Recording {
            app: (*app).into(),
            icon: String::new(),
            muted: false,
            corked: false,
        })
        .collect();
    *lock(&AUDIO) = Some(Ok(a));
    tell();
}

/// The sample's sound with `apps` playing, each heard a moment ago and
/// without an icon, as though the reader had read it and the meters had
/// heard them, for the tests, which record no stream.
#[cfg(test)]
pub(crate) fn playing(apps: &[&str]) {
    let mut a = sample();
    a.streams = (0..)
        .zip(apps)
        .map(|(index, app)| Stream {
            index,
            app: (*app).into(),
            title: String::new(),
            icon: String::new(),
            volume: 1.0,
            muted: false,
            corked: false,
        })
        .collect();
    {
        let mut heard = lock(&HEARD);
        for s in &a.streams {
            heard.insert(s.index, Instant::now());
        }
    }
    *lock(&AUDIO) = Some(Ok(a));
    tell();
}

/// The read failed for `why`, as pactl or the sound server said, for the
/// tests.
#[cfg(test)]
pub(crate) fn failed(why: &str) {
    *lock(&AUDIO) = Some(Err(why.to_owned()));
    tell();
}

/// `t`'s volume and whether it is muted, as last read or set, for the
/// tests.
#[cfg(test)]
pub(crate) fn level(t: Target) -> Option<(f32, bool)> {
    audio()?.ok()?.level(t)
}

// ── Levels ───────────────────────────────────────────────────────────────────

/// How long a stream stays playing after it was last heard: a call's app
/// keeps its stream open and unpaused, playing silence, long after the
/// call, which only its level tells; and music has its quiet moments.
const QUIET: Duration = Duration::from_millis(2500);
/// The least a sample of the level is off silence, of 128, to be heard.
const AUDIBLE: u8 = 2;

/// When each stream was last heard, by its number.
static HEARD: Mutex<BTreeMap<u32, Instant>> = Mutex::new(BTreeMap::new());
/// The recordings of each unpaused stream's level, by its number.
static METERS: Mutex<BTreeMap<u32, Kept>> = Mutex::new(BTreeMap::new());

fn heard(index: u32) -> bool {
    lock(&HEARD)
        .get(&index)
        .is_some_and(|t| t.elapsed() < QUIET)
}

/// The meters end, on a thread of their own, which waits for each `parec`
/// as it ends, which the shell's thread never does.
fn stop_meters() {
    let meters = std::mem::take(&mut *lock(&METERS));
    lock(&HEARD).clear();
    if !meters.is_empty() {
        sync::spawn("sound level", "ending the streams' levels", move || {
            drop(meters)
        });
    }
}

/// Each unpaused stream's level is recorded, as pavucontrol's meters are,
/// at a rate low enough to cost nothing: 8000 samples a second of one
/// channel. Those that ended or paused stop.
fn meter(streams: &[Stream]) {
    if cfg!(test) {
        return;
    }
    let mut meters = lock(&METERS);
    let live: Vec<u32> = (streams.iter().filter(|s| !s.corked))
        .map(|s| s.index)
        .collect();
    meters.retain(|index, _| {
        let keep = live.contains(index);
        if !keep {
            lock(&HEARD).remove(index);
        }
        keep
    });
    for index in live {
        if meters.contains_key(&index) {
            continue;
        }
        let child = children::spawn(
            Command::new("parec")
                .args([
                    &format!("--monitor-stream={index}"),
                    "--raw",
                    "--channels=1",
                    "--rate=8000",
                    "--format=u8",
                    "--latency-msec=50",
                    "--client-name=tonish",
                    "--stream-name=level",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::null()),
        );
        let child = match child {
            Ok(c) => c,
            Err(e) => {
                warn!("cannot hear a stream's level: {e}");
                return;
            }
        };
        let Some(mut out) = child.stdout() else {
            continue;
        };
        meters.insert(index, child);
        sync::spawn("sound level", "a stream's level", move || {
            let mut chunk = [0u8; 400];
            let mut was = false;
            while out.read_exact(&mut chunk).is_ok() {
                let peak = chunk.iter().map(|b| b.abs_diff(128)).max().unwrap_or(0);
                if peak >= AUDIBLE {
                    lock(&HEARD).insert(index, Instant::now());
                }
                // Only as it starts or stops being heard, for the bar.
                let now = heard(index);
                if now != was {
                    was = now;
                    tell();
                }
            }
        });
    }
}

// ── Setting ──────────────────────────────────────────────────────────────────

/// The volume asked for last and not yet set, which a drag replaces many
/// times while pactl sets one: only the latest is set.
static WANTED: Mutex<Option<(Target, String, f32)>> = Mutex::new(None);
static SETTING: AtomicBool = AtomicBool::new(false);

/// `t`'s volume at `share` of full, of its ceiling's for a device.
pub(super) fn set_volume(t: Target, share: f32) {
    let share = share.clamp(0.0, 1.5);
    let (name, own) = {
        let mut audio = lock(&AUDIO);
        let Some(Ok(a)) = audio.as_mut() else {
            return;
        };
        let Some((name, volume, _)) = a.level_mut(t) else {
            return;
        };
        // An app's volume is a share of its device's already.
        let own = match t {
            Target::Output | Target::Input => share * ceiling(&name),
            Target::Stream(_) => share,
        };
        // A held slider asks at every frame, each of which this would
        // otherwise draw again.
        if (*volume - own).abs() < 0.0005 {
            return;
        }
        *volume = own;
        (name, own)
    };
    tell();
    let mut wanted = lock(&WANTED);
    *wanted = Some((t, name, own));
    if SETTING.swap(true, Ordering::Relaxed) {
        return;
    }
    drop(wanted);
    sync::spawn("volume", "setting the volume", || {
        loop {
            let next = {
                let mut wanted = lock(&WANTED);
                let next = wanted.take();
                if next.is_none() {
                    SETTING.store(false, Ordering::Relaxed);
                }
                next
            };
            let Some((t, name, own)) = next else {
                break;
            };
            if let Err(e) = pactl(&[t.commands().0, &name, &pactl_volume(own)]) {
                warn!("cannot set the volume: {e}");
            }
        }
    });
}

/// The volume `own`, 1 at the device's full, as pactl takes it: in the
/// server's own steps rather than whole per cent, since under a ceiling of
/// 40 %, a step of 1 % is 0.4 % of the device's, which whole per cent
/// would round away.
fn pactl_volume(own: f32) -> String {
    (own * FULL).round().to_string()
}

/// `t`'s volume `by` a share of full from where it is, as a wheel turns
/// it, to `most` at the most, or where it is if that is higher.
pub(super) fn step(t: Target, by: f32, most: f32) {
    let Some(now) = (audio().and_then(Result::ok)).and_then(|a| a.level(t).map(|(v, _)| v)) else {
        return;
    };
    // To whole steps, so that a wheel lands on round figures.
    let to = ((now + by) / by.abs()).round() * by.abs();
    set_volume(t, to.clamp(0.0, most.max(now)));
}

pub(super) fn toggle_mute(t: Target) {
    let (name, muted) = {
        let mut audio = lock(&AUDIO);
        let Some(Ok(a)) = audio.as_mut() else {
            return;
        };
        let Some((name, _, muted)) = a.level_mut(t) else {
            return;
        };
        *muted = !*muted;
        (name, *muted)
    };
    tell();
    sync::spawn("mute", "muting", move || {
        if let Err(e) = pactl(&[t.commands().1, &name, if muted { "1" } else { "0" }]) {
            warn!("cannot mute: {e}");
        }
    });
}

/// Device `name` becomes the output in use, or the input.
pub(super) fn choose(output: bool, name: &str) {
    {
        let mut audio = lock(&AUDIO);
        let Some(Ok(a)) = audio.as_mut() else {
            return;
        };
        if output {
            a.output = name.to_owned();
        } else {
            a.input = name.to_owned();
        }
    }
    tell();
    let what = if output {
        "set-default-sink"
    } else {
        "set-default-source"
    };
    let name = name.to_owned();
    info!(device = %name, output, "sound device chosen");
    sync::spawn("sound device", "choosing a sound device", move || {
        if let Err(e) = pactl(&[what, &name]) {
            warn!("cannot choose the sound device: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `parec` for each stream, only while the faces on the bar want
    /// what each app plays: the indicator shows the devices' volumes,
    /// which pactl's lists tell.
    #[test]
    fn only_the_faces_on_the_bar_meter_the_streams() {
        let streams = [Stream {
            index: 7,
            app: "mpv".into(),
            title: String::new(),
            icon: String::new(),
            volume: 1.0,
            muted: false,
            corked: false,
        }];
        for (want, meters) in [(Want::Levels, 1), (Want::Volumes, 0), (Want::Nothing, 0)] {
            follow(want);
            assert_eq!(wanted(), want);
            assert_eq!(metered(&streams).len(), meters, "{want:?}");
        }
    }

    // ── Ceilings ─────────────────────────────────────────────────────────────

    /// The sample's speakers at `own` of their full volume, the microphone
    /// at 80 %, under the ceilings in per cent by name `percent`.
    fn under(own: f32, percent: &[(&str, f32)]) {
        stand_in((own, false), (0.8, false));
        ceilings(
            &(percent.iter())
                .map(|&(name, p)| (name.to_owned(), p))
                .collect(),
        );
    }

    /// The speakers' volume as the reader keeps it, the server's own.
    fn kept() -> f32 {
        match lock(&AUDIO).as_ref() {
            Some(Ok(a)) => a.device(true).unwrap().volume,
            _ => panic!("the stand-in's sound is read"),
        }
    }

    fn volume_of(t: Target) -> f32 {
        level(t).unwrap().0
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// At 40 % of their own under a ceiling of 40: tonish's 100 %, and its
    /// Set as 100% sets the ceiling they have.
    #[test]
    fn a_ceiling_makes_its_device_s_volume_tonish_s_100_percent() {
        under(0.4, &[("speakers", 40.0)]);
        assert!(near(volume_of(Target::Output), 1.0));
        let a = audio().unwrap().unwrap();
        assert_eq!(own_percent(a.device(true).unwrap()), 40.0);
        assert!(near(volume_of(Target::Input), 0.8));
    }

    /// Under a ceiling of 40, half is 20 % of their own, and a notch of
    /// the wheel 1 % of tonish's, 0.4 % of their own, which reaches pactl
    /// as the server's own steps rather than rounded to whole per cent.
    #[test]
    fn a_level_set_is_scaled_by_the_ceiling_before_pactl() {
        under(0.4, &[("speakers", 40.0)]);
        set_volume(Target::Output, 0.5);
        assert!(near(kept(), 0.2), "{}", kept());
        assert!(near(volume_of(Target::Output), 0.5));
        step(Target::Output, 0.01, 1.0);
        assert!(near(kept(), 0.204), "{}", kept());
        assert!(near(volume_of(Target::Output), 0.51));
        assert_eq!(pactl_volume(0.2), "13107");
        assert_eq!(pactl_volume(0.204), "13369");
    }

    /// A ceiling named for another device changes nothing of theirs.
    #[test]
    fn a_device_without_a_ceiling_keeps_its_full_range() {
        under(0.62, &[("headphones", 40.0)]);
        assert!(near(volume_of(Target::Output), 0.62));
        set_volume(Target::Output, 0.5);
        assert!(near(kept(), 0.5));
        let a = audio().unwrap().unwrap();
        assert_eq!(own_percent(a.device(true).unwrap()), 50.0);
    }

    /// As pavucontrol or the device's own buttons may raise it: 60 % of
    /// their own under a ceiling of 40 is 150 % in tonish.
    #[test]
    fn a_device_raised_past_its_ceiling_shows_over_100() {
        under(0.6, &[("speakers", 40.0)]);
        assert!(near(volume_of(Target::Output), 1.5));
    }

    #[test]
    fn the_example_sound_has_speakers_and_a_microphone_at_the_volumes_given() {
        let a = example(0.3, 0.7);
        let (output, input) = (a.device(true).unwrap(), a.device(false).unwrap());
        assert_eq!(
            (output.kind, output.volume, output.muted),
            (Kind::Speaker, 0.3, false)
        );
        assert_eq!(
            (input.kind, input.volume, input.muted),
            (Kind::Mic, 0.7, false)
        );
        assert_eq!((a.outputs.len(), a.inputs.len()), (1, 1));
    }
}
