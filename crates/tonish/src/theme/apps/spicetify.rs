//! Spicetify: its colours as the section `[tonish]` in the `color.ini` of
//! the theme `config-xpui.ini` names, which its `color_scheme` picks, so
//! that the theme's own look stays, in tonish's colours. `spicetify
//! refresh` then writes them into Spotify's `colors.css`, which Spotify
//! reads only as it starts, and tonish's extension `tonish.js`, which
//! `config-xpui.ini` lists, reads it again inside a running Spotify, so
//! that the colours change at once without a restart. Only `spicetify
//! apply` puts an extension into Spotify, so tonish applies where the list
//! and Spotify's files differ, and refreshes otherwise. Where Spotify
//! updated itself since spicetify last applied, refresh fails until
//! spicetify is applied again, which tonish then does in its place.
//!
//! The colours are bare `rrggbb`, as spicetify's own themes write them: in
//! go-ini, which spicetify reads `color.ini` with, a `#` starts a comment
//! and leaves the value empty.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use tracing::{debug, info};

use super::{Put, Target, edit};
use crate::{children, xdg};

pub(super) const APP: Target = Target {
    name: "spicetify",
    on: |a| a.spicetify,
    folders: &["spicetify"],
    put,
    take_back,
    reload: Some(reload),
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/spicetify/color.ini");

const SCRIPT: &str = include_str!("../../../../../assets/app-colours/spicetify/tonish.js");

/// As `color_scheme` names it, and the section's heading.
const SCHEME: &str = "tonish";

/// tonish's extension, as `[AdditionalOptions]`'s `extensions` lists it and
/// spicetify finds it, in its `Extensions` folder.
const EXTENSION: &str = "tonish.js";

/// How long `spicetify refresh` may take: with `check_spicetify_update`,
/// it first asks GitHub for its latest release, with no time limit of its
/// own, which offline can take long.
const REFRESH: Duration = Duration::from_secs(20);

/// How long `spicetify backup apply` or `apply` may take: the first unpacks
/// Spotify's apps again and fetches a map of Spotify's CSS classes from
/// GitHub, both with no time limit of their own, and took 4.2 s here; both
/// copy Spotify's apps over again.
const APPLY: Duration = Duration::from_secs(60);

fn put(p: &mut Put) {
    let theme = current_theme(p);
    let Some(colours) = colour_file(p, &theme) else {
        debug!(
            theme = %theme,
            "Spicetify has no theme with colours, so its colours are skipped"
        );
        return;
    };
    let Some(body) = p.render(TEMPLATE) else {
        return;
    };
    let wrote = p.colours_in(&colours, |text| match text {
        Some(text) => Ok(Some(section(text, SCHEME, &body))),
        None => Err("it is gone".into()),
    });
    if !wrote {
        return;
    }
    let script = p.file(&p.path("spicetify/Extensions").join(EXTENSION), SCRIPT);
    p.edit(&p.path("spicetify/config-xpui.ini"), |text| {
        Ok(text.and_then(|t| point(t, script)))
    });
}

/// The pick and the extension's listing go first, so that spicetify never
/// names a section or an extension that is gone. With the pick gone,
/// spicetify takes the theme's first section. The section goes from every
/// theme, not only the current one: a theme the user left while the switch
/// was on keeps the section `put` wrote into it.
fn take_back(p: &mut Put) {
    let config = p.path("spicetify/config-xpui.ini");
    let unpointed = p.take_out(&config, |text| Ok(text.and_then(unpoint)));
    if !unpointed {
        return;
    }
    p.remove(&p.path("spicetify/Extensions").join(EXTENSION));
    for colours in colour_files(p) {
        p.take_out(&colours, |text| {
            Ok(text.and_then(|t| without_section(t, SCHEME)))
        });
    }
}

/// The theme `config-xpui.ini` names, or blank where it names none.
fn current_theme(p: &Put) -> String {
    let config = fs::read_to_string(p.path("spicetify/config-xpui.ini"));
    (config.ok().as_deref().and_then(theme))
        .unwrap_or_default()
        .to_owned()
}

/// `theme`'s `color.ini`; none where it is blank, or the theme has no
/// colours of its own, as spicetify then shows Spotify's own.
fn colour_file(p: &Put, theme: &str) -> Option<PathBuf> {
    let file = p.path("spicetify/Themes").join(theme).join("color.ini");
    (!theme.is_empty() && file.is_file()).then_some(file)
}

/// Every theme's `color.ini`, in its name's order.
fn colour_files(p: &Put) -> Vec<PathBuf> {
    let Ok(themes) = fs::read_dir(p.path("spicetify/Themes")) else {
        return Vec::new();
    };
    let mut files: Vec<_> = (themes.flatten())
        .map(|theme| theme.path().join("color.ini"))
        .filter(|file| file.is_file())
        .collect();
    files.sort();
    files
}

/// The theme `config-xpui.ini` names, as its `current_theme` in
/// `[Setting]`; none where it names none.
fn theme(config_xpui: &str) -> Option<&str> {
    value(config_xpui, Some("Setting"), "current_theme").filter(|t| !t.is_empty())
}

/// The value the first line that sets `key` in `section` gives it, as
/// [`edit::set`] finds that line, or, without a section, before the first
/// heading, as go-ini reads its default section.
fn value<'a>(text: &'a str, section: Option<&str>, key: &str) -> Option<&'a str> {
    let mut inside = section.is_none();
    for line in text.lines() {
        if let Some(name) = edit::heading(line) {
            inside = section == Some(name);
        } else if inside && edit::key_of(line) == Some(key) {
            return edit::value_of(line);
        }
    }
    None
}

/// `config-xpui.ini` picking tonish's section, in place of another; none
/// where it picks it already. spicetify realigns the `=` of every line as
/// it saves the file, which a plain [`edit::set`] would undo at every
/// write, as an edit of the user's config.
fn pick(text: &str) -> Option<String> {
    if value(text, Some("Setting"), "color_scheme") == Some(SCHEME) {
        return None;
    }
    Some(edit::set(
        text,
        Some("Setting"),
        "color_scheme",
        &format!("color_scheme = {SCHEME}"),
    ))
}

/// `config-xpui.ini` picking tonish's section, and listing its extension
/// where `list`, in one write; none where it does both already. Without
/// `list`, as where the extension couldn't be written, spicetify would only
/// complain of an extension it can't find.
fn point(text: &str, list: bool) -> Option<String> {
    let picked = pick(text);
    let text = picked.as_deref().unwrap_or(text);
    let listed = if list { with_extension(text) } else { None };
    listed.or(picked)
}

/// `config-xpui.ini` without tonish's pick and its extension; none where
/// it has neither.
fn unpoint(text: &str) -> Option<String> {
    let unpicked = edit::unset(text, Some("Setting"), "color_scheme", SCHEME);
    let text = unpicked.as_deref().unwrap_or(text);
    without_extension(text).or(unpicked)
}

/// The extensions `config-xpui.ini` lists, as go-ini's `Strings("|")`
/// reads them for spicetify, each without its spaces.
fn extensions(text: &str) -> Vec<&str> {
    let list = value(text, Some("AdditionalOptions"), "extensions").unwrap_or_default();
    (list.split('|').map(str::trim))
        .filter(|e| !e.is_empty())
        .collect()
}

/// `config-xpui.ini` listing tonish's extension after the user's own; none
/// where it lists it already.
fn with_extension(text: &str) -> Option<String> {
    let mut list = extensions(text);
    if list.contains(&EXTENSION) {
        return None;
    }
    if value(text, Some("AdditionalOptions"), "extensions").is_none() {
        let line = format!("extensions = {EXTENSION}");
        return Some(edit::set(
            text,
            Some("AdditionalOptions"),
            "extensions",
            &line,
        ));
    }
    list.push(EXTENSION);
    Some(relisted(text, &list.join("|")))
}

/// `config-xpui.ini` without tonish's extension in its list, which keeps
/// the user's own; none where it isn't listed.
fn without_extension(text: &str) -> Option<String> {
    let list = extensions(text);
    if !list.contains(&EXTENSION) {
        return None;
    }
    let rest: Vec<_> = list.into_iter().filter(|e| *e != EXTENSION).collect();
    Some(relisted(text, &rest.join("|")))
}

/// `text` with the line that lists the extensions, as [`value`] finds it,
/// giving `list` instead, its key and the spaces round its `=` as they
/// were: spicetify aligns every `=` of the file as it saves it, which a
/// line written anew would undo.
fn relisted(text: &str, list: &str) -> String {
    let mut out = String::with_capacity(text.len() + list.len());
    let mut inside = false;
    let mut done = false;
    for each in text.split_inclusive('\n') {
        let bare = each.trim_end_matches(['\n', '\r']);
        if let Some(name) = edit::heading(bare) {
            inside = name == "AdditionalOptions";
        } else if inside
            && !done
            && edit::key_of(bare) == Some("extensions")
            && let Some((key, after)) = bare.split_once('=')
        {
            let gap = &after[..after.len() - after.trim_start().len()];
            out.push_str(&format!("{key}={gap}{list}"));
            out.push_str(&each[bare.len()..]);
            done = true;
            continue;
        }
        out.push_str(each);
    }
    out
}

// ── The colour scheme's section ──────────────────────────────────────────────

/// Where section `name` is in `lines`: its heading, and the line after its
/// last that isn't blank, which leaves the blank lines that part it from
/// the next section outside.
fn section_lines(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| edit::heading(l) == Some(name))?;
    let next = (lines.iter().skip(start + 1))
        .position(|l| edit::heading(l).is_some())
        .map_or(lines.len(), |n| start + 1 + n);
    let mut end = next;
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    Some((start, end))
}

/// `text`, a `color.ini`, with section `name` holding `body`: in place of
/// the section it has, else at the end, after a blank line. Every other
/// byte stays.
fn section(text: &str, name: &str, body: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let heading = format!("[{name}]\n");
    let Some((start, end)) = section_lines(&lines, name) else {
        let mut out = text.to_owned();
        if !out.is_empty() {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.ends_with("\n\n") {
                out.push('\n');
            }
        }
        out.push_str(&heading);
        out.push_str(body);
        return out;
    };
    let mut out = lines[..start].concat();
    out.push_str(&heading);
    out.push_str(body);
    if !body.ends_with('\n') && end < lines.len() {
        out.push('\n');
    }
    out.push_str(&lines[end..].concat());
    out
}

/// `text`, a `color.ini`, without section `name` and the blank lines
/// before it, which [`section`] put there; none where it has no such
/// section.
fn without_section(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (mut start, end) = section_lines(&lines, name)?;
    while start > 0 && lines[start - 1].trim().is_empty() {
        start -= 1;
    }
    Some(lines[..start].concat() + &lines[end..].concat())
}

// ── Applying and refreshing ──────────────────────────────────────────────────

/// spicetify writes the colours into Spotify's own files, and leaves a
/// running Spotify as it is: refresh never restarts it, and `-n` keeps
/// `apply` from doing so. Where Spotify updated itself since spicetify's
/// backup, refresh would fail, so spicetify backs Spotify up and applies
/// again instead, as its own message after an update asks the user to.
/// Where tonish's extension was listed or taken out of the list since
/// spicetify last applied, it applies, as refresh leaves the extensions
/// as they were.
fn reload() -> Result<(), String> {
    let config = xdg::config_home();
    if let Some(Outdated { spotify, backup }) = config.as_deref().and_then(outdated) {
        info!(
            spotify = %spotify,
            backup = %backup,
            "Spotify was updated, so Spicetify is applied again"
        );
        return spicetify(&["backup", "apply"], APPLY);
    }
    if let Some(listed) = config.as_deref().and_then(unapplied) {
        info!(
            listed,
            "tonish's Spotify extension changed, so Spicetify is applied again"
        );
        // Where apply fails, as after spicetify updated itself, which then
        // asks for `restore backup apply`, refresh still works, and Spotify
        // shows the colours as it starts.
        return spicetify(&["apply"], APPLY)
            .or_else(|e| spicetify(&["refresh"], REFRESH).and(Err(e)));
    }
    spicetify(&["refresh"], REFRESH)
}

/// Whether `config-xpui.ini` in config home `config` lists tonish's
/// extension, where Spotify's files, which only `apply` puts an extension
/// into, don't follow the list: Spotify's `index.html` holds the script's
/// tag where the list lacks it, or lacks it where the list has it, or holds
/// a copy of the script other than tonish's. None where they agree, and
/// where Spotify's files can't be read, as where Spicetify isn't applied:
/// apply would then apply it, which tonish leaves to the user.
fn unapplied(config: &Path) -> Option<bool> {
    let folder = config.join("spicetify");
    let config_xpui = fs::read_to_string(folder.join("config-xpui.ini")).ok()?;
    let listed = extensions(&config_xpui).contains(&EXTENSION);
    // spicetify fills it in itself at its first run, where it is blank.
    let spotify = value(&config_xpui, Some("Setting"), "spotify_path").filter(|p| !p.is_empty())?;
    let xpui = Path::new(spotify).join("Apps/xpui");
    let index = fs::read_to_string(xpui.join("index.html")).ok()?;
    // As `htmlMod` in spicetify's apply.go writes it.
    let tagged = index.contains(&format!("src='extensions/{EXTENSION}'"));
    let script = |folder: &Path| fs::read(folder.join(EXTENSION)).ok();
    let stale =
        listed && tagged && script(&xpui.join("extensions")) != script(&folder.join("Extensions"));
    (listed != tagged || stale).then_some(listed)
}

/// `spicetify -q -n` with `command`, which may run for `limit`. `-q`
/// silences its words, so an error has only its exit status.
fn spicetify(command: &[&str], limit: Duration) -> Result<(), String> {
    let mut run = Command::new("spicetify");
    run.args(["-q", "-n"]).args(command);
    let out = children::output_within(&mut run, limit)
        .map_err(|e| format!("cannot run spicetify: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let command = command.join(" ");
        Err(format!("spicetify {command} failed with {}", out.status))
    }
}

/// Spotify's version, and the one spicetify backed up, which differ.
#[derive(Debug, PartialEq)]
struct Outdated {
    spotify: String,
    backup: String,
}

/// Whether Spotify updated itself since spicetify backed it up, from
/// config home `config`, as spicetify checks it (`CheckStates` and
/// `backupstatus.Get` at v2.46.7): `[Backup]`'s `version` in
/// `config-xpui.ini` against `app.last-launched-version` in Spotify's
/// `prefs`, which `[Setting]`'s `prefs_path` names, else the one in the
/// config home. None where either is missing or blank: without a backup,
/// spicetify was never applied, and tonish never applies it for the first
/// time.
fn outdated(config: &Path) -> Option<Outdated> {
    let config_xpui = fs::read_to_string(config.join("spicetify/config-xpui.ini")).ok()?;
    let backup = value(&config_xpui, Some("Backup"), "version").filter(|v| !v.is_empty())?;
    let named = value(&config_xpui, Some("Setting"), "prefs_path")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let prefs = named.unwrap_or_else(|| config.join("spotify/prefs"));
    let prefs = fs::read_to_string(prefs).ok()?;
    let spotify = value(&prefs, None, "app.last-launched-version").filter(|v| !v.is_empty())?;
    (spotify != backup).then(|| Outdated {
        spotify: spotify.to_owned(),
        backup: backup.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{colours, hex};
    use super::*;
    use crate::testing::Folder;

    /// `config-xpui.ini` as spicetify saves it, with its `=` aligned, a
    /// theme with colours, a scheme the user picked and two extensions of
    /// their own.
    const CONFIG: &str = "[Setting]\nspotify_path           = /opt/spotify\n\
        current_theme          = Comfy\ncolor_scheme           = Comfy\n\n\
        [AdditionalOptions]\nextensions             = a.js| b.js\ncustom_apps            = \n";

    /// Comfy's `color.ini`, two schemes of its own.
    const COMFY: &str = "[Comfy]\ntext = ffffff\nmain = 000000\n\n[Mono]\ntext = eeeeee\n";

    /// A config home with Spicetify's `config` and its theme Comfy's
    /// `colours`.
    fn spicetify_home(name: &str, config: &str, colours: &str) -> Folder {
        let home = Folder::new(name);
        let comfy = home.path().join("spicetify/Themes/Comfy");
        fs::create_dir_all(&comfy).unwrap();
        fs::write(comfy.join("color.ini"), colours).unwrap();
        fs::write(home.path().join("spicetify/config-xpui.ini"), config).unwrap();
        home
    }

    fn read(home: &Folder, name: &str) -> String {
        fs::read_to_string(home.path().join("spicetify").join(name)).unwrap()
    }

    /// `put` with `scheme`, the dark side shown: whether it wrote and
    /// whether it edited.
    fn put_in(home: &Folder, scheme: &str) -> (bool, bool) {
        let colours = colours(scheme);
        let mut p = Put::new("spicetify", home.path(), &colours, "monospace");
        put(&mut p);
        (p.wrote, p.edited)
    }

    fn take_back_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("spicetify", home.path(), &colours, "monospace");
        take_back(&mut p);
        (p.wrote, p.edited)
    }

    /// The section's body as `put` writes it with `scheme`.
    fn body(scheme: &str) -> String {
        let colours = colours(scheme);
        let p = Put::new("spicetify", Path::new("/"), &colours, "monospace");
        p.render(TEMPLATE).unwrap()
    }

    /// The scheme the user picked in Comfy's own `color.ini` stays as it
    /// was, byte for byte, and `config-xpui.ini` picks tonish's in its
    /// place.
    #[test]
    fn the_tonish_section_is_written_into_the_current_theme_s_color_ini_and_picked() {
        let home = spicetify_home("spicetify-section", CONFIG, COMFY);
        assert_eq!(put_in(&home, "Nord"), (true, true));
        let colours = read(&home, "Themes/Comfy/color.ini");
        assert_eq!(colours, format!("{COMFY}\n[tonish]\n{}", body("Nord")));
        let surface = hex(&super::super::colours("Nord"), "surface");
        assert!(colours.contains(&format!("main               = {}\n", &surface[1..])));
        let config = read(&home, "config-xpui.ini");
        assert_eq!(
            value(&config, Some("Setting"), "color_scheme"),
            Some("tonish")
        );
        assert_eq!(config.matches("color_scheme").count(), 1, "{config}");
        assert_eq!(put_in(&home, "Nord"), (false, false), "as it was");
    }

    /// In its place, between the theme's own schemes, with the blank line
    /// that parts it from the next.
    #[test]
    fn a_second_write_replaces_the_section_and_keeps_the_rest() {
        let before = "[Comfy]\r\ntext = ffffff\n\n";
        let after = "\n[Mono]\ntext = eeeeee";
        let text = format!("{before}[tonish]\nold = 1\nmain = 123456\n{after}");
        let home = spicetify_home("spicetify-again", CONFIG, &text);
        put_in(&home, "Nord");
        let want = |scheme| format!("{before}[tonish]\n{}{after}", body(scheme));
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), want("Nord"));
        assert_eq!(put_in(&home, "Tokyo Night"), (true, false));
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), want("Tokyo Night"));
        let at_the_end = format!("{COMFY}\n[tonish]\nold = 1\n");
        let home = spicetify_home("spicetify-again-end", CONFIG, &at_the_end);
        put_in(&home, "Nord");
        let want = format!("{COMFY}\n[tonish]\n{}", body("Nord"));
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), want);
    }

    /// go-ini, which spicetify reads `color.ini` with, takes a `#` for a
    /// comment's start, which would leave the value empty. Every key that
    /// spicetify gives a default of its own is there (`BaseColorList` in
    /// spicetify 2.46.7's `utils/color.go`).
    #[test]
    fn colours_are_written_without_a_hash() {
        for scheme in ["Nord", "Rosé Pine"] {
            let body = body(scheme);
            let mut keys = Vec::new();
            for line in body.lines().filter(|l| edit::key_of(l).is_some()) {
                let value = edit::value_of(line).unwrap();
                assert!(
                    value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit()),
                    "{line}"
                );
                keys.push(edit::key_of(line).unwrap());
            }
            for key in [
                "text",
                "subtext",
                "main",
                "main-elevated",
                "highlight",
                "highlight-elevated",
                "sidebar",
                "player",
                "card",
                "shadow",
                "selected-row",
                "button",
                "button-active",
                "button-disabled",
                "tab-active",
                "notification",
                "notification-error",
                "misc",
            ] {
                assert!(keys.contains(&key), "{key}");
            }
            assert!(!body.contains('#'), "{body}");
        }
    }

    /// No theme named, or one without colours of its own: spicetify then
    /// shows Spotify's own colours, and nothing is written or picked.
    #[test]
    fn a_spicetify_without_a_theme_is_left_as_it_is() {
        for config in [
            CONFIG.replace(
                "current_theme          = Comfy",
                "current_theme          = ",
            ),
            CONFIG.replace("Comfy\ncolor", "Dribbblish\ncolor"),
            CONFIG.replace("current_theme          = Comfy\n", ""),
        ] {
            let home = spicetify_home("spicetify-no-theme", &config, COMFY);
            assert_eq!(put_in(&home, "Nord"), (false, false), "{config}");
            assert_eq!(read(&home, "config-xpui.ini"), config);
            assert_eq!(read(&home, "Themes/Comfy/color.ini"), COMFY);
            assert!(!home.path().join("spicetify/Extensions").exists());
        }
    }

    /// The pick and the section go, and the theme's first section shows
    /// again: the user's own pick, which tonish's replaced, isn't put back.
    #[test]
    fn spicetify_switched_off_loses_its_section_and_its_pick() {
        let home = spicetify_home("spicetify-take-back", CONFIG, COMFY);
        put_in(&home, "Nord");
        assert_eq!(take_back_in(&home), (true, true));
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), COMFY);
        let config = read(&home, "config-xpui.ini");
        assert_eq!(value(&config, Some("Setting"), "color_scheme"), None);
        assert_eq!(
            config,
            CONFIG
                .replace("color_scheme           = Comfy\n", "")
                .replace("a.js| b.js", "a.js|b.js")
        );
        assert_eq!(take_back_in(&home), (false, false), "once");
    }

    /// A scheme the user picked in place of tonish's while it was on.
    #[test]
    fn a_color_scheme_the_user_picked_stays_at_the_take_back() {
        let home = spicetify_home("spicetify-user-pick", CONFIG, COMFY);
        put_in(&home, "Nord");
        let file = home.path().join("spicetify/config-xpui.ini");
        let picked =
            read(&home, "config-xpui.ini").replace("color_scheme = tonish", "color_scheme = Mono");
        fs::write(&file, &picked).unwrap();
        take_back_in(&home);
        let config = read(&home, "config-xpui.ini");
        assert_eq!(
            value(&config, Some("Setting"), "color_scheme"),
            Some("Mono")
        );
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), COMFY);
    }

    /// A theme the user left for another while the switch was on keeps the
    /// section tonish wrote into it until the switch goes off.
    #[test]
    fn every_theme_loses_its_section_at_the_take_back() {
        let home = spicetify_home("spicetify-left-theme", CONFIG, COMFY);
        put_in(&home, "Nord");
        let mono = home.path().join("spicetify/Themes/Mono");
        fs::create_dir_all(&mono).unwrap();
        fs::write(mono.join("color.ini"), "[Mono]\ntext = eeeeee\n").unwrap();
        let file = home.path().join("spicetify/config-xpui.ini");
        let moved = read(&home, "config-xpui.ini").replace("= Comfy", "= Mono");
        fs::write(&file, moved).unwrap();
        put_in(&home, "Nord");
        assert!(read(&home, "Themes/Mono/color.ini").contains("[tonish]\n"));
        assert!(read(&home, "Themes/Comfy/color.ini").contains("[tonish]\n"));
        assert_eq!(take_back_in(&home), (true, true));
        assert_eq!(read(&home, "Themes/Comfy/color.ini"), COMFY);
        assert_eq!(
            read(&home, "Themes/Mono/color.ini"),
            "[Mono]\ntext = eeeeee\n"
        );
    }

    /// A config home with `config-xpui.ini` holding `config`, and Spotify's
    /// `prefs`, as Spotify writes it, giving `version` where there is one.
    fn versions(name: &str, config: &str, version: Option<&str>) -> Folder {
        let home = Folder::new(name);
        fs::create_dir_all(home.path().join("spicetify")).unwrap();
        fs::write(home.path().join("spicetify/config-xpui.ini"), config).unwrap();
        if let Some(version) = version {
            let prefs = home.path().join("spotify/prefs");
            fs::create_dir_all(prefs.parent().unwrap()).unwrap();
            let text =
                format!("app.autostart-configured=true\napp.last-launched-version=\"{version}\"\n");
            fs::write(prefs, text).unwrap();
        }
        home
    }

    const OLD: &str = "1.3.4.479.g2ab4dd8d";
    const NEW: &str = "1.3.12.335.g7bb3de2e";

    /// Spotify updated itself since spicetify backed it up, which a refresh
    /// would fail on, as spicetify's own check finds it.
    #[test]
    fn a_stale_backup_runs_backup_apply() {
        let config = format!("[Setting]\nprefs_path             = \n\n[Backup]\nversion = {OLD}\n");
        let home = versions("spicetify-stale", &config, Some(NEW));
        let want = Outdated {
            spotify: NEW.into(),
            backup: OLD.into(),
        };
        assert_eq!(outdated(home.path()), Some(want));
    }

    #[test]
    fn matching_versions_refresh() {
        let config = format!("[Setting]\n[Backup]\nversion = {NEW}\n");
        let home = versions("spicetify-matching", &config, Some(NEW));
        assert_eq!(outdated(home.path()), None);
    }

    /// Without a backup, spicetify was never applied, which tonish never
    /// does for the first time; without prefs, Spotify never ran.
    #[test]
    fn an_empty_backup_version_refreshes() {
        for config in [
            "[Backup]\nversion = \n",
            "[Setting]\ncurrent_theme = Comfy\n",
        ] {
            let home = versions("spicetify-no-backup", config, Some(NEW));
            assert_eq!(outdated(home.path()), None, "{config}");
        }
        let config = format!("[Backup]\nversion = {OLD}\n");
        let home = versions("spicetify-no-prefs", &config, None);
        assert_eq!(outdated(home.path()), None);
    }

    /// As spicetify finds them: the file `prefs_path` names where it is
    /// there, else Spotify's own in the config home.
    #[test]
    fn the_prefs_are_found_through_prefs_path_else_in_the_config_home() {
        let elsewhere = Folder::new("spicetify-prefs-elsewhere");
        let named = elsewhere.path().join("prefs");
        fs::write(&named, format!("app.last-launched-version=\"{NEW}\"\n")).unwrap();
        let config = |prefs: &Path| {
            format!(
                "[Setting]\nprefs_path = {}\n\n[Backup]\nversion = {OLD}\n",
                prefs.display()
            )
        };
        let home = versions("spicetify-prefs-named", &config(&named), Some(OLD));
        let found = outdated(home.path()).map(|o| o.spotify);
        assert_eq!(found.as_deref(), Some(NEW));
        let gone = elsewhere.path().join("gone");
        let home = versions("spicetify-prefs-fallback", &config(&gone), Some(NEW));
        let found = outdated(home.path()).map(|o| o.spotify);
        assert_eq!(found.as_deref(), Some(NEW));
    }

    /// As spicetify saves it, with its `=` aligned, which a pick written
    /// anew would undo at every write, as an edit of the user's config.
    #[test]
    fn an_aligned_color_scheme_line_is_left_alone() {
        assert_eq!(pick("[Setting]\ncolor_scheme          = tonish\n"), None);
        assert_eq!(
            pick("[Setting]\ncolor_scheme          = Comfy\n").as_deref(),
            Some("[Setting]\ncolor_scheme = tonish\n")
        );
        assert_eq!(
            pick("[Setting]\n[Other]\ncolor_scheme = tonish\n").as_deref(),
            Some("[Setting]\ncolor_scheme = tonish\n[Other]\ncolor_scheme = tonish\n")
        );
    }

    /// After the user's own, in spicetify's list form, and with the spaces
    /// before its `=` as spicetify aligned them.
    #[test]
    fn the_extension_is_written_and_listed_after_the_user_s_own() {
        let home = spicetify_home("spicetify-extension", CONFIG, COMFY);
        put_in(&home, "Nord");
        assert_eq!(read(&home, "Extensions/tonish.js"), SCRIPT);
        let config = read(&home, "config-xpui.ini");
        assert!(
            config.contains("\nextensions             = a.js|b.js|tonish.js\n"),
            "{config}"
        );
        assert_eq!(extensions(&config), ["a.js", "b.js", "tonish.js"]);
    }

    #[test]
    fn an_extension_listed_already_is_left_alone() {
        let text = "[Setting]\ncolor_scheme = tonish\n\n[AdditionalOptions]\nextensions = a.js | tonish.js\n";
        assert_eq!(point(text, true), None);
        assert_eq!(with_extension(text), None);
    }

    /// In `[AdditionalOptions]`, or in a section of its own where the file
    /// has none.
    #[test]
    fn a_config_without_an_extensions_line_gets_one() {
        let picked = "[Setting]\ncolor_scheme = tonish\n";
        let text = format!("{picked}\n[AdditionalOptions]\ncustom_apps = \n");
        assert_eq!(
            point(&text, true),
            Some(format!(
                "{picked}\n[AdditionalOptions]\nextensions = tonish.js\ncustom_apps = \n"
            ))
        );
        assert_eq!(
            point(picked, true),
            Some(format!(
                "{picked}\n[AdditionalOptions]\nextensions = tonish.js\n"
            ))
        );
    }

    /// The pick goes in the same write, and the extension's file after it;
    /// the list keeps the user's own, and is left empty as spicetify writes
    /// an empty list where tonish's was the only one.
    #[test]
    fn spicetify_switched_off_loses_its_extension_and_keeps_the_user_s() {
        let text = "[Setting]\ncolor_scheme = tonish\n[AdditionalOptions]\nextensions            = a.js|tonish.js|b.js\n";
        assert_eq!(
            unpoint(text).as_deref(),
            Some("[Setting]\n[AdditionalOptions]\nextensions            = a.js|b.js\n")
        );
        let only = "[AdditionalOptions]\nextensions            = tonish.js\r\n";
        assert_eq!(
            unpoint(only).as_deref(),
            Some("[AdditionalOptions]\nextensions            = \r\n")
        );
        assert_eq!(unpoint("[AdditionalOptions]\nextensions = a.js\n"), None);
        let home = spicetify_home("spicetify-extension-take-back", CONFIG, COMFY);
        put_in(&home, "Nord");
        take_back_in(&home);
        assert!(!home.path().join("spicetify/Extensions/tonish.js").exists());
        let config = read(&home, "config-xpui.ini");
        assert_eq!(extensions(&config), ["a.js", "b.js"]);
        assert_eq!(value(&config, Some("Setting"), "color_scheme"), None);
    }

    /// spicetify would only complain of an extension it can't find.
    #[test]
    fn an_extension_that_couldn_t_be_written_isn_t_listed() {
        let picked = point(CONFIG, false).unwrap();
        assert_eq!(
            value(&picked, Some("Setting"), "color_scheme"),
            Some("tonish")
        );
        assert_eq!(extensions(&picked), ["a.js", "b.js"]);
        assert!(picked.contains("a.js| b.js"), "{picked}");
        assert_eq!(point(&picked, false), None);
    }

    /// A config home whose `config-xpui.ini` lists tonish's extension where
    /// `listed`, and a Spotify whose page has its tag where `tagged`, with
    /// `copy` as the script Spotify holds, beside tonish's own.
    fn spotify(name: &str, listed: bool, tagged: bool, copy: Option<&str>) -> Folder {
        let home = Folder::new(name);
        let spotify = home.path().join("spotify-install");
        let xpui = spotify.join("Apps/xpui");
        fs::create_dir_all(xpui.join("extensions")).unwrap();
        fs::create_dir_all(home.path().join("spicetify/Extensions")).unwrap();
        let list = if listed { "a.js|tonish.js" } else { "a.js" };
        let config = format!(
            "[Setting]\nspotify_path           = {}\n\n[AdditionalOptions]\nextensions             = {list}\n",
            spotify.display()
        );
        fs::write(home.path().join("spicetify/config-xpui.ini"), config).unwrap();
        fs::write(home.path().join("spicetify/Extensions/tonish.js"), SCRIPT).unwrap();
        let tag = if tagged {
            "<script defer src='extensions/tonish.js'></script>"
        } else {
            ""
        };
        let page =
            format!("<body><link rel='stylesheet' class='userCSS' href='colors.css'>{tag}</body>");
        fs::write(xpui.join("index.html"), page).unwrap();
        if let Some(copy) = copy {
            fs::write(xpui.join("extensions/tonish.js"), copy).unwrap();
        }
        home
    }

    #[test]
    fn a_listed_extension_missing_from_spotify_s_page_applies() {
        let home = spotify("spicetify-missing", true, false, None);
        assert_eq!(unapplied(home.path()), Some(true));
    }

    /// So that Spotify loses the script's tag once the switch is off.
    #[test]
    fn an_extension_taken_out_of_the_list_but_still_in_the_page_applies() {
        let home = spotify("spicetify-taken-out", false, true, Some(SCRIPT));
        assert_eq!(unapplied(home.path()), Some(false));
    }

    /// As after an update of tonish, whose script then differs.
    #[test]
    fn an_older_copy_of_the_script_applies() {
        let home = spotify(
            "spicetify-older",
            true,
            true,
            Some("// an older tonish.js\n"),
        );
        assert_eq!(unapplied(home.path()), Some(true));
        let home = spotify("spicetify-no-copy", true, true, None);
        assert_eq!(unapplied(home.path()), Some(true));
    }

    #[test]
    fn a_list_spotify_follows_refreshes() {
        let home = spotify("spicetify-follows", true, true, Some(SCRIPT));
        assert_eq!(unapplied(home.path()), None);
        let home = spotify("spicetify-follows-unlisted", false, false, None);
        assert_eq!(unapplied(home.path()), None);
    }

    /// Where Spicetify was never applied, or restored, which an apply would
    /// apply: tonish leaves that to the user.
    #[test]
    fn a_spotify_without_spicetify_s_page_never_applies() {
        let home = spotify("spicetify-no-page", true, false, None);
        fs::remove_file(home.path().join("spotify-install/Apps/xpui/index.html")).unwrap();
        assert_eq!(unapplied(home.path()), None);
        let home = spotify("spicetify-blank-path", true, false, None);
        let file = home.path().join("spicetify/config-xpui.ini");
        let config = fs::read_to_string(&file).unwrap();
        let blank: String = (config.lines())
            .map(|l| {
                if l.starts_with("spotify_path") {
                    "spotify_path = \n".into()
                } else {
                    format!("{l}\n")
                }
            })
            .collect();
        fs::write(&file, blank).unwrap();
        assert_eq!(unapplied(home.path()), None);
    }
}
