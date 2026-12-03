//! Profiles: sets of what the settings' window changes, each over the one
//! `config.luau` written by hand, one of them active at a time.
//!
//! The active profile's changes are `changes.luau`, where the window writes
//! and where an edit by hand applies at once, and the others wait in
//! `profiles/` beside it, a file each. The engine watches a set of files
//! fixed for the whole run, `changes.luau` among them, so a switch moves
//! the files rather than the watch: every profile living in `profiles/`
//! would have the engine watch a folder for no change anyone sees.
//!
//! A profile's name is its file's name, in characters safe in one, so that
//! no list of names is kept beside the files to disagree with them.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tracing::{info, warn};

use crate::changes::{self, Changes};

/// The profile there is before any other, which takes the changes the
/// settings made before there were profiles.
pub const DEFAULT: &str = "Default";
/// Beside the settings, the profiles that wait.
const FOLDER: &str = "profiles";
/// In the state folder: each folder of settings with its active profile,
/// a line each, `FOLDER<TAB>NAME`, so that a `--config` elsewhere keeps an
/// active profile of its own.
const STATE: &str = "profile";
const LONGEST: usize = 32;
const NO_STATE: &str = "there is no state folder to keep the active profile in";

/// What the settings' window asks of the profiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Switch(String),
    /// A copy of the active profile, switched to.
    New,
    Rename {
        from: String,
        to: String,
    },
    Delete(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profiles {
    /// The settings file's folder, which holds `changes.luau` and
    /// `profiles/`.
    folder: PathBuf,
    active: String,
    /// Where the active profile of each folder is kept, which a test names
    /// in a folder of its own; none where there is no state folder.
    state: Option<PathBuf>,
}

/// Whether `name` can name a profile, or what is wrong with it, as the
/// settings' window says it under the field.
///
/// `tonish msg` and the command line take a name as words, so a name with
/// a space at an end or two in a row would never reach the shell as it is,
/// and one that starts with `-` would reach clap as an option.
pub fn check(name: &str) -> Result<(), String> {
    let edge = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    if name.is_empty() {
        return Err("a name needs a letter or a digit".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("a name is {LONGEST} characters at most"));
    }
    if let Some(c) =
        (name.chars()).find(|&c| !(c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')))
    {
        return Err(format!(
            "a name takes letters, digits, spaces, - and _, not {c}"
        ));
    }
    if !edge(name.chars().next()) || !edge(name.chars().last()) {
        return Err("a name starts and ends with a letter or a digit".into());
    }
    if name.contains("  ") {
        return Err("a name has one space between its words".into());
    }
    Ok(())
}

impl Profiles {
    /// The profiles beside the settings file `config`, in the one active
    /// when tonish last ran, with a switch that was cut short finished.
    pub fn open(config: &Path) -> Self {
        let folder = (config.parent())
            .filter(|f| !f.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        // Absolute, as the state file names the folder whatever folder
        // tonish starts in.
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
        Self::at(folder, crate::xdg::state_file(STATE))
    }

    /// The profiles in `folder`, with its active profile kept in `state`.
    pub(crate) fn at(folder: PathBuf, state: Option<PathBuf>) -> Self {
        let mut p = Self {
            folder,
            active: DEFAULT.into(),
            state,
        };
        if let Some(name) = p.kept() {
            p.active = name;
        }
        p.finish();
        p
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    /// The file whose changes are the active profile's.
    pub fn changes_file(&self) -> PathBuf {
        self.folder.join(changes::FILE)
    }

    /// Where profile `name` waits while it is not active.
    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(FOLDER).join(format!("{name}.luau"))
    }

    /// Every profile, the active one first, then the others by name.
    pub fn names(&self) -> Vec<String> {
        std::iter::once(self.active.clone())
            .chain(self.others())
            .collect()
    }

    /// The profiles that wait, by name: the files in `profiles/` whose
    /// names can name one.
    pub fn others(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.folder.join(FOLDER)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = (entries.flatten())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "luau"))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
            .filter(|n| check(n).is_ok() && n.to_lowercase() != self.active.to_lowercase())
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// The profile named `name`, as its own name is written, which may
    /// differ in case.
    pub fn find(&self, name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        (self.names().into_iter()).find(|n| n.to_lowercase() == lower)
    }

    /// The first of "Profile 2", "Profile 3" and on that names none yet.
    pub fn next_name(&self) -> String {
        (2..)
            .map(|i| format!("Profile {i}"))
            .find(|n| self.find(n).is_none())
            .expect("the numbers run out after the profiles do")
    }

    /// The active profile's name as kept for this folder.
    fn kept(&self) -> Option<String> {
        let lines = crate::xdg::read_lines(self.state.as_deref()?);
        let folder = self.folder.to_string_lossy();
        // From the end: a name holds no tab, where a folder may.
        let name = (lines.iter())
            .filter_map(|l| l.rsplit_once('\t'))
            .find(|(f, _)| *f == folder)
            .map(|(_, name)| name.to_owned())?;
        match check(&name) {
            Ok(()) => Some(name),
            Err(e) => {
                warn!(profile = %name, "the profile kept as active can name none, so Default is active: {e}");
                None
            }
        }
    }

    /// Keeps `name` as this folder's active profile, for the next start.
    fn remember(&self, name: &str) -> Result<(), String> {
        let state = self.state.as_deref().ok_or(NO_STATE)?;
        let folder = self.folder.to_string_lossy();
        let mut lines: Vec<String> = (crate::xdg::read_lines(state).into_iter())
            .filter(|l| l.rsplit_once('\t').is_none_or(|(f, _)| f != folder))
            .collect();
        lines.push(format!("{folder}\t{name}"));
        crate::xdg::write_lines(state, &lines).map_err(|e| format!("{}: {e}", state.display()))
    }

    /// The active profile's file, still in `profiles/`, is a switch to it
    /// cut short, which the rename that ends a switch finishes. What that
    /// rename goes over is safe in `profiles/` already: the profile the
    /// switch came from, which it kept there first, or, cut short before
    /// the new name was kept, the same changes.
    fn finish(&self) {
        let waiting = self.file(&self.active);
        if !waiting.exists() {
            return;
        }
        match fs::rename(&waiting, self.changes_file()) {
            Ok(()) => {
                info!(profile = %self.active, "finished a switch of profile that was cut short")
            }
            Err(e) => {
                warn!(profile = %self.active, "cannot finish a switch of profile cut short: {e}")
            }
        }
    }

    /// Makes `to` the active profile, in an order that a crash at any step
    /// loses no profile to: the active profile's changes are kept in
    /// `profiles/` first, then the new name, and last the new profile goes
    /// over `changes.luau` in one rename. Cut short after its name was kept,
    /// the switch is finished at the next start.
    pub fn switch(&mut self, to: &str) -> Result<(), String> {
        let to = self.find(to).ok_or_else(|| self.missing(to))?;
        if to == self.active {
            return Ok(());
        }
        // Without a state folder, the next start would be in the profile
        // switched from, and take the copy kept in `profiles/` for a switch
        // to it cut short, over the changes made since.
        if self.state.is_none() {
            return Err(NO_STATE.into());
        }
        let was = self.file(&self.active);
        copy(&self.changes_file(), &was)?;
        let brought = self.remember(&to).and_then(|()| {
            let file = self.file(&to);
            fs::rename(&file, self.changes_file()).map_err(|e| format!("{}: {e}", file.display()))
        });
        if let Err(e) = brought {
            // Back as it was, so that the next start doesn't take a switch
            // that never happened for one cut short. Where the name kept
            // can't be put back, the copy stays, since the next start may
            // be in the profile switched to, and the copy is then the only
            // one of the profile switched from.
            if self.remember(&self.active).is_ok() {
                let _ = fs::remove_file(&was);
            }
            return Err(e);
        }
        info!(profile = %to, "profile switched");
        self.active = to;
        Ok(())
    }

    /// What says that `name` names no profile, and which do.
    pub fn missing(&self, name: &str) -> String {
        format!(
            "there is no profile {name}; the profiles are {}",
            self.names().join(", ")
        )
    }

    /// Whether `name` can name a profile beside the others, all but
    /// `renaming`, the one it would rename, as its name is written, or
    /// what is wrong with it.
    pub fn free(&self, name: &str, renaming: Option<&str>) -> Result<(), String> {
        check(name)?;
        match self.find(name) {
            Some(there) if renaming != Some(there.as_str()) => {
                Err(format!("there is a profile {there} already"))
            }
            _ => Ok(()),
        }
    }

    /// A profile named `name`, with the active profile's changes, which
    /// waits until it is switched to.
    pub fn create(&self, name: &str) -> Result<(), String> {
        self.free(name, None)?;
        copy(&self.changes_file(), &self.file(name))?;
        info!(profile = %name, "profile made");
        Ok(())
    }

    /// Names profile `from` `to`: its file, or, for the active one, which
    /// has none, the name kept.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let from = self.find(from).ok_or_else(|| self.missing(from))?;
        self.free(to, Some(&from))?;
        if from == self.active {
            self.remember(to)?;
            self.active = to.to_owned();
        } else {
            let file = self.file(&from);
            fs::rename(&file, self.file(to)).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        info!(profile = %to, was = %from, "profile renamed");
        Ok(())
    }

    /// Deletes profile `name`, which may not be the active one: its file
    /// goes, and with it its changes, while the active one's are what the
    /// settings' window shows.
    pub fn delete(&self, name: &str) -> Result<(), String> {
        let name = self.find(name).ok_or_else(|| self.missing(name))?;
        if name == self.active {
            return Err("the active profile can't be deleted".into());
        }
        let file = self.file(&name);
        fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        info!(profile = %name, "profile deleted");
        Ok(())
    }
}

/// `from`'s text to `to`, through a file beside it and a rename, so that a
/// crash leaves `to` whole or as it was, never half written; a missing
/// `from` as no changes.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let text = match fs::read_to_string(from) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => Changes::default().luau(),
        Err(e) => return Err(format!("{}: {e}", from.display())),
    };
    let fail = |e: std::io::Error| format!("{}: {e}", to.display());
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(fail)?;
    }
    // Not a `.luau`, so that it is never taken for a profile.
    let new = to.with_extension("luau.new");
    fs::write(&new, text).map_err(fail)?;
    fs::rename(&new, to).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// The profiles of `folder`, with their active one kept in it too.
    fn open(folder: &Folder) -> Profiles {
        Profiles::at(folder.path().into(), Some(folder.path().join("state")))
    }

    /// `text` in `file`, a path in `folder`.
    fn put(folder: &Folder, file: &str, text: &str) {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// What `file`, a path in `folder`, holds, where it is.
    fn held(folder: &Folder, file: &str) -> Option<String> {
        fs::read_to_string(folder.path().join(file)).ok()
    }

    /// The files in `profiles/`, by name.
    fn waiting(folder: &Folder) -> Vec<String> {
        let mut names: Vec<String> = (fs::read_dir(folder.path().join(FOLDER)).unwrap())
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    const HOME: &str = "return { border = 1 }";
    const WORK: &str = "return { border = 2 }";

    /// Default's changes in `changes.luau`, and Work waiting.
    fn default_and_work(name: &str) -> Folder {
        let folder = Folder::new(name);
        put(&folder, "changes.luau", HOME);
        put(&folder, "profiles/Work.luau", WORK);
        folder
    }

    /// Each profile's changes stay its own across switches there and back,
    /// and the next start is in the profile switched to.
    #[test]
    fn a_switch_keeps_the_old_profile_and_brings_in_the_new() {
        let folder = default_and_work("profiles-switch");
        let mut p = open(&folder);
        assert_eq!(p.active(), DEFAULT);
        p.switch("Work").unwrap();
        assert_eq!(p.active(), "Work");
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(WORK));
        assert_eq!(
            held(&folder, "profiles/Default.luau").as_deref(),
            Some(HOME)
        );
        assert_eq!(open(&folder).active(), "Work");
        p.switch("Default").unwrap();
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(HOME));
        assert_eq!(held(&folder, "profiles/Work.luau").as_deref(), Some(WORK));
        assert_eq!(open(&folder).active(), DEFAULT);
    }

    /// `profiles/` holds the others alone, whatever was switched, made or
    /// renamed, and nothing left half written.
    #[test]
    fn the_active_profile_lives_only_in_changes_luau() {
        let folder = default_and_work("profiles-alone");
        let mut p = open(&folder);
        p.create("Home").unwrap();
        p.switch("Home").unwrap();
        p.rename("Home", "House").unwrap();
        p.switch("Work").unwrap();
        assert_eq!(waiting(&folder), ["Default.luau", "House.luau"]);
        assert_eq!(p.names(), ["Work", "Default", "House"]);
        // A file of the active profile's name, or one that names none,
        // is no other profile.
        put(&folder, "profiles/work.luau", HOME);
        put(&folder, "profiles/-x.luau", HOME);
        put(&folder, "profiles/notes.txt", HOME);
        assert_eq!(p.others(), ["Default", "House"]);
    }

    /// A start finishes a switch that stopped after the new name was kept,
    /// and undoes nothing of one that stopped before it.
    #[test]
    fn a_switch_cut_short_is_finished_at_start() {
        let folder = default_and_work("profiles-cut-short");
        let p = open(&folder);
        // Cut short before the rename.
        copy(&p.changes_file(), &p.file(DEFAULT)).unwrap();
        p.remember("Work").unwrap();
        let p = open(&folder);
        assert_eq!(p.active(), "Work");
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(WORK));
        assert_eq!(waiting(&folder), ["Default.luau"]);
        // Cut short before the name: what goes over `changes.luau` is the
        // same changes.
        copy(&p.changes_file(), &p.file("Work")).unwrap();
        let p = open(&folder);
        assert_eq!(p.active(), "Work");
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(WORK));
        assert_eq!(waiting(&folder), ["Default.luau"]);
    }

    /// Without a state folder, the next start couldn't tell which profile
    /// is in `changes.luau`, so nothing is moved.
    #[test]
    fn a_switch_with_nowhere_to_keep_the_name_changes_nothing() {
        let folder = default_and_work("profiles-no-state");
        let mut p = Profiles::at(folder.path().into(), None);
        assert!(p.switch("Work").is_err());
        assert_eq!(p.active(), DEFAULT);
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(HOME));
        assert_eq!(waiting(&folder), ["Work.luau"]);
    }

    /// Two folders of settings, as `--config` names another, keep an active
    /// profile each in the one state file.
    #[test]
    fn each_folder_of_settings_keeps_its_own_active_profile() {
        let one = default_and_work("profiles-folder-one");
        let two = default_and_work("profiles-folder-two");
        let state = one.path().join("state");
        let at = |f: &Folder| Profiles::at(f.path().into(), Some(state.clone()));
        at(&one).switch("Work").unwrap();
        assert_eq!(at(&two).active(), DEFAULT);
        at(&two).switch("Work").unwrap();
        at(&one).switch("Default").unwrap();
        assert_eq!((at(&one).active(), at(&two).active()), (DEFAULT, "Work"));
    }

    #[test]
    fn a_name_breaking_the_rules_is_refused_saying_why() {
        for name in ["Work", "Work 2", "my-profile_1", "Ärger", &"x".repeat(32)] {
            assert_eq!(check(name), Ok(()), "{name}");
        }
        let says = |name: &str| check(name).unwrap_err();
        assert_eq!(says(""), "a name needs a letter or a digit");
        assert_eq!(says(&"x".repeat(33)), "a name is 32 characters at most");
        assert_eq!(
            says("../Work"),
            "a name takes letters, digits, spaces, - and _, not ."
        );
        for name in [" Work", "Work ", "-Work", "Work_"] {
            assert_eq!(
                says(name),
                "a name starts and ends with a letter or a digit"
            );
        }
        assert_eq!(says("Work  2"), "a name has one space between its words");
        let folder = default_and_work("profiles-rules");
        let mut p = open(&folder);
        assert!(p.create("a/b").is_err());
        assert!(p.rename("Work", "a/b").is_err());
        assert_eq!(waiting(&folder), ["Work.luau"]);
    }

    #[test]
    fn names_are_unique_ignoring_case() {
        let folder = default_and_work("profiles-case");
        let mut p = open(&folder);
        let taken = Err("there is a profile Work already".to_owned());
        assert_eq!(p.create("work"), taken);
        assert_eq!(p.rename("Default", "WORK"), taken);
        assert_eq!(p.free("work", Some("Work")), Ok(()), "itself");
        // Found as typed, and kept as written.
        p.switch("WORK").unwrap();
        assert_eq!(p.active(), "Work");
        p.rename("default", "DEFAULT").unwrap();
        assert_eq!(waiting(&folder), ["DEFAULT.luau"]);
    }

    /// The active profile's name is kept in the state folder, as it has no
    /// file; another's is its file's.
    #[test]
    fn a_rename_moves_the_file_or_for_the_active_one_the_name_kept() {
        let folder = default_and_work("profiles-rename");
        let mut p = open(&folder);
        p.rename("Default", "Home").unwrap();
        p.rename("Work", "Office").unwrap();
        assert_eq!(p.names(), ["Home", "Office"]);
        assert_eq!(open(&folder).active(), "Home");
        assert_eq!(held(&folder, "profiles/Office.luau").as_deref(), Some(WORK));
        let missing = "there is no profile Work; the profiles are Home, Office";
        assert_eq!(p.rename("Work", "Job"), Err(missing.into()));
    }

    #[test]
    fn the_active_profile_cannot_be_deleted() {
        let folder = default_and_work("profiles-delete");
        let p = open(&folder);
        let refused = Err("the active profile can't be deleted".to_owned());
        assert_eq!(p.delete("default"), refused);
        assert_eq!(held(&folder, "changes.luau").as_deref(), Some(HOME));
        p.delete("Work").unwrap();
        assert_eq!(p.names(), [DEFAULT]);
        assert!(waiting(&folder).is_empty());
    }

    /// A new profile is a copy of the active one's changes, and its name
    /// counts on from 2, past those taken.
    #[test]
    fn a_new_profile_copies_the_active_one_under_the_next_free_name() {
        let folder = default_and_work("profiles-new");
        let mut p = open(&folder);
        assert_eq!(p.next_name(), "Profile 2");
        p.create("Profile 2").unwrap();
        p.rename("Work", "profile 3").unwrap();
        assert_eq!(p.next_name(), "Profile 4");
        let copied = held(&folder, "profiles/Profile 2.luau");
        assert_eq!(copied.as_deref(), Some(HOME));
        assert_eq!(p.active(), DEFAULT, "not active until switched to");
    }
}
