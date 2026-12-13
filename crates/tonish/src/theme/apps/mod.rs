//! The other apps' colours: tonish writes the scheme into a file of its own
//! for each app the settings turn on, points the app's own config at it
//! once, and tells a running app to read it again, as Noctalia did with its
//! templates. It happens on a thread of its own, which waits while the
//! colours stay as they are.
//!
//! Nothing comes back to the shell, which has nothing to draw for it:
//! what fails is logged.

mod btop;
mod cava;
mod edit;
mod gtk;
mod hyprland;
mod kitty;
mod lazygit;
mod qt;
mod render;
mod write;
mod yazi;

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;
use std::sync::{Condvar, Mutex, Once};

use tracing::{debug, info, warn};

use super::roles::{self, Roles};
use super::schemes::{Palette, Scheme};
use crate::config::AppColours;
use crate::sync::{self, lock};
use crate::{children, xdg};

/// Every role of both sides of the scheme, and which side the desktop
/// shows, which a template's `default` takes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Colours {
    pub(crate) dark: Roles,
    pub(crate) light: Roles,
    pub(crate) shows_light: bool,
}

/// What the thread is asked to do: put `colours` into each app `apps` turns
/// on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job {
    pub(crate) colours: Colours,
    pub(crate) apps: AppColours,
    /// Whether every app reloads, as `colours apply` has them, rather than
    /// only those whose files changed.
    pub(crate) reload: bool,
}

/// An app tonish colours.
struct App {
    /// As the settings name it, under `theme.apps`.
    name: &'static str,
    on: fn(&AppColours) -> bool,
    /// Its folders in the config home, one of which is there where the app
    /// is.
    folders: &'static [&'static str],
    put: fn(&mut Put),
    /// Tells the running app to read its colours again: none for an app
    /// that reads them only as it starts. An error says why it couldn't.
    reload: Option<fn() -> Result<(), String>>,
}

const APPS: [App; 8] = [
    gtk::APP,
    qt::APP,
    hyprland::APP,
    kitty::APP,
    btop::APP,
    cava::APP,
    yazi::APP,
    lazygit::APP,
];

/// The scheme's sides and the side shown, and the apps, as last asked, to
/// tell a change from the same asked again.
struct Asked {
    dark: Palette,
    light: Palette,
    shows_light: bool,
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
            apps: self.apps,
            reload,
        }
    }
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
static JOB: Mutex<Option<Job>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();

/// The apps the settings turn on take `scheme`'s colours, its light side
/// shown where `light`. Asked at every change of the settings and of the
/// scheme, it hands the thread a job only where the colours changed, which
/// compares every colour of the palette rather than the shell's theme
/// alone, or where an app was switched on. An app switched off is left as
/// it is.
pub(crate) fn ask(scheme: &Scheme, light: bool, apps: &AppColours) {
    let now = Asked {
        dark: scheme.dark.clone(),
        light: scheme.light.clone(),
        shows_light: light,
        apps: *apps,
    };
    let mut asked = lock(&ASKED);
    let wanted = asked.as_ref().is_none_or(|before| {
        (&before.dark, &before.light, before.shows_light) != (&now.dark, &now.light, light)
            || APPS.iter().any(|a| (a.on)(apps) && !(a.on)(&before.apps))
    });
    let job = (wanted && names(apps).next().is_some()).then(|| now.job(false));
    *asked = Some(now);
    drop(asked);
    if let Some(job) = job {
        hand(job);
    }
}

/// Every app that is on takes the colours last asked for again, makes the
/// edit of its config that was undone since, and reloads, as after the
/// user changed its config by hand. Returns the apps' names.
pub(crate) fn apply_now() -> Vec<&'static str> {
    let asked = lock(&ASKED);
    let Some(a) = asked.as_ref() else {
        return Vec::new();
    };
    let on: Vec<_> = names(&a.apps).collect();
    if !on.is_empty() {
        let job = a.job(true);
        drop(asked);
        hand(job);
    }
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
            Some(home) => put_all(&home, &job),
            None => warn!("cannot write the other apps' colours: no HOME"),
        }
    }
}

/// `job`, into the apps' folders in config home `home`.
fn put_all(home: &Path, job: &Job) {
    let mut written = Vec::new();
    for app in APPS.iter().filter(|a| (a.on)(&job.apps)) {
        if !app.folders.iter().any(|f| home.join(f).is_dir()) {
            debug!(app = app.name, "app missing, its colours skipped");
            continue;
        }
        let mut put = Put::new(app.name, home, &job.colours);
        (app.put)(&mut put);
        if put.wrote {
            written.push(app.name);
        } else {
            debug!(app = app.name, "app colours unchanged");
        }
        if !(put.wrote || put.edited || job.reload) {
            continue;
        }
        if let Some(Err(reason)) = app.reload.map(|reload| reload()) {
            debug!(app = app.name, "app not reloaded: {reason}");
        }
    }
    if !written.is_empty() {
        info!(apps = %written.join(", "), "app colours written");
    }
}

/// One app's colours being put in, which its module's `put` does through
/// this, so that every failure is logged alike, and what changed noted for
/// the reload.
pub(super) struct Put<'a> {
    app: &'static str,
    /// The config home, which the app's files are in.
    home: &'a Path,
    colours: &'a Colours,
    /// Whether a file of tonish's changed.
    wrote: bool,
    /// Whether the app's own config changed.
    edited: bool,
}

impl<'a> Put<'a> {
    pub(super) fn new(app: &'static str, home: &'a Path, colours: &'a Colours) -> Self {
        Self {
            app,
            home,
            colours,
            wrote: false,
            edited: false,
        }
    }

    /// `name`, a path in the config home.
    pub(super) fn path(&self, name: &str) -> std::path::PathBuf {
        self.home.join(name)
    }

    /// `template` with the colours filled in, or none, logged, where it
    /// names a colour there isn't.
    pub(super) fn render(&self, template: &str) -> Option<String> {
        match render::fill(template, self.colours) {
            Ok(text) => Some(text),
            Err(unknown) => {
                warn!(
                    app = self.app,
                    "an app's template names an unknown colour: {unknown}"
                );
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
        match write::write(path, &text) {
            Ok(wrote) => {
                self.wrote |= wrote;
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
        ask(&scheme, false, &kitty);
        assert!(taken().is_some());
        ask(&scheme, false, &kitty);
        assert_eq!(taken(), None);
        let red = renderer::Rgba::from_rgb(0xff, 0x00, 0x00, 1.0);
        scheme.dark.terminal.normal[1] = Some(red);
        ask(&scheme, false, &kitty);
        let job = taken().expect("asked for the new red");
        assert_eq!(job.colours.dark.get("terminal_normal_red"), Some(red));
    }

    /// Every template of every app fills with every role it names, so that
    /// each app writes its files, without a token left in them.
    #[test]
    fn every_app_s_templates_fill_and_write_its_files() {
        let home = Folder::new("app-colours-every");
        for (file, text) in [
            ("kitty/kitty.conf", ""),
            ("hypr/hyprland.lua", ""),
            ("lazygit/config.yml", "gui:\n"),
        ] {
            let path = home.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        for app in &APPS {
            for folder in app.folders {
                fs::create_dir_all(home.path().join(folder)).unwrap();
            }
        }
        let colours = colours("Nord");
        for app in &APPS {
            let mut put = Put::new(app.name, home.path(), &colours);
            (app.put)(&mut put);
            assert!(put.wrote, "{} wrote nothing", app.name);
        }
        let mut folders = vec![home.path().to_owned()];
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
            apps: AppColours {
                gtk: true,
                hyprland: true,
                ..only("")
            },
            reload: false,
        };
        put_all(home.path(), &job);
        assert!(home.path().join("gtk-3.0/tonish.css").is_file());
        assert!(!home.path().join("gtk-4.0").exists());
        assert!(!home.path().join("hypr").exists());
    }
}
