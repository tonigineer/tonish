//! Which of the apps in the tray show, and where, as the settings have it,
//! and what a drop changes of that, apart from the thread that reads them,
//! so that it is worked out from the items alone.

use super::sni::Item;
use super::view::Where;
use crate::changes::Value;
use crate::config;

/// What the settings say about which apps show where. An app is matched by
/// its title, whatever its case, as a name typed into the settings may
/// differ from the app's in it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rules {
    passive: bool,
    /// In lower case.
    hide: Vec<String>,
    /// As the settings write them, which a change writes back.
    hidden: Vec<String>,
    order: Vec<String>,
}

/// The apps that show: on the bar, and under the chevron, each in its
/// order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Arranged {
    pub(super) bar: Vec<Item>,
    pub(super) hidden: Vec<Item>,
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Where `title` is in `names`, whatever its case.
fn place(names: &[String], title: &str) -> Option<usize> {
    (names.iter()).position(|n| same(n, title))
}

impl Rules {
    pub(super) fn new(settings: &config::TraySettings) -> Self {
        let hide = (settings.hide.split(','))
            .map(|n| n.trim().to_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        Self {
            passive: settings.passive,
            hide,
            hidden: settings.overflow.apps.clone(),
            order: settings.order.clone(),
        }
    }

    pub(super) fn hides(&self, title: &str) -> bool {
        place(&self.hidden, title).is_some()
    }

    /// The list under the chevron with the app titled `title` on the bar,
    /// where `keep`, or else under the chevron, after the others.
    pub(super) fn kept(&self, title: &str, keep: bool) -> Vec<String> {
        let mut hidden = self.hidden.clone();
        match place(&self.hidden, title) {
            Some(i) if keep => {
                hidden.remove(i);
            }
            None if !keep => hidden.push(title.to_owned()),
            _ => {}
        }
        hidden
    }
}

/// The items to show: one that rests keeps out of sight unless the
/// settings show those, and those the settings hide never show; those the
/// list under the chevron names wait there, in its order, and the rest are
/// on the bar, those `order` names first, in its order, and then the rest
/// in the order they came.
pub(super) fn arrange(items: Vec<Item>, rules: &Rules) -> Arranged {
    let (mut hidden, mut bar): (Vec<Item>, Vec<Item>) = (items.into_iter())
        .filter(|i| rules.passive || i.status != "Passive")
        .filter(|i| !rules.hide.contains(&i.title.to_lowercase()))
        .partition(|i| rules.hides(&i.title));
    hidden.sort_by_key(|i| place(&rules.hidden, &i.title));
    // A stable sort, and `None` last, for the apps it doesn't name.
    bar.sort_by_key(|i| place(&rules.order, &i.title).map_or((1, 0), |n| (0, n)));
    Arranged { bar, hidden }
}

/// The titles of `items` but the one titled `title`, with it put back at
/// `at`, and the names of `was` that none of them have after them, so that
/// an app that doesn't run now keeps its place in the list for when it
/// does.
fn moved(items: &[Item], title: &str, at: usize, was: &[String]) -> Vec<String> {
    let mut names: Vec<String> = (items.iter())
        .filter(|i| !same(&i.title, title))
        .map(|i| i.title.clone())
        .collect();
    names.insert(at.min(names.len()), title.to_owned());
    let absent: Vec<String> = (was.iter())
        .filter(|n| place(&names, n).is_none())
        .cloned()
        .collect();
    names.extend(absent);
    names
}

/// What a drop of the app titled `title` at `to` sets: the bar's order,
/// and the list under the chevron, where they change.
pub(super) fn dropped(
    a: &Arranged,
    rules: &Rules,
    title: &str,
    to: Where,
) -> Vec<(&'static str, Value)> {
    let mut change = Vec::new();
    match to {
        Where::Bar(at) => {
            let hidden = rules.hides(title);
            let order = moved(&a.bar, title, at, &rules.order);
            let stays = (a.bar.iter().zip(&order)).all(|(i, n)| same(&i.title, n));
            if hidden || !stays {
                change.push(("tray.order", Value::List(order)));
            }
            if hidden {
                change.push(("tray.overflow.apps", Value::List(rules.kept(title, true))));
            }
        }
        Where::Hidden(at) => {
            let hidden = moved(&a.hidden, title, at, &rules.hidden);
            if hidden != rules.hidden {
                change.push(("tray.overflow.apps", Value::List(hidden)));
            }
        }
        Where::Away => {}
    }
    change
}
