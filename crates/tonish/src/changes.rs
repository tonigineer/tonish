//! What the settings' window changes, in a file of its own beside the
//! user's, `changes.luau`, which goes over it. The user's file is a script
//! that may work a setting out, such as a length from the monitor's width,
//! which no window could write back into it; a value set beside it can.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mlua::{Lua, Table, Value as LuaValue};

use crate::config::Spacer;

/// A setting's value, as the window sets it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f32),
    Bool(bool),
    Text(String),
    /// Texts in order, as the widgets in a part of the bar.
    List(Vec<String>),
    /// Numbers by name, as the sound's ceilings by device, at one of
    /// [`MAPS`](crate::config::MAPS): a table whose keys are names rather
    /// than settings, which may hold any character.
    Map(BTreeMap<String, f32>),
    /// Lists of texts by name, as the user's own colours by scheme, at one
    /// of [`LISTS`](crate::config::LISTS), whose keys are names as a
    /// [`Value::Map`]'s are.
    Lists(BTreeMap<String, Vec<String>>),
    /// Pairs of numbers in order, as a curve's points, each a temperature
    /// and a duty.
    Points(Vec<(f32, f32)>),
}

impl Value {
    /// 0 for a value that is not a number.
    pub fn number(&self) -> f32 {
        match self {
            Value::Number(n) => *n,
            _ => 0.0,
        }
    }

    /// Empty for a value that is not a text.
    pub fn text(&self) -> &str {
        match self {
            Value::Text(t) => t,
            _ => "",
        }
    }

    /// Empty for a value that is not a list.
    pub fn list(&self) -> &[String] {
        match self {
            Value::List(l) => l,
            _ => &[],
        }
    }
}

/// By each setting's path, as `bar.thickness`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes(BTreeMap<String, Value>);

/// Whether `key` is `path` or a setting inside it.
fn inside(key: &str, path: &str) -> bool {
    key.strip_prefix(path)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The file's name, beside the user's settings.
pub const FILE: &str = "changes.luau";

const HEADER: &str = "\
-- The settings' window writes this file, and tonish reads it after
-- config.luau beside it: what it sets goes over what config.luau sets. Delete
-- a line, or press the arrow before its setting in the window, to let
-- config.luau decide again.
";

impl Changes {
    /// Over what it set inside `path` or around it, as `bar.radius.top_left`
    /// goes over `bar.radius = 0`: the file can hold a table or a value
    /// there, not both. A map goes over the names it holds and keeps the
    /// others, so that setting one device's ceiling leaves the rest set,
    /// and so do lists by name.
    ///
    /// # Examples
    ///
    /// ```
    /// use tonish::changes::{Changes, Value};
    ///
    /// let mut changes = Changes::default();
    /// changes.set("bar.radius", Value::Number(0.0));
    /// changes.set("bar.radius.top_left", Value::Number(12.0));
    /// assert!(changes.sets("bar.radius"));
    /// // `bar.radius = 0` is gone, and the user's settings round the rest.
    /// assert!(!changes.sets("bar.radius.top_right"));
    /// ```
    pub fn set(&mut self, path: &str, value: Value) {
        let value = match (value, self.0.get(path)) {
            (Value::Map(new), Some(Value::Map(old))) => {
                let mut map = old.clone();
                map.extend(new);
                Value::Map(map)
            }
            (Value::Lists(new), Some(Value::Lists(old))) => {
                let mut lists = old.clone();
                lists.extend(new);
                Value::Lists(lists)
            }
            (value, _) => value,
        };
        self.0.retain(|k, _| !inside(k, path) && !inside(path, k));
        self.0.insert(path.to_owned(), value);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether it sets `path`, or a setting inside it, as `controls` holds
    /// `controls.slider`.
    pub fn sets(&self, path: &str) -> bool {
        self.0.keys().any(|k| inside(k, path))
    }

    /// Drops `path`, and every setting inside it.
    pub fn unset(&mut self, path: &str) {
        self.0.retain(|k, _| !inside(k, path));
    }

    /// Its settings set by their old names under their new ones, and those
    /// of the [`RENAMED_SECTIONS`](crate::config::RENAMED_SECTIONS) under
    /// their sections' new names, so that the row of each finds it, and the
    /// next write leaves the old name out. Where it sets both, the new name
    /// wins. A value the old name can't have stays as it is, for the
    /// settings to name as wrong.
    fn rename(&mut self) {
        use crate::config::Moved;
        for &(old, new) in crate::config::RENAMED_SECTIONS {
            let moved: Vec<String> = (self.0.keys())
                .filter(|k| inside(k, old))
                .cloned()
                .collect();
            for path in moved {
                let Some(value) = self.0.remove(&path) else {
                    continue;
                };
                let to = format!("{new}{}", &path[old.len()..]);
                self.0.entry(to).or_insert(value);
            }
        }
        for r in crate::config::RENAMED {
            let Some(value) = self.0.get(r.old) else {
                continue;
            };
            let text = match value {
                Value::Text(t) => Some(t.as_str()),
                _ => None,
            };
            let new = match r.moved(text) {
                Moved::As(to) => Value::Text(to.into()),
                Moved::Carried => value.clone(),
                Moved::Kept | Moved::Wrong => continue,
            };
            self.0.remove(r.old);
            self.0.entry(r.new.to_owned()).or_insert(new);
        }
    }

    /// Its sizes in pixels of [`RESIZED`](crate::config::RESIZED) as the
    /// scales that take their place, each a share of `font.size` and
    /// `icons.size` as it sets them, or as the shipped file does, which runs
    /// in Luau, and so only for a file that has such a size.
    fn resize(&mut self) {
        let resized = crate::config::RESIZED;
        if !resized.iter().any(|r| self.0.contains_key(r.old)) {
            return;
        }
        let shipped = crate::config::Config::default();
        let number = |path: &str, or: f32| match self.0.get(path) {
            Some(Value::Number(n)) => *n,
            _ => or,
        };
        let font = number("font.size", shipped.font.size);
        let icons = number("icons.size", shipped.icons.size);
        for r in resized {
            if let Some(&Value::Number(size)) = self.0.get(r.old) {
                self.0.remove(r.old);
                let share = Value::Number(r.share(size, font, icons));
                self.0.entry(r.new.to_owned()).or_insert(share);
            }
        }
    }

    /// Its settings without the [`RETIRED`](crate::config::RETIRED) ones,
    /// and its parts of the bar without the
    /// [`RETIRED_WIDGETS`](crate::config::RETIRED_WIDGETS), which an older
    /// tonish's settings wrote, so that the next write leaves them out.
    fn retire(&mut self) {
        for path in crate::config::RETIRED {
            self.unset(path);
        }
        for part in ["widgets.left", "widgets.center", "widgets.right"] {
            if let Some(Value::List(names)) = self.0.get_mut(part) {
                names.retain(|n| !crate::config::RETIRED_WIDGETS.contains(&n.as_str()));
            }
        }
    }

    /// Its times that an older tonish's settings wrote in milliseconds, in
    /// seconds, as [`SECONDS`](crate::config::SECONDS) tells them apart, so
    /// that they keep working, and the next write holds them in seconds.
    fn in_seconds(&mut self) {
        for s in crate::config::SECONDS {
            if let Some(Value::Number(n)) = self.0.get_mut(s.path)
                && *n > s.most
            {
                *n /= 1000.0;
            }
        }
    }

    /// As a Luau script that returns them, nested as the settings are.
    ///
    /// # Examples
    ///
    /// ```
    /// use tonish::changes::{Changes, Value};
    ///
    /// let mut changes = Changes::default();
    /// changes.set("bar.thickness", Value::Number(36.0));
    /// changes.set("bar.radius.top_left", Value::Number(12.5));
    /// let script = changes.luau();
    /// let table = "\
    /// return {
    ///     bar = {
    ///         radius = {
    ///             top_left = 12.5,
    ///         },
    ///         thickness = 36,
    ///     },
    /// }
    /// ";
    /// assert!(script.ends_with(table), "{script}");
    /// assert_eq!(Changes::parse(&script), Ok(changes));
    /// ```
    pub fn luau(&self) -> String {
        #[derive(Default)]
        struct Node<'a> {
            value: Option<&'a Value>,
            children: BTreeMap<&'a str, Node<'a>>,
        }
        let mut root = Node::default();
        for (path, value) in &self.0 {
            let mut node = &mut root;
            for key in path.split('.') {
                node = node.children.entry(key).or_default();
            }
            node.value = Some(value);
        }
        fn write(node: &Node, depth: usize, out: &mut String) {
            for (key, child) in &node.children {
                let indent = "    ".repeat(depth);
                match child.value {
                    Some(value) => out.push_str(&format!("{indent}{key} = {},\n", literal(value))),
                    None => {
                        out.push_str(&format!("{indent}{key} = {{\n"));
                        write(child, depth + 1, out);
                        out.push_str(&format!("{indent}}},\n"));
                    }
                }
            }
        }
        let mut out = format!("{HEADER}return {{\n");
        write(&root, 1, &mut out);
        out.push_str("}\n");
        out
    }

    /// From a script such as [`Changes::luau`] writes, or one edited by
    /// hand: a table of tables whose leaves are numbers, booleans or
    /// strings.
    pub fn parse(text: &str) -> Result<Self, String> {
        let lua = Lua::new();
        lua.sandbox(true).map_err(|e| e.to_string())?;
        let table = match lua.load(text).set_name("=changes.luau").eval::<LuaValue>() {
            Ok(LuaValue::Table(table)) => table,
            Ok(other) => return Err(format!("returns {}, not a table", other.type_name())),
            Err(e) => return Err(e.to_string()),
        };
        let mut changes = Self::default();
        flatten(&table, "", &mut changes)?;
        changes.rename();
        changes.resize();
        changes.retire();
        changes.in_seconds();
        Ok(changes)
    }

    /// Its spacers' widths past [`Spacer::MOST`], which the window of an
    /// older tonish wrote, at the most, as the settings read them, so that
    /// the next write holds them there. Returns those it cut, each with the
    /// width it had.
    fn narrow(&mut self) -> Vec<(String, f32)> {
        let wide = Spacer::too_wide(|path| match self.0.get(path) {
            Some(Value::Number(n)) => Some(*n),
            _ => None,
        });
        for (path, _) in &wide {
            self.0.insert(path.clone(), Value::Number(Spacer::MOST));
        }
        wide
    }

    /// Empty where there is no file yet. `narrow` runs here rather than in
    /// [`Changes::parse`], which has no file for its warning to name.
    pub fn read(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(text) => {
                let mut changes =
                    Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
                for (setting, width) in changes.narrow() {
                    crate::config::warn_too_wide(&setting, width, path);
                }
                Ok(changes)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        fs::write(path, self.luau())
    }
}

fn flatten(table: &Table, prefix: &str, into: &mut Changes) -> Result<(), String> {
    for pair in table.pairs::<String, LuaValue>() {
        let (key, value) = pair.map_err(|e| e.to_string())?;
        let path = if prefix.is_empty() {
            key
        } else {
            format!("{prefix}.{key}")
        };
        let value = match value {
            LuaValue::Table(t) if crate::config::MAPS.contains(&path.as_str()) => {
                let numbers = (t.pairs::<String, f32>())
                    .collect::<mlua::Result<BTreeMap<_, _>>>()
                    .map_err(|e| format!("{path}: {e}"))?;
                Value::Map(numbers)
            }
            // With a first item it is one list, as an older tonish wrote
            // the user's own colours.
            LuaValue::Table(t)
                if crate::config::LISTS.contains(&path.as_str())
                    && t.raw_len() == 0
                    && t.pairs::<LuaValue, LuaValue>().next().is_some() =>
            {
                let lists = (t.pairs::<String, Vec<String>>())
                    .collect::<mlua::Result<BTreeMap<_, _>>>()
                    .map_err(|e| format!("{path}: {e}"))?;
                Value::Lists(lists)
            }
            LuaValue::Table(t) if matches!(t.raw_get(1), Ok(LuaValue::Table(_))) => {
                let points = (t.sequence_values::<Table>())
                    .map(|p| p.and_then(|p| Ok((p.raw_get(1)?, p.raw_get(2)?))))
                    .collect::<mlua::Result<Vec<_>>>()
                    .map_err(|e| format!("{path}: {e}"))?;
                Value::Points(points)
            }
            // A list, or an empty table, which as a section would set
            // nothing, as an empty part of the bar.
            LuaValue::Table(t)
                if t.raw_len() > 0 || t.pairs::<LuaValue, LuaValue>().next().is_none() =>
            {
                let items = (t.sequence_values::<String>())
                    .collect::<mlua::Result<Vec<_>>>()
                    .map_err(|e| format!("{path}: {e}"))?;
                Value::List(items)
            }
            LuaValue::Table(t) => {
                flatten(&t, &path, into)?;
                continue;
            }
            LuaValue::Integer(n) => Value::Number(n as f32),
            LuaValue::Number(n) => Value::Number(n as f32),
            LuaValue::Boolean(b) => Value::Bool(b),
            LuaValue::String(s) => Value::Text(s.to_string_lossy()),
            other => return Err(format!("{path} is {}", other.type_name())),
        };
        into.set(&path, value);
    }
    Ok(())
}

/// As Luau writes it: a whole number without a point, and a fraction to at
/// most three places, as the sliders' steps are.
fn literal(value: &Value) -> String {
    match value {
        Value::Number(n) if n.fract() == 0.0 => format!("{n:.0}"),
        Value::Number(n) => {
            let text = format!("{n:.3}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => quoted(s),
        Value::List(items) => {
            let items: Vec<_> = items.iter().map(|s| quoted(s)).collect();
            format!("{{ {} }}", items.join(", "))
        }
        Value::Map(numbers) if numbers.is_empty() => "{}".to_owned(),
        // Each name quoted in brackets, as a bare key takes no dots or
        // dashes, which a device's name has.
        Value::Map(numbers) => {
            let pairs: Vec<_> = (numbers.iter())
                .map(|(name, n)| format!("[{}] = {}", quoted(name), literal(&Value::Number(*n))))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
        Value::Lists(lists) if lists.is_empty() => "{}".to_owned(),
        Value::Lists(lists) => {
            let pairs: Vec<_> = (lists.iter())
                .map(|(name, items)| {
                    format!(
                        "[{}] = {}",
                        quoted(name),
                        literal(&Value::List(items.clone()))
                    )
                })
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
        Value::Points(points) => {
            let number = |n: f32| literal(&Value::Number(n));
            let pairs: Vec<_> = (points.iter())
                .map(|&(t, duty)| format!("{{ {}, {} }}", number(t), number(duty)))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
    }
}

fn quoted(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_goes_over_the_table_around_it_and_the_settings_inside_it() {
        let mut c = Changes::default();
        c.set("bar.radius", Value::Number(0.0));
        c.set("bar.radius.top_left", Value::Number(12.0));
        c.set("bar.radius.top_right", Value::Number(12.0));
        c.set("bar.thickness", Value::Number(40.0));
        assert!(!c.0.contains_key("bar.radius"));
        assert!(c.luau().contains("radius = {"), "{}", c.luau());
        c.set("bar.radius", Value::Number(4.0));
        assert_eq!(c.0.len(), 2, "{:?}", c.0);
        assert!(c.sets("bar.thickness"));
    }

    /// As the settings of a tonish wrote them that took the three times in
    /// milliseconds.
    #[test]
    fn a_time_the_settings_wrote_in_milliseconds_is_read_in_seconds() {
        let old = "return { panel = { close_after = 2500 }, hover = { delay = 500 },
            notifications = { timeout = 8000 } }";
        let c = Changes::parse(old).unwrap();
        let times = |c: &Changes| {
            ["panel.close_after", "hover.delay", "notifications.timeout"]
                .map(|path| c.0.get(path).cloned())
                .map(|v| v.map_or(f32::NAN, |v| v.number()))
        };
        assert_eq!(times(&c), [2.5, 0.5, 8.0]);
        // Written again they are in seconds, which reads as it is, at the
        // ends of their ranges too.
        assert_eq!(times(&Changes::parse(&c.luau()).unwrap()), [2.5, 0.5, 8.0]);
        let ends = "return { panel = { close_after = 10 }, hover = { delay = 3 },
            notifications = { timeout = 30 } }";
        assert_eq!(times(&Changes::parse(ends).unwrap()), [10.0, 3.0, 30.0]);
    }

    /// As the window of tonish 0.10.0 wrote it, which took spacers up to
    /// 400 wide.
    #[test]
    fn a_spacer_wider_than_40_in_the_changes_is_cut_to_40() {
        let folder = crate::testing::Folder::new("changes-wide-spacer");
        let path = folder.path().join("changes.luau");
        let text = "return { spacer = { width = 20 }, spacer2 = { width = 400 } }";
        fs::write(&path, text).unwrap();
        let c = Changes::read(&path).unwrap();
        assert_eq!(c.0.get("spacer2.width"), Some(&Value::Number(Spacer::MOST)));
        assert_eq!(c.0.get("spacer.width"), Some(&Value::Number(20.0)));
        assert!(
            c.luau().contains("spacer2 = {\n        width = 40,"),
            "{}",
            c.luau()
        );
    }

    fn some() -> Changes {
        let mut c = Changes::default();
        c.set("bar.thickness", Value::Number(40.0));
        c.set("animation.detaching.pull", Value::Number(0.35));
        c.set("hud.show", Value::Bool(false));
        c.set("clock.format", Value::Text("{:%-I:%M} \"{:%p}\"".into()));
        c
    }

    #[test]
    fn they_are_written_nested_as_the_settings_are() {
        let text = some().luau();
        assert!(
            text.contains("    bar = {\n        thickness = 40,\n    },\n"),
            "{text}"
        );
        assert!(
            text.contains("        detaching = {\n            pull = 0.35,\n"),
            "{text}"
        );
        assert!(
            text.contains("format = \"{:%-I:%M} \\\"{:%p}\\\"\","),
            "{text}"
        );
    }

    #[test]
    fn a_setting_is_set_and_dropped_with_what_is_inside_it() {
        let mut c = Changes::default();
        c.set("controls.slider", Value::Text("wave".into()));
        c.set("controls.toggle", Value::Text("wave".into()));
        c.set("bar.radius", Value::Number(8.0));
        assert!(c.sets("controls") && c.sets("controls.slider") && c.sets("bar.radius"));
        assert!(c.sets("bar"));
        assert!(!c.sets("controls.choice") && !c.sets("bar.radiu"));
        c.unset("controls");
        assert!(!c.sets("controls") && c.sets("bar.radius"));
        c.unset("bar.radius");
        assert!(c.is_empty());
    }

    #[test]
    fn what_is_written_reads_back() {
        assert_eq!(Changes::parse(&some().luau()), Ok(some()));
        assert_eq!(
            Changes::parse(&Changes::default().luau()),
            Ok(Changes::default())
        );
    }

    /// So that the settings' row finds it, and writes it back by the new
    /// name alone; but a value the old name can't have stays, for the
    /// settings to name as wrong.
    #[test]
    fn a_setting_by_its_old_name_is_read_by_its_new_one() {
        let form = |c: &Changes| c.0.get("hover.form").cloned();
        let c = Changes::parse("return { hover = { layout = \"row\" } }").unwrap();
        assert_eq!(form(&c), Some(Value::Text("line".into())));
        assert!(!c.sets("hover.layout"));
        assert!(!c.luau().contains("layout"), "{}", c.luau());
        let c = Changes::parse("return { hover = { detail = \"simple\" } }").unwrap();
        assert_eq!(form(&c), Some(Value::Text("line".into())));
        assert!(!c.sets("hover.detail"));
        let both = "return { hover = { layout = \"row\", detail = \"detailed\" } }";
        let c = Changes::parse(both).unwrap();
        assert_eq!(form(&c), Some(Value::Text("card".into())));
        assert!(!c.sets("hover.layout") && !c.sets("hover.detail"));
        let wrong = Changes::parse("return { hover = { layout = \"grid\" } }").unwrap();
        assert!(wrong.sets("hover.layout") && !wrong.sets("hover.form"));
    }

    /// The NZXT modes' presets by the power modes' names, and the game
    /// mode's NZXT mode by a power mode's, as the user's own file has them:
    /// the next write holds the new names alone, and of two settings that
    /// land on one path, the one set by the new name wins.
    #[test]
    fn old_preset_sections_are_written_under_the_new_names() {
        let text = r#"return {
            nzxt = {
                power_saver = { fan = { source = "cpu" } },
                balanced = { pump = { source = "cpu" }, fan = { source = "cpu" } },
                normal = { fan = { source = "liquid" } },
                performance = { screen = { brightness = 90 } },
            },
            gamemode = { nzxt = "performance" },
        }"#;
        let c = Changes::parse(text).unwrap();
        let text = |t: &str| Some(Value::Text(t.into()));
        for (path, value) in [
            ("nzxt.quiet.fan.source", text("cpu")),
            ("nzxt.normal.pump.source", text("cpu")),
            ("nzxt.normal.fan.source", text("liquid")),
            ("nzxt.full.screen.brightness", Some(Value::Number(90.0))),
            ("gamemode.nzxt", text("full")),
        ] {
            assert_eq!(c.0.get(path).cloned(), value, "{path}");
        }
        for old in ["nzxt.power_saver", "nzxt.balanced", "nzxt.performance"] {
            assert!(!c.sets(old), "{old}");
        }
        let written = c.luau();
        for old in ["power_saver", "balanced", "performance"] {
            assert!(!written.contains(old), "{written}");
        }
        let kept = Changes::parse(r#"return { gamemode = { nzxt = "quiet" } }"#).unwrap();
        assert_eq!(kept.0.get("gamemode.nzxt").cloned(), text("quiet"));
    }

    /// Into a widget's look, under another section too, as the tray's old
    /// `look` goes to its `app_icons`; or kept under its old name for a
    /// value it still takes, as the OS's colour keeps the distribution's.
    #[test]
    fn a_setting_moved_into_a_look_is_read_there() {
        let text = r#"return {
            os = { color = "second" },
            tray = { look = "own" },
            net = { font = { family = "serif", weight = 500 } },
            layout = { color = "dimmed", text_size = 1.25 },
        }"#;
        let c = Changes::parse(text).unwrap();
        let text = |t: &str| Some(Value::Text(t.into()));
        for (path, value) in [
            ("os.look.color", text("second")),
            ("tray.app_icons", text("own")),
            ("net.look.font.family", text("serif")),
            ("net.look.font.weight", Some(Value::Number(500.0))),
            ("layout.look.color", text("scheme")),
            ("layout.look.scale", Some(Value::Number(1.25))),
        ] {
            assert_eq!(c.0.get(path).cloned(), value, "{path}");
        }
        for old in ["os.color", "tray.look", "net.font", "layout.color"] {
            assert!(!c.sets(old), "{old}");
        }
        let kept = Changes::parse(r#"return { os = { color = "distro" } }"#).unwrap();
        assert_eq!(kept.0.get("os.color").cloned(), text("distro"));
        assert!(!kept.sets("os.look"));
    }

    /// A share of the text's or the icons' size as the same file sets them,
    /// or else as shipped, so that the next write holds the scale alone.
    #[test]
    fn a_size_in_pixels_becomes_its_share() {
        let text = "return { font = { size = 12 }, net = { font = { size = 7 } },
            tray = { size = 18 } }";
        let c = Changes::parse(text).unwrap();
        assert_eq!(c.0.get("net.look.scale"), Some(&Value::Number(0.89)));
        assert_eq!(c.0.get("tray.look.scale"), Some(&Value::Number(1.5)));
        assert!(!c.sets("net.font") && !c.sets("tray.size"));
        assert!(!c.luau().contains("size = 7"), "{}", c.luau());
        let shipped = "return { net = { font = { size = 17 } }, tray = { size = 0 } }";
        let c = Changes::parse(shipped).unwrap();
        assert_eq!(c.0.get("net.look.scale"), Some(&Value::Number(2.0)));
        assert_eq!(c.0.get("tray.look.scale"), Some(&Value::Number(1.0)));
    }

    /// A setting an older tonish's settings wrote, which this tonish lacks:
    /// left out, and the rest kept.
    #[test]
    fn a_write_leaves_a_retired_setting_out() {
        let c = Changes::parse("return { hover = { gap = 6, size = 1.2 } }").unwrap();
        assert!(!c.sets("hover.gap"));
        assert_eq!(c.0.get("hover.size"), Some(&Value::Number(1.2)));
        assert!(!c.luau().contains("gap"), "{}", c.luau());
    }

    /// The switch, as an older tonish's settings wrote it: its section and its
    /// place on the bar left out, and the rest of the bar kept.
    #[test]
    fn a_write_leaves_a_retired_widget_off_the_bar() {
        let text = r#"return {
            switch = { command = "noctalia" },
            widgets = { right = { "net", "switch", "clock" } },
        }"#;
        let c = Changes::parse(text).unwrap();
        assert!(!c.sets("switch.command"));
        let right = ["net", "clock"].map(String::from).to_vec();
        assert_eq!(c.0.get("widgets.right"), Some(&Value::List(right)));
        assert!(!c.luau().contains("switch"), "{}", c.luau());
    }

    /// The VPN's widget, as an older tonish's settings wrote it, which the
    /// network's took in: its section and its place on the bar left out,
    /// the network kept.
    #[test]
    fn a_write_leaves_the_vpn_off_the_bar() {
        let text = r#"return {
            vpn = { label = true },
            widgets = { right = { "network", "vpn", "clock" } },
        }"#;
        let c = Changes::parse(text).unwrap();
        assert!(!c.sets("vpn.label"));
        let right = ["network", "clock"].map(String::from).to_vec();
        assert_eq!(c.0.get("widgets.right"), Some(&Value::List(right)));
        assert!(!c.luau().contains("vpn"), "{}", c.luau());
    }

    /// A device's name as the sound server has it, with dots and dashes,
    /// which a bare key can't hold.
    const SOUNDBAR: &str = "alsa_output.usb-Razer_Leviathan-01.analog-stereo";

    fn ceilings(pairs: &[(&str, f32)]) -> Value {
        Value::Map(
            (pairs.iter())
                .map(|&(name, n)| (name.to_owned(), n))
                .collect(),
        )
    }

    #[test]
    fn a_table_of_names_is_written_with_its_names_quoted_and_read_back() {
        let mut c = Changes::default();
        c.set(
            "sound.ceilings",
            ceilings(&[(SOUNDBAR, 40.0), ("speakers", 62.5)]),
        );
        let text = c.luau();
        let table = format!("ceilings = {{ [\"{SOUNDBAR}\"] = 40, [\"speakers\"] = 62.5 }},");
        assert!(text.contains(&table), "{text}");
        assert_eq!(Changes::parse(&text), Ok(c));
    }

    /// So that a press sets one device's ceiling and leaves the others the
    /// file holds.
    #[test]
    fn setting_one_name_in_a_table_keeps_the_others() {
        let text = format!(
            "return {{ sound = {{ ceilings = {{ [\"{SOUNDBAR}\"] = 40, speakers = 50 }} }} }}"
        );
        let mut c = Changes::parse(&text).unwrap();
        c.set("sound.ceilings", ceilings(&[("speakers", 100.0)]));
        let both = ceilings(&[(SOUNDBAR, 40.0), ("speakers", 100.0)]);
        assert_eq!(c.0.get("sound.ceilings"), Some(&both));
    }

    /// An NZXT curve, as `{ °C, % }` pairs, as the shipped file writes
    /// one.
    #[test]
    fn points_are_written_as_a_luau_table_of_pairs() {
        let mut c = Changes::default();
        let curve = vec![(20.0, 40.0), (35.0, 62.5), (59.0, 100.0)];
        c.set("nzxt.normal.pump.liquid", Value::Points(curve));
        let text = c.luau();
        let table = "liquid = { { 20, 40 }, { 35, 62.5 }, { 59, 100 } },";
        assert!(text.contains(table), "{text}");
        assert_eq!(Changes::parse(&text), Ok(c));
    }

    /// Where any other empty table is a list, as an empty part of the bar.
    #[test]
    fn an_empty_table_of_names_reads_as_a_table_not_a_list() {
        let text = "return { sound = { ceilings = {} }, widgets = { left = {} } }";
        let c = Changes::parse(text).unwrap();
        assert_eq!(c.0.get("sound.ceilings"), Some(&ceilings(&[])));
        assert_eq!(c.0.get("widgets.left"), Some(&Value::List(Vec::new())));
        assert_eq!(Changes::parse(&c.luau()), Ok(c));
    }

    fn lists(named: &[(&str, &[&str])]) -> Value {
        let texts = |items: &[&str]| items.iter().map(|i| (*i).to_owned()).collect();
        Value::Lists(
            (named.iter())
                .map(|(name, items)| ((*name).to_owned(), texts(items)))
                .collect(),
        )
    }

    /// A scheme's name may hold what a bare key can't, and a scheme may
    /// have had its last colour taken out. One list, as the window of
    /// tonish up to 0.17 wrote the colours, still reads as a list.
    #[test]
    fn lists_by_name_are_written_whole_and_read_back() {
        let mut c = Changes::default();
        let palette = lists(&[
            ("Nord", &["#d9665a", "#8fbf7f"]),
            ("Rosé Pine", &[]),
            ("my \"own\"", &["#11223380"]),
        ]);
        c.set("theme.palette", palette);
        let text = c.luau();
        let table = "palette = { [\"Nord\"] = { \"#d9665a\", \"#8fbf7f\" }, \
                     [\"Rosé Pine\"] = {  }, [\"my \\\"own\\\"\"] = { \"#11223380\" } },";
        assert!(text.contains(table), "{text}");
        assert_eq!(Changes::parse(&text), Ok(c));
        let old = r##"return { theme = { palette = { "#112233", "#445566" } } }"##;
        let one = Value::List(vec!["#112233".into(), "#445566".into()]);
        let c = Changes::parse(old).unwrap();
        assert_eq!(c.0.get("theme.palette"), Some(&one));
    }

    /// So that keeping a colour for one scheme leaves the other schemes'
    /// colours the file holds. Over one list, which has no schemes to
    /// keep, the lists by name are all there is.
    #[test]
    fn a_scheme_s_list_goes_over_its_own_and_keeps_the_others() {
        let text = r##"return { theme = { palette = {
            Nord = { "#d9665a", "#8fbf7f" }, Tonish = { "#112233" } } } }"##;
        let mut c = Changes::parse(text).unwrap();
        c.set("theme.palette", lists(&[("Nord", &["#445566"])]));
        let both = lists(&[("Nord", &["#445566"]), ("Tonish", &["#112233"])]);
        assert_eq!(c.0.get("theme.palette"), Some(&both));
        let old = r##"return { theme = { palette = { "#112233" } } }"##;
        let mut c = Changes::parse(old).unwrap();
        let nord = lists(&[("Nord", &["#112233", "#445566"])]);
        c.set("theme.palette", nord.clone());
        assert_eq!(c.0.get("theme.palette"), Some(&nord));
    }

    #[test]
    fn a_file_that_is_not_settings_is_an_error() {
        assert!(Changes::parse("return 3").is_err());
        assert!(Changes::parse("return { bar = { thickness = print } }").is_err());
    }
}
