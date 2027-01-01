//! The open windows the launcher finds beside the apps, and how the two are
//! listed together.

use super::apps::{self, App};
use super::state::Found;
use crate::config::{WindowLine, WindowList};
use crate::hyprland::{Client, Desktop, short};

/// A window open as the launcher opened.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OpenWindow {
    pub client: Client,
    /// Its app, by its place among the launcher's: none without a desktop
    /// file, and the window then goes by its class.
    pub app: Option<usize>,
    /// Its app's name and icon.
    pub name: String,
    pub icon: String,
    /// Its workspace's number, which its keys go by, whatever it is named;
    /// or, for one without, its name, a special one's without `special:`.
    pub workspace: String,
    /// It has the focus, on a workspace in sight. On an empty workspace,
    /// Hyprland still counts the window used last as the focused one, which
    /// is then one to go back to.
    pub here: bool,
    /// Its app's name and its title in lower case, as an app's are.
    lower: String,
    title: String,
}

impl OpenWindow {
    /// Its first line and its second, as `line` picks between its title and
    /// its app.
    pub fn lines(&self, line: WindowLine) -> (&str, &str) {
        let title = match self.client.title.trim() {
            "" => &self.name,
            title => title,
        };
        match line {
            WindowLine::Title => (title, &self.name),
            WindowLine::App => (&self.name, title),
        }
    }

    /// Where it is, for its pill.
    pub fn place(&self) -> String {
        let here = if self.here { "here · " } else { "" };
        format!("{here}{}", self.workspace)
    }
}

/// The windows of `desktop`, the one used last first and the one with the
/// focus last, each with its app from `apps`.
pub(super) fn read(desktop: &Desktop, apps: &[App]) -> Vec<OpenWindow> {
    let shown = (desktop.focused()).and_then(|m| Some(desktop.shown_on(&m.name)?.id));
    let mut windows: Vec<OpenWindow> = (desktop.clients.iter())
        .filter(|c| !(c.class.trim().is_empty() && c.title.trim().is_empty()))
        .map(|c| {
            let app = apps::of_window(apps, &c.class, c.pid);
            let (name, icon) = match app {
                Some(i) => (apps[i].name.clone(), apps[i].icon.clone()),
                None => (c.class.clone(), c.class.to_lowercase()),
            };
            OpenWindow {
                app,
                workspace: (desktop.workspace(c.workspace))
                    .filter(|w| w.id <= 0)
                    .map_or_else(|| c.workspace.to_string(), |w| short(&w.name).to_owned()),
                here: c.focus == 0 && shown.is_none_or(|id| id == c.workspace),
                lower: name.to_lowercase(),
                title: c.title.to_lowercase(),
                name,
                icon,
                client: c.clone(),
            }
        })
        .collect();
    windows.sort_by_key(|w| (w.here, w.client.focus));
    windows
}

/// The windows that match `q`, in lower case, by their places, best first,
/// each with its rank among [`apps::rank`]'s: by its app's name as the app
/// itself, and by its title as an app by what else describes it. All of
/// them for an empty `q`. The window with the focus only where `current`.
pub(super) fn matching(
    windows: &[OpenWindow],
    q: &str,
    loose: bool,
    current: bool,
) -> Vec<(u32, usize)> {
    let mut ranked: Vec<(u32, usize)> = (windows.iter().enumerate())
        .filter(|(_, w)| current || !w.here)
        .filter_map(|(i, w)| {
            let rank = if q.is_empty() {
                0
            } else {
                apps::rank(&w.lower, q, loose, || starts_word(&w.title, q))?
            };
            Some((rank, i))
        })
        .collect();
    // Stable, so that equals stay in the order they were used.
    ranked.sort_by_key(|&(rank, _)| rank);
    ranked
}

/// Whether a word in `title` starts with `q`, wherever a letter or a digit
/// follows none: titles are full of paths and addresses, whose parts no
/// space sets apart.
fn starts_word(title: &str, q: &str) -> bool {
    (title.match_indices(q)).any(|(i, _)| !title[..i].ends_with(char::is_alphanumeric))
}

/// The rows for `found`, windows that match, and `apps`, apps that do, each
/// best first with their ranks, laid out as `list` has it. Windows come
/// before the apps that match alike where `first`.
pub(super) fn rows(
    list: WindowList,
    first: bool,
    windows: &[OpenWindow],
    found: &[(u32, usize)],
    apps: &[(u32, usize)],
) -> Vec<Found> {
    let apps = apps.iter().map(|&(rank, a)| (rank, Found::App(a)));
    let row = |at: usize| Found::Window { at, under: false };
    match list {
        WindowList::Mixed | WindowList::Sign => {
            let windows = found.iter().map(|&(rank, w)| (rank, !first, row(w)));
            let mut all: Vec<_> = (apps.map(|(rank, a)| (rank, first, a)))
                .chain(windows)
                .collect();
            all.sort_by_key(|&(rank, later, _)| (rank, later));
            all.into_iter().map(|(.., f)| f).collect()
        }
        WindowList::Grouped => {
            let windows = found.iter().map(|&(_, w)| row(w)).collect();
            let apps = apps.map(|(_, a)| a).collect();
            let mut groups: [(&str, Vec<Found>); 2] = [("Open windows", windows), ("Apps", apps)];
            if !first {
                groups.reverse();
            }
            (groups.into_iter())
                .filter(|(_, rows)| !rows.is_empty())
                .flat_map(|(title, rows)| std::iter::once(Found::Heading(title)).chain(rows))
                .collect()
        }
        WindowList::Under => {
            // A window without an app stands for itself.
            let heads = found.iter().map(|&(rank, w)| {
                let head = windows[w].app.map_or(row(w), Found::App);
                (rank, head)
            });
            // Among equals, an app with a window before one without, or Enter
            // would start the second rather than go to the first's window.
            let mut heads: Vec<_> = if first {
                heads.chain(apps).collect()
            } else {
                apps.chain(heads).collect()
            };
            heads.sort_by_key(|&(rank, _)| rank);
            let mut rows = Vec::new();
            for (_, head) in heads {
                if rows.contains(&head) {
                    continue;
                }
                let app = match head {
                    Found::App(a) => Some(a),
                    _ => None,
                };
                rows.push(head);
                rows.extend(
                    (found.iter())
                        .filter(|&&(_, w)| app.is_some() && windows[w].app == app)
                        .map(|&(_, at)| Found::Window { at, under: true }),
                );
            }
            rows
        }
    }
}
