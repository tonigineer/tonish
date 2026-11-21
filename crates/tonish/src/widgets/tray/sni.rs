//! The tray as apps publish it on D-Bus: StatusNotifierItem, which every
//! desktop has agreed on, for the icons, and com.canonical.dbusmenu for their
//! menus.
//!
//! Apps register with the one StatusNotifierWatcher of the session. Where no
//! other bar is that already, tonish is; where one is, tonish only asks it
//! which apps there are, as a host. A thread follows the items' signals and
//! reads them all again after each burst of them, then nudges the shell.
//!
//! Calls to an app time out soon: one that hangs must not hold the bar up.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock, mpsc};
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::proxy::CacheProperties;

use crate::sync::{self, lock};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";

/// How an item looks: an icon by its name in the theme or by its path, or
/// its own pixels, which Electron apps send, as ARGB in network order.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Look {
    Named(String),
    Pixels {
        size: (usize, usize),
        argb: Arc<Vec<u8>>,
        hash: u64,
    },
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
static START: Once = Once::new();
static CONNECTION: OnceLock<Connection> = OnceLock::new();

/// The items as last read, which starts following them the first time.
pub(super) fn items() -> Vec<Item> {
    START.call_once(start);
    lock(&ITEMS).clone()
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
        if let Err(e) = serve() {
            warn!("cannot show the tray: {e}");
        }
    });
}

fn serve() -> zbus::Result<()> {
    let registry = Arc::new(Mutex::new(Registry::default()));
    let c = zbus::blocking::connection::Builder::session()?
        .serve_at(WATCHER_PATH, Watcher(registry.clone()))?
        .method_timeout(Duration::from_millis(400))
        .build()?;
    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    let watcher = c.request_name_with_flags(WATCHER, flags).is_ok();
    if watcher {
        info!("tray watcher started");
    } else {
        // Another bar is the watcher: tonish shows what it lists, as a host.
        let _ = c.object_server().remove::<Watcher, _>(WATCHER_PATH);
        let host = format!("org.kde.StatusNotifierHost-{}-tonish", std::process::id());
        let _ = c.request_name(host.as_str());
        let proxy = Proxy::new(&c, WATCHER, WATCHER_PATH, WATCHER)?;
        proxy.call_method("RegisterStatusNotifierHost", &(host.as_str(),))?;
        info!("tray host started");
    }
    let _ = CONNECTION.set(c.clone());
    let (tx, updates) = mpsc::channel();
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
    while let Ok(update) = updates.recv() {
        if let Update::Registered(full) = &update {
            let _ = c.emit_signal(
                None::<&str>,
                WATCHER_PATH,
                WATCHER,
                "StatusNotifierItemRegistered",
                &(full.as_str(),),
            );
        }
        // A change is usually several signals in a row: one look for all.
        std::thread::sleep(Duration::from_millis(60));
        while updates.try_recv().is_ok() {}
        rescan(&c, own);
    }
    Ok(())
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
    match largest {
        Some((w, h, argb)) => {
            let mut hasher = DefaultHasher::new();
            argb.hash(&mut hasher);
            Look::Pixels {
                size: (w as usize, h as usize),
                argb: Arc::new(argb),
                hash: hasher.finish(),
            }
        }
        None => Look::Nothing,
    }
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

/// Item `key`'s menu for the settings' preview of the panel, which draws
/// it at every frame: read once, and again only after a while, so that the
/// app is not asked at every frame.
pub(super) fn kept_menu(key: &str) -> Vec<Entry> {
    type Kept = Option<(String, std::time::Instant, Vec<Entry>)>;
    static KEPT: Mutex<Kept> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    if let Some((k, at, entries)) = kept.as_ref()
        && k == key
        && at.elapsed() < Duration::from_secs(5)
    {
        return entries.clone();
    }
    let entries = menu(key).unwrap_or_default();
    *kept = Some((key.to_owned(), std::time::Instant::now(), entries.clone()));
    entries
}

/// Item `key`'s menu, its root's children. Many fill their menu in only as
/// they are told it is about to show.
pub(super) fn menu(key: &str) -> Result<Vec<Entry>, String> {
    let c = CONNECTION.get().ok_or("the tray is not running")?;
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
    let Some(c) = CONNECTION.get().cloned() else {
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
    let c = CONNECTION.get()?;
    let dbus = zbus::blocking::fdo::DBusProxy::new(c).ok()?;
    let name = zbus::names::BusName::try_from(service).ok()?;
    let pid = i64::from(dbus.get_connection_unix_process_id(name).ok()?);
    lock(&KEPT).push((service.to_owned(), pid));
    Some(pid)
}

/// The usual click: the app shows its window. Wayland gives no place on the
/// screen to say where it was clicked.
pub(super) fn activate(key: &str) {
    call(key, "activating a tray icon", |c, key| {
        let p = item(c, key).ok_or_else(|| zbus::Error::Failure("gone".into()))?;
        p.call_method("Activate", &(0i32, 0i32)).map(|_| ())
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
        let menu = menu_of(c, key).map_err(zbus::Error::Failure)?;
        let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
            .map_or(0, |d| d.as_secs() as u32);
        let data = zbus::zvariant::Value::I32(0);
        menu.call_method("Event", &(id, "clicked", data, now))
            .map(|_| ())
    });
}
