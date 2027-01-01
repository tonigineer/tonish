//! The apps, as their desktop files describe them, and finding them by
//! what is typed.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use crate::sync::lock;
use tracing::{debug, info};

/// An app, as its desktop file has it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct App {
    pub name: String,
    /// What says more of it under its name: its generic name or comment.
    pub about: String,
    pub exec: String,
    pub terminal: bool,
    /// As its desktop file names it, a theme's name or a path.
    pub icon: String,
    /// The class its windows have, where its desktop file says, which is
    /// how a window is told to be the app's.
    pub wm_class: String,
    /// Its desktop file's id, without `.desktop`, by which a notification's
    /// `desktop-entry` names it.
    pub id: String,
    /// Its name, and everything else it is found by, in lower case once
    /// rather than at every key.
    lower: String,
    more: String,
}

impl App {
    /// How well it matches `q`, as [`rank`] has it.
    pub(super) fn rank(&self, q: &str, loose: bool) -> Option<u32> {
        rank(&self.lower, q, loose, || {
            self.more.split_whitespace().any(|w| w.starts_with(q))
        })
    }
}

/// The apps read last, and every folder they were read from with the time
/// it last changed, by which the next open tells whether to read them all
/// again. Installing or removing an app adds or removes a file, which
/// changes its folder's time; a desktop file edited in place is read again
/// only once something else in its folder changes.
struct Read {
    folders: Vec<(PathBuf, Option<SystemTime>)>,
    apps: Arc<[App]>,
}

static READ: Mutex<Option<Read>> = Mutex::new(None);

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The apps to show on this desktop, by name, as read before where no
/// folder has changed since.
pub(crate) fn all() -> Arc<[App]> {
    let mut read = lock(&READ);
    let folders = folders();
    let same = read.as_ref().is_some_and(|r| {
        // The top folders count even when they are not there, since one
        // made later is one to read.
        folders
            .iter()
            .all(|f| r.folders.iter().any(|(g, _)| g == f))
            && (r.folders.iter()).all(|(f, t)| changed(f) == *t)
    });
    if !same {
        let started = Instant::now();
        let new = read_all(&folders, &desktops());
        info!(apps = new.apps.len(), took = ?started.elapsed(), "apps read");
        *read = Some(new);
    } else {
        debug!("apps as read before");
    }
    read.as_ref()
        .map_or_else(|| Arc::from([]), |r| r.apps.clone())
}

/// The desktops the session runs, which a desktop file can show its app
/// on only, or not on.
fn desktops() -> Vec<String> {
    (std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
        .split(':')
        .filter(|d| !d.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The folders desktop files are in, the user's first, which hide the
/// system's of the same name.
fn folders() -> Vec<PathBuf> {
    (crate::xdg::data_folders().iter())
        .map(|d| d.join("applications"))
        .collect()
}

fn read_all(folders: &[PathBuf], desktops: &[String]) -> Read {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    let mut walked = Vec::new();
    for folder in folders {
        let mut files = Vec::new();
        walk(folder, &mut files, &mut walked);
        for file in files {
            // The desktop file's id, as the spec makes it of its path below
            // the folder, by which one hides another.
            let Ok(rel) = file.strip_prefix(folder) else {
                continue;
            };
            let id = rel.to_string_lossy().replace('/', "-");
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            if let Some(mut app) = parse(&text, desktops) {
                app.id = id.strip_suffix(".desktop").unwrap_or(&id).to_owned();
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.lower.cmp(&b.lower));
    Read {
        folders: walked,
        apps: apps.into(),
    }
}

/// The desktop files under `dir` into `files`, and every folder looked in,
/// there or not, with its time into `walked`.
fn walk(dir: &Path, files: &mut Vec<PathBuf>, walked: &mut Vec<(PathBuf, Option<SystemTime>)>) {
    walked.push((dir.to_owned(), changed(dir)));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&path, files, walked);
        } else if path.extension().is_some_and(|e| e == "desktop") {
            files.push(path);
        }
    }
}

/// The app a desktop file describes, if it is one to show on `desktops`.
pub(super) fn parse(text: &str, desktops: &[String]) -> Option<App> {
    let mut entry = false;
    let mut get = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            entry = line == "[Desktop Entry]";
            continue;
        }
        if !entry || line.starts_with('#') {
            continue;
        }
        // The first of a key wins, and the localised ones, Name[de] and
        // the like, are other keys.
        if let Some((k, v)) = line.split_once('=') {
            get.entry(k.trim()).or_insert(v.trim());
        }
    }
    let yes = |k: &str| get.get(k).is_some_and(|v| *v == "true");
    let on = |k: &str| {
        get.get(k).map(|v| {
            v.split(';')
                .any(|d| !d.is_empty() && desktops.contains(&d.to_lowercase()))
        })
    };
    if get.get("Type") != Some(&"Application")
        || yes("NoDisplay")
        || yes("Hidden")
        || on("OnlyShowIn") == Some(false)
        || on("NotShowIn") == Some(true)
    {
        return None;
    }
    let name = get.get("Name")?.to_string();
    let exec = strip_codes(get.get("Exec")?);
    let about =
        (get.get("GenericName").or(get.get("Comment"))).map_or(String::new(), |s| s.to_string());
    let keywords = get
        .get("Keywords")
        .map_or(String::new(), |s| s.replace(';', " "));
    Some(App {
        lower: name.to_lowercase(),
        more: format!("{about} {keywords} {exec}").to_lowercase(),
        name,
        about,
        exec,
        terminal: yes("Terminal"),
        icon: get.get("Icon").map_or(String::new(), |s| s.to_string()),
        wm_class: (get.get("StartupWMClass")).map_or(String::new(), |s| s.to_string()),
        id: String::new(),
    })
}

/// The command without the field codes for files and URLs, which a
/// launcher with none to give leaves out, and with `%%` a `%`.
fn strip_codes(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
        } else if chars.next() == Some('%') {
            out.push('%');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The apps that match `query`, best first: by their name's start, a
/// word's start in it, anywhere in it, in what else describes them, or,
/// where `loose`, its letters in order. Among equals, the one that counts
/// most in `uses`, by its id, then the shorter name: use never puts a worse
/// match first, so that typing a name finds that name first.
pub(super) fn matching(
    apps: &[App],
    query: &str,
    uses: &HashMap<String, f32>,
    loose: bool,
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u32, usize)> = (apps.iter().enumerate())
        .filter_map(|(i, a)| Some((a.rank(&q, loose)?, i)))
        .collect();
    let used = |i: usize| uses.get(&apps[i].id).copied().unwrap_or(0.0);
    scored.sort_by(|&(sa, a), &(sb, b)| {
        (sa.cmp(&sb))
            .then(used(b).total_cmp(&used(a)))
            .then(apps[a].name.len().cmp(&apps[b].name.len()))
            .then(a.cmp(&b))
    });
    scored.into_iter().map(|(_, i)| i).collect()
}

/// How well something of the name `name` matches `q`, both in lower case,
/// from 0, the best: by its name whole, its start, a word's start in it, or
/// anywhere in it; by what else describes it, as `described` tells; or,
/// where `loose`, by its name's letters in order.
pub(super) fn rank(
    name: &str,
    q: &str,
    loose: bool,
    described: impl FnOnce() -> bool,
) -> Option<u32> {
    if name == q {
        Some(0)
    } else if name.starts_with(q) {
        Some(1)
    } else if name.split_whitespace().any(|w| w.starts_with(q)) {
        Some(2)
    } else if name.contains(q) {
        Some(3)
    } else if described() {
        Some(4)
    } else if loose && in_order(name, q) {
        Some(5)
    } else {
        None
    }
}

/// The app a window of `class` of process `pid` is of, by its place in
/// `apps`: found by the class its desktop file says its windows have, by its
/// name, or by the program the process runs, as the sound finds an app's. A
/// browser such as Zen has the class "zen", the program "zen-bin" and the
/// icon "zen-browser", none of them the others.
pub(crate) fn of_window(apps: &[App], class: &str, pid: i64) -> Option<usize> {
    let lower = class.to_lowercase();
    let exe = std::fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .and_then(|p| Some(p.file_name()?.to_str()?.to_lowercase()))
        .filter(|_| pid > 0)
        .unwrap_or_default();
    let program = |exec: &str| {
        let first = exec.split_whitespace().next().unwrap_or_default();
        (Path::new(first).file_name())
            .and_then(|f| f.to_str())
            .unwrap_or_default()
            .to_lowercase()
    };
    // A window may name no class, as many a desktop file names none.
    let classed = !lower.is_empty();
    // By its name before its program: a game's shortcut runs Steam's
    // program too, with its own icon.
    let tries: [&dyn Fn(&App) -> bool; 5] = [
        &|a| classed && a.wm_class.eq_ignore_ascii_case(class),
        &|a| classed && (a.lower == lower || a.icon.to_lowercase() == lower),
        &|a| !exe.is_empty() && program(&a.exec) == exe,
        &|a| classed && program(&a.exec) == lower,
        &|a| {
            let p = program(&a.exec);
            p.len() > 2 && lower.starts_with(&p)
        },
    ];
    tries.iter().find_map(|t| apps.iter().position(t))
}

/// Whether `q`'s letters are in `name` in order, each at the start of a
/// word or right after the one before, as "lw" is in "libreoffice writer":
/// any letters anywhere match far too much.
fn in_order(name: &str, q: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    let start = |i: usize| i == 0 || !name[i - 1].is_alphanumeric();
    let mut last: Option<usize> = None;
    for c in q.chars().filter(|c| !c.is_whitespace()) {
        let from = last.map_or(0, |l| l + 1);
        let next = (from..name.len())
            .find(|&i| name[i] == c && (start(i) || last.is_some_and(|l| i == l + 1)));
        match next {
            Some(i) => last = Some(i),
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn entry(lines: &str) -> String {
        format!("[Desktop Entry]\nType=Application\n{lines}")
    }

    fn app(name: &str) -> App {
        let mut app = parse(&entry(&format!("Name={name}\nExec={name}")), &[]).unwrap();
        app.id = name.to_lowercase();
        app
    }

    /// The names of `apps` that match `q`, best first, with these uses, by
    /// id, and loose matching on.
    fn found<'a>(apps: &'a [App], q: &str, uses: &[(&str, f32)]) -> Vec<&'a str> {
        let uses = uses.iter().map(|&(id, n)| (id.to_owned(), n)).collect();
        (matching(apps, q, &uses, true).into_iter())
            .map(|i| apps[i].name.as_str())
            .collect()
    }

    #[test]
    fn a_desktop_file_gives_its_name_command_and_what_says_more() {
        let text = entry(
            "Name=Files\nName[de]=Dateien\nGenericName=File Manager\nComment=Browse\n\
             Exec=nautilus --new-window %U\nIcon=org.gnome.Nautilus\nTerminal=false\n\
             [Desktop Action new]\nName=New Window\nExec=other",
        );
        let app = parse(&text, &[]).unwrap();
        assert_eq!(app.name, "Files");
        assert_eq!(app.about, "File Manager");
        assert_eq!(app.exec, "nautilus --new-window");
        assert_eq!(app.icon, "org.gnome.Nautilus");
        assert!(!app.terminal);
        let comment = parse(&entry("Name=A\nComment=Says more\nExec=a"), &[]).unwrap();
        assert_eq!(comment.about, "Says more");
    }

    #[test]
    fn what_is_not_an_app_to_show_here_is_left_out() {
        let here = ["hyprland".to_owned()];
        let none = |lines: &str| parse(&entry(lines), &here).is_none();
        assert!(none("Name=A\nExec=a\nNoDisplay=true"));
        assert!(none("Name=A\nExec=a\nHidden=true"));
        assert!(none("Name=A\nExec=a\nOnlyShowIn=GNOME;KDE;"));
        assert!(none("Name=A\nExec=a\nNotShowIn=Hyprland;"));
        assert!(none("Name=A"));
        assert!(none("Exec=a"));
        assert!(parse("[Desktop Entry]\nType=Link\nName=A\nExec=a", &here).is_none());
        assert!(!none("Name=A\nExec=a\nOnlyShowIn=Hyprland;"));
        assert!(!none("Name=A\nExec=a\nNotShowIn=GNOME;"));
    }

    #[test]
    fn field_codes_go_and_a_double_percent_is_one() {
        assert_eq!(strip_codes("app %f --x %% %U  -y"), "app --x % -y");
        assert_eq!(strip_codes("app %"), "app");
    }

    #[test]
    fn matches_come_best_first() {
        let apps: Vec<App> = [
            "LibreOffice Writer",
            "Firefox",
            "Fire",
            "Bonfire",
            "Text Editor",
            "Firewall",
        ]
        .map(app)
        .into();
        let names = |q: &str| found(&apps, q, &[]);
        assert_eq!(names("fire"), ["Fire", "Firefox", "Firewall", "Bonfire"]);
        assert_eq!(names("edit"), ["Text Editor"]);
        assert_eq!(names("lw"), ["LibreOffice Writer"]);
        assert_eq!(names("  "), Vec::<&str>::new());
        assert_eq!(names("zz"), Vec::<&str>::new());
    }

    #[test]
    fn an_app_is_found_by_its_keywords_and_what_says_more() {
        let a = parse(
            &entry("Name=Kitty\nComment=Fast terminal\nKeywords=shell;tty;\nExec=kitty"),
            &[],
        )
        .unwrap();
        let none = HashMap::new();
        assert_eq!(matching(std::slice::from_ref(&a), "tty", &none, true), [0]);
        assert_eq!(matching(&[a], "term", &none, true), [0]);
    }

    /// By its name before its program, which a game's shortcut shares with
    /// Steam. The process is the test's own, whose program is known.
    #[test]
    fn a_window_s_app_is_found_by_its_class_its_program_or_its_name() {
        let own = std::env::current_exe().unwrap();
        let apps: Vec<App> = [
            "Name=Steam\nExec=/usr/bin/steam %U\nIcon=steam".to_owned(),
            "Name=Portal\nExec=steam steam://rungameid/400\nIcon=steam_icon_400".to_owned(),
            "Name=Zen Browser\nExec=/opt/zen/zen-bin\nIcon=zen-browser\nStartupWMClass=zen"
                .to_owned(),
            "Name=Files\nExec=nautilus --new-window\nIcon=org.gnome.Nautilus".to_owned(),
            format!("Name=Own\nExec={}", own.display()),
        ]
        .map(|lines| parse(&entry(&lines), &[]).unwrap())
        .into();
        let found = |class: &str, pid: i64| of_window(&apps, class, pid).map(|i| &*apps[i].name);
        for (class, name) in [
            ("Zen", "Zen Browser"),
            ("portal", "Portal"),
            ("steam_icon_400", "Portal"),
            ("org.gnome.Nautilus", "Files"),
            ("nautilus", "Files"),
            ("steamwebhelper", "Steam"),
        ] {
            assert_eq!(found(class, 0), Some(name), "{class}");
        }
        let pid = i64::from(std::process::id());
        assert_eq!(found("unheard-of", pid), Some("Own"));
        assert_eq!(found("unheard-of", 0), None);
        assert_eq!(found("", 0), None, "no app is without a name");
    }

    #[test]
    fn among_equal_matches_the_more_used_comes_first() {
        let apps: Vec<App> = ["Firewall", "Firefox", "Fire"].map(app).into();
        assert_eq!(found(&apps, "fi", &[]), ["Fire", "Firefox", "Firewall"]);
        let used = [("firewall", 3.0), ("firefox", 0.5)];
        assert_eq!(found(&apps, "fi", &used), ["Firewall", "Firefox", "Fire"]);
    }

    /// So that typing an app's name finds that app first, however much
    /// another that only holds the word is used.
    #[test]
    fn use_never_puts_a_worse_match_first() {
        let apps: Vec<App> = ["Bonfire", "Firefox"].map(app).into();
        let used = [("bonfire", 100.0)];
        assert_eq!(found(&apps, "fire", &used), ["Firefox", "Bonfire"]);
    }

    #[test]
    fn without_loose_matching_letters_in_order_find_nothing() {
        let apps: Vec<App> = ["LibreOffice Writer", "Files"].map(app).into();
        let none = HashMap::new();
        assert_eq!(matching(&apps, "lw", &none, true), [0]);
        assert_eq!(matching(&apps, "lw", &none, false), Vec::<usize>::new());
        assert_eq!(matching(&apps, "libre", &none, false), [0]);
    }

    #[test]
    fn letters_in_order_count_only_at_words_or_together() {
        assert!(in_order("libreoffice writer", "lw"));
        assert!(in_order("libreoffice writer", "libw"));
        assert!(!in_order("libreoffice writer", "lr"));
        assert!(!in_order("files", "fz"));
    }

    #[test]
    fn the_users_app_hides_the_systems_of_the_same_id_and_a_change_is_read_again() {
        let folder = Folder::new("launcher-apps");
        let (user, system) = (folder.path().join("user"), folder.path().join("system"));
        std::fs::create_dir_all(system.join("sub")).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        let write = |dir: &Path, file: &str, name: &str| {
            std::fs::write(dir.join(file), entry(&format!("Name={name}\nExec=x"))).unwrap();
        };
        write(&system, "a.desktop", "System A");
        write(&system.join("sub"), "b.desktop", "B");
        write(&user, "a.desktop", "User A");
        std::fs::write(system.join("notes.txt"), "").unwrap();
        let folders = [user.clone(), system.clone()];
        let read = read_all(&folders, &[]);
        let names: Vec<&str> = read.apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["B", "User A"]);
        // Every folder looked in, so that a new file in any of them shows.
        let walked: Vec<&Path> = read.folders.iter().map(|(f, _)| f.as_path()).collect();
        assert_eq!(
            walked,
            [user.as_path(), system.as_path(), &system.join("sub")]
        );
        assert!(read.folders.iter().all(|(f, t)| changed(f) == *t));
    }
}
