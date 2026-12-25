//! The other apps' colours: tonish writes the scheme into a file of its own
//! for each app the settings turn on, points the app's own config at it
//! once, and has a running app read it again, as Noctalia did with its
//! templates. From an app switched off, it takes both back. It happens on a
//! thread of its own, which waits while the colours stay as they are.
//!
//! Nothing comes back to the shell, which has nothing to draw for it:
//! what fails is logged.

mod btop;
mod cava;
mod code;
mod edit;
mod gtk;
mod hyprland;
mod kinds;
mod kitty;
mod lazygit;
mod libreoffice;
mod luciole;
mod neovim;
mod qt;
mod render;
mod spicetify;
mod vesktop;
mod write;
mod yazi;
mod zed;
mod zen;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Condvar, Mutex, Once};

use tracing::{debug, info, warn};

use super::roles::{self, Roles};
use super::schemes::{Palette, Scheme};
use crate::config::AppColours;
use crate::sync::{self, lock};
use crate::{children, xdg};

/// Every role of both sides of the scheme, and which side tonish shows,
/// which a template's `default` takes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Colours {
    pub(crate) dark: Roles,
    pub(crate) light: Roles,
    pub(crate) shows_light: bool,
}

/// What the thread is asked to do: put `colours` into each app `apps` turns
/// on, and take them back from the rest.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job {
    pub(crate) colours: Colours,
    /// tonish's font, as `font.family` names it, for the apps that take it
    /// too.
    pub(crate) family: String,
    pub(crate) apps: AppColours,
    /// Whether every app that is on reloads, as `colours apply` has them,
    /// rather than only those whose files changed. An app that is off
    /// reloads only where its take-back changed something either way.
    pub(crate) reload: bool,
}

/// An app tonish colours.
struct Target {
    /// As the settings name it, under `theme.apps`.
    name: &'static str,
    on: fn(&AppColours) -> bool,
    /// Its folders, one of which is there where the app is: in the config
    /// home, or in the home folder for one that starts with `~/`.
    folders: &'static [&'static str],
    put: fn(&mut Put),
    /// Takes `put`'s line out of the app's config, and then its files, only
    /// where the config no longer points at them, so that the app never
    /// reads an include of a file that is gone. What the line replaced
    /// isn't put back: the app falls back on its own default.
    take_back: fn(&mut Put),
    /// Tells the running app to read its colours again: none for an app
    /// that reads them only as it starts. An error says why it couldn't.
    reload: Option<fn() -> Result<(), String>>,
    /// Whether the running app reads the files of its config again by
    /// itself when one it read changes, as Hyprland does unless
    /// `misc:disable_autoreload` is set, so that [`Target::reload`] would
    /// have it read them twice. None for every other app, Code among them:
    /// it watches the theme it shows, but its reload writes the themes
    /// again once it has switched sides.
    reads_itself: Option<fn() -> bool>,
}

/// Code and Spicetify come after every other app that shows a change at
/// once, as each app waits for the reloads of those before it: Code's waits
/// 1 s for Code to switch to its other theme, and Spicetify's may wait on
/// the network for as long as 20 s, or a minute where it applies.
/// LibreOffice sits between them, as it takes its colours only as it
/// starts, and so loses nothing by the wait.
const APPS: [Target; 16] = [
    gtk::APP,
    qt::APP,
    hyprland::APP,
    kitty::APP,
    btop::APP,
    cava::APP,
    yazi::APP,
    neovim::APP,
    lazygit::APP,
    vesktop::APP,
    zed::APP,
    zen::APP,
    luciole::APP,
    code::APP,
    libreoffice::APP,
    spicetify::APP,
];

/// The scheme's sides and the side shown, the font's family and the apps,
/// as last asked, to tell a change from the same asked again.
struct Asked {
    dark: Palette,
    light: Palette,
    shows_light: bool,
    family: String,
    apps: AppColours,
}

impl Asked {
    fn job(&self, reload: bool) -> Job {
        Job {
            colours: Colours {
                dark: roles::expand(&self.dark, true),
                light: roles::expand(&self.light, false),
                shows_light: self.shows_light,
            },
            family: self.family.clone(),
            apps: self.apps,
            reload,
        }
    }
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
static JOB: Mutex<Option<Job>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();

/// The apps the settings turn on take `scheme`'s colours, its light side
/// shown where `light`, and those that take a font `family` too, and the
/// rest lose them. Asked at every change of the settings and of the
/// scheme, it hands the thread a job at its first call, whatever is on, so
/// that an app switched off while tonish wasn't running is taken back too.
/// After that, only where the colours or the family changed while an app
/// is on, which compares every colour of the palette rather than the
/// shell's theme alone, or where an app was switched on or off.
pub(crate) fn ask(scheme: &Scheme, light: bool, family: &str, apps: &AppColours) {
    let now = Asked {
        dark: scheme.dark.clone(),
        light: scheme.light.clone(),
        shows_light: light,
        family: family.to_owned(),
        apps: *apps,
    };
    let mut asked = lock(&ASKED);
    let wanted = asked.as_ref().is_none_or(|before| {
        let was = (
            &before.dark,
            &before.light,
            before.shows_light,
            &before.family,
        );
        let changed = was != (&now.dark, &now.light, light, &now.family);
        (changed && names(apps).next().is_some())
            || APPS.iter().any(|a| (a.on)(apps) != (a.on)(&before.apps))
    });
    let job = wanted.then(|| now.job(false));
    *asked = Some(now);
    drop(asked);
    if let Some(job) = job {
        hand(job);
    }
}

/// Every app that is on takes the colours last asked for again, makes the
/// edit of its config that was undone since, and reloads, as after the
/// user changed its config by hand, and every app that is off is taken
/// back, which reloads it only where something of tonish's was left.
/// Returns the names of the apps that are on.
pub(crate) fn apply_now() -> Vec<&'static str> {
    let asked = lock(&ASKED);
    let Some(a) = asked.as_ref() else {
        return Vec::new();
    };
    let on = names(&a.apps).collect();
    let job = a.job(true);
    drop(asked);
    hand(job);
    on
}

fn names(apps: &AppColours) -> impl Iterator<Item = &'static str> + '_ {
    (APPS.iter().filter(|a| (a.on)(apps))).map(|a| a.name)
}

/// The newest job, for the thread, which takes the last of a burst of
/// changes and leaves the rest. The thread starts at the first.
fn hand(job: Job) {
    *lock(&JOB) = Some(job);
    // The tests take the job with `taken` instead: a thread would write
    // into the apps of the user who runs them.
    if cfg!(test) {
        return;
    }
    static STARTED: Once = Once::new();
    STARTED.call_once(|| sync::spawn("app colours", "the other apps' colours", run));
    WAKE.notify_one();
}

/// The job handed last, which the tests take where the thread would.
#[cfg(test)]
pub(crate) fn taken() -> Option<Job> {
    lock(&JOB).take()
}

fn run() {
    loop {
        let job = {
            let mut waiting = lock(&JOB);
            loop {
                match waiting.take() {
                    Some(job) => break job,
                    None => waiting = sync::wait(&WAKE, waiting, None),
                }
            }
        };
        match xdg::config_home() {
            Some(config) => put_all(&config, xdg::home().as_deref(), &job),
            None => warn!("cannot write the other apps' colours: no HOME"),
        }
    }
}

/// `job`, into the apps' folders in config home `config` and home folder
/// `home`. Every app that is off is taken back at every job, rather than
/// those just switched off, which the last job of a burst would have to
/// gather from the jobs it replaced: one with nothing of tonish's left
/// costs a few reads.
fn put_all(config: &Path, home: Option<&Path>, job: &Job) {
    let (mut written, mut taken) = (Vec::new(), Vec::new());
    for app in &APPS {
        let on = (app.on)(&job.apps);
        if !app.folders.iter().any(|f| present(f, config, home)) {
            if on {
                debug!(app = app.name, "app missing, its colours skipped");
            }
            continue;
        }
        // Asked before anything is written: Hyprland starts on its config
        // the moment a file of it changes, and answers nothing until it has
        // run it, which can take longer than tonish waits for an answer.
        let reads_itself = app.reads_itself.is_some_and(|reads| reads());
        let mut put = Put::of_job(app.name, config, home, job);
        if on {
            (app.put)(&mut put);
            if put.wrote {
                written.push(app.name);
            } else {
                debug!(app = app.name, "app colours unchanged");
            }
        } else {
            (app.take_back)(&mut put);
            if put.wrote || put.edited {
                taken.push(app.name);
            }
        }
        // `job.reload` reloads only the apps that are on: a reload of
        // Hyprland drops what `hyprctl keyword` set since it read its config,
        // which `colours apply` would then do at every call while the user
        // has Hyprland switched off.
        if !(put.wrote || put.edited || (job.reload && on)) {
            continue;
        }
        // An app that watches the files it read sees an edit of its config
        // and a file of tonish's it read before, never one written where
        // there was none.
        let seen = put.edited || (put.wrote && !put.created);
        if seen && reads_itself {
            debug!(app = app.name, "app reads its colours again by itself");
            continue;
        }
        if let Some(Err(reason)) = app.reload.map(|reload| reload()) {
            debug!(app = app.name, "app not reloaded: {reason}");
        }
    }
    if !written.is_empty() {
        info!(apps = %written.join(", "), "app colours written");
    }
    if !taken.is_empty() {
        info!(apps = %taken.join(", "), "app colours taken back");
    }
}

/// Where `folder`, as [`Target::folders`] names one, is: in home folder
/// `home` for one that starts with `~/`, else in config home `config`. None
/// for one in the home folder without one.
fn place(folder: &str, config: &Path, home: Option<&Path>) -> Option<PathBuf> {
    match folder.strip_prefix("~/") {
        Some(rest) => Some(home?.join(rest)),
        None => Some(config.join(folder)),
    }
}

/// Whether `folder`, as [`place`] has it, is there.
fn present(folder: &str, config: &Path, home: Option<&Path>) -> bool {
    place(folder, config, home).is_some_and(|f| f.is_dir())
}

/// One app's colours being put in or taken back, which its module's `put`
/// and `take_back` do through this, so that every failure is logged alike,
/// and what changed noted for the reload.
pub(super) struct Put<'a> {
    app: &'static str,
    /// The config home, which the app's files are in.
    config: &'a Path,
    /// The home folder, for an app outside the config home: none where
    /// there is none, and in the tests, which keep out of the user's.
    home: Option<&'a Path>,
    colours: &'a Colours,
    /// tonish's font, as `font.family` names it.
    family: &'a str,
    /// Whether it may change the desktop's own settings, as GTK's light or
    /// dark preference: only on the app colours thread, never in the tests.
    desktop: bool,
    /// Whether a file of tonish's changed, or went.
    wrote: bool,
    /// Whether a file of tonish's was written where there was none.
    created: bool,
    /// Whether the app's own config changed.
    edited: bool,
}

impl<'a> Put<'a> {
    /// Without the home folder or the desktop's settings, which the tests
    /// keep out of: [`Put::of_job`] gives the thread's put both.
    pub(super) fn new(
        app: &'static str,
        config: &'a Path,
        colours: &'a Colours,
        family: &'a str,
    ) -> Self {
        Self {
            app,
            config,
            home: None,
            colours,
            family,
            desktop: false,
            wrote: false,
            created: false,
            edited: false,
        }
    }

    /// As [`put_all`] has one, for `app` in config home `config` and home
    /// folder `home`, which may change the desktop's own settings, but not
    /// in the tests: a test's would change the session of the user who runs
    /// it.
    fn of_job(app: &'static str, config: &'a Path, home: Option<&'a Path>, job: &'a Job) -> Self {
        Self {
            home,
            desktop: !cfg!(test),
            ..Self::new(app, config, &job.colours, &job.family)
        }
    }

    /// `name`, a path in the config home.
    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.config.join(name)
    }

    /// tonish's font, as `font.family` names it.
    pub(super) fn family(&self) -> &'a str {
        self.family
    }

    /// The app's folders that are there, as [`Target::folders`] names them.
    pub(super) fn folders(&self, folders: &[&str]) -> Vec<PathBuf> {
        (folders.iter())
            .filter_map(|f| place(f, self.config, self.home))
            .filter(|f| f.is_dir())
            .collect()
    }

    /// `template` with the colours and the font filled in, or none, logged,
    /// where it doesn't fill.
    pub(super) fn render(&self, template: &str) -> Option<String> {
        self.fill(template, self.colours)
    }

    /// As [`Put::render`], in the light side where `light`, else in the
    /// dark, whichever side tonish shows: `default` and `{{mode}}` fill as
    /// that side's, for an app that takes a file for each side.
    pub(super) fn render_side(&self, template: &str, light: bool) -> Option<String> {
        let colours = Colours {
            shows_light: light,
            ..self.colours.clone()
        };
        self.fill(template, &colours)
    }

    fn fill(&self, template: &str, colours: &Colours) -> Option<String> {
        match render::fill(template, colours, self.family) {
            Ok(text) => Some(text),
            Err(e) => {
                warn!(app = self.app, "cannot fill an app's template: {e}");
                None
            }
        }
    }

    /// `template` rendered into `path`, a file of tonish's own. Returns
    /// whether the file holds it.
    pub(super) fn file(&mut self, path: &Path, template: &str) -> bool {
        let Some(text) = self.render(template) else {
            return false;
        };
        self.write(path, &text)
    }

    /// `text` into `path`, a file of tonish's own, as [`Put::file`] writes
    /// a template it rendered. Returns whether the file holds it.
    pub(super) fn write(&mut self, path: &Path, text: &str) -> bool {
        let missing = !path.exists();
        match write::write(path, text) {
            Ok(wrote) => {
                self.wrote |= wrote;
                self.created |= wrote && missing;
                true
            }
            Err(e) => {
                warn!(app = self.app, path = %path.display(), "cannot write an app's colours: {e}");
                false
            }
        }
    }

    /// The app's config `file` pointed at tonish's file by `change`, which
    /// is given its text, or none where it is missing, and gives the text
    /// to write, or none to leave it as it is, or why it can't. Returns
    /// whether it points there.
    pub(super) fn edit(
        &mut self,
        file: &Path,
        change: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    ) -> bool {
        match changed(file, change) {
            Ok(true) => {
                self.edited = true;
                info!(app = self.app, file = %file.display(), "app config pointed at tonish's colours");
                true
            }
            Ok(false) => true,
            Err(e) => {
                warn!(app = self.app, file = %file.display(), "cannot point an app's config at tonish's colours: {e}");
                false
            }
        }
    }

    /// The colours into the app's config `file` itself, by `change`, as
    /// [`Put::edit`] has it, for an app that reads no file of tonish's: it
    /// counts and fails as a file of tonish's does.
    pub(super) fn colours_in(
        &mut self,
        file: &Path,
        change: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    ) -> bool {
        match changed(file, change) {
            Ok(wrote) => {
                self.wrote |= wrote;
                true
            }
            Err(e) => {
                warn!(app = self.app, path = %file.display(), "cannot write an app's colours: {e}");
                false
            }
        }
    }

    /// The line [`Put::edit`] gave the app's config `file` taken out again
    /// by `change`, which is given its text and gives the text to write, as
    /// [`Put::edit`]'s does. Returns whether the config no longer points at
    /// tonish's file, which may then go: not where the change failed.
    pub(super) fn take_out(
        &mut self,
        file: &Path,
        change: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    ) -> bool {
        match changed(file, change) {
            Ok(wrote) => {
                self.edited |= wrote;
                true
            }
            Err(e) => {
                warn!(app = self.app, file = %file.display(), "cannot take tonish's colours out of an app's config: {e}");
                false
            }
        }
    }

    /// `path`, a file of tonish's own, removed where it is there. Where it
    /// is a symlink, the link goes, and the file it points to stays, as it
    /// is the user's.
    pub(super) fn remove(&mut self, path: &Path) {
        match fs::remove_file(path) {
            Ok(()) => self.wrote = true,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                warn!(app = self.app, path = %path.display(), "cannot remove an app's colours: {e}");
            }
        }
    }
}

/// `file` with `change` made to it, as [`Put::edit`] has it. Returns
/// whether it wrote.
fn changed(
    file: &Path,
    change: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<bool, String> {
    let text = read(file)?;
    match change(text.as_deref())? {
        Some(text) => write::write(file, &text).map_err(|e| e.to_string()),
        None => Ok(false),
    }
}

/// `file`'s text, or none where it is missing.
fn read(file: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Sends `signal` to every running `program`, as pkill does. An error says
/// that none runs, or why pkill couldn't.
fn signal(program: &str, signal: &str) -> Result<(), String> {
    let out = children::output(Command::new("pkill").args([signal, "-x", program]))
        .map_err(|e| format!("cannot run pkill: {e}"))?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(format!("no {program} runs")),
        _ => Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()),
    }
}

/// Whether a `program` runs, for an app whose config may be edited only
/// while it is closed. A pgrep that can't run counts as none: the edit is
/// then lost where one does run, and made again at a later write, where
/// counted the other way it would never be made.
fn runs(program: &str) -> bool {
    children::output(Command::new("pgrep").args(["-x", program]))
        .is_ok_and(|out| out.status.success())
}

/// Both sides of scheme `name` grown, the dark one shown, as the tests
/// of every app fill their templates with.
#[cfg(test)]
pub(super) fn colours(name: &str) -> Colours {
    let scheme = super::schemes::named(name);
    Colours {
        dark: roles::expand(&scheme.dark, true),
        light: roles::expand(&scheme.light, false),
        shows_light: false,
    }
}

/// `role` of the side `c` shows, as `#rrggbb`.
#[cfg(test)]
pub(super) fn hex(c: &Colours, role: &str) -> String {
    let side = if c.shows_light { &c.light } else { &c.dark };
    let c = side.get(role).unwrap_or_else(|| panic!("no {role}"));
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// `role` of scheme `name`'s light side where `light`, else of its dark,
/// as `#rrggbb`, whichever side is shown, for the apps that take both.
#[cfg(test)]
pub(super) fn side_hex(name: &str, light: bool, role: &str) -> String {
    let c = Colours {
        shows_light: light,
        ..colours(name)
    };
    hex(&c, role)
}

/// skwd-wall's light side shown, a palette of the user's whose terminal
/// colours are a dark terminal's, too faint as text on its surface, for
/// the tests of the apps that colour text from them, and tonish's own dark
/// side.
#[cfg(test)]
pub(super) fn faint() -> Colours {
    let tonish = super::schemes::named(super::schemes::TONISH);
    Colours {
        dark: roles::expand(&tonish.dark, true),
        light: roles::expand(&roles::faint_terminal(), false),
        shows_light: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn only(name: &str) -> AppColours {
        let mut on = serde_json::Map::new();
        for app in &APPS {
            on.insert(app.name.into(), (app.name == name).into());
        }
        serde_json::from_value(on.into()).unwrap()
    }

    fn reloads(hyprland: &crate::hyprland::Answering) -> usize {
        hyprland.asked().iter().filter(|a| *a == "reload").count()
    }

    /// The name the settings and `colours apply` give an app is the
    /// switch it answers to.
    #[test]
    fn every_app_answers_to_its_own_switch() {
        for app in &APPS {
            let on = only(app.name);
            let answering: Vec<_> = names(&on).collect();
            assert_eq!(answering, [app.name]);
        }
    }

    /// Asked again with the same colours, it hands nothing; with a colour
    /// the shell's own theme leaves out changed, it hands a job.
    #[test]
    fn a_change_of_a_colour_the_shell_leaves_out_asks_again() {
        let mut scheme = super::super::schemes::named("Nord");
        let kitty = only("kitty");
        ask(&scheme, false, "monospace", &kitty);
        assert!(taken().is_some());
        ask(&scheme, false, "monospace", &kitty);
        assert_eq!(taken(), None);
        let red = renderer::Rgba::from_rgb(0xff, 0x00, 0x00, 1.0);
        scheme.dark.terminal.normal[1] = Some(red);
        ask(&scheme, false, "monospace", &kitty);
        let job = taken().expect("asked for the new red");
        assert_eq!(job.colours.dark.get("terminal_normal_red"), Some(red));
    }

    /// So that an app switched off while tonish wasn't running is taken
    /// back as it starts.
    #[test]
    fn the_first_ask_hands_a_job_with_every_app_off() {
        let mut scheme = super::super::schemes::named("Nord");
        let none = only("");
        ask(&scheme, false, "monospace", &none);
        let job = taken().expect("asked as it starts");
        assert_eq!((names(&job.apps).count(), job.reload), (0, false));
        ask(&scheme, false, "monospace", &none);
        assert_eq!(taken(), None);
        let red = renderer::Rgba::from_rgb(0xff, 0x00, 0x00, 1.0);
        scheme.dark.terminal.normal[1] = Some(red);
        ask(&scheme, false, "monospace", &none);
        assert_eq!(taken(), None, "a new colour with no app on");
    }

    /// The colours stay as they were, and the job takes it back.
    #[test]
    fn switching_an_app_off_asks_again() {
        let scheme = super::super::schemes::named("Nord");
        ask(&scheme, false, "monospace", &only("kitty"));
        assert!(taken().is_some());
        ask(&scheme, false, "monospace", &only(""));
        let job = taken().expect("asked for kitty switched off");
        assert!(!job.apps.kitty);
        ask(&scheme, false, "monospace", &only(""));
        assert_eq!(taken(), None);
    }

    /// The shell's theme stays as it was, but kitty and Vesktop write the
    /// family again.
    #[test]
    fn a_change_of_the_font_family_alone_asks_again() {
        let scheme = super::super::schemes::named("Nord");
        let vesktop = only("vesktop");
        ask(&scheme, false, "sans-serif", &vesktop);
        assert_eq!(taken().map(|j| j.family), Some("sans-serif".into()));
        ask(&scheme, false, "sans-serif", &vesktop);
        assert_eq!(taken(), None);
        ask(&scheme, false, "Monaspace Neon", &vesktop);
        let job = taken().expect("asked for the new family");
        assert_eq!(job.family, "Monaspace Neon");
        assert_eq!(job.colours, colours("Nord"));
    }

    /// A put that may change the desktop is the shell's thread's alone: one
    /// a test builds, by hand or as the thread does, would set the desktop's
    /// light or dark preference of the user who runs the tests.
    #[test]
    fn a_put_of_the_tests_never_changes_the_desktop() {
        let home = Folder::new("app-colours-desktop");
        let job = Job {
            colours: colours("Nord"),
            family: "sans-serif".into(),
            apps: only("gtk"),
            reload: false,
        };
        let by_hand = Put::new("gtk", home.path(), &job.colours, &job.family);
        assert!(!by_hand.desktop);
        let as_the_thread = Put::of_job("gtk", home.path(), Some(home.path()), &job);
        assert!(!as_the_thread.desktop);
        assert_eq!(as_the_thread.home, Some(home.path()));
    }

    /// Zen's `~/.zen` is in the home folder, which the config home need not
    /// be under, and isn't there at all without a home folder.
    #[test]
    fn a_folder_under_home_counts_for_presence() {
        let root = Folder::new("app-colours-home");
        let (config, home) = (root.path().join("config"), root.path().join("home"));
        fs::create_dir_all(home.join(".zen")).unwrap();
        fs::create_dir_all(config.join("zed")).unwrap();
        assert!(present("~/.zen", &config, Some(&home)));
        assert!(!present("~/.zen", &config, None));
        assert!(!present(".zen", &config, Some(&home)), "in the config home");
        assert!(present("zed", &config, Some(&home)));
        assert!(present("zed", &config, None));
        assert!(
            !present("~/zed", &config, Some(&home)),
            "in the home folder"
        );
        let colours = colours("Nord");
        let mut put = Put::new("zen", &config, &colours, "sans-serif");
        assert_eq!(put.folders(&["~/.zen", "zen"]), Vec::<PathBuf>::new());
        put.home = Some(&home);
        assert_eq!(put.folders(&["~/.zen", "zen"]), [home.join(".zen")]);
    }

    /// For an app that takes a file for each side, as Code and Zed do:
    /// `default` and `{{mode}}` fill as the side named, and a side named in
    /// the token stays that side.
    #[test]
    fn render_side_fills_the_side_named_whatever_is_shown() {
        let root = Folder::new("app-colours-side");
        let template = "{{mode}} {{colors.surface.default.hex}} {{colors.surface.dark.hex}}";
        for shows_light in [false, true] {
            let shown = Colours {
                shows_light,
                ..colours("Nord")
            };
            let put = Put::new("code", root.path(), &shown, "monospace");
            for (light, mode) in [(false, "dark"), (true, "light")] {
                let side = Colours {
                    shows_light: light,
                    ..colours("Nord")
                };
                let dark = hex(&colours("Nord"), "surface");
                let want = format!("{mode} {} {dark}", hex(&side, "surface"));
                assert_eq!(put.render_side(template, light), Some(want));
            }
            let mode = if shows_light { "light " } else { "dark " };
            assert!(put.render(template).unwrap().starts_with(mode));
        }
    }

    /// Every template of every app fills with every role it names, so that
    /// each app writes its files, without a token left in them.
    #[test]
    fn every_app_s_templates_fill_and_write_its_files() {
        let root = Folder::new("app-colours-every");
        let (config, home) = (root.path().join("config"), root.path().join("home"));
        for (file, text) in [
            ("config/kitty/kitty.conf", ""),
            ("config/hypr/hyprland.lua", ""),
            ("config/lazygit/config.yml", "gui:\n"),
            (
                "home/.zen/profiles.ini",
                "[Profile0]\nPath=p\nIsRelative=1\n",
            ),
            ("home/.zen/p/prefs.js", ""),
            (
                "config/spicetify/config-xpui.ini",
                "[Setting]\ncurrent_theme = Comfy\n",
            ),
            ("config/spicetify/Themes/Comfy/color.ini", "[Comfy]\n"),
            (
                "config/libreoffice/4/user/registrymodifications.xcu",
                "<oor:items>\n</oor:items>\n",
            ),
        ] {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        for app in &APPS {
            for folder in app.folders {
                let folder = place(folder, &config, Some(&home)).unwrap();
                fs::create_dir_all(folder).unwrap();
            }
        }
        let colours = colours("Nord");
        for app in &APPS {
            let mut put = Put::new(app.name, &config, &colours, "monospace");
            put.home = Some(&home);
            // Code's put would run Code's own command line, which would
            // install into the Code of the user who runs the tests, and
            // LibreOffice's would wait while their LibreOffice runs.
            match app.name {
                "code" => code::put_with(&mut put, code::stand_in),
                "libreoffice" => libreoffice::put_with(&mut put, || false),
                _ => (app.put)(&mut put),
            }
            assert!(put.wrote, "{} wrote nothing", app.name);
        }
        let mut folders = vec![root.path().to_owned()];
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let text = fs::read_to_string(&path).unwrap();
                    assert!(!text.contains("{{"), "{}", path.display());
                }
            }
        }
    }

    /// Every file in `assets/app-colours`, by its path there, with its
    /// text: the templates, and the lists the tests read.
    fn shipped() -> Vec<(String, String)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/app-colours");
        let mut files = Vec::new();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(&root).unwrap().display().to_string();
                    files.push((name, fs::read_to_string(&path).unwrap()));
                }
            }
        }
        assert!(files.len() >= 20, "{}", files.len());
        files
    }

    /// With either side of every scheme tonish has on every machine shown,
    /// so that no template names a role or a form some scheme lacks.
    #[test]
    fn every_template_fills_every_token_it_names() {
        let files = shipped();
        for scheme in super::super::schemes::read_in(&[], None) {
            for shows_light in [false, true] {
                let c = Colours {
                    dark: roles::expand(&scheme.dark, true),
                    light: roles::expand(&scheme.light, false),
                    shows_light,
                };
                for (name, text) in &files {
                    if let Err(e) = render::fill(text, &c, "monospace") {
                        panic!("{name} in {}: {e}", scheme.name);
                    }
                }
            }
        }
    }

    /// Every template is tonish's own, and none says it was adapted from
    /// another's work or names a copyright or a licence. Noctalia's name
    /// alone may stand, as Zen's names Noctalia's stylesheet, whose
    /// overrides take its colours too, so only its versions and its
    /// project's name are looked for.
    #[test]
    fn no_template_names_a_source_it_was_adapted_from() {
        for (name, text) in shipped() {
            let text = text.to_lowercase();
            for word in [
                "adapted from",
                "copyright",
                "©",
                "licence",
                "license",
                "noctalia v",
                "noctalia-dev",
                "refact0r",
                "microsoft",
            ] {
                assert!(!text.contains(word), "{name} names {word:?}");
            }
        }
    }

    /// The templates are tonish's own, so no notice of another's work
    /// comes with them.
    #[test]
    fn no_licence_file_is_left_in_the_app_colours() {
        for (name, _) in shipped() {
            let name = name.to_lowercase();
            for word in ["licen", "copying", "notice"] {
                assert!(!name.contains(word), "{name}");
            }
        }
    }

    /// Hyprland's file, which would make its folder, is left out. Only
    /// with apps whose reload stays in the tests: a signal would reach the
    /// apps of the user who runs them, where Hyprland's goes to the tests'
    /// stand-in, or nowhere.
    #[test]
    fn an_app_without_its_folder_is_skipped() {
        let home = Folder::new("app-colours-skipped");
        fs::create_dir_all(home.path().join("gtk-3.0")).unwrap();
        let job = Job {
            colours: colours("Nord"),
            family: "sans-serif".into(),
            apps: AppColours {
                gtk: true,
                hyprland: true,
                ..only("")
            },
            reload: false,
        };
        put_all(home.path(), Some(home.path()), &job);
        assert!(home.path().join("gtk-3.0/tonish.css").is_file());
        assert!(!home.path().join("gtk-4.0").exists());
        assert!(!home.path().join("hypr").exists());
    }

    /// GTK and Zed, whose reload stays in the tests, as for
    /// [`an_app_without_its_folder_is_skipped`]: switched from one to the
    /// other, each job writes the app that is on and takes back the other.
    #[test]
    fn a_job_puts_the_apps_that_are_on_and_takes_back_the_rest() {
        let home = Folder::new("app-colours-take-back");
        fs::create_dir_all(home.path().join("gtk-3.0")).unwrap();
        fs::create_dir_all(home.path().join("zed")).unwrap();
        let (gtk_css, gtk_colours, zed_theme) = (
            home.path().join("gtk-3.0/gtk.css"),
            home.path().join("gtk-3.0/tonish.css"),
            home.path().join("zed/themes/tonish.json"),
        );
        let job = |apps| Job {
            colours: colours("Nord"),
            family: "sans-serif".into(),
            apps,
            reload: false,
        };
        put_all(home.path(), None, &job(only("gtk")));
        assert!(gtk_colours.is_file() && fs::read_to_string(&gtk_css).unwrap() != "");
        assert!(!zed_theme.exists());
        put_all(home.path(), None, &job(only("zed")));
        assert!(zed_theme.is_file());
        assert!(!gtk_colours.exists());
        assert_eq!(fs::read_to_string(&gtk_css).unwrap(), "");
    }

    /// Hyprland, whose reload goes to the tests' stand-in, in a config home
    /// with no other app's folder, so that no signal reaches the apps of the
    /// user who runs the tests. A reload of an app that is off for
    /// `job.reload` alone would have each `colours apply` drop what
    /// `hyprctl keyword` set in a Hyprland the user switched off.
    #[test]
    fn a_job_that_reloads_leaves_out_an_app_that_is_off_with_nothing_to_take_back() {
        let home = Folder::new("app-colours-reload");
        let (main, lua) = (
            "require(\"conf.vanity\")\n",
            home.path().join("hypr/hyprland.lua"),
        );
        fs::create_dir_all(lua.parent().unwrap()).unwrap();
        fs::write(&lua, main).unwrap();
        let hyprland = crate::hyprland::Answering::new(true, &[]);
        let job = |apps| Job {
            colours: colours("Nord"),
            family: "sans-serif".into(),
            apps,
            reload: true,
        };
        put_all(home.path(), None, &job(only("")));
        assert_eq!(
            hyprland.asked(),
            ["j/getoption misc:disable_autoreload"],
            "only whether it reloads by itself"
        );
        put_all(home.path(), None, &job(only("hyprland")));
        put_all(home.path(), None, &job(only("hyprland")));
        assert_eq!(reloads(&hyprland), 2, "written, then as it was");
        put_all(home.path(), None, &job(only("")));
        assert!(!home.path().join("hypr/tonish.lua").exists());
        assert_eq!(fs::read_to_string(&lua).unwrap(), main);
        assert_eq!(reloads(&hyprland), 3, "for what it took back");
        put_all(home.path(), None, &job(only("")));
        assert_eq!(reloads(&hyprland), 3, "with nothing left");
    }

    /// Hyprland reads its config again by itself where a file of it
    /// changed, unless `misc:disable_autoreload` is set (its
    /// `CConfigWatcher`, 0.57.2): a reload asked as well would have it read
    /// the whole config twice, and run twice all it runs on load.
    #[test]
    fn a_hyprland_that_reloads_by_itself_is_asked_for_no_second_reload() {
        use crate::hyprland::{Answering, Value};
        let home = Folder::new("app-colours-autoreload");
        let lua = home.path().join("hypr/hyprland.lua");
        fs::create_dir_all(lua.parent().unwrap()).unwrap();
        fs::write(&lua, "require(\"conf.vanity\")\n").unwrap();
        let hyprland = Answering::new(true, &[("misc:disable_autoreload", Value::Bool(false))]);
        let job = |scheme, reload| Job {
            colours: colours(scheme),
            family: "sans-serif".into(),
            apps: only("hyprland"),
            reload,
        };
        put_all(home.path(), None, &job("Nord", false));
        put_all(home.path(), None, &job("Dracula", false));
        assert_eq!(
            reloads(&hyprland),
            0,
            "its config pointed at tonish.lua, then tonish.lua again"
        );
        put_all(home.path(), None, &job("Dracula", true));
        assert_eq!(
            reloads(&hyprland),
            1,
            "as colours apply asks, with nothing changed"
        );
        hyprland.set("misc:disable_autoreload", Value::Bool(true));
        put_all(home.path(), None, &job("Nord", false));
        assert_eq!(reloads(&hyprland), 2, "with its own reloads off");
    }

    /// Hyprland starts on its config the moment tonish.lua changes, and
    /// answers nothing until it has run it, which takes longer than tonish
    /// waits for an answer: asked only then whether it reloads by itself,
    /// it would seem not to, and tonish would have it read the config a
    /// second time.
    #[test]
    fn a_hyprland_busy_with_its_own_reload_is_asked_for_no_second_one() {
        use crate::hyprland::{Answering, Value};
        let home = Folder::new("app-colours-autoreload-busy");
        let lua = home.path().join("hypr/hyprland.lua");
        fs::create_dir_all(lua.parent().unwrap()).unwrap();
        fs::write(&lua, "require(\"conf.vanity\")\n").unwrap();
        let hyprland = Answering::new(true, &[("misc:disable_autoreload", Value::Bool(false))]);
        let job = |scheme| Job {
            colours: colours(scheme),
            family: "sans-serif".into(),
            apps: only("hyprland"),
            reload: false,
        };
        put_all(home.path(), None, &job("Nord"));
        hyprland.watch(&home.path().join("hypr/tonish.lua"));
        put_all(home.path(), None, &job("Dracula"));
        assert_eq!(reloads(&hyprland), 0);
    }

    /// Hyprland watches only the files it read: a tonish.lua that a pcall
    /// in its config found missing is read only by a reload.
    #[test]
    fn a_tonish_lua_hyprland_never_read_is_reloaded_for() {
        use crate::hyprland::{Answering, Value};
        let home = Folder::new("app-colours-autoreload-new");
        let hypr = home.path().join("hypr");
        fs::create_dir_all(hypr.join("conf")).unwrap();
        fs::write(hypr.join("hyprland.lua"), "require(\"conf.colors\")\n").unwrap();
        fs::write(
            hypr.join("conf/colors.lua"),
            "local ok, tonish = pcall(require, \"tonish\")\n",
        )
        .unwrap();
        let hyprland = Answering::new(true, &[("misc:disable_autoreload", Value::Bool(false))]);
        let job = Job {
            colours: colours("Nord"),
            family: "sans-serif".into(),
            apps: only("hyprland"),
            reload: false,
        };
        put_all(home.path(), None, &job);
        assert!(hypr.join("tonish.lua").is_file());
        assert_eq!(reloads(&hyprland), 1);
    }
}
