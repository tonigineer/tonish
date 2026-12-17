//! Code: its colours as four themes of an extension of tonish's own,
//! `tonish.tonish`: tonish and tonish Modern, each as "… Dark" and
//! "… Light", which Code - OSS and VSCodium, both keeping their extensions
//! in `~/.vscode-oss`, get once through their own command line. tonish
//! then writes every theme file at every change, and a running Code takes
//! each at once, as it watches the theme it shows where the extension asks
//! for it with `_watch`. Code's settings are left alone, as the user's
//! choice of theme is theirs: they name a dark and a light one of tonish's,
//! which Code follows with the desktop's light or dark, as GTK's switch,
//! `theme.apps.gtk`, sets it.
//!
//! The command line installs the extension, rather than tonish adding its
//! folder to `extensions/extensions.json`: Code loads only what that list
//! names, and rewrites it itself, reading, changing and writing it back
//! with no lock against another process, so that an edit of tonish's could
//! be lost, or undo one of Code's (Code 1.138.0's
//! `extensionsProfileScannerService.ts`). The command line has Code's own
//! code write it, once.
//!
//! The extension holds a theme for each side, rather than one theme of the
//! side tonish shows, as kitty's is: only `uiTheme` in `package.json` makes
//! a theme light or dark, and Code reads that only as its window loads, so
//! that a light theme on a dark base would take Code's dark defaults for
//! every colour it leaves out (`colorThemeData.ts`).
//!
//! The four themes are made from one table of Code's keys rather than from
//! templates, as a theme of Code's names some 280 colours: each side fills
//! the table with its own roles, and tonish Modern is the plain table with
//! lists of its keys set to Modern's looks, so that a colour changed in the
//! table changes in all four, and the syntax and the terminal look alike
//! in both. Code has no transparent theme, as Zed has: its main window is
//! always opaque, as only its auxiliary windows ask Electron for a
//! transparent one (`auxiliaryWindowsMainService.ts` and `windows.ts`), so
//! that a colour with an alpha would only blend into Code's own
//! background, and such a theme could be no clearer than Modern, one colour
//! without lines.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use renderer::Rgba;
use serde_json::{Map, Value, json};
use tracing::{debug, info, warn};

use self::Colour::{Role, Tint};
use super::kinds::Kind;
use super::{Put, Target, write};
use crate::config::color_text;
use crate::theme::roles::Roles;
use crate::{children, xdg};

pub(super) const APP: Target = Target {
    name: "code",
    on: |a| a.code,
    folders: &[ROOT],
    put,
    take_back,
    reload: Some(reload),
    reads_itself: None,
};

/// Code's own folder, as Code - OSS's and VSCodium's `product.json` name
/// it in `dataFolderName`. Microsoft's Visual Studio Code keeps its own in
/// `~/.vscode`, and is left out: Arch's `code` package, Code - OSS, has a
/// `code` command line too, which installs into this one.
const ROOT: &str = "~/.vscode-oss";

const PACKAGE: &str = include_str!("../../../../../assets/app-colours/code/package.json");

/// The extension's id, its `publisher` and `name` in `package.json`.
const ID: &str = "tonish.tonish";

/// The version in `package.json`, raised at every change of it: Code
/// writes the installed `package.json` again in its own form, so that only
/// the version tells an extension installed from an older one, which is
/// then installed again.
const VERSION: &str = "1.3.0";

/// Every theme, each kind in both sides, dark first, in the order of
/// `package.json`.
const THEMES: [(Kind, bool); 4] = [
    (Kind::Normal, false),
    (Kind::Normal, true),
    (Kind::Modern, false),
    (Kind::Modern, true),
];

/// Code's command lines, Code - OSS's and then VSCodium's: the first that
/// starts installs.
const COMMANDS: [&str; 2] = ["code-oss", "codium"];

/// How long Code's command line may take, which installed in 0.2 s here:
/// the limit only keeps one that hangs from holding the thread for good.
const COMMAND: Duration = Duration::from_secs(60);

/// How long Code is given to switch to its other theme, once the desktop's
/// light or dark changed.
const SWITCH: Duration = Duration::from_secs(1);

fn put(p: &mut Put) {
    put_with(p, install);
}

/// As [`put`], with `install` for Code's command line, which is given the
/// extension packed as a `.vsix` and the folder of Code's extensions.
pub(super) fn put_with(p: &mut Put, install: impl FnOnce(&[u8], &Path) -> Result<(), String>) {
    let Some(extensions) = extensions(p) else {
        return;
    };
    let installed = match installed(&extensions) {
        Ok(installed) => installed,
        // Code can't read the list either, and an install would only add to
        // a list it can't read.
        Err(e) => {
            warn!("cannot read Code's extensions: {e}");
            return;
        }
    };
    let themes = themes(p);
    let current = (installed.filter(|i| i.version == VERSION))
        .and_then(|i| i.folder)
        .filter(|f| f.is_dir());
    if let Some(folder) = current {
        for (name, text) in &themes {
            p.write(&folder.join("themes").join(name), text);
        }
        return;
    }
    let paths: Vec<_> = (themes.iter())
        .map(|(name, _)| format!("extension/themes/{name}"))
        .collect();
    let mut files = vec![("extension/package.json", PACKAGE.as_bytes())];
    files.extend(
        (paths.iter().zip(&themes)).map(|(path, (_, text))| (path.as_str(), text.as_bytes())),
    );
    match install(&vsix(&files), &extensions) {
        Ok(()) => {
            info!(version = VERSION, "Code gets tonish's themes");
            p.wrote = true;
        }
        Err(e) => warn!("cannot install tonish's themes into Code: {e}"),
    }
}

fn take_back(p: &mut Put) {
    take_back_with(p, uninstall);
}

/// As [`take_back`], with `uninstall` for Code's command line, which is
/// given the folder of Code's extensions. Where a window shows one of
/// tonish's themes, Code then falls back on its default dark theme and
/// writes it into its settings, as the theme of the side shown
/// (`workbenchThemeService.ts`), as it does whenever the theme it shows
/// goes.
fn take_back_with(p: &mut Put, uninstall: impl FnOnce(&Path) -> Result<(), String>) {
    let Some(extensions) = extensions(p) else {
        return;
    };
    match installed(&extensions) {
        Ok(Some(_)) => {}
        Ok(None) => return,
        // Not a warning, as it would come at every job while Code is
        // switched off: Code can't read the list either, and so shows none
        // of tonish's themes.
        Err(e) => {
            debug!("cannot read Code's extensions: {e}");
            return;
        }
    }
    match uninstall(&extensions) {
        Ok(()) => {
            info!("Code loses tonish's themes");
            p.wrote = true;
        }
        Err(e) => warn!("cannot uninstall tonish's themes from Code: {e}"),
    }
}

/// The folder of Code's extensions, in Code's own folder; none where Code
/// isn't there.
fn extensions(p: &Put) -> Option<PathBuf> {
    let root = p.folders(APP.folders).into_iter().next()?;
    Some(root.join("extensions"))
}

/// tonish's extension, as Code's list of extensions names it.
#[derive(Debug, PartialEq)]
struct Installed {
    /// Its folder, which may be gone; none where the entry names none.
    folder: Option<PathBuf>,
    version: String,
}

/// tonish's extension, where `extensions.json` in `extensions`, the folder
/// of Code's extensions, lists it; none where it doesn't, or there is no
/// list yet. The list is only read: Code writes it. One that isn't a JSON
/// list, which Code can't read either, gives an error.
fn installed(extensions: &Path) -> Result<Option<Installed>, String> {
    let text = match fs::read_to_string(extensions.join("extensions.json")) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    // Code reads a blank list as an empty one.
    if text.trim().is_empty() {
        return Ok(None);
    }
    let list: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let entries = list.as_array().ok_or("it isn't a list")?;
    let ours =
        |e: &&Value| (e["identifier"]["id"].as_str()).is_some_and(|id| id.eq_ignore_ascii_case(ID));
    let Some(entry) = entries.iter().find(ours) else {
        return Ok(None);
    };
    // As Code finds it: the folder relative to the list's, else the path
    // an older Code wrote.
    let relative = (entry["relativeLocation"].as_str())
        .filter(|r| !r.is_empty())
        .map(|r| extensions.join(r));
    let folder = relative.or_else(|| entry["location"]["path"].as_str().map(PathBuf::from));
    Ok(Some(Installed {
        folder,
        version: entry["version"].as_str().unwrap_or_default().to_owned(),
    }))
}

// ── The themes ───────────────────────────────────────────────────────────────

/// Every theme file, by name, each made in its own side, with a first line
/// naming the side tonish shows: a change of it alone leaves both sides'
/// colours as they were, which would write nothing, where Code needs every
/// file written again, for [`reload`].
fn themes(p: &Put) -> Vec<(String, String)> {
    let shown = if p.colours.shows_light {
        "light"
    } else {
        "dark"
    };
    let themes = THEMES.iter().map(|&(kind, light)| {
        let roles = if light {
            &p.colours.light
        } else {
            &p.colours.dark
        };
        let theme = theme(kind, light, roles);
        let text = format!("// Written while the desktop showed {shown}.\n{theme:#}\n");
        (file(kind, light), text)
    });
    themes.collect()
}

/// The theme of `kind` in the light side where `light`, else the dark, in
/// `roles`, that side's. Both kinds take one table, so that a colour
/// changed in it changes in all four themes, and Modern its looks over it.
fn theme(kind: Kind, light: bool, roles: &Roles) -> Value {
    let mut colours: Map<String, Value> = (COLOURS.iter())
        .filter_map(|&(key, colour)| Some((key.to_owned(), colour.text(roles)?.into())))
        .collect();
    if kind == Kind::Modern {
        for (keys, colour) in MODERN {
            if let Some(text) = colour.text(roles) {
                for key in keys {
                    colours.insert((*key).to_owned(), text.clone().into());
                }
            }
        }
    }
    let style = |role: Option<&'static str>, font: &str| {
        let mut style = Map::new();
        if let Some(text) = role.and_then(|role| Role(role).text(roles)) {
            style.insert("foreground".into(), text.into());
        }
        if !font.is_empty() {
            style.insert("fontStyle".into(), font.into());
        }
        Value::Object(style)
    };
    let tokens: Vec<_> = (TOKENS.iter())
        .map(|&(scopes, role, font)| json!({ "scope": scopes, "settings": style(role, font) }))
        .collect();
    let semantic: Map<String, Value> = (SEMANTIC.iter())
        .map(|&(selector, role, font)| (selector.to_owned(), style(role, font)))
        .collect();
    json!({
        "name": kind.name(light),
        "type": if light { "light" } else { "dark" },
        "semanticHighlighting": true,
        "semanticTokenColors": semantic,
        "tokenColors": tokens,
        "colors": colours,
    })
}

/// A colour of a theme: a role of its side, or a role at an alpha, for what
/// Code draws over the text and its background, such as a selection.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Colour {
    Role(&'static str),
    Tint(&'static str, u8),
}

impl Colour {
    /// The colour as a theme writes it, `#rrggbb` or `#rrggbbaa`; none where
    /// `roles` has no such role.
    fn text(self, roles: &Roles) -> Option<String> {
        match self {
            Role(role) => roles.get(role).map(color_text),
            Tint(role, a) => roles.get(role).map(|c| color_text(Rgba { a, ..c })),
        }
    }
}

/// The alpha of Modern's hover, Zed's Modern's too.
const HOVER: u8 = 0x0f;

/// Modern's looks, each a list of keys and the colour they all take, over
/// the plain theme's [`COLOURS`].
const MODERN: [(&[&str], Colour); 8] = [
    (&PARTS, Role("surface")),
    (&LINES, Role("surface")),
    (&POPUPS, Role("surface_container_high")),
    (&OUTLINES, Role("outline_variant")),
    (&FIELDS, Role("surface_container_highest")),
    (&MARKS, Role("primary")),
    (&ON_MARKS, Role("on_primary")),
    (&HOVERS, Tint("on_surface", HOVER)),
];

/// The syntax's colours by TextMate scope, each line one of the highlight
/// groups of tonish's Neovim template, with that group's role and style, so
/// that code looks alike in both: the code in the terminal's colours, as
/// base16 schemes colour it, so that a scheme's own colours for code show,
/// each by its text twin, which reads on the editor's background where the
/// scheme's own is too faint. Of the selectors that match a token, the most
/// specific wins, whatever their order, so that `keyword.operator` takes
/// Operator's colour over Keyword's. Variables and punctuation take the
/// terminal's foreground, as Neovim's Identifier and Delimiter do, rather
/// than the editor's text.
const TOKENS: [(&[&str], Option<&str>, &str); 18] = [
    // Comment.
    (
        &["comment", "punctuation.definition.comment"],
        Some("text_bright_black"),
        "italic",
    ),
    // String and Character.
    (
        &[
            "string",
            "punctuation.definition.string",
            "constant.character",
        ],
        Some("text_normal_green"),
        "",
    ),
    // Constant, Number and Boolean.
    (
        &[
            "constant",
            "constant.numeric",
            "constant.language",
            "support.constant",
            "variable.other.constant",
            "variable.other.enummember",
        ],
        Some("text_normal_magenta"),
        "",
    ),
    // Identifier, Delimiter and `@variable`.
    (
        &[
            "variable",
            "variable.parameter",
            "variable.other",
            "punctuation",
            "meta.brace",
        ],
        Some("text_foreground"),
        "",
    ),
    // Function.
    (
        &[
            "entity.name.function",
            "support.function",
            "variable.function",
        ],
        Some("text_normal_blue"),
        "",
    ),
    // Statement and Keyword.
    (
        &["keyword", "storage", "storage.type", "storage.modifier"],
        Some("text_normal_red"),
        "",
    ),
    // Operator.
    (&["keyword.operator"], Some("text_normal_cyan"), ""),
    // PreProc, with Include, Define and Macro, which Neovim links to it.
    (
        &[
            "meta.preprocessor",
            "keyword.control.directive",
            "keyword.control.import",
            "entity.name.function.preprocessor",
            "entity.name.function.macro",
            "support.function.macro",
            "meta.attribute",
        ],
        Some("text_normal_yellow"),
        "",
    ),
    // Type.
    (
        &[
            "entity.name.type",
            "entity.name.class",
            "entity.name.namespace",
            "entity.other.inherited-class",
            "support.type",
            "support.class",
        ],
        Some("text_normal_yellow"),
        "",
    ),
    // Special, with SpecialChar and Tag, which Neovim links to it, and the
    // builtins and the punctuation around code inside a string, whose
    // Tree-sitter groups Neovim links to it too.
    (
        &[
            "constant.character.escape",
            "constant.other.placeholder",
            "string.regexp",
            "entity.name.tag",
            "variable.language",
            "storage.type.primitive",
            "storage.type.built-in",
            "punctuation.section.embedded",
        ],
        Some("text_normal_cyan"),
        "",
    ),
    // Error.
    (&["invalid", "invalid.illegal"], Some("error"), ""),
    // Title.
    (
        &["markup.heading", "entity.name.section"],
        Some("primary"),
        "bold",
    ),
    // Added, Changed and Removed.
    (&["markup.inserted"], Some("text_normal_green"), ""),
    (&["markup.changed"], Some("text_normal_yellow"), ""),
    (&["markup.deleted"], Some("text_normal_red"), ""),
    // Neovim's own `@markup.strong` and `@markup.italic`, and Underlined,
    // which its `@markup.link` links to.
    (&["markup.bold"], None, "bold"),
    (&["markup.italic"], None, "italic"),
    (&["markup.underline.link"], None, "underline"),
];

/// The semantic tokens' colours where the scopes Code falls back on for
/// them would differ from Neovim's: Neovim strikes out what the language
/// server marks deprecated (its `@lsp.mod.deprecated`). Every other token
/// takes the colour of its scope in [`TOKENS`], by Code's own mapping of
/// token types to scopes.
const SEMANTIC: [(&str, Option<&str>, &str); 1] = [("*.deprecated", None, "strikethrough")];

/// The workbench's colours of tonish's plain theme, by the keys of Code's
/// theme colour reference
/// (<https://code.visualstudio.com/api/references/theme-color>): the editor on
/// the scheme's surface, the window's parts around it a step off it, and the
/// popups a step further, outlined, as tonish's own panels are. Warnings
/// take the terminal's yellow, as in Neovim's template and GTK's files: its
/// text twin for what Code draws in it on the window, and `warning` for a
/// fill, with `on_warning` on it. Selections, matches and hovers are tints,
/// as Code draws them over the text and its background. A key left out
/// takes Code's default for the base `package.json` gives the theme, `vs`
/// or `vs-dark`.
const COLOURS: [(&str, Colour); 279] = [
    ("foreground", Role("on_surface")),
    ("descriptionForeground", Role("on_surface_variant")),
    ("disabledForeground", Role("outline")),
    ("errorForeground", Role("error")),
    ("icon.foreground", Role("on_surface_variant")),
    ("focusBorder", Role("primary")),
    ("selection.background", Tint("primary", 0x40)),
    ("widget.border", Role("outline_variant")),
    ("widget.shadow", Tint("shadow", 0x66)),
    ("sash.hoverBorder", Role("primary")),
    ("textLink.foreground", Role("primary")),
    ("textLink.activeForeground", Role("primary")),
    ("textPreformat.foreground", Role("tertiary")),
    ("textBlockQuote.background", Role("surface_container_low")),
    ("textBlockQuote.border", Role("outline_variant")),
    ("textCodeBlock.background", Role("surface_container_low")),
    ("progressBar.background", Role("primary")),
    ("titleBar.activeBackground", Role("surface_container_low")),
    ("titleBar.activeForeground", Role("on_surface")),
    ("titleBar.inactiveBackground", Role("surface_container_low")),
    ("titleBar.inactiveForeground", Role("on_surface_variant")),
    ("titleBar.border", Role("outline_variant")),
    ("commandCenter.background", Role("surface_container")),
    ("commandCenter.foreground", Role("on_surface")),
    (
        "commandCenter.activeBackground",
        Role("surface_container_high"),
    ),
    ("commandCenter.border", Role("outline_variant")),
    ("activityBar.background", Role("surface_container_low")),
    ("activityBar.foreground", Role("on_surface")),
    ("activityBar.inactiveForeground", Role("on_surface_variant")),
    ("activityBar.activeBorder", Role("primary")),
    ("activityBar.border", Role("outline_variant")),
    ("activityBarBadge.background", Role("primary")),
    ("activityBarBadge.foreground", Role("on_primary")),
    ("activityBarTop.foreground", Role("on_surface")),
    (
        "activityBarTop.inactiveForeground",
        Role("on_surface_variant"),
    ),
    ("activityBarTop.activeBorder", Role("primary")),
    ("sideBar.background", Role("surface_container_low")),
    ("sideBar.foreground", Role("on_surface")),
    ("sideBar.border", Role("outline_variant")),
    ("sideBarTitle.background", Role("surface_container_low")),
    ("sideBarTitle.foreground", Role("on_surface")),
    (
        "sideBarSectionHeader.background",
        Role("surface_container_low"),
    ),
    ("sideBarSectionHeader.foreground", Role("on_surface")),
    ("sideBarSectionHeader.border", Role("outline_variant")),
    ("editor.background", Role("surface")),
    ("editor.foreground", Role("on_surface")),
    ("editorCursor.foreground", Role("primary")),
    ("editorLineNumber.foreground", Role("outline")),
    ("editorLineNumber.activeForeground", Role("on_surface")),
    (
        "editor.lineHighlightBackground",
        Role("surface_container_low"),
    ),
    ("editor.lineHighlightBorder", Role("surface_container_low")),
    ("editor.selectionBackground", Tint("primary", 0x40)),
    ("editor.inactiveSelectionBackground", Tint("primary", 0x20)),
    ("editor.selectionHighlightBackground", Tint("primary", 0x26)),
    ("editor.wordHighlightBackground", Tint("on_surface", 0x1a)),
    (
        "editor.wordHighlightStrongBackground",
        Tint("on_surface", 0x26),
    ),
    ("editor.findMatchBackground", Tint("tertiary", 0x80)),
    (
        "editor.findMatchHighlightBackground",
        Tint("tertiary", 0x40),
    ),
    ("editorWhitespace.foreground", Role("outline_variant")),
    ("editorIndentGuide.background1", Role("outline_variant")),
    ("editorIndentGuide.activeBackground1", Role("outline")),
    ("editorRuler.foreground", Role("outline_variant")),
    ("editorBracketMatch.background", Tint("primary", 0x26)),
    ("editorBracketMatch.border", Role("primary")),
    ("editorLink.activeForeground", Role("primary")),
    ("editorCodeLens.foreground", Role("on_surface_variant")),
    ("editorInlayHint.foreground", Role("on_surface_variant")),
    ("editorInlayHint.background", Role("surface_container_low")),
    ("editorGhostText.foreground", Role("outline")),
    ("editorError.foreground", Role("error")),
    ("editorWarning.foreground", Role("text_normal_yellow")),
    ("editorInfo.foreground", Role("primary")),
    ("editorHint.foreground", Role("secondary")),
    ("editorGutter.background", Role("surface")),
    (
        "editorGutter.addedBackground",
        Role("terminal_normal_green"),
    ),
    (
        "editorGutter.modifiedBackground",
        Role("terminal_normal_yellow"),
    ),
    (
        "editorGutter.deletedBackground",
        Role("terminal_normal_red"),
    ),
    ("editorOverviewRuler.border", Role("outline_variant")),
    ("editorOverviewRuler.errorForeground", Role("error")),
    (
        "editorOverviewRuler.warningForeground",
        Role("text_normal_yellow"),
    ),
    ("editorOverviewRuler.infoForeground", Role("primary")),
    (
        "editorOverviewRuler.addedForeground",
        Tint("terminal_normal_green", 0x99),
    ),
    (
        "editorOverviewRuler.modifiedForeground",
        Tint("terminal_normal_yellow", 0x99),
    ),
    (
        "editorOverviewRuler.deletedForeground",
        Tint("terminal_normal_red", 0x99),
    ),
    ("editorStickyScroll.background", Role("surface")),
    (
        "editorStickyScrollHover.background",
        Role("surface_container_low"),
    ),
    ("minimap.background", Role("surface")),
    ("minimap.findMatchHighlight", Role("tertiary")),
    ("minimap.errorHighlight", Role("error")),
    ("breadcrumb.background", Role("surface")),
    ("breadcrumb.foreground", Role("on_surface_variant")),
    ("breadcrumb.focusForeground", Role("on_surface")),
    ("breadcrumb.activeSelectionForeground", Role("on_surface")),
    ("editorGroup.border", Role("outline_variant")),
    ("editorGroup.emptyBackground", Role("surface")),
    ("editorGroup.dropBackground", Tint("primary", 0x26)),
    (
        "editorGroupHeader.tabsBackground",
        Role("surface_container_low"),
    ),
    ("editorGroupHeader.tabsBorder", Role("outline_variant")),
    ("editorGroupHeader.noTabsBackground", Role("surface")),
    ("tab.activeBackground", Role("surface")),
    ("tab.activeForeground", Role("on_surface")),
    ("tab.activeBorderTop", Role("primary")),
    ("tab.inactiveBackground", Role("surface_container_low")),
    ("tab.inactiveForeground", Role("on_surface_variant")),
    ("tab.unfocusedActiveForeground", Role("on_surface_variant")),
    ("tab.unfocusedActiveBorderTop", Role("outline")),
    ("tab.border", Role("outline_variant")),
    ("tab.hoverBackground", Tint("on_surface", 0x1a)),
    ("editorWidget.background", Role("surface_container")),
    ("editorWidget.foreground", Role("on_surface")),
    ("editorWidget.border", Role("outline_variant")),
    ("editorSuggestWidget.background", Role("surface_container")),
    ("editorSuggestWidget.foreground", Role("on_surface")),
    ("editorSuggestWidget.border", Role("outline_variant")),
    (
        "editorSuggestWidget.selectedBackground",
        Role("primary_container"),
    ),
    (
        "editorSuggestWidget.selectedForeground",
        Role("on_primary_container"),
    ),
    ("editorSuggestWidget.highlightForeground", Role("primary")),
    (
        "editorSuggestWidget.focusHighlightForeground",
        Role("on_primary_container"),
    ),
    ("editorHoverWidget.background", Role("surface_container")),
    ("editorHoverWidget.foreground", Role("on_surface")),
    ("editorHoverWidget.border", Role("outline_variant")),
    ("breadcrumbPicker.background", Role("surface_container")),
    ("menu.background", Role("surface_container")),
    ("menu.foreground", Role("on_surface")),
    ("menu.border", Role("outline_variant")),
    ("menu.selectionBackground", Role("primary_container")),
    ("menu.selectionForeground", Role("on_primary_container")),
    ("menu.separatorBackground", Role("outline_variant")),
    ("quickInput.background", Role("surface_container")),
    ("quickInput.foreground", Role("on_surface")),
    ("quickInputTitle.background", Role("surface_container_high")),
    ("quickInputList.focusBackground", Role("primary_container")),
    (
        "quickInputList.focusForeground",
        Role("on_primary_container"),
    ),
    ("pickerGroup.foreground", Role("primary")),
    ("pickerGroup.border", Role("outline_variant")),
    ("notifications.background", Role("surface_container")),
    ("notifications.foreground", Role("on_surface")),
    ("notifications.border", Role("outline_variant")),
    (
        "notificationCenterHeader.background",
        Role("surface_container_high"),
    ),
    ("notificationCenterHeader.foreground", Role("on_surface")),
    ("notificationLink.foreground", Role("primary")),
    ("notificationsErrorIcon.foreground", Role("error")),
    (
        "notificationsWarningIcon.foreground",
        Role("text_normal_yellow"),
    ),
    ("notificationsInfoIcon.foreground", Role("primary")),
    ("debugToolBar.background", Role("surface_container")),
    ("debugToolBar.border", Role("outline_variant")),
    ("peekView.border", Role("primary")),
    ("peekViewEditor.background", Role("surface_container_low")),
    (
        "peekViewEditor.matchHighlightBackground",
        Tint("tertiary", 0x66),
    ),
    ("peekViewResult.background", Role("surface_container")),
    (
        "peekViewResult.matchHighlightBackground",
        Tint("tertiary", 0x66),
    ),
    (
        "peekViewResult.selectionBackground",
        Role("primary_container"),
    ),
    (
        "peekViewResult.selectionForeground",
        Role("on_primary_container"),
    ),
    ("peekViewTitle.background", Role("surface_container")),
    ("peekViewTitleLabel.foreground", Role("on_surface")),
    (
        "peekViewTitleDescription.foreground",
        Role("on_surface_variant"),
    ),
    ("input.background", Role("surface_container_high")),
    ("input.foreground", Role("on_surface")),
    ("input.border", Role("outline_variant")),
    ("input.placeholderForeground", Role("on_surface_variant")),
    ("inputOption.activeBackground", Role("primary_container")),
    ("inputOption.activeForeground", Role("on_primary_container")),
    ("inputOption.activeBorder", Role("primary")),
    ("inputOption.hoverBackground", Tint("on_surface", 0x1a)),
    ("inputValidation.errorBackground", Role("error_container")),
    (
        "inputValidation.errorForeground",
        Role("on_error_container"),
    ),
    ("inputValidation.errorBorder", Role("error")),
    (
        "inputValidation.warningBackground",
        Role("warning_container"),
    ),
    (
        "inputValidation.warningForeground",
        Role("on_warning_container"),
    ),
    ("inputValidation.warningBorder", Role("warning")),
    ("inputValidation.infoBackground", Role("primary_container")),
    (
        "inputValidation.infoForeground",
        Role("on_primary_container"),
    ),
    ("inputValidation.infoBorder", Role("primary")),
    ("dropdown.background", Role("surface_container_high")),
    ("dropdown.foreground", Role("on_surface")),
    ("dropdown.border", Role("outline_variant")),
    ("dropdown.listBackground", Role("surface_container")),
    ("checkbox.background", Role("surface_container_high")),
    ("checkbox.foreground", Role("on_surface")),
    ("checkbox.border", Role("outline_variant")),
    ("keybindingLabel.background", Role("surface_container_high")),
    ("keybindingLabel.foreground", Role("on_surface")),
    ("keybindingLabel.border", Role("outline_variant")),
    ("keybindingLabel.bottomBorder", Role("outline_variant")),
    ("button.background", Role("primary")),
    ("button.foreground", Role("on_primary")),
    ("button.hoverBackground", Tint("primary", 0xe6)),
    ("button.secondaryBackground", Role("surface_container_high")),
    ("button.secondaryForeground", Role("on_surface")),
    (
        "button.secondaryHoverBackground",
        Role("surface_container_highest"),
    ),
    ("badge.background", Role("primary_container")),
    ("badge.foreground", Role("on_primary_container")),
    ("toolbar.hoverBackground", Tint("on_surface", 0x1a)),
    ("scrollbar.shadow", Tint("shadow", 0x66)),
    ("scrollbarSlider.background", Tint("outline_variant", 0x80)),
    ("scrollbarSlider.hoverBackground", Tint("outline", 0x80)),
    ("scrollbarSlider.activeBackground", Role("outline")),
    ("list.activeSelectionBackground", Role("primary_container")),
    (
        "list.activeSelectionForeground",
        Role("on_primary_container"),
    ),
    (
        "list.activeSelectionIconForeground",
        Role("on_primary_container"),
    ),
    (
        "list.inactiveSelectionBackground",
        Role("surface_container_high"),
    ),
    ("list.inactiveSelectionForeground", Role("on_surface")),
    ("list.hoverBackground", Tint("on_surface", 0x1a)),
    ("list.hoverForeground", Role("on_surface")),
    ("list.focusOutline", Role("primary")),
    ("list.highlightForeground", Role("primary")),
    ("list.dropBackground", Tint("primary", 0x26)),
    ("list.errorForeground", Role("error")),
    ("list.warningForeground", Role("text_normal_yellow")),
    ("tree.indentGuidesStroke", Role("outline_variant")),
    ("panel.background", Role("surface")),
    ("panel.border", Role("outline_variant")),
    ("panelTitle.activeForeground", Role("on_surface")),
    ("panelTitle.inactiveForeground", Role("on_surface_variant")),
    ("panelTitle.activeBorder", Role("primary")),
    ("panelInput.border", Role("outline_variant")),
    ("panelSection.border", Role("outline_variant")),
    (
        "panelSectionHeader.background",
        Role("surface_container_low"),
    ),
    ("terminal.background", Role("terminal_background")),
    ("terminal.foreground", Role("terminal_foreground")),
    (
        "terminal.selectionBackground",
        Role("terminal_selection_bg"),
    ),
    (
        "terminal.selectionForeground",
        Role("terminal_selection_fg"),
    ),
    ("terminal.border", Role("outline_variant")),
    ("terminal.tab.activeBorder", Role("primary")),
    ("terminalCursor.foreground", Role("terminal_cursor")),
    ("terminalCursor.background", Role("terminal_cursor_text")),
    ("terminal.ansiBlack", Role("terminal_normal_black")),
    ("terminal.ansiRed", Role("terminal_normal_red")),
    ("terminal.ansiGreen", Role("terminal_normal_green")),
    ("terminal.ansiYellow", Role("terminal_normal_yellow")),
    ("terminal.ansiBlue", Role("terminal_normal_blue")),
    ("terminal.ansiMagenta", Role("terminal_normal_magenta")),
    ("terminal.ansiCyan", Role("terminal_normal_cyan")),
    ("terminal.ansiWhite", Role("terminal_normal_white")),
    ("terminal.ansiBrightBlack", Role("terminal_bright_black")),
    ("terminal.ansiBrightRed", Role("terminal_bright_red")),
    ("terminal.ansiBrightGreen", Role("terminal_bright_green")),
    ("terminal.ansiBrightYellow", Role("terminal_bright_yellow")),
    ("terminal.ansiBrightBlue", Role("terminal_bright_blue")),
    (
        "terminal.ansiBrightMagenta",
        Role("terminal_bright_magenta"),
    ),
    ("terminal.ansiBrightCyan", Role("terminal_bright_cyan")),
    ("terminal.ansiBrightWhite", Role("terminal_bright_white")),
    ("statusBar.background", Role("surface_container_low")),
    ("statusBar.foreground", Role("on_surface_variant")),
    ("statusBar.border", Role("outline_variant")),
    (
        "statusBar.noFolderBackground",
        Role("surface_container_low"),
    ),
    ("statusBar.debuggingBackground", Role("tertiary")),
    ("statusBar.debuggingForeground", Role("on_tertiary")),
    ("statusBarItem.hoverBackground", Tint("on_surface", 0x1a)),
    ("statusBarItem.remoteBackground", Role("primary")),
    ("statusBarItem.remoteForeground", Role("on_primary")),
    (
        "statusBarItem.prominentBackground",
        Role("surface_container_high"),
    ),
    ("statusBarItem.errorBackground", Role("error")),
    ("statusBarItem.errorForeground", Role("on_error")),
    ("statusBarItem.warningBackground", Role("warning")),
    ("statusBarItem.warningForeground", Role("on_warning")),
    // The diffs, the merges and the files' git states take the terminal's
    // green, yellow and red, as Neovim's do, so that a change looks alike in
    // both: the files' names, which are text, by the colours' text twins.
    (
        "diffEditor.insertedTextBackground",
        Tint("terminal_normal_green", 0x26),
    ),
    (
        "diffEditor.removedTextBackground",
        Tint("terminal_normal_red", 0x26),
    ),
    (
        "diffEditor.insertedLineBackground",
        Tint("terminal_normal_green", 0x14),
    ),
    (
        "diffEditor.removedLineBackground",
        Tint("terminal_normal_red", 0x14),
    ),
    ("diffEditor.diagonalFill", Tint("outline_variant", 0x80)),
    (
        "merge.currentHeaderBackground",
        Tint("terminal_normal_green", 0x66),
    ),
    (
        "merge.currentContentBackground",
        Tint("terminal_normal_green", 0x26),
    ),
    (
        "merge.incomingHeaderBackground",
        Tint("terminal_normal_blue", 0x66),
    ),
    (
        "merge.incomingContentBackground",
        Tint("terminal_normal_blue", 0x26),
    ),
    ("merge.commonHeaderBackground", Tint("outline", 0x66)),
    ("merge.commonContentBackground", Tint("outline", 0x26)),
    (
        "gitDecoration.addedResourceForeground",
        Role("text_normal_green"),
    ),
    (
        "gitDecoration.untrackedResourceForeground",
        Role("text_normal_green"),
    ),
    (
        "gitDecoration.modifiedResourceForeground",
        Role("text_normal_yellow"),
    ),
    (
        "gitDecoration.deletedResourceForeground",
        Role("text_normal_red"),
    ),
    (
        "gitDecoration.conflictingResourceForeground",
        Role("text_normal_magenta"),
    ),
    ("gitDecoration.ignoredResourceForeground", Role("outline")),
    ("problemsErrorIcon.foreground", Role("error")),
    ("problemsWarningIcon.foreground", Role("text_normal_yellow")),
    ("problemsInfoIcon.foreground", Role("primary")),
    ("settings.headerForeground", Role("on_surface")),
    ("settings.modifiedItemIndicator", Role("tertiary")),
    ("settings.focusedRowBackground", Tint("on_surface", 0x0a)),
];

/// The backgrounds of the window's parts, which Modern gives the editor's
/// own, so that the window reads as one surface, as in Zed's Modern.
const PARTS: [&str; 23] = [
    "activityBar.background",
    "sideBar.background",
    "sideBarTitle.background",
    "sideBarSectionHeader.background",
    "titleBar.activeBackground",
    "titleBar.inactiveBackground",
    "statusBar.background",
    "statusBar.noFolderBackground",
    "panel.background",
    "panelSectionHeader.background",
    "terminal.background",
    "editorGroupHeader.tabsBackground",
    "editorGroupHeader.noTabsBackground",
    "tab.activeBackground",
    "tab.inactiveBackground",
    "breadcrumb.background",
    "editorGutter.background",
    "minimap.background",
    "editorStickyScroll.background",
    "peekViewEditor.background",
    "peekViewResult.background",
    "peekViewTitle.background",
    "editorGroup.emptyBackground",
];

/// The lines around and between the window's parts, which Modern draws in
/// the editor's background, so that they vanish: a key left out would take
/// Code's default line rather than none. The popups' outlines are
/// [`OUTLINES`], and focus still shows in [`MARKS`].
const LINES: [&str; 12] = [
    "activityBar.border",
    "sideBar.border",
    "sideBarSectionHeader.border",
    "titleBar.border",
    "statusBar.border",
    "panel.border",
    "panelSection.border",
    "editorGroup.border",
    "editorGroupHeader.tabsBorder",
    "tab.border",
    "editorOverviewRuler.border",
    "terminal.border",
];

/// The popups, which Modern raises a step above the ladder's middle, so
/// that they stand out from the window's one colour.
const POPUPS: [&str; 11] = [
    "editorWidget.background",
    "editorSuggestWidget.background",
    "editorHoverWidget.background",
    "breadcrumbPicker.background",
    "menu.background",
    "quickInput.background",
    "notifications.background",
    "notificationCenterHeader.background",
    "dropdown.listBackground",
    "debugToolBar.background",
    "commandCenter.background",
];

/// The popups' outlines, which Modern keeps, as the window around them has
/// no lines left to set them apart.
const OUTLINES: [&str; 8] = [
    "widget.border",
    "editorWidget.border",
    "editorSuggestWidget.border",
    "editorHoverWidget.border",
    "menu.border",
    "notifications.border",
    "debugToolBar.border",
    "commandCenter.border",
];

/// The inputs and dropdowns, which Modern raises a step above the popups,
/// so that a field in a popup, as the quick input's, still shows.
const FIELDS: [&str; 5] = [
    "input.background",
    "dropdown.background",
    "checkbox.background",
    "quickInputTitle.background",
    "commandCenter.activeBackground",
];

/// What marks something in Modern, in the accent: the active tab's top line,
/// the active activity and panel, focus, the buttons, the badges and the
/// progress bar. [`ON_MARKS`] are the texts on them.
const MARKS: [&str; 9] = [
    "focusBorder",
    "tab.activeBorderTop",
    "activityBar.activeBorder",
    "activityBarTop.activeBorder",
    "panelTitle.activeBorder",
    "button.background",
    "badge.background",
    "activityBarBadge.background",
    "progressBar.background",
];

const ON_MARKS: [&str; 3] = [
    "button.foreground",
    "badge.foreground",
    "activityBarBadge.foreground",
];

/// What shows a hover in Modern, a tint of the text at [`HOVER`], as Zed's
/// Modern hovers.
const HOVERS: [&str; 5] = [
    "list.hoverBackground",
    "tab.hoverBackground",
    "toolbar.hoverBackground",
    "statusBarItem.hoverBackground",
    "inputOption.hoverBackground",
];

/// The theme file of `kind` in the light side where `light`, else the
/// dark, as `package.json` names it: its name in lower case, with hyphens,
/// as `tonish-modern-dark.json`.
fn file(kind: Kind, light: bool) -> String {
    format!("{}.json", kind.name(light).to_lowercase().replace(' ', "-"))
}

// ── Packing the extension ────────────────────────────────────────────────────

/// The signatures of a zip's local header, central directory header and
/// end record, as PKWARE's APPNOTE.TXT 6.3.10 gives them (4.3.7, 4.3.12 and
/// 4.3.16), which also gives the order of the fields.
const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;

/// Version 1.0, which a file stored without compression needs, and made by
/// Unix, whose permissions the external attributes then hold: 0o644, a
/// plain file's.
const NEEDS: u16 = 10;
const MADE_BY: u16 = 3 << 8 | 20;
const FILE: u32 = 0o100_644 << 16;
const STORED: u16 = 0;

/// 1 January 1980, midnight, the first time a zip can hold, for every
/// file, so that the same files make the same bytes.
const DATE: u16 = 1 << 5 | 1;
const MIDNIGHT: u16 = 0;

/// The extension packed as a `.vsix`, as Code's command line installs one:
/// a zip of `files`, each its path in the zip and its bytes, stored rather
/// than compressed, which Code reads too. A `.vsix` from the marketplace
/// also holds `extension.vsixmanifest` and `[Content_Types].xml`, which an
/// install from a file doesn't need.
fn vsix(files: &[(&str, &[u8])]) -> Vec<u8> {
    // A theme file is about 16 KB, far below zip's 4 GiB, past which it
    // would need its 64-bit fields.
    let small = |n: usize| u32::try_from(n).expect("the extension's files are kilobytes");
    let short = |n: usize| u16::try_from(n).expect("the extension has five short paths");
    let (mut zip, mut central) = (Vec::new(), Vec::new());
    for (path, bytes) in files {
        let offset = small(zip.len());
        let size = small(bytes.len()).to_le_bytes();
        // From the version needed on, the same in both headers, with no
        // flags and no extra field, and the size both compressed and not.
        let shared = [
            &NEEDS.to_le_bytes()[..],
            &0u16.to_le_bytes(),
            &STORED.to_le_bytes(),
            &MIDNIGHT.to_le_bytes(),
            &DATE.to_le_bytes(),
            &crc32fast::hash(bytes).to_le_bytes(),
            &size,
            &size,
            &short(path.len()).to_le_bytes(),
            &0u16.to_le_bytes(),
        ]
        .concat();
        zip.extend(LOCAL.to_le_bytes());
        zip.extend(&shared);
        zip.extend(path.as_bytes());
        zip.extend(*bytes);
        central.extend(CENTRAL.to_le_bytes());
        central.extend(MADE_BY.to_le_bytes());
        central.extend(&shared);
        // No comment, the first disk, and no internal attributes.
        central.extend([0u8; 6]);
        central.extend(FILE.to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(path.as_bytes());
    }
    let start = small(zip.len());
    let count = short(files.len()).to_le_bytes();
    zip.extend(&central);
    zip.extend(END.to_le_bytes());
    // The first disk, which holds the whole directory, and no comment last.
    zip.extend([0u8; 4]);
    zip.extend(count);
    zip.extend(count);
    zip.extend(small(central.len()).to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    zip
}

// ── Code's command line ──────────────────────────────────────────────────────

/// Code's command line installs `vsix` into `extensions`, the folder of
/// Code's extensions, again where it is there already. The command line
/// takes only a file whose name ends in `.vsix` (`cliProcessMain.ts`),
/// which is written into tonish's cache folder for it and removed after.
fn install(vsix: &[u8], extensions: &Path) -> Result<(), String> {
    let cache = xdg::cache_home().ok_or("HOME is not set")?.join("tonish");
    let file = cache.join("tonish.vsix");
    (fs::create_dir_all(&cache).and_then(|()| fs::write(&file, vsix)))
        .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    let installed = code(&[
        OsStr::new("--extensions-dir"),
        extensions.as_os_str(),
        OsStr::new("--install-extension"),
        file.as_os_str(),
        OsStr::new("--force"),
    ]);
    let _ = fs::remove_file(&file);
    installed
}

/// Code's command line takes tonish's extension out of `extensions`, the
/// folder of Code's extensions, and out of its list. Code removes its
/// folder itself, once nothing runs it.
fn uninstall(extensions: &Path) -> Result<(), String> {
    code(&[
        OsStr::new("--extensions-dir"),
        extensions.as_os_str(),
        OsStr::new("--uninstall-extension"),
        OsStr::new(ID),
    ])
}

/// Code's command line, the first of [`COMMANDS`] that starts, with
/// `args`. An error says why it couldn't, with the exit status and the
/// last line the command line wrote where it failed.
fn code(args: &[&OsStr]) -> Result<(), String> {
    code_with(&COMMANDS, args)
}

/// As [`code`], with `programs` in place of [`COMMANDS`], for the tests.
fn code_with(programs: &[&str], args: &[&OsStr]) -> Result<(), String> {
    for &program in programs {
        let mut command = Command::new(program);
        command.args(args);
        let out = match children::output_within(&mut command, COMMAND) {
            Ok(out) => out,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("cannot run {program}: {e}")),
        };
        if out.status.success() {
            return Ok(());
        }
        let said = last_line(&out.stderr)
            .or_else(|| last_line(&out.stdout))
            .unwrap_or_default();
        return Err(format!("{program} failed with {}: {said}", out.status));
    }
    Err(format!("neither {} is installed", programs.join(" nor ")))
}

/// The last line of `output` that isn't blank.
fn last_line(output: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(output);
    let last = text.lines().map(str::trim).rfind(|l| !l.is_empty());
    last.map(str::to_owned)
}

// ── Following a switch of side ───────────────────────────────────────────────

/// Code switches to its other theme as the desktop's light or dark
/// changes, which GTK's put set earlier in this job, and may do so after
/// `put` wrote, to a theme it loaded before in that window, which it
/// doesn't read again: it reads the theme it shows only as it first loads
/// it and at each change of its file (`workbenchThemeService.ts`). So once
/// Code has had time to switch, every file is written again, the same
/// bytes through a rename, which Code takes for a change of the one it
/// then shows. The others aren't watched, and cost it nothing.
fn reload() -> Result<(), String> {
    let root = xdg::expand(ROOT).ok_or("HOME is not set")?;
    let Some(folder) = installed(&root.join("extensions"))?.and_then(|i| i.folder) else {
        return Ok(());
    };
    thread::sleep(SWITCH);
    for (kind, light) in THEMES {
        let name = file(kind, light);
        write::again(&folder.join("themes").join(&name))
            .map_err(|e| format!("cannot write {name} again: {e}"))?;
    }
    Ok(())
}

// ── A stand-in for the tests ─────────────────────────────────────────────────

/// A stand-in for Code's command line, for the tests, which must never run
/// Code's own: it installs `vsix` into `extensions` as Code's did when
/// tried, its files unpacked into `tonish.tonish-<version>`, and listed in
/// `extensions.json` in place of an older entry of tonish's.
#[cfg(test)]
pub(super) fn stand_in(vsix: &[u8], extensions: &Path) -> Result<(), String> {
    let files = unzipped(vsix);
    let package = (files.iter())
        .find(|(path, ..)| path == "extension/package.json")
        .ok_or("no package.json")?;
    let package: Value = serde_json::from_slice(&package.1).map_err(|e| e.to_string())?;
    let version = package["version"].as_str().ok_or("no version")?;
    let relative = format!("{ID}-{version}");
    let folder = extensions.join(&relative);
    for (path, bytes, _) in &files {
        let to = folder.join(
            path.strip_prefix("extension/")
                .ok_or("outside extension/")?,
        );
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(to, bytes).map_err(|e| e.to_string())?;
    }
    let list = extensions.join("extensions.json");
    let mut entries: Vec<Value> = (fs::read_to_string(&list).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    entries.retain(|e| e["identifier"]["id"] != ID);
    entries.push(serde_json::json!({
        "identifier": { "id": ID },
        "version": version,
        "location": { "$mid": 1, "path": folder, "scheme": "file" },
        "relativeLocation": relative,
        "metadata": { "source": "vsix", "pinned": true },
    }));
    fs::write(&list, Value::from(entries).to_string()).map_err(|e| e.to_string())
}

/// The files of `zip`, a zip of stored entries as [`vsix`] packs one, each
/// its path, its bytes, and the CRC-32 its local header gives, read from
/// the local headers alone.
#[cfg(test)]
fn unzipped(zip: &[u8]) -> Vec<(String, Vec<u8>, u32)> {
    let u16_at = |at: usize| usize::from(u16::from_le_bytes([zip[at], zip[at + 1]]));
    let u32_at = |at: usize| u32::from_le_bytes(zip[at..at + 4].try_into().unwrap());
    let mut files = Vec::new();
    let mut at = 0;
    while u32_at(at) == LOCAL {
        assert_eq!(u16_at(at + 8), usize::from(STORED), "stored");
        let size = u32_at(at + 18) as usize;
        let (name, extra) = (u16_at(at + 26), u16_at(at + 28));
        let start = at + 30 + name + extra;
        let path = String::from_utf8(zip[at + 30..at + 30 + name].to_vec()).unwrap();
        files.push((path, zip[start..start + size].to_vec(), u32_at(at + 14)));
        at = start + size;
    }
    files
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use serde_json::Map;

    use super::super::{Colours, colours, faint, neovim, side_hex};
    use super::*;
    use crate::config::parse_color;
    use crate::testing::Folder;
    use crate::theme::roles::contrast;

    /// A config home and a home folder in a throwaway folder, the home
    /// folder with Code's own.
    fn code_home(name: &str) -> Folder {
        let root = Folder::new(name);
        fs::create_dir_all(root.path().join("config")).unwrap();
        fs::create_dir_all(root.path().join("home/.vscode-oss")).unwrap();
        root
    }

    fn extensions_in(root: &Folder) -> PathBuf {
        root.path().join("home/.vscode-oss/extensions")
    }

    /// `put_with` in `root`, with `scheme` and its light side shown where
    /// `shows_light`, and the stand-in for Code's command line: whether it
    /// wrote, and for each install, the folder it was given and the paths
    /// in the `.vsix`.
    fn put_in(
        root: &Folder,
        scheme: &str,
        shows_light: bool,
    ) -> (bool, Vec<(PathBuf, Vec<String>)>) {
        let colours = Colours {
            shows_light,
            ..colours(scheme)
        };
        let (config, home) = (root.path().join("config"), root.path().join("home"));
        let mut p = Put::new("code", &config, &colours, "monospace");
        p.home = Some(&home);
        let mut installs = Vec::new();
        put_with(&mut p, |vsix, extensions| {
            let paths = unzipped(vsix).into_iter().map(|(path, ..)| path).collect();
            installs.push((extensions.to_owned(), paths));
            stand_in(vsix, extensions)
        });
        (p.wrote, installs)
    }

    /// `take_back_with` in `root`, with a stand-in for Code's command line
    /// that takes tonish's entry out of the list, as Code's does: whether it
    /// wrote, and the folders the stand-in was given.
    fn take_back_in(root: &Folder) -> (bool, Vec<PathBuf>) {
        let colours = colours("Nord");
        let (config, home) = (root.path().join("config"), root.path().join("home"));
        let mut p = Put::new("code", &config, &colours, "monospace");
        p.home = Some(&home);
        let mut calls = Vec::new();
        take_back_with(&mut p, |extensions| {
            calls.push(extensions.to_owned());
            let list = extensions.join("extensions.json");
            let entries: Vec<Value> =
                serde_json::from_str(&fs::read_to_string(&list).unwrap()).unwrap();
            let rest: Vec<_> = (entries.into_iter())
                .filter(|e| e["identifier"]["id"] != ID)
                .collect();
            fs::write(&list, Value::from(rest).to_string()).map_err(|e| e.to_string())
        });
        (p.wrote, calls)
    }

    /// The installed extension's folder, as Code's list names it.
    fn installed_in(root: &Folder) -> Installed {
        installed(&extensions_in(root)).unwrap().expect("installed")
    }

    /// The theme file of `kind` in the light side where `light`, in the
    /// installed extension: its first line, and the theme, parsed as the
    /// JSON that follows it.
    fn theme(root: &Folder, kind: Kind, light: bool) -> (String, Value) {
        let folder = installed_in(root).folder.unwrap();
        let text = fs::read_to_string(folder.join("themes").join(file(kind, light))).unwrap();
        let (first, rest) = text.split_once('\n').unwrap();
        (first.to_owned(), serde_json::from_str(rest).unwrap())
    }

    fn paths() -> Vec<String> {
        let mut paths = vec!["extension/package.json".to_owned()];
        paths.extend((THEMES.iter()).map(|&(k, l)| format!("extension/themes/{}", file(k, l))));
        paths
    }

    /// Installed by Code's command line, into the folder tonish reads the
    /// list from, and from then on only its themes written, in place.
    #[test]
    fn code_gets_tonish_s_extension_once_and_its_themes_after() {
        let root = code_home("code-once");
        let (wrote, installs) = put_in(&root, "Nord", false);
        assert!(wrote);
        assert_eq!(installs, [(extensions_in(&root), paths())]);
        assert_eq!(installed_in(&root).version, VERSION);
        let (wrote, installs) = put_in(&root, "Tokyo Night", false);
        assert!(wrote);
        assert_eq!(installs, []);
        let (_, dark) = theme(&root, Kind::Normal, false);
        let tokyo = side_hex("Tokyo Night", false, "background");
        assert_eq!(dark["colors"]["editor.background"], tokyo);
        assert_eq!(put_in(&root, "Tokyo Night", false), (false, vec![]));
    }

    /// Each theme in its own side, whichever side tonish shows, so that
    /// Code shows the right one of the pair as it follows the desktop, with
    /// the theme right after that first line.
    #[test]
    fn every_theme_is_written_in_its_own_side_with_the_side_shown_first() {
        for (shows_light, shown) in [(false, "dark"), (true, "light")] {
            let root = code_home("code-sides");
            // Installed from the `.vsix`, then written in place.
            for scheme in ["Nord", "Rosé Pine"] {
                put_in(&root, scheme, shows_light);
                for (kind, light) in THEMES {
                    let (first, theme) = theme(&root, kind, light);
                    assert_eq!(
                        first,
                        format!("// Written while the desktop showed {shown}.")
                    );
                    assert_eq!(theme["name"], kind.name(light));
                    assert_eq!(theme["type"], if light { "light" } else { "dark" });
                    let editor = side_hex(scheme, light, "background");
                    assert_eq!(
                        theme["colors"]["editor.background"],
                        editor,
                        "{}",
                        kind.name(light)
                    );
                }
            }
        }
    }

    /// With the same scheme, so that both sides' colours stay as they were,
    /// for the reload, which has Code read the theme it switched to.
    #[test]
    fn a_change_between_light_and_dark_rewrites_every_theme() {
        let root = code_home("code-flip");
        assert!(put_in(&root, "Nord", false).0);
        assert_eq!(put_in(&root, "Nord", false), (false, vec![]));
        assert_eq!(put_in(&root, "Nord", true), (true, vec![]));
        for (kind, light) in THEMES {
            let (first, theme) = theme(&root, kind, light);
            assert_eq!(first, "// Written while the desktop showed light.");
            let editor = side_hex("Nord", light, "background");
            assert_eq!(theme["colors"]["editor.background"], editor);
        }
    }

    /// Each kind's colours, by key, in the light side where `light`.
    fn colours_of(root: &Folder, kind: Kind, light: bool) -> Map<String, Value> {
        let (_, theme) = theme(root, kind, light);
        theme["colors"].as_object().unwrap().clone()
    }

    /// Every background of the window's parts is the editor's own, and the
    /// lines between the parts take it too, so that they vanish, in both
    /// sides, as Zed's Modern has it.
    #[test]
    fn code_s_modern_has_one_background_and_no_lines() {
        let root = code_home("code-modern-one");
        put_in(&root, "Nord", false);
        for light in [false, true] {
            let modern = colours_of(&root, Kind::Modern, light);
            let editor = side_hex("Nord", light, "background");
            let plain = colours_of(&root, Kind::Normal, light);
            assert_ne!(plain["sideBar.background"], editor, "the plain theme's own");
            for key in [
                "editor.background",
                "sideBar.background",
                "activityBar.background",
                "titleBar.activeBackground",
                "statusBar.background",
                "panel.background",
                "terminal.background",
                "tab.activeBackground",
                "tab.inactiveBackground",
                "editorGroupHeader.tabsBackground",
                "breadcrumb.background",
                "editorGutter.background",
                "minimap.background",
                // The lines between the parts.
                "activityBar.border",
                "editorGroup.border",
                "editorGroupHeader.tabsBorder",
                "panel.border",
                "sideBar.border",
                "statusBar.border",
                "tab.border",
                "titleBar.border",
            ] {
                assert_eq!(modern[key], editor, "{key}");
            }
        }
    }

    /// The popups, the inputs and the dropdowns stand apart from the
    /// window's one colour in a raised tone, and the popups keep their
    /// outlines.
    #[test]
    fn code_s_modern_raises_the_popups_with_their_outlines() {
        let root = code_home("code-modern-raised");
        put_in(&root, "Nord", false);
        for light in [false, true] {
            let modern = colours_of(&root, Kind::Modern, light);
            let role = |role| side_hex("Nord", light, role);
            let editor = role("background");
            let raised = [
                (
                    "surface_container_high",
                    &[
                        "editorWidget.background",
                        "editorSuggestWidget.background",
                        "editorHoverWidget.background",
                        "menu.background",
                        "quickInput.background",
                        "notifications.background",
                    ][..],
                ),
                (
                    "surface_container_highest",
                    &["input.background", "dropdown.background"],
                ),
                (
                    "outline_variant",
                    &[
                        "editorWidget.border",
                        "menu.border",
                        "notifications.border",
                        "widget.border",
                    ],
                ),
            ];
            for (name, keys) in raised {
                let colour = role(name);
                assert_ne!(colour, editor, "{name}");
                for key in keys {
                    assert_eq!(modern[*key], colour, "{key}");
                }
            }
            let (popup, field) = (
                role("surface_container_high"),
                role("surface_container_highest"),
            );
            assert_ne!(popup, field, "a field in a popup shows");
        }
    }

    /// The scheme's accent wherever something is marked, with the text on
    /// the accent in its own colour, and a hovered row, tab or button shows
    /// a faint tint of the text, as in Zed's Modern.
    #[test]
    fn code_s_modern_marks_with_the_accent_and_hovers_with_a_tint() {
        let root = code_home("code-modern-accent");
        put_in(&root, "Nord", false);
        for light in [false, true] {
            let modern = colours_of(&root, Kind::Modern, light);
            let role = |role| side_hex("Nord", light, role);
            for key in [
                "tab.activeBorderTop",
                "focusBorder",
                "button.background",
                "activityBar.activeBorder",
                "activityBarTop.activeBorder",
                "badge.background",
                "progressBar.background",
            ] {
                assert_eq!(modern[key], role("primary"), "{key}");
            }
            for key in ["button.foreground", "badge.foreground"] {
                assert_eq!(modern[key], role("on_primary"), "{key}");
            }
            let text = role("on_surface");
            assert_eq!(modern["editor.foreground"], text);
            for key in [
                "list.hoverBackground",
                "toolbar.hoverBackground",
                "tab.hoverBackground",
            ] {
                assert_eq!(modern[key], format!("{text}0f"), "{key}");
            }
        }
    }

    /// Code and its terminal look as in tonish's plain theme of the same
    /// side, and as in kitty and Zed.
    #[test]
    fn code_s_modern_takes_tonish_s_syntax_and_terminal() {
        let terminal = |theme: &Value| -> Vec<(String, Value)> {
            (theme["colors"].as_object().unwrap().iter())
                .filter(|(key, _)| key.starts_with("terminal.ansi"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        };
        let root = code_home("code-modern-code");
        put_in(&root, "Rosé Pine", false);
        for light in [false, true] {
            let (_, plain) = theme(&root, Kind::Normal, light);
            let (_, modern) = theme(&root, Kind::Modern, light);
            for key in ["semanticHighlighting", "semanticTokenColors", "tokenColors"] {
                assert!(plain.get(key).is_some(), "{key}");
                assert_eq!(modern[key], plain[key], "{key}");
            }
            assert_eq!(terminal(&plain).len(), 16);
            assert_eq!(terminal(&modern), terminal(&plain));
        }
    }

    /// Every key of the table, and of Modern's lists, is one of the colour
    /// ids Code - OSS 1.138.0 knows, which `colour-ids.txt` lists: Code
    /// drops a key it doesn't know without a word.
    #[test]
    fn every_colour_key_is_one_code_knows() {
        let ids = include_str!("../../../../../assets/app-colours/code/colour-ids.txt");
        let known: Vec<_> = (ids.lines())
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .collect();
        assert!(known.len() > 900, "{}", known.len());
        let keys = (COLOURS.iter().map(|(key, _)| *key))
            .chain(MODERN.iter().flat_map(|(keys, _)| keys.iter().copied()));
        for key in keys {
            assert!(known.contains(&key), "{key}");
        }
    }

    /// The role of the token colour [`TOKENS`] gives `scope`.
    fn token_role(scope: &str) -> Option<&'static str> {
        let entry = TOKENS.iter().find(|(scopes, ..)| scopes.contains(&scope));
        entry.unwrap_or_else(|| panic!("no {scope}")).1
    }

    /// A keyword, a string, a function, a comment, a type, a number and an
    /// operator each take the role Neovim's group for it takes, so that
    /// code looks alike in both.
    #[test]
    fn code_s_syntax_follows_neovim_s() {
        for (scope, group) in [
            ("keyword", "Keyword"),
            ("string", "String"),
            ("entity.name.function", "Function"),
            ("comment", "Comment"),
            ("entity.name.type", "Type"),
            ("constant.numeric", "Number"),
            ("keyword.operator", "Operator"),
            ("variable", "Identifier"),
            ("markup.inserted", "Added"),
        ] {
            let neovim = neovim::group_role(group, "fg");
            assert_eq!(token_role(scope), neovim, "{scope} and {group}");
        }
    }

    /// In skwd-wall's light side, whose terminal's yellow and cyan read at
    /// 1.2:1 on its surface, every colour of the code reads on the editor's
    /// background, and the terminal keeps the scheme's own colours.
    #[test]
    fn code_s_syntax_reads_on_the_editor_s_background_and_its_terminal_keeps_the_scheme_s() {
        let roles = faint().light;
        for kind in [Kind::Normal, Kind::Modern] {
            let theme = super::theme(kind, true, &roles);
            let editor = parse_color(theme["colors"]["editor.background"].as_str().unwrap());
            let editor = editor.unwrap();
            let tokens = theme["tokenColors"].as_array().unwrap();
            let coloured: Vec<_> = (tokens.iter())
                .filter_map(|t| t["settings"]["foreground"].as_str())
                .collect();
            assert!(coloured.len() >= 15, "{}", coloured.len());
            for text in coloured {
                let ratio = contrast(parse_color(text).unwrap(), editor);
                assert!(ratio >= 4.5, "{text} at {ratio:.2}");
            }
            for (i, colour) in crate::theme::schemes::ANSI.iter().enumerate() {
                let mut name = (*colour).to_owned();
                name[..1].make_ascii_uppercase();
                for (key, role) in [
                    (
                        format!("terminal.ansi{name}"),
                        format!("terminal_normal_{colour}"),
                    ),
                    (
                        format!("terminal.ansiBright{name}"),
                        format!("terminal_bright_{colour}"),
                    ),
                ] {
                    let own = color_text(roles.get(&role).unwrap());
                    assert_eq!(theme["colors"][&key], own, "{key} ({i})");
                }
            }
            assert_eq!(theme["colors"]["terminal.ansiYellow"], "#e1e0ff");
        }
    }

    /// What Code draws in the warning's colour on the window is the
    /// terminal's yellow made to read there, its fills the yellow itself
    /// with text that reads on them, in both kinds and sides.
    #[test]
    fn code_s_warnings_take_the_terminal_s_yellow() {
        let colours = faint();
        for (kind, light) in THEMES {
            let roles = if light { &colours.light } else { &colours.dark };
            let theme = super::theme(kind, light, roles);
            let role = |name: &str| color_text(roles.get(name).unwrap());
            for (key, name) in [
                ("editorWarning.foreground", "text_normal_yellow"),
                (
                    "editorOverviewRuler.warningForeground",
                    "text_normal_yellow",
                ),
                ("list.warningForeground", "text_normal_yellow"),
                ("notificationsWarningIcon.foreground", "text_normal_yellow"),
                ("problemsWarningIcon.foreground", "text_normal_yellow"),
                (
                    "gitDecoration.modifiedResourceForeground",
                    "text_normal_yellow",
                ),
                ("inputValidation.warningBackground", "warning_container"),
                ("inputValidation.warningForeground", "on_warning_container"),
                ("inputValidation.warningBorder", "warning"),
                ("statusBarItem.warningBackground", "warning"),
                ("statusBarItem.warningForeground", "on_warning"),
            ] {
                assert_eq!(
                    theme["colors"][key],
                    role(name),
                    "{} {key}",
                    kind.name(light)
                );
            }
            assert_eq!(role("warning"), role("terminal_normal_yellow"));
        }
    }

    /// Code finds a theme by the path `package.json` gives it, and names it
    /// by its label, which the user's settings name: the names the first
    /// version had stay.
    #[test]
    fn the_installed_names_follow_the_package() {
        let package: Value = serde_json::from_str(PACKAGE).unwrap();
        let themes = package["contributes"]["themes"].as_array().unwrap();
        assert_eq!(themes.len(), THEMES.len());
        for (theme, &(kind, light)) in themes.iter().zip(&THEMES) {
            assert_eq!(theme["label"], kind.name(light));
            assert_eq!(theme["path"], format!("./themes/{}", file(kind, light)));
            assert_eq!(theme["uiTheme"], if light { "vs" } else { "vs-dark" });
        }
        let labels: Vec<_> = themes
            .iter()
            .map(|t| t["label"].as_str().unwrap())
            .collect();
        assert!(labels.contains(&"tonish Dark") && labels.contains(&"tonish Light"));
        let root = code_home("code-names");
        put_in(&root, "Nord", false);
        let mut written: Vec<_> = fs::read_dir(installed_in(&root).folder.unwrap().join("themes"))
            .unwrap()
            .map(|e| format!("./themes/{}", e.unwrap().file_name().to_str().unwrap()))
            .collect();
        written.sort();
        let mut named: Vec<_> = themes.iter().map(|t| t["path"].as_str().unwrap()).collect();
        named.sort_unstable();
        assert_eq!(written, named);
    }

    /// Code installs an extension's `package.json` again in its own form,
    /// so only the version tells an older install, which installs again.
    #[test]
    fn the_package_names_four_themes_with_watch_and_tonish_s_version() {
        let package: Value = serde_json::from_str(PACKAGE).unwrap();
        assert_eq!(package["version"], VERSION);
        assert_eq!(
            format!(
                "{}.{}",
                package["publisher"].as_str().unwrap(),
                package["name"].as_str().unwrap()
            ),
            ID
        );
        let themes = package["contributes"]["themes"].as_array().unwrap();
        assert_eq!(themes.len(), 4);
        for theme in themes {
            assert!(
                theme["uiTheme"].is_string() && theme["path"].is_string(),
                "{theme}"
            );
            assert_eq!(theme["_watch"], true, "{theme}");
        }
    }

    /// An entry as Code wrote one for the extension of `version`, beside
    /// another extension's, in `root`'s list, with its folder.
    fn listed(root: &Folder, version: &str) {
        let extensions = extensions_in(root);
        let relative = format!("{ID}-{version}");
        fs::create_dir_all(extensions.join(&relative).join("themes")).unwrap();
        let list = serde_json::json!([
            { "identifier": { "id": "rust-lang.rust-analyzer" }, "version": "0.3.0",
              "relativeLocation": "rust-lang.rust-analyzer-0.3.0" },
            { "identifier": { "id": ID }, "version": version, "relativeLocation": relative },
        ]);
        fs::write(extensions.join("extensions.json"), list.to_string()).unwrap();
    }

    /// As 1.0.0, with only tonish Dark and tonish Light, 1.1.0, with
    /// Transparent too, and 1.2.0, with Modern from templates, are.
    #[test]
    fn an_older_version_is_installed_again() {
        for version in ["1.0.0", "1.1.0", "1.2.0"] {
            let root = code_home("code-older");
            listed(&root, version);
            let (wrote, installs) = put_in(&root, "Nord", false);
            assert!(wrote);
            assert_eq!(installs.len(), 1);
            assert_eq!(installed_in(&root).version, VERSION);
            let text = fs::read_to_string(extensions_in(&root).join("extensions.json")).unwrap();
            assert!(text.contains("rust-lang.rust-analyzer"), "{text}");
        }
    }

    #[test]
    fn an_install_whose_folder_is_gone_is_installed_again() {
        let root = code_home("code-gone");
        assert_eq!(put_in(&root, "Nord", false).1.len(), 1);
        fs::remove_dir_all(installed_in(&root).folder.unwrap()).unwrap();
        let (wrote, installs) = put_in(&root, "Nord", false);
        assert!(wrote);
        assert_eq!(installs.len(), 1);
        assert!(
            installed_in(&root)
                .folder
                .unwrap()
                .join("themes/tonish-dark.json")
                .is_file()
        );
    }

    /// Code can't read it either, and an install would only add to it.
    #[test]
    fn a_list_code_cannot_read_is_left_alone() {
        for text in ["{\"not\": \"a list\"}", "[{\"identifier\":"] {
            let root = code_home("code-unreadable");
            let list = extensions_in(&root).join("extensions.json");
            fs::create_dir_all(list.parent().unwrap()).unwrap();
            fs::write(&list, text).unwrap();
            assert_eq!(put_in(&root, "Nord", false), (false, vec![]), "{text}");
            assert_eq!(fs::read_to_string(&list).unwrap(), text);
            assert_eq!(fs::read_dir(list.parent().unwrap()).unwrap().count(), 1);
        }
    }

    /// Through Code's command line, given the folder tonish read the list
    /// from, and only where the list names tonish's, whatever its version,
    /// as an older tonish installed it: the other extensions stay.
    #[test]
    fn code_switched_off_uninstalls_tonish_s_extension_once() {
        for version in [VERSION, "1.1.0"] {
            let root = code_home("code-take-back");
            listed(&root, version);
            assert_eq!(take_back_in(&root), (true, vec![extensions_in(&root)]));
            assert_eq!(installed(&extensions_in(&root)), Ok(None));
            let text = fs::read_to_string(extensions_in(&root).join("extensions.json")).unwrap();
            assert!(text.contains("rust-lang.rust-analyzer"), "{text}");
            assert_eq!(take_back_in(&root), (false, vec![]));
        }
        let bare = code_home("code-take-back-bare");
        assert_eq!(take_back_in(&bare), (false, vec![]));
    }

    /// The user's choice of theme is theirs, in Code's own settings.
    #[test]
    fn code_s_settings_are_never_written() {
        let root = code_home("code-settings");
        let settings = root.path().join("config/Code - OSS/User/settings.json");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let text = "{\n  \"workbench.preferredDarkColorTheme\": \"tonish Modern Dark\",\n}\n";
        fs::write(&settings, text).unwrap();
        let before = fs::metadata(&settings).unwrap().ino();
        put_in(&root, "Nord", false);
        put_in(&root, "Nord", true);
        take_back_in(&root);
        assert_eq!(fs::read_to_string(&settings).unwrap(), text);
        assert_eq!(fs::metadata(&settings).unwrap().ino(), before);
        let names: Vec<_> = (fs::read_dir(settings.parent().unwrap()).unwrap())
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
    }

    /// Code - OSS's command line, else VSCodium's where Code - OSS's isn't
    /// installed: the first that starts runs, and where it fails, its
    /// failure is the answer, with no other tried.
    #[test]
    fn the_first_command_line_installed_runs_and_its_failure_stands() {
        let none = "tonish-test-no-such-program";
        let args: [&OsStr; 0] = [];
        assert_eq!(code_with(&[none, "true"], &args), Ok(()));
        let failed = code_with(&["false", "true"], &args).unwrap_err();
        assert!(
            failed.starts_with("false failed with exit status: 1"),
            "{failed}"
        );
        assert_eq!(
            code_with(&[none, none], &args),
            Err(format!("neither {none} nor {none} is installed"))
        );
    }

    /// CRC-32 as zip's APPNOTE.TXT gives it (4.4.7), bit by bit, apart
    /// from the crate the `.vsix` takes it from.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    crc >> 1 ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    /// Seven entries, the extension's, read back by unzip, which checks
    /// every header and CRC, where it is installed, and by hand: each
    /// local header's CRC, and the central directory's entries and offsets
    /// as its end record gives them.
    #[test]
    fn the_vsix_is_a_zip_code_can_read() {
        let texts: Vec<_> = (0..7)
            .map(|n| format!("{{\"file\": {n}}}\n").repeat(n * 50 + 1))
            .collect();
        let names: Vec<_> = (0..7)
            .map(|n| format!("extension/themes/{n}.json"))
            .collect();
        let files: Vec<_> = (names.iter().zip(&texts))
            .map(|(name, text)| (name.as_str(), text.as_bytes()))
            .collect();
        let zip = vsix(&files);
        let read = unzipped(&zip);
        assert_eq!(read.len(), 7);
        for ((path, bytes, crc), (name, text)) in read.iter().zip(&files) {
            assert_eq!((path.as_str(), bytes.as_slice()), (*name, *text));
            assert_eq!(*crc, crc32(text), "{name}");
        }
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926, "the check value");
        let end = zip.len() - 22;
        let u32_at = |at: usize| u32::from_le_bytes(zip[at..at + 4].try_into().unwrap());
        let u16_at = |at: usize| u16::from_le_bytes([zip[at], zip[at + 1]]);
        assert_eq!(u32_at(end), END);
        assert_eq!((u16_at(end + 8), u16_at(end + 10)), (7, 7));
        let (size, start) = (u32_at(end + 12) as usize, u32_at(end + 16) as usize);
        assert_eq!(start + size, end);
        let mut at = start;
        for (path, ..) in &read {
            assert_eq!(u32_at(at), CENTRAL);
            let name = usize::from(u16_at(at + 28));
            assert_eq!(&zip[at + 46..at + 46 + name], path.as_bytes());
            let offset = u32_at(at + 42) as usize;
            assert_eq!(u32_at(offset), LOCAL);
            assert_eq!(&zip[offset + 30..offset + 30 + name], path.as_bytes());
            at += 46 + name;
        }
        assert_eq!(at, end);
        let folder = Folder::new("code-vsix");
        let file = folder.path().join("tonish.vsix");
        fs::write(&file, &zip).unwrap();
        match Command::new("unzip").arg("-tq").arg(&file).output() {
            Ok(out) => assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stdout)
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => eprintln!("skipped unzip: not installed"),
            Err(e) => panic!("cannot run unzip: {e}"),
        }
    }

    /// Code's own command line, in folders of the test's own, and with a
    /// home folder of the test's, so that it never reaches the user's
    /// Code: the `.vsix` tonish packs installs as tonish's extension, with
    /// its version and its four themes.
    #[test]
    fn code_installs_tonish_s_vsix_into_a_scratch_folder() {
        let folder = Folder::new("code-real");
        let (extensions, data) = (folder.path().join("extensions"), folder.path().join("data"));
        let packed = folder.path().join("tonish.vsix");
        let colours = colours("Nord");
        let p = Put::new("code", folder.path(), &colours, "monospace");
        let themes = themes(&p);
        let theme_paths: Vec<_> = (themes.iter())
            .map(|(name, _)| format!("extension/themes/{name}"))
            .collect();
        let mut files = vec![("extension/package.json", PACKAGE.as_bytes())];
        files.extend(
            (theme_paths.iter().zip(&themes))
                .map(|(path, (_, text))| (path.as_str(), text.as_bytes())),
        );
        fs::write(&packed, vsix(&files)).unwrap();
        let mut command = Command::new("code-oss");
        command
            .arg("--extensions-dir")
            .arg(&extensions)
            .arg("--user-data-dir")
            .arg(&data)
            .arg("--install-extension")
            .arg(&packed)
            .env("HOME", folder.path())
            .env("XDG_CONFIG_HOME", folder.path().join("config"))
            .env("XDG_CACHE_HOME", folder.path().join("cache"))
            .env("XDG_DATA_HOME", folder.path().join("share"));
        let out = match children::output_within(&mut command, COMMAND) {
            Ok(out) => out,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                eprintln!("skipped: code-oss is not installed");
                return;
            }
            Err(e) => panic!("cannot run code-oss: {e}"),
        };
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let installed = installed(&extensions).unwrap().expect("listed");
        assert_eq!(installed.version, VERSION);
        let themes_folder = installed.folder.unwrap().join("themes");
        for (kind, light) in THEMES {
            assert!(
                themes_folder.join(file(kind, light)).is_file(),
                "{}",
                kind.name(light)
            );
        }
    }
}
