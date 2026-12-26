//! The tray as apps publish it on D-Bus: StatusNotifierItem, which every
//! desktop has agreed on, for the icons, and com.canonical.dbusmenu for their
//! menus.
//!
//! Apps register with the one StatusNotifierWatcher of the session. Where no
//! other bar is that already, tonish is; where one is, tonish only asks it
//! which apps there are, as a host. A thread follows the items' signals and
//! reads them all again after each burst of them, then nudges the shell.
//! While no bar holds the tray and no card shows its panel, it lets its
//! names and its connection go, so that another bar on the session can be
//! the watcher meanwhile.
//!
//! Every call to an app is made on that thread, and times out soon: one
//! that hangs must not hold the bar up, nor its menu a frame.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::proxy::CacheProperties;

use crate::icons::pixels::{Format, Pixels};
use crate::sync::{self, lock, wait};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";

/// How an item looks: an icon by its name in the theme or by its path, or
/// its own pixels, which Electron apps send, as ARGB in network order.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Look {
    Named(String),
    Pixels(Pixels),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    /// Its bus name and object path, "name/path", by which it is asked.
    pub key: String,
    pub title: String,
    /// Active, Passive or NeedsAttention.
    pub status: String,
    pub look: Look,
    pub menu: bool,
    /// Whether a click on it should show its menu rather than activate it.
    pub is_menu: bool,
    pub tooltip: String,
}

/// An entry of an item's menu.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    /// A check or a radio's state, where it is one, and which.
    pub checked: Option<bool>,
    pub radio: bool,
    /// Its icon's name in the theme, where it has one.
    pub icon: String,
    pub children: Vec<Entry>,
}

static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the thread runs: it ends where it cannot reach the bus, and
/// starts again when a bar next takes the widget.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// The connection while the tray is served, for the calls made on threads
/// of their own.
static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);
static STATE: Mutex<State> = Mutex::new(State {
    wanted: false,
    updates: None,
});
static WAKE: Condvar = Condvar::new();

/// Whether the widget is wanted, on a bar or by a card that shows its
/// panel, and where the tray is served, where to tell it so. One lock for
/// both, so that a rest can't slip in between the tray's start and its
/// taking updates.
struct State {
    wanted: bool,
    updates: Option<mpsc::Sender<Update>>,
}

#[cfg(test)]
thread_local! {
    /// The items a test gives its tray in place of those read, per thread,
    /// so that tests running beside it don't see them.
    static PRETENDED: std::cell::RefCell<Option<Vec<Item>>> = const { std::cell::RefCell::new(None) };
}

/// Has [`items`] give `items` on this thread, as if the tray's thread had
/// read them.
#[cfg(test)]
pub(super) fn pretend(items: Vec<Item>) {
    PRETENDED.set(Some(items));
}

/// Entry `id` of a menu, enabled, and neither a separator, a check nor a
/// submenu, for the tests to build menus from.
#[cfg(test)]
pub(super) fn entry(id: i32, label: &str) -> Entry {
    Entry {
        id,
        label: label.into(),
        enabled: true,
        separator: false,
        checked: None,
        radio: false,
        icon: String::new(),
        children: Vec::new(),
    }
}

/// The items as last read.
pub(super) fn items() -> Vec<Item> {
    #[cfg(test)]
    if let Some(items) = PRETENDED.with_borrow(Clone::clone) {
        return items;
    }
    lock(&ITEMS).clone()
}

/// Serves the tray while a bar holds the widget or a card shows its panel,
/// from the first time either does. While neither does, it lets the
/// watcher's or the host's name and its connection go, and its thread
/// rests. A connection that failed is tried again when the widget is next
/// wanted.
pub(crate) fn follow(wanted: bool) {
    {
        let mut s = lock(&STATE);
        s.wanted = wanted;
        if !wanted && let Some(tx) = s.updates.take() {
            let _ = tx.send(Update::Rest);
        }
    }
    WAKE.notify_one();
    if wanted && !RUNNING.swap(true, Ordering::SeqCst) {
        start();
    }
}

/// Has the tray's thread read item `key`'s menu, which `read_menu` then
/// gives.
pub(super) fn ask_menu(key: &str) {
    if let Some(tx) = &lock(&STATE).updates {
        let _ = tx.send(Update::Menu(key.to_owned()));
    }
}

/// The menu last read, of which item, and its number among the reads, for
/// a panel to tell a new one: what the tray's thread read, or why it could
/// not.
type Read = (u64, String, Result<Vec<Entry>, String>);
static LAST_MENU: Mutex<Option<Read>> = Mutex::new(None);

/// Item `key`'s menu as last read, with the read's number.
pub(super) fn read_menu(key: &str) -> Option<(u64, Result<Vec<Entry>, String>)> {
    (lock(&LAST_MENU).as_ref())
        .filter(|(_, k, _)| k == key)
        .map(|(n, _, read)| (*n, read.clone()))
}

/// What the tray's thread read of item `key`'s menu, for the panel to draw.
fn keep_menu(key: String, read: Result<Vec<Entry>, String>) {
    let mut kept = lock(&LAST_MENU);
    let n = kept.as_ref().map_or(0, |(n, ..)| n + 1);
    *kept = Some((n, key, read));
    drop(kept);
    tell();
}

/// Whether they changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

// ── The watcher ──────────────────────────────────────────────────────────────

/// The items registered, as "name/path", where tonish is the watcher.
#[derive(Default)]
struct Registry {
    items: Vec<String>,
    updates: Option<mpsc::Sender<Update>>,
}

enum Update {
    Rescan,
    Registered(String),
    /// A panel shows this item's menu.
    Menu(String),
    /// No bar holds the tray any more.
    Rest,
}

struct Watcher(Arc<Mutex<Registry>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) {
        // Some give their bus name, others only their object path, whose
        // name is then the caller's.
        let caller = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let full = if service.starts_with('/') {
            format!("{caller}{service}")
        } else {
            format!("{service}/StatusNotifierItem")
        };
        let mut r = lock(&self.0);
        if !r.items.contains(&full) {
            r.items.push(full.clone());
            if let Some(tx) = &r.updates {
                let _ = tx.send(Update::Registered(full));
            }
        }
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        lock(&self.0).items.clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

/// Tests draw the widget without the session's bus. A check at run time
/// rather than another `start` for them, which would leave the rest unused
/// in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("tray", "the tray", || {
        loop {
            let mut s = lock(&STATE);
            while !s.wanted {
                s = wait(&WAKE, s, None);
            }
            drop(s);
            if let Err(e) = serve() {
                warn!("cannot show the tray: {e}");
                RUNNING.store(false, Ordering::SeqCst);
                return;
            }
        }
    });
}

/// Serves the tray until nothing wants it.
fn serve() -> zbus::Result<()> {
    let registry = Arc::new(Mutex::new(Registry::default()));
    let c = zbus::blocking::connection::Builder::session()?
        .serve_at(WATCHER_PATH, Watcher(registry.clone()))?
        .method_timeout(Duration::from_millis(400))
        .build()?;
    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    let watcher = c.request_name_with_flags(WATCHER, flags).is_ok();
    let host = format!("org.kde.StatusNotifierHost-{}-tonish", std::process::id());
    if watcher {
        info!("tray watcher started");
    } else {
        // Another bar is the watcher: tonish shows what it lists, as a host.
        let _ = c.object_server().remove::<Watcher, _>(WATCHER_PATH);
        let _ = c.request_name(host.as_str());
        let proxy = Proxy::new(&c, WATCHER, WATCHER_PATH, WATCHER)?;
        proxy.call_method("RegisterStatusNotifierHost", &(host.as_str(),))?;
        info!("tray host started");
    }
    let (tx, updates) = mpsc::channel();
    {
        let mut s = lock(&STATE);
        if !s.wanted {
            return c.close();
        }
        s.updates = Some(tx.clone());
    }
    *lock(&CONNECTION) = Some(c.clone());
    lock(&registry).updates = Some(tx.clone());

    // An item's own signals, NewIcon, NewStatus and the rest; the other
    // watcher's; and an app leaving the bus, which takes its items along.
    let signal = |interface: &'static str, member: Option<&'static str>| {
        let b = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(interface)
            .ok()?;
        Some(
            match member {
                Some(m) => b.member(m).ok()?,
                None => b,
            }
            .build(),
        )
    };
    let rules = [
        signal(ITEM, None),
        signal(WATCHER, None),
        signal("org.freedesktop.DBus", Some("NameOwnerChanged")),
    ];
    for rule in rules.into_iter().flatten() {
        let (c, tx) = (c.clone(), tx.clone());
        sync::spawn("tray signals", "the tray's signals", move || {
            let Ok(messages) = MessageIterator::for_match_rule(rule, &c, Some(32)) else {
                return;
            };
            for _ in messages {
                if tx.send(Update::Rescan).is_err() {
                    break;
                }
            }
        });
    }

    let own = watcher.then_some(&*registry);
    rescan(&c, own);
    'serving: while let Ok(first) = updates.recv() {
        // A change is usually several signals in a row: one look for all,
        // but a menu a panel waits for at once.
        if !matches!(first, Update::Menu(_)) {
            std::thread::sleep(Duration::from_millis(60));
        }
        let mut changed = false;
        for update in std::iter::once(first).chain(updates.try_iter()) {
            match update {
                Update::Rest => break 'serving,
                Update::Menu(key) => {
                    let read = menu(&c, &key);
                    if let Err(e) = &read {
                        debug!(item = %key, "tray menu cannot be read: {e}");
                    }
                    keep_menu(key, read);
                }
                Update::Registered(full) => {
                    let _ = c.emit_signal(
                        None::<&str>,
                        WATCHER_PATH,
                        WATCHER,
                        "StatusNotifierItemRegistered",
                        &(full.as_str(),),
                    );
                    changed = true;
                }
                Update::Rescan => changed = true,
            }
        }
        if changed {
            rescan(&c, own);
        }
    }
    // The names go first, for another bar to take; closing the connection
    // ends the threads that follow the signals too.
    lock(&CONNECTION).take();
    lock(&registry).updates = None;
    let _ = c.release_name(if watcher { WATCHER } else { host.as_str() });
    lock(&ITEMS).clear();
    tell();
    info!("tray let go");
    c.close()
}

fn split(full: &str) -> (&str, String) {
    match full.find('/') {
        Some(k) => (&full[..k], full[k..].to_owned()),
        None => (full, "/StatusNotifierItem".to_owned()),
    }
}

fn item(c: &Connection, full: &str) -> Option<Proxy<'static>> {
    let (service, path) = split(full);
    // Uncached: items tell of changes with NewIcon and the rest, not with
    // PropertiesChanged.
    zbus::blocking::proxy::Builder::new(c)
        .destination(service.to_owned())
        .ok()?
        .path(path)
        .ok()?
        .interface(ITEM)
        .ok()?
        .cache_properties(CacheProperties::No)
        .build()
        .ok()
}

fn look(p: &Proxy) -> Look {
    let name: String = p.get_property("IconName").unwrap_or_default();
    if !name.is_empty() {
        // Some bring a folder of their own icons, apart from the theme.
        let dir: String = p.get_property("IconThemePath").unwrap_or_default();
        if !dir.is_empty() {
            for ext in ["svg", "png"] {
                let path = std::path::Path::new(&dir).join(format!("{name}.{ext}"));
                if path.exists() {
                    return Look::Named(path.to_string_lossy().into_owned());
                }
            }
        }
        return Look::Named(name);
    }
    let pixmaps: Vec<(i32, i32, Vec<u8>)> = p.get_property("IconPixmap").unwrap_or_default();
    // The largest, which is scaled down to the bar's size.
    let largest = (pixmaps.into_iter())
        .filter(|(w, h, d)| *w > 0 && *h > 0 && d.len() == (*w * *h * 4) as usize)
        .max_by_key(|(w, _, _)| *w);
    (largest.and_then(|(w, h, argb)| {
        let (w, h) = (w as usize, h as usize);
        Pixels::new((w, h), w * 4, Format::Argb, argb)
    }))
    .map_or(Look::Nothing, Look::Pixels)
}

/// A name for an item that gives no title, from its id, which is often
/// made up as "vesktop_status_icon_1": its first word, capitalised.
fn named(id: &str) -> String {
    let word = id
        .split(['_', '-', '.'])
        .find(|w| !w.is_empty())
        .unwrap_or(id);
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if !id.contains(' ') => first.to_uppercase().chain(chars).collect(),
        _ => id.to_owned(),
    }
}

fn listed(c: &Connection, own: Option<&Mutex<Registry>>) -> Vec<String> {
    match own {
        Some(r) => lock(r).items.clone(),
        None => (Proxy::new(c, WATCHER, WATCHER_PATH, WATCHER).ok())
            .and_then(|p| {
                p.get_property::<Vec<String>>("RegisteredStatusNotifierItems")
                    .ok()
            })
            .unwrap_or_default(),
    }
}

fn rescan(c: &Connection, own: Option<&Mutex<Registry>>) {
    let mut gone = Vec::new();
    let items: Vec<Item> = (listed(c, own).into_iter())
        .filter_map(|full| {
            let p = item(c, &full)?;
            // Where not even its id answers, its app has gone.
            let Ok(id) = p.get_property::<String>("Id") else {
                gone.push(full);
                return None;
            };
            let title: String = p.get_property("Title").unwrap_or_default();
            let menu = (p.get_property::<zbus::zvariant::OwnedObjectPath>("Menu"))
                .is_ok_and(|m| m.as_str() != "/" && !m.as_str().is_empty());
            let (_, _, tooltip, _) = (p
                .get_property::<(String, Vec<(i32, i32, Vec<u8>)>, String, String)>("ToolTip"))
            .unwrap_or_default();
            Some(Item {
                title: if title.is_empty() { named(&id) } else { title },
                status: p
                    .get_property("Status")
                    .unwrap_or_else(|_| "Active".to_owned()),
                look: look(&p),
                menu,
                is_menu: p.get_property("ItemIsMenu").unwrap_or(false),
                tooltip,
                key: full,
            })
        })
        .collect();
    if let Some(r) = own {
        lock(r).items.retain(|e| !gone.contains(e));
    }
    let mut kept = lock(&ITEMS);
    if *kept != items {
        debug!(items = items.len(), "tray changed");
        *kept = items;
        drop(kept);
        tell();
    }
}

// ── Asking the items ─────────────────────────────────────────────────────────

fn menu_of(c: &Connection, key: &str) -> Result<Proxy<'static>, String> {
    let p = item(c, key).ok_or("the icon is gone")?;
    let path: zbus::zvariant::OwnedObjectPath =
        p.get_property("Menu").map_err(|_| "the icon has no menu")?;
    let (service, _) = split(key);
    zbus::blocking::proxy::Builder::new(c)
        .destination(service.to_owned())
        .and_then(|b| b.path(path))
        .and_then(|b| b.interface(MENU))
        .map(|b| b.cache_properties(CacheProperties::No))
        .and_then(|b| b.build())
        .map_err(|e| e.to_string())
}

/// A node of the menu's tree, (id, properties, children), each child
/// another in a variant.
fn node(v: &zbus::zvariant::Value) -> Option<Entry> {
    use zbus::zvariant::Value;
    let v = if let Value::Value(inner) = v {
        inner
    } else {
        v
    };
    let Value::Structure(s) = v else {
        return None;
    };
    let [Value::I32(id), Value::Dict(props), Value::Array(children)] = s.fields() else {
        return None;
    };
    let text = |k: &str| {
        props
            .get::<&str, &str>(&k)
            .ok()
            .flatten()
            .map(str::to_owned)
    };
    let flag = |k: &str| props.get::<&str, bool>(&k).ok().flatten();
    if flag("visible") == Some(false) {
        return None;
    }
    // "_File" marks the key to press, and "__" is an underscore.
    let label = (text("label").unwrap_or_default())
        .replace("__", "\u{1}")
        .replace('_', "")
        .replace('\u{1}', "_");
    let toggle = text("toggle-type").filter(|t| !t.is_empty());
    let checked = (toggle.as_ref())
        .map(|_| props.get::<&str, i32>(&"toggle-state").ok().flatten() == Some(1));
    Some(Entry {
        id: *id,
        label,
        enabled: flag("enabled").unwrap_or(true),
        separator: text("type").as_deref() == Some("separator"),
        checked,
        radio: toggle.as_deref() == Some("radio"),
        icon: text("icon-name").unwrap_or_default(),
        children: children.iter().filter_map(node).collect(),
    })
}

/// Item `key`'s menu, its root's children. Many fill their menu in only as
/// they are told it is about to show.
fn menu(c: &Connection, key: &str) -> Result<Vec<Entry>, String> {
    let menu = menu_of(c, key)?;
    let _ = menu.call_method("AboutToShow", &(0i32,));
    let reply = menu
        .call_method("GetLayout", &(0i32, -1i32, Vec::<&str>::new()))
        .map_err(|e| e.to_string())?;
    type Root = (
        i32,
        std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
        Vec<zbus::zvariant::OwnedValue>,
    );
    let body = reply.body();
    let (_, (_, _, children)): (u32, Root) = body
        .deserialize()
        .map_err(|e| format!("the app's menu cannot be read: {e}"))?;
    Ok(children.iter().filter_map(|c| node(c)).collect())
}

/// Calls `method` on item `key` on a thread of its own, so that an app
/// slow to answer holds nothing up.
fn call(
    key: &str,
    what: &'static str,
    f: impl FnOnce(&Connection, &str) -> zbus::Result<()> + Send + 'static,
) {
    let Some(c) = lock(&CONNECTION).clone() else {
        return;
    };
    let key = key.to_owned();
    sync::spawn("tray call", what, move || {
        if let Err(e) = f(&c, &key) {
            debug!(item = %key, what, "tray call failed: {e}");
        }
    });
}

/// The process behind item `key`, which the bus knows by the name the item
/// is on; kept, as an app keeps its name for as long as it runs.
pub(super) fn pid(key: &str) -> Option<i64> {
    static KEPT: Mutex<Vec<(String, i64)>> = Mutex::new(Vec::new());
    let (service, _) = split(key);
    if let Some(&(_, pid)) = lock(&KEPT).iter().find(|(s, _)| s == service) {
        return Some(pid);
    }
    let c = lock(&CONNECTION).clone()?;
    let dbus = zbus::blocking::fdo::DBusProxy::new(&c).ok()?;
    let name = zbus::names::BusName::try_from(service).ok()?;
    let pid = i64::from(dbus.get_connection_unix_process_id(name).ok()?);
    lock(&KEPT).push((service.to_owned(), pid));
    Some(pid)
}

/// The entry of its menu that shows an app's window, by the item's id and
/// the entry's label, for the apps whose items have no Activate:
/// libayatana-appindicator, which Steam's item comes from, serves a menu
/// and a middle click alone, and a click on its icon has nothing to call
/// while Steam has no window. The label is the app's English one, as the
/// menu gives no name that stays the same in every language.
const SHOWS: &[(&str, &str)] = &[("steam", "Library")];

/// The entry of `menu` that shows the window of the app whose item's id is
/// `id`, as [`SHOWS`] has it.
fn shows(id: &str, menu: &[Entry]) -> Option<i32> {
    let (_, label) = SHOWS.iter().find(|(app, _)| *app == id)?;
    (menu.iter())
        .find(|e| e.label == *label && e.enabled)
        .map(|e| e.id)
}

/// The usual click: the app shows its window. Wayland gives no place on the
/// screen to say where it was clicked. An item that refuses is asked
/// through its menu instead, where [`shows`] names an entry for it.
pub(super) fn activate(key: &str) {
    call(key, "activating a tray icon", |c, key| {
        let p = item(c, key).ok_or_else(|| zbus::Error::Failure("gone".into()))?;
        let Err(refused) = p.call_method("Activate", &(0i32, 0i32)) else {
            return Ok(());
        };
        let id: String = p.get_property("Id").unwrap_or_default();
        match menu(c, key).ok().and_then(|m| shows(&id, &m)) {
            Some(entry) => send_click(c, key, entry),
            None => Err(refused),
        }
    });
}

pub(super) fn secondary(key: &str) {
    call(key, "a tray icon's middle click", |c, key| {
        let p = item(c, key).ok_or_else(|| zbus::Error::Failure("gone".into()))?;
        p.call_method("SecondaryActivate", &(0i32, 0i32))
            .map(|_| ())
    });
}

/// Entry `id` of item `key`'s menu was clicked.
pub(super) fn click(key: &str, id: i32) {
    call(key, "a tray menu's click", move |c, key| {
        send_click(c, key, id)
    });
}

fn send_click(c: &Connection, key: &str, id: i32) -> zbus::Result<()> {
    let menu = menu_of(c, key).map_err(zbus::Error::Failure)?;
    let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |d| d.as_secs() as u32);
    let data = zbus::zvariant::Value::I32(0);
    menu.call_method("Event", &(id, "clicked", data, now))
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use engine::Button;

    use super::super::Tray;
    use super::super::view::{Showing, view};
    use super::*;
    use crate::config::Config;
    use crate::icons::symbols::Symbols;
    use crate::panel::Orientation;
    use crate::widgets::{BarPress, Fit, Widget};

    /// Steam's item has no Activate, and its menu's Library shows its
    /// window. A disabled entry would do nothing, and another app's Library
    /// may be anything.
    #[test]
    fn an_app_without_activate_is_shown_by_its_menu_s_own_entry() {
        let menu = [entry(360, "Store"), entry(361, "Library")];
        assert_eq!(shows("steam", &menu), Some(361));
        assert_eq!(shows("steam", &menu[..1]), None);
        assert_eq!(shows("music", &menu), None);
        let off = Entry {
            enabled: false,
            ..entry(361, "Library")
        };
        assert_eq!(shows("steam", &[off]), None);
    }

    /// No thread serves the tray here, so a press that called the app
    /// itself would find nobody to ask, and open nothing.
    #[test]
    fn the_tray_s_menu_is_never_fetched_on_the_drawing_thread() {
        let key = "org.example.App/StatusNotifierItem";
        pretend(vec![Item {
            key: key.into(),
            title: "App".into(),
            status: "Active".into(),
            look: Look::Nothing,
            menu: true,
            is_menu: false,
            tooltip: String::new(),
        }]);
        let config = Config::default();
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let symbols = Symbols::from_config(&config);
        let tray = Tray::new(&config.tray, &symbols, config.font.size, fit);
        assert_eq!(tray.press_bar(0.0, Button::Right), BarPress::Panel);
        let open = || match &view().showing {
            Some(Showing::Menu(o)) => Some((o.read, o.entries.clone())),
            _ => None,
        };
        assert_eq!(open(), Some((None, Vec::new())), "asking the app");
        keep_menu(key.into(), Ok(vec![entry(1, "Quit")]));
        tray.panel_size();
        assert_eq!(open(), Some((Some(0), vec![entry(1, "Quit")])));
    }

    /// A node of a menu's layout, as an app gives one in its reply to
    /// GetLayout: its id, its properties, and its children, each child in a
    /// variant.
    fn node_of<'a>(
        id: i32,
        props: &[(&'a str, zbus::zvariant::Value<'a>)],
        children: Vec<zbus::zvariant::Value<'a>>,
    ) -> zbus::zvariant::Value<'a> {
        use std::collections::HashMap;
        let props: HashMap<&str, zbus::zvariant::Value> = props.iter().cloned().collect();
        zbus::zvariant::Structure::from((id, props, children)).into()
    }

    /// The entries of a menu whose root holds `children`, read from the
    /// bytes of a GetLayout reply, as [`menu`] reads them.
    fn read(children: Vec<zbus::zvariant::Value<'_>>) -> Vec<Entry> {
        use zbus::zvariant::serialized::Context;
        use zbus::zvariant::{LE, OwnedValue, to_bytes};
        let props = [("children-display", zbus::zvariant::Value::from("submenu"))];
        let root = (0i32, std::collections::HashMap::from(props), children);
        let bytes = to_bytes(Context::new_dbus(LE, 0), &(3u32, root)).unwrap();
        type Root = (
            i32,
            std::collections::HashMap<String, OwnedValue>,
            Vec<OwnedValue>,
        );
        let ((_, (_, _, children)), _): ((u32, Root), usize) = bytes.deserialize().unwrap();
        children.iter().filter_map(|c| node(c)).collect()
    }

    /// "_" marks the key to press, which the label leaves out, and "__"
    /// stands for an underscore; an entry is enabled unless it says not.
    #[test]
    fn a_menu_entry_s_label_drops_its_key_s_mark_but_keeps_a_doubled_underscore() {
        let entries = read(vec![
            node_of(1, &[("label", "_Open snake__case.txt".into())], vec![]),
            node_of(
                2,
                &[("label", "Quit".into()), ("enabled", false.into())],
                vec![],
            ),
        ]);
        let open = entry(1, "Open snake_case.txt");
        let mut quit = entry(2, "Quit");
        quit.enabled = false;
        assert_eq!(entries, vec![open, quit]);
    }

    /// A check's or a radio's state is 1 for on; an entry of neither kind
    /// has none, even where it sends a state, as some apps do for every one.
    #[test]
    fn a_check_or_a_radio_entry_reads_its_state_and_others_have_none() {
        let toggle = |id: i32, kind: &'static str, state: i32| {
            let props = [
                ("label", "Mute".into()),
                ("toggle-type", kind.into()),
                ("toggle-state", state.into()),
            ];
            node_of(id, &props, vec![])
        };
        let entries = read(vec![
            toggle(1, "checkmark", 1),
            toggle(2, "checkmark", 0),
            toggle(3, "radio", 1),
            toggle(4, "", 1),
        ]);
        let kinds: Vec<_> = entries.iter().map(|e| (e.id, e.checked, e.radio)).collect();
        let expected = [
            (1, Some(true), false),
            (2, Some(false), false),
            (3, Some(true), true),
            (4, None, false),
        ];
        assert_eq!(kinds, expected);
    }

    /// A hidden entry is left out with its submenu; a shown one keeps its
    /// own, a separator says it is one, and an icon is named for the theme.
    #[test]
    fn hidden_entries_are_left_out_and_submenus_and_separators_are_read() {
        let entries = read(vec![
            node_of(
                1,
                &[
                    ("label", "Recent".into()),
                    ("icon-name", "document-open-recent".into()),
                ],
                vec![node_of(5, &[("label", "a.txt".into())], vec![])],
            ),
            node_of(2, &[("type", "separator".into())], vec![]),
            node_of(
                3,
                &[("label", "Debug".into()), ("visible", false.into())],
                vec![node_of(6, &[("label", "Logs".into())], vec![])],
            ),
        ]);
        let ids: Vec<i32> = entries.iter().map(|e| e.id).collect();
        assert_eq!(ids, [1, 2]);
        assert_eq!(entries[0].icon, "document-open-recent");
        assert_eq!(entries[0].children.len(), 1);
        assert_eq!(entries[0].children[0].label, "a.txt");
        assert!(entries[1].separator && !entries[0].separator);
    }

    /// Items that give no title are named after their id, as Electron's
    /// "vesktop_status_icon_1"; an id with a space is a name already.
    #[test]
    fn an_item_without_a_title_is_named_after_the_first_word_of_its_id() {
        assert_eq!(named("vesktop_status_icon_1"), "Vesktop");
        assert_eq!(named("chrome-status-icon"), "Chrome");
        assert_eq!(named("_nm.applet"), "Nm");
        assert_eq!(named("KeePassXC - Passwords"), "KeePassXC - Passwords");
        assert_eq!(named(""), "");
    }

    /// Another bar's watcher may list an item by its bus name alone, which
    /// is then at the protocol's usual path, or by its name and its path.
    #[test]
    fn an_item_listed_by_its_bus_name_alone_is_asked_at_the_usual_path() {
        assert_eq!(split(":1.52"), (":1.52", "/StatusNotifierItem".into()));
        let (name, path) =
            split("org.kde.StatusNotifierItem-4242-1/org/ayatana/NotificationItem/nm");
        assert_eq!(name, "org.kde.StatusNotifierItem-4242-1");
        assert_eq!(path, "/org/ayatana/NotificationItem/nm");
    }
}
