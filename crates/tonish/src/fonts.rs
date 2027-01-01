//! The system's fonts, as fontconfig picks them for a family and a weight,
//! each loaded once it is chosen or first used rather than at start, so
//! that tonish starts as fast without text.
//!
//! A face holds its font's file, and the files of the 67 families on the
//! machine this was measured on come to 110 MB, so tonish keeps only the
//! faces in use, and each once, by the file fontconfig names for it. Those
//! the settings name stay until a change of the settings after which
//! nothing asks for them. The face the list of fonts' line shows stays
//! only while it shows it. What goes is trimmed as it is freed, since
//! glibc keeps freed memory for itself until a trim.
//!
//! The list of fonts offers only the families for text, as [`families`]
//! tells them from fontconfig's listing and the fonts' own class.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::os::unix::fs::FileExt;
use std::process::Command;
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use renderer::Font;
use tracing::{debug, warn};

use crate::config;
use crate::sync::{self, lock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// The settings' family and weight.
    Sans,
    /// The settings' family a step lighter, for what describes a setting.
    Light,
}

/// The text size the settings ship with, `font.size`, which every panel
/// is laid out at and grows with as a whole, and the settings' window too.
pub const SHIPPED: f32 = 13.0;

/// What a line of text is set in: one of tonish's families, the font
/// fontconfig picks for a pattern, as a family's row shows the family set
/// in itself, or the face of the family the list of fonts' line shows,
/// which [`Fonts::preview`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face<'a> {
    Of(Family),
    Named(&'a str),
    Preview,
}

impl From<Family> for Face<'_> {
    fn from(family: Family) -> Self {
        Face::Of(family)
    }
}

/// The font of a pattern, or the settings' own where there is none.
impl<'a> From<&'a Option<String>> for Face<'a> {
    fn from(pattern: &'a Option<String>) -> Self {
        (pattern.as_deref()).map_or(Face::Of(Family::Sans), Face::Named)
    }
}

pub struct Fonts {
    /// The family chosen, which [`Fonts::weighted`] gives in other weights.
    family: String,
    /// The fontconfig pattern for [`Family::Sans`].
    sans: String,
    light: String,
    /// The file fontconfig names for each pattern asked for, `None` where
    /// it names none, kept so that a system without it warns once.
    named: HashMap<String, Option<File>>,
    /// By file rather than by pattern, since fontconfig names one file for
    /// several: FreeSans's regular and light are one, as it has no light,
    /// and the `:charset=` patterns for the signs the settings' font lacks,
    /// as in Chinese names, may all name WenQuanYi Micro Hei.
    faces: HashMap<File, Loaded>,
    /// The patterns loading on threads since [`Fonts::choose`] chose them,
    /// with the generation they were last chosen in. A face loaded at its
    /// first use holds up that frame by the 5 to 9 ms `fc-match` takes to
    /// name its file, as the settings' lighter face, which the bar never
    /// uses, would hold up their first frame with text. One channel each,
    /// so that a load whose thread never started, or panicked, ends its
    /// channel, and its face loads at its first use instead.
    loading: HashMap<String, (mpsc::Receiver<Arrival>, u64)>,
    preview: Preview,
    /// Counts the sweeps. Generations rather than time, since a bar at rest
    /// asks for no face: one let go after some seconds unused would load
    /// again on the main thread at the bar's next change, such as a switch
    /// of workspace.
    generation: u64,
}

struct Loaded {
    /// `None` where the file doesn't load, kept so that it warns once.
    font: Option<Font>,
    /// The generation it was last asked for in.
    asked: u64,
    /// Brought in for the list of fonts' line, and asked for by nothing
    /// else since. It goes once the line shows another family, and never in
    /// a sweep, which would leave the line without it.
    previewed: bool,
}

/// The list of fonts' line. Its face goes with it, rather than in one bound
/// with the other faces, as the apps' icons have, since a sweep of the
/// pointer down the list would push out the faces the bar names, each of
/// which would then load again on the main thread at the bar's next draw.
#[derive(Default)]
struct Preview {
    /// The family the line shows, whose face `named` and `faces` hold.
    shown: Option<Sample>,
    /// One at a time: a load for every family the pointer passes would run
    /// them all at once, 67 runs of `fc-match` and 110 MB of files for one
    /// sweep down the list.
    coming: Option<(Sample, mpsc::Receiver<Arrival>)>,
    /// The family asked for last, which loads after the one on its way in
    /// place of any asked for before it, so that the line loads the family
    /// the pointer stops on rather than every family it passes.
    wanted: Option<Sample>,
}

/// A family as the list of fonts shows it: by its name, and by its pattern
/// at the weight of the row the list is open for.
#[derive(Clone, PartialEq, Eq)]
struct Sample {
    family: String,
    pattern: String,
}

/// A face's file, as fontconfig names it, and the face in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct File {
    path: String,
    /// fontconfig's index, which packs two numbers as FreeType's
    /// `face_index` does: [`File::face`] and [`File::instance`].
    index: u32,
}

impl File {
    /// The face's place in the file, from bits 0 to 15 of the index: 0 but
    /// in a collection (`.ttc`), whose one file holds several families, as
    /// WenQuanYi Micro Hei's holds its Mono as the second.
    fn face(&self) -> u32 {
        self.index & 0xFFFF
    }

    /// The named instance of a variable font, from bits 16 to 30 of the
    /// index, counted from 1, and 0 for the font's default: fontconfig
    /// names Adwaita Sans Light as the third instance of its one file.
    fn instance(&self) -> u32 {
        (self.index >> 16) & 0x7FFF
    }
}

/// What a load sends for a pattern.
enum Arrival {
    /// fontconfig names no file for it.
    Unnamed,
    /// Its file, and the file's face, `None` where it doesn't load. Boxed,
    /// since the other two are small.
    Loaded(File, Option<Box<Font>>),
    /// Its file, whose face `Fonts` held when the load started, or which
    /// came with a pattern before it in the same load, and so isn't loaded
    /// again.
    Held(File),
}

impl Arrival {
    fn font(self) -> Option<Font> {
        match self {
            Arrival::Loaded(_, font) => font.map(|f| *f),
            Arrival::Unnamed | Arrival::Held(_) => None,
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            family: "sans-serif".into(),
            sans: "sans-serif".into(),
            light: "sans-serif:weight=light".into(),
            named: HashMap::new(),
            faces: HashMap::new(),
            loading: HashMap::new(),
            preview: Preview::default(),
            generation: 0,
        }
    }
}

impl Fonts {
    /// The text from now on in the family and the weight of `font`. Its
    /// faces start loading at once, ahead of the first text in them, and
    /// only once, since this runs at every draw.
    pub fn choose(&mut self, font: &config::Font) {
        self.family = font.family.clone();
        let sans = pattern(&font.family, font.weight);
        let light = pattern(&font.family, lighter(font.weight));
        // In one load, which loads a file they both name once.
        let mut load = Vec::new();
        for p in [&sans, &light] {
            if !self.ask(p) && !load.contains(p) {
                load.push(p.clone());
            }
        }
        self.load_ahead(load);
        (self.sans, self.light) = (sans, light);
    }

    /// Keeps the face of `pattern` from the next sweep. Returns whether it
    /// needs no load: it is held, on its way, or fontconfig names no file.
    fn ask(&mut self, pattern: &str) -> bool {
        let now = self.generation;
        if self.known(pattern) {
            if let Some(face) = self.held(pattern) {
                face.asked = now;
                face.previewed = false;
            }
            true
        } else if let Some((_, asked)) = self.loading.get_mut(pattern) {
            *asked = now;
            true
        } else {
            false
        }
    }

    /// Starts loading `patterns` on a thread, in turn.
    fn load_ahead(&mut self, patterns: Vec<String>) {
        if patterns.is_empty() {
            return;
        }
        let arrives = ahead(patterns.clone(), self.held_files());
        let now = self.generation;
        for (pattern, arrives) in patterns.into_iter().zip(arrives) {
            self.loading.insert(pattern, (arrives, now));
        }
    }

    /// Whether `pattern` needs no load: fontconfig has named its file,
    /// which is held, or has named none.
    fn known(&self, pattern: &str) -> bool {
        match self.named.get(pattern) {
            Some(Some(file)) => self.faces.contains_key(file),
            Some(None) => true,
            None => false,
        }
    }

    fn held(&mut self, pattern: &str) -> Option<&mut Loaded> {
        let file = self.named.get(pattern)?.as_ref()?;
        self.faces.get_mut(file)
    }

    fn held_files(&self) -> Vec<File> {
        self.faces.keys().cloned().collect()
    }

    /// The pattern of the family chosen at `weight`, for a [`Face::Named`].
    pub fn weighted(&self, weight: u16) -> String {
        pattern(&self.family, weight)
    }

    /// `None` where fontconfig names no font for the family, or its file
    /// doesn't load: text in it then doesn't show.
    pub fn get(&mut self, family: Family) -> Option<&mut Font> {
        self.face(Face::Of(family))
    }

    pub fn face(&mut self, face: Face) -> Option<&mut Font> {
        let pattern = match face {
            Face::Of(Family::Sans) => self.sans.clone(),
            Face::Of(Family::Light) => self.light.clone(),
            Face::Named(pattern) => pattern.to_owned(),
            Face::Preview => return self.previewed(),
        };
        if !self.known(&pattern) {
            // Waiting for a load under way is never slower than starting
            // one over.
            let arrival = match self.loading.remove(&pattern) {
                Some((arrives, _)) => arrives
                    .recv()
                    .unwrap_or_else(|_| fetch(&pattern, &self.held_files())),
                None => fetch(&pattern, &self.held_files()),
            };
            self.hold(&pattern, arrival, false);
        }
        let now = self.generation;
        let face = self.held(&pattern)?;
        face.asked = now;
        face.previewed = false;
        face.font.as_mut()
    }

    /// Keeps what a load brought for `pattern`, its file's face once.
    /// `previewed` where it was the list of fonts' line's load.
    fn hold(&mut self, pattern: &str, arrival: Arrival, previewed: bool) {
        let now = self.generation;
        let file = match arrival {
            Arrival::Unnamed => None,
            Arrival::Loaded(file, font) => {
                let font = font.map(|f| *f);
                match self.faces.entry(file.clone()) {
                    // A load that started before this one brought it for
                    // another of its patterns.
                    Entry::Occupied(mut held) => {
                        // Something besides the line asks for it now.
                        held.get_mut().previewed &= previewed;
                        let_go(font);
                    }
                    Entry::Vacant(v) => {
                        v.insert(Loaded {
                            font,
                            asked: now,
                            previewed,
                        });
                    }
                }
                Some(file)
            }
            Arrival::Held(file) => {
                // It came with a pattern before this one in the same load,
                // whose arrival may still wait in its channel.
                if !self.faces.contains_key(&file) {
                    self.settle();
                }
                // Or it went, in a sweep since the load started.
                if !self.faces.contains_key(&file) {
                    let font = open(&file)
                        .inspect_err(|e| warn!(pattern, "text shows without a font: {e}"))
                        .ok();
                    let face = Loaded {
                        font,
                        asked: now,
                        previewed,
                    };
                    self.faces.insert(file.clone(), face);
                }
                Some(file)
            }
        };
        self.named.insert(pattern.to_owned(), file);
    }

    /// Holds every load that has arrived, without waiting for any.
    fn settle(&mut self) {
        let arrived: Vec<(String, Arrival)> = (self.loading.iter())
            .filter_map(|(pattern, (arrives, _))| Some((pattern.clone(), arrives.try_recv().ok()?)))
            .collect();
        for (pattern, arrival) in arrived {
            self.loading.remove(&pattern);
            self.hold(&pattern, arrival, false);
        }
    }

    /// How long `text` is in `family`, `size` to the em, or without the
    /// font, a guess from its number of characters, so that what is laid
    /// out before it is drawn still takes some room.
    pub fn measure<'f>(&mut self, face: impl Into<Face<'f>>, text: &str, size: f32) -> f32 {
        match self.face(face.into()) {
            Some(font) => font.width(text, size),
            None => text.chars().count() as f32 * size * 0.6,
        }
    }

    /// `text` cut where its font changes, each run with the pattern of its
    /// own, `None` for the settings': a sign the settings' font lacks is in
    /// the one fontconfig picks for it, and the signs after it stay in that
    /// font while it has them and the settings' lacks them, so that a long
    /// foreign name asks fontconfig once. A sign no font has stays in the
    /// settings', whose box it then shows.
    pub(crate) fn runs<'t>(&mut self, text: &'t str) -> Vec<(&'t str, Option<String>)> {
        let lacking = (self.get(Family::Sans))
            .and_then(|font| text.find(|c: char| !c.is_whitespace() && !font.has(c)));
        let Some(lacking) = lacking else {
            return vec![(text, None)];
        };
        let mut runs = Vec::new();
        let (mut from, mut current) = (0, None);
        for (at, c) in text.char_indices().skip_while(|&(at, _)| at < lacking) {
            // A space stays with the run before it, which it would only cut.
            if c.is_whitespace() {
                continue;
            }
            let next = if self.has(&None, c) {
                None
            } else if current.is_some() && self.has(&current, c) {
                continue;
            } else {
                let other = Some(charset(c));
                if self.has(&other, c) { other } else { None }
            };
            if next != current {
                if at > from {
                    runs.push((&text[from..at], current));
                }
                (from, current) = (at, next);
            }
        }
        runs.push((&text[from..], current));
        runs
    }

    /// Whether the font of `pattern`, the settings' where `None`, has a
    /// glyph for `c`.
    fn has(&mut self, pattern: &Option<String>, c: char) -> bool {
        self.face(pattern.into()).is_some_and(|font| font.has(c))
    }

    /// As [`Fonts::measure`], of `text` in the fonts of its
    /// [`runs`](Fonts::runs).
    pub(crate) fn measure_mixed(&mut self, text: &str, size: f32) -> f32 {
        (self.runs(text).iter())
            .map(|(run, pattern)| self.measure(pattern, run, size))
            .sum()
    }

    /// The family the list of fonts' line shows, in [`Face::Preview`],
    /// once it has asked for `family` at `weight`. It never waits for a
    /// face: until the one asked for has loaded, the line shows the family
    /// whose face arrived last.
    pub fn preview(&mut self, family: &str, weight: u16) -> Option<&str> {
        self.preview.wanted = Some(Sample {
            family: family.to_owned(),
            pattern: pattern(family, weight),
        });
        self.follow();
        (self.preview.shown.as_ref()).map(|sample| sample.family.as_str())
    }

    /// Takes the face of the line that has arrived, if one has, and starts
    /// the family wanted next. Returns whether the line changed.
    pub fn arrived(&mut self) -> bool {
        let Some((sample, arrives)) = self.preview.coming.take() else {
            return false;
        };
        let arrival = match arrives.try_recv() {
            Ok(arrival) => arrival,
            Err(mpsc::TryRecvError::Empty) => {
                self.preview.coming = Some((sample, arrives));
                return false;
            }
            // Its thread never started, or panicked.
            Err(mpsc::TryRecvError::Disconnected) => fetch(&sample.pattern, &self.held_files()),
        };
        self.hold(&sample.pattern, arrival, true);
        let p = &self.preview;
        let changed = if p.shown.is_some() && p.shown == p.wanted {
            // The pointer went back to the family shown while this loaded.
            self.let_go_previewed(&sample);
            false
        } else {
            self.show(sample);
            true
        };
        self.follow() || changed
    }

    /// Lets the line's face go, once the list has closed. A face still on
    /// its way finds its channel closed, and its thread lets it go.
    pub fn end_preview(&mut self) {
        let Preview { shown, .. } = std::mem::take(&mut self.preview);
        if let Some(sample) = shown {
            self.let_go_previewed(&sample);
        }
    }

    /// Moves the line toward the family wanted: at once where its face is
    /// held, or else by loading it, once no other is on its way. Returns
    /// whether the line changed.
    fn follow(&mut self) -> bool {
        let Some(wanted) = self.preview.wanted.clone() else {
            return false;
        };
        if !self.known(&wanted.pattern) {
            if self.preview.coming.is_none() {
                let arrives = ahead(vec![wanted.pattern.clone()], self.held_files());
                self.preview.coming = arrives.into_iter().next().map(|a| (wanted, a));
            }
            return false;
        }
        if self.preview.shown.as_ref() == Some(&wanted) {
            return false;
        }
        // Held already, as the family set is.
        self.show(wanted);
        true
    }

    /// The line in `sample` from now on.
    fn show(&mut self, sample: Sample) {
        if let Some(before) = self.preview.shown.replace(sample) {
            self.let_go_previewed(&before);
        }
    }

    /// Lets the face of `sample` go where only the line asked for it, and
    /// the line doesn't show its file under another name, as sans-serif
    /// and the family fontconfig stands it for.
    fn let_go_previewed(&mut self, sample: &Sample) {
        let Some(Some(file)) = self.named.get(&sample.pattern).cloned() else {
            return;
        };
        let shown = (self.preview.shown.as_ref()).and_then(|s| self.named.get(&s.pattern));
        if shown.is_some_and(|f| f.as_ref() == Some(&file)) {
            return;
        }
        if !self.faces.get(&file).is_some_and(|face| face.previewed) {
            return;
        }
        let face = self.faces.remove(&file);
        self.named.retain(|_, f| f.as_ref() != Some(&file));
        let_go(face.and_then(|face| face.font));
    }

    fn previewed(&mut self) -> Option<&mut Font> {
        let sample = self.preview.shown.as_ref()?;
        let file = self.named.get(&sample.pattern)?.as_ref()?;
        let face = self.faces.get_mut(file)?;
        face.asked = self.generation;
        face.font.as_mut()
    }

    /// Lets go of the faces not asked for since the sweep before. The shell
    /// sweeps at every change of the settings, after which it draws every
    /// surface again, so that a face still in use is asked for between two
    /// sweeps; and once the new settings' layout has asked for its own, so
    /// that a family set back at the next change loads nothing again. The
    /// line's face goes with the line, and never in a sweep.
    pub fn sweep(&mut self) {
        let now = self.generation;
        let mut gone = Vec::new();
        self.faces.retain(|_, face| {
            let kept = face.previewed || face.asked >= now;
            if !kept {
                gone.extend(face.font.take());
            }
            kept
        });
        // A pattern whose file went has fontconfig name it again at its
        // next ask, on a thread.
        let faces = &self.faces;
        self.named
            .retain(|_, file| file.as_ref().is_none_or(|f| faces.contains_key(f)));
        // One still on its way finds its channel closed, and its thread
        // lets it go.
        self.loading.retain(|_, (arrives, asked)| {
            let kept = *asked >= now;
            if !kept {
                gone.extend(arrives.try_recv().ok().and_then(Arrival::font));
            }
            kept
        });
        let_go(gone);
        self.generation += 1;
    }
}

/// `text` cut to `width`, as `width_of` measures a line, with an ellipsis
/// where it is longer.
pub fn fit(text: &str, width: f32, mut width_of: impl FnMut(&str) -> f32) -> String {
    if width_of(text) <= width {
        return text.into();
    }
    let mut cut: String = text.into();
    while !cut.is_empty() && width_of(&format!("{cut}…")) > width {
        cut.pop();
    }
    format!("{}…", cut.trim_end())
}

/// `text` cut to `width` at its start, as `width_of` measures a line, with
/// an ellipsis there where it is longer, for a path, whose end says the most.
pub fn fit_start(text: &str, width: f32, mut width_of: impl FnMut(&str) -> f32) -> String {
    if width_of(text) <= width {
        return text.into();
    }
    let mut cut = text;
    while !cut.is_empty() && width_of(&format!("…{cut}")) > width {
        let mut chars = cut.chars();
        chars.next();
        cut = chars.as_str();
    }
    format!("…{}", cut.trim_start())
}

/// `text` in lines no wider than `width`, as `width_of` measures a line,
/// broken between words, and inside a word too long for a line of its
/// own, as a link is.
pub fn wrap(text: &str, width: f32, mut width_of: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let joined = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if width_of(&joined) <= width {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in word.chars() {
            line.push(c);
            if width_of(&line) > width {
                line.pop();
                lines.push(std::mem::take(&mut line));
                line.push(c);
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The weight of [`Family::Light`]: two steps of fontconfig's below
/// `weight`, as from regular to light, but never below light, nor heavier
/// than `weight` itself. A variable font draws its named instances, whose
/// Thin and ExtraLight are hard to read at the settings' small size.
fn lighter(weight: u16) -> u16 {
    weight.saturating_sub(200).max(300).min(weight)
}

/// As fontconfig reads a family and a weight: the family with its special
/// characters escaped, and the weight as the name of fontconfig's own,
/// whose numbers are on a scale of their own.
pub fn pattern(family: &str, weight: u16) -> String {
    let mut out = String::new();
    for c in family.trim().chars() {
        if matches!(c, '\\' | '-' | ':' | ',') {
            out.push('\\');
        }
        out.push(c);
    }
    let name = match weight {
        ..150 => "thin",
        150..250 => "extralight",
        250..350 => "light",
        350..450 => "regular",
        450..550 => "medium",
        550..650 => "semibold",
        650..750 => "bold",
        750..850 => "extrabold",
        _ => "black",
    };
    format!("{out}:weight={name}")
}

/// The pattern of the font fontconfig picks for a text with `sign` in it.
pub(crate) fn charset(sign: char) -> String {
    format!(":charset={:x}", sign as u32)
}

/// What fontconfig shows for `family`: the family of the font it picks,
/// or, where it has none called so and picks another, what is wrong.
/// Generic names, such as sans-serif, are always some font. Kept, since the
/// settings' window asks again at every frame it draws the family's field.
pub fn shows(family: &str) -> Result<String, String> {
    static SHOWN: Mutex<Option<HashMap<String, Result<String, String>>>> = Mutex::new(None);
    let mut shown = lock(&SHOWN);
    let shown = shown.get_or_insert_with(HashMap::new);
    if let Some(answer) = shown.get(family) {
        return answer.clone();
    }
    let answer = match_family(family);
    shown.insert(family.to_owned(), answer.clone());
    answer
}

/// Every family fontconfig has a font for text of, as `fc-list` names
/// them, after the generic names, which are always some font: a TrueType
/// or CFF face with outlines that covers English and whose maker doesn't
/// class it as symbolic. Asked once: fonts installed while tonish runs
/// show after a restart.
pub fn families() -> &'static [String] {
    &listed().text
}

/// The families fontconfig has a TrueType or CFF font of that aren't for
/// text, such as icons, emoji and dingbats, sorted as [`families`] are.
pub fn others() -> &'static [String] {
    &listed().others
}

/// The families the list of fonts offers, and those it leaves out.
struct Families {
    /// For text, after the generic names.
    text: Vec<String>,
    others: Vec<String>,
}

/// What the list of fonts offers before the families, always some font.
const GENERIC: [&str; 3] = ["sans-serif", "serif", "monospace"];

fn listed() -> &'static Families {
    static FAMILIES: std::sync::OnceLock<Families> = std::sync::OnceLock::new();
    FAMILIES.get_or_init(|| {
        let started = Instant::now();
        let format = "%{family[0]}\t%{fontformat}\t%{outline}\t%{lang}\t%{file}\t%{index}\n";
        let listing = Command::new("fc-list")
            .args(["--format", format])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        let families = for_text(&listing, symbolic);
        let text = families.text.len() - GENERIC.len();
        let left_out = families.others.len();
        debug!(text, left_out, took = ?started.elapsed(), "fonts listed");
        families
    })
}

/// The families in `fc-list`'s `listing`, on each line a face's family,
/// format, whether it has outlines, its languages split at `|`, its file
/// and its index. A face counts for text where the renderer reads its
/// format, not a bitmap font's such as PCF, it has outlines, not only
/// bitmaps, which the renderer draws nothing of, and it covers English,
/// in which tonish's own words are. fontconfig gives a font with a symbol
/// encoding no languages at all. A family is for text where one of its
/// faces counts and the first of them isn't `symbolic`: the faces of a
/// family share their class, and reading every face's would read every
/// file of the family at the first opening of the list.
fn for_text(listing: &str, symbolic: impl Fn(&File) -> bool) -> Families {
    // Each family's first face that counts, by its name, sorted for a
    // list in the same order however fontconfig ordered its faces.
    let mut faces: BTreeMap<&str, Option<File>> = BTreeMap::new();
    for line in listing.lines() {
        let mut fields = line.splitn(5, '\t').map(str::trim);
        let mut field = || fields.next().unwrap_or_default();
        let (family, format, outline, langs, file) = (field(), field(), field(), field(), field());
        if family.is_empty() || !matches!(format, "TrueType" | "CFF") {
            continue;
        }
        let face = faces.entry(family).or_default();
        if face.is_none() && outline == "True" && langs.split('|').any(|lang| lang == "en") {
            *face = file_of(file);
        }
    }
    let (mut text, mut others) = (Vec::new(), Vec::new());
    for (family, face) in faces {
        match face {
            Some(file) if !symbolic(&file) => text.push(family.to_owned()),
            _ => others.push(family.to_owned()),
        }
    }
    text.sort_by_key(|n| n.to_lowercase());
    others.sort_by_key(|n| n.to_lowercase());
    Families {
        text: GENERIC.into_iter().map(String::from).chain(text).collect(),
        others,
    }
}

/// How much of a font's file [`symbolic`] reads for its table directory:
/// the longest on the machine this was measured on, the second face's of
/// `wqy-microhei.ttc`, ends 684 bytes in.
const DIRECTORY: u64 = 4096;

/// Whether the maker of the face in `file` classes it as symbolic: class
/// 12 in the high byte of its OS/2 table's `sFamilyClass`, of IBM's
/// classes. URW's Dingbats (D050000L) and Standard Symbols PS put their
/// symbols on the Latin letters, with no symbol encoding, so that
/// fontconfig gives them English, and say what they are only there. A file
/// whose class doesn't read counts as text: fontconfig listed it, and
/// loading it warns where it is broken.
fn symbolic(file: &File) -> bool {
    match family_class(file) {
        Ok(class) => class == Some(12),
        Err(e) => {
            debug!(file = %file.path, "a font's class is unread: {e}");
            false
        }
    }
}

/// The high byte of the face's `sFamilyClass`, at byte 30 of every
/// version of the OS/2 table, or `None` without the table. Only the table
/// directory and those two bytes are read, rather than the file, which
/// ttf-parser's `Face` would need whole, and whose `os2::Table` leaves the
/// field unread.
fn family_class(file: &File) -> Result<Option<u8>, String> {
    const OS2: ttf_parser::Tag = ttf_parser::Tag::from_bytes(b"OS/2");
    const FAMILY_CLASS: u64 = 30;
    let opened = fs::File::open(&file.path).map_err(|e| e.to_string())?;
    let mut head = Vec::new();
    (&opened)
        .take(DIRECTORY)
        .read_to_end(&mut head)
        .map_err(|e| e.to_string())?;
    let face = ttf_parser::RawFace::parse(&head, file.face()).map_err(|e| e.to_string())?;
    let Some(os2) = face.table_records.into_iter().find(|r| r.tag == OS2) else {
        return Ok(None);
    };
    if u64::from(os2.length) < FAMILY_CLASS + 2 {
        return Err("its OS/2 table is too short".into());
    }
    let mut class = [0; 2];
    opened
        .read_exact_at(&mut class, u64::from(os2.offset) + FAMILY_CLASS)
        .map_err(|e| e.to_string())?;
    Ok(Some(class[0]))
}

fn match_family(family: &str) -> Result<String, String> {
    if family.trim().is_empty() {
        return Err("a family needs a name".into());
    }
    let out = Command::new("fc-match")
        .args(["--format=%{family}", &pattern(family, 400)])
        .output()
        .map_err(|e| format!("cannot run fc-match: {e}"))?;
    let names = String::from_utf8_lossy(&out.stdout).into_owned();
    // One family in several languages, separated by commas.
    let names: Vec<&str> = names.split(',').map(str::trim).collect();
    let first = names.first().copied().unwrap_or_default();
    if !out.status.success() || first.is_empty() {
        return Err(format!("fontconfig has no font for {family}"));
    }
    let generic = [
        "sans-serif",
        "sans",
        "serif",
        "monospace",
        "mono",
        "system-ui",
    ];
    let wanted = family.trim();
    if generic.iter().any(|g| g.eq_ignore_ascii_case(wanted))
        || names.iter().any(|n| n.eq_ignore_ascii_case(wanted))
    {
        Ok(first.to_owned())
    } else {
        Err(format!("no font is called {wanted}: it would show {first}"))
    }
}

/// Whether the font fontconfig picks for `family` is monospaced, as a
/// terminal takes it. An error says why fontconfig couldn't tell.
pub fn monospaced(family: &str) -> Result<bool, String> {
    let out = Command::new("fc-match")
        .args(["--format=%{spacing}", &pattern(family, 400)])
        .output()
        .map_err(|e| format!("cannot run fc-match: {e}"))?;
    if !out.status.success() {
        return Err(format!("fontconfig has no font for {family}"));
    }
    // fontconfig's dual and mono, which kitty takes as monospaced
    // (`all_fonts_map` in kitty 0.51's fonts/fontconfig.py). A proportional
    // font has no spacing, and a charcell one, 110, isn't among those kitty
    // picks from.
    let spacing = String::from_utf8_lossy(&out.stdout);
    Ok(matches!(spacing.trim(), "90" | "100"))
}

/// Loads `patterns` on a thread, in turn, and each file once: a pattern
/// that names a file `held` has, or one a pattern before it brought, as a
/// family's light weight does where it has none of its own, arrives as
/// [`Arrival::Held`]. fontconfig names the file only here, since asking it
/// takes 7 to 9 ms, so a file held under another pattern isn't known
/// before.
fn ahead(patterns: Vec<String>, held: Vec<File>) -> Vec<mpsc::Receiver<Arrival>> {
    #[cfg(test)]
    did(|w| w.started += 1);
    let (sends, arrives): (Vec<_>, Vec<_>) = patterns.iter().map(|_| mpsc::channel()).unzip();
    let missing = "the faces loaded off the main thread";
    sync::spawn("fonts", missing, move || {
        let mut held = held;
        for (pattern, send) in patterns.iter().zip(sends) {
            let arrival = fetch(pattern, &held);
            let brought = match &arrival {
                Arrival::Loaded(file, _) => Some(file.clone()),
                Arrival::Unnamed | Arrival::Held(_) => None,
            };
            match send.send(arrival) {
                Ok(()) => {
                    held.extend(brought);
                    // The list of fonts' line waits for its face with the
                    // loop at rest.
                    engine::nudge();
                }
                // No one wants it any more: the line moved on, a sweep went
                // past it, or the `Fonts` went.
                Err(mpsc::SendError(arrival)) => release(arrival.font().into_iter().collect()),
            }
        }
    });
    arrives
}

/// Lets `faces` go where it is called, the main thread for a change of the
/// settings, rather than on a thread of its own, which costs more than it
/// saves: a face holds little more than its file, which ab_glyph reads its
/// glyphs from as they are drawn, and the one or two faces a change of
/// family lets go took 0.18 to 0.56 ms to free and trim on an i9-13900K,
/// changed from one family to two others in turn and back, three times.
fn let_go(faces: impl IntoIterator<Item = Font>) {
    let faces: Vec<Font> = faces.into_iter().collect();
    if !faces.is_empty() {
        release(faces);
    }
}

/// Frees `faces` and trims, since glibc keeps freed memory for later: 64
/// faces freed left 97 MB in use until a trim, once glibc had raised its
/// threshold for mapping an allocation of its own, as it does when the
/// first large one is freed.
fn release(faces: Vec<Font>) {
    let started = Instant::now();
    let count = faces.len();
    drop(faces);
    engine::trim();
    debug!(faces = count, took = ?started.elapsed(), "fonts let go");
}

/// The file fontconfig names for `pattern`, and its face unless the file
/// is among `held`.
fn fetch(pattern: &str, held: &[File]) -> Arrival {
    let started = Instant::now();
    let file = match name(pattern) {
        Ok(file) => file,
        Err(e) => {
            warn!(pattern, "text shows without a font: {e}");
            return Arrival::Unnamed;
        }
    };
    if held.contains(&file) {
        return Arrival::Held(file);
    }
    let font = open(&file)
        .inspect(|_| debug!(file = %file.path, index = file.index, took = ?started.elapsed(), "font loaded"))
        .inspect_err(|e| warn!(pattern, "text shows without a font: {e}"))
        .ok();
    Arrival::Loaded(file, font.map(Box::new))
}

fn name(pattern: &str) -> Result<File, String> {
    #[cfg(test)]
    did(|w| w.named += 1);
    let out = Command::new("fc-match")
        .args(["--format=%{file}\t%{index}", pattern])
        .output()
        .map_err(|e| format!("cannot run fc-match: {e}"))?;
    let file = file_of(&String::from_utf8_lossy(&out.stdout));
    file.filter(|_| out.status.success())
        .ok_or_else(|| format!("fc-match names no font for {pattern}"))
}

/// The file in `fc-match`'s answer to `--format=%{file}\t%{index}`, the
/// index 0 where it gives none.
fn file_of(named: &str) -> Option<File> {
    let (path, index) = named.split_once('\t').unwrap_or((named, ""));
    (!path.is_empty()).then(|| File {
        path: path.to_owned(),
        index: index.trim().parse().unwrap_or(0),
    })
}

fn open(file: &File) -> Result<Font, String> {
    #[cfg(test)]
    did(|w| w.parsed += 1);
    let path = &file.path;
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Font::from_bytes(bytes, file.face(), file.instance()).map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
thread_local! {
    /// Counted per thread, so that a test tells the work its own thread
    /// does, which holds up a frame, from what the `fonts` threads do.
    static WORK: std::cell::Cell<Work> = const {
        std::cell::Cell::new(Work {
            started: 0,
            named: 0,
            parsed: 0,
        })
    };
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Work {
    /// Loads started on a thread.
    started: usize,
    /// Runs of `fc-match`.
    named: usize,
    parsed: usize,
}

#[cfg(test)]
fn did(work: impl FnOnce(&mut Work)) {
    WORK.with(|w| {
        let mut now = w.get();
        work(&mut now);
        w.set(now);
    });
}

#[cfg(test)]
impl Fonts {
    /// For the shell's tests: whether the face of `pattern` is held, its
    /// file named and loaded.
    pub(crate) fn holds(&self, pattern: &str) -> bool {
        matches!(self.named.get(pattern), Some(Some(file)) if self.faces.contains_key(file))
    }
}

/// For the tests that ask fontconfig: whether it runs here, as it may not
/// where the tests are built, which they then pass without asking.
#[cfg(test)]
pub(crate) fn fontconfig_runs() -> bool {
    Command::new("fc-match").arg("--version").output().is_ok()
}

/// For the tests of what kitty takes: a family fontconfig spaces as
/// mono, which is the one it stands monospace for where that one is. A
/// machine's stand-in may carry no spacing, as Noto Sans Mono of
/// noto-fonts 2026.12.01 doesn't, and kitty then passes it over too.
/// `None` where fontconfig has no such family, or doesn't run.
#[cfg(test)]
pub(crate) fn a_monospaced_family() -> Option<String> {
    if monospaced("monospace") == Ok(true) {
        return shows("monospace").ok();
    }
    let out = Command::new("fc-list")
        .args([":spacing=100", "family"])
        .output()
        .ok()?;
    let mut names: Vec<String> = (String::from_utf8_lossy(&out.stdout).lines())
        .filter_map(|l| l.split(',').next())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .collect();
    names.sort();
    names.into_iter().find(|n| monospaced(n) == Ok(true))
}

/// For the tests that load faces: `N` families whose regular faces are
/// each a file of their own, so that one's face going leaves the others',
/// or `None` where fontconfig names fewer, or doesn't run.
#[cfg(test)]
pub(crate) fn families_apart<const N: usize>() -> Option<[String; N]> {
    let mut files = Vec::new();
    let mut apart = Vec::new();
    for family in families() {
        if apart.len() == N {
            break;
        }
        if let Ok(file) = name(&pattern(family, 400))
            && !files.contains(&file)
        {
            files.push(file);
            apart.push(family.clone());
        }
    }
    apart.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{elsewhere, until};

    fn font(family: &str) -> config::Font {
        config::Font {
            family: family.into(),
            size: 13.0,
            weight: 400,
        }
    }

    fn work() -> Work {
        WORK.with(std::cell::Cell::get)
    }

    /// The list of fonts' line asked for `family`, until its face has
    /// arrived and the line shows it.
    fn previewed(fonts: &mut Fonts, family: &str) {
        fonts.preview(family, 400);
        assert!(until(|| fonts.arrived()), "{family} never arrived");
        assert_eq!(fonts.preview(family, 400), Some(family));
    }

    #[test]
    fn a_face_chosen_loads_on_a_thread_before_it_is_first_asked_for() {
        let Some([family]) = families_apart() else {
            return;
        };
        let sans = pattern(&family, 400);
        let mut fonts = Fonts::default();
        fonts.choose(&font(&family));
        assert!(fonts.loading.contains_key(&sans));
        assert!(until(|| {
            fonts.settle();
            fonts.holds(&sans)
        }));
        let before = work();
        assert!(fonts.get(Family::Sans).is_some());
        assert_eq!(work(), before);
    }

    #[test]
    fn a_face_asked_for_while_it_loads_waits_for_that_load() {
        let Some([family]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        fonts.choose(&font(&family));
        let before = work();
        assert!(fonts.get(Family::Sans).is_some());
        assert_eq!(work(), before, "loaded again on the caller's thread");
        assert!(!fonts.loading.contains_key(&pattern(&family, 400)));
    }

    #[test]
    fn choosing_the_same_font_again_starts_nothing() {
        let mut fonts = Fonts::default();
        fonts.choose(&font("sans-serif"));
        let chosen = work();
        fonts.choose(&font("sans-serif"));
        assert_eq!(work(), chosen, "while it loads");
        fonts.get(Family::Sans);
        fonts.get(Family::Light);
        let held = work();
        fonts.choose(&font("sans-serif"));
        assert_eq!(work(), held, "once it is held");
    }

    #[test]
    fn asking_for_a_preview_never_waits_for_its_face() {
        let Some([a, b]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        let before = work();
        assert_eq!(fonts.preview(&a, 400), None);
        assert_eq!(fonts.preview(&b, 400), None);
        assert!(!fonts.arrived() || fonts.preview(&b, 400) == Some(a.as_str()));
        let after = work();
        assert_eq!(
            (after.named, after.parsed),
            (before.named, before.parsed),
            "fontconfig or a file on the caller's thread"
        );
    }

    #[test]
    fn the_preview_shows_the_family_last_arrived_until_the_one_asked_for_arrives() {
        let Some([a, b]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        previewed(&mut fonts, &a);
        assert_eq!(fonts.preview(&b, 400), Some(a.as_str()));
        assert!(until(|| fonts.arrived()));
        assert_eq!(fonts.preview(&b, 400), Some(b.as_str()));
        assert!(
            !fonts.holds(&pattern(&a, 400)),
            "the face shown before goes"
        );
    }

    #[test]
    fn only_the_newest_family_asked_for_loads_after_the_one_on_its_way() {
        let Some([a, b, c]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        let before = work();
        for family in [&a, &b, &c] {
            fonts.preview(family, 400);
        }
        assert!(until(|| fonts.arrived()));
        assert_eq!(fonts.preview(&c, 400), Some(a.as_str()));
        assert!(until(|| fonts.arrived()));
        assert_eq!(fonts.preview(&c, 400), Some(c.as_str()));
        assert_eq!(work().started - before.started, 2, "a's load and c's");
        assert!(!fonts.named.contains_key(&pattern(&b, 400)), "b's load");
    }

    /// The face the line showed goes on with the text set in it, loaded
    /// once, though the list closes, and the line goes, before any text is
    /// set in it.
    #[test]
    fn a_family_picked_from_the_list_takes_its_face_from_the_preview() {
        let Some([family]) = families_apart() else {
            return;
        };
        let sans = pattern(&family, 400);
        let mut fonts = Fonts::default();
        previewed(&mut fonts, &family);
        fonts.choose(&font(&family));
        assert!(fonts.holds(&sans) && !fonts.loading.contains_key(&sans));
        fonts.end_preview();
        let before = work();
        assert!(fonts.get(Family::Sans).is_some());
        assert_eq!(work(), before);
    }

    /// A path keeps its end, which says the most of where it is.
    #[test]
    fn a_path_too_long_is_cut_at_its_start() {
        let chars = |text: &str| text.chars().count() as f32;
        assert_eq!(fit_start("/home/toni/Music", 8.0, chars), "…i/Music");
        assert_eq!(
            fit_start("/home/toni/Music", 16.0, chars),
            "/home/toni/Music"
        );
        assert_eq!(
            fit_start("/a b", 3.0, chars),
            "…b",
            "no space after the cut"
        );
        assert_eq!(fit_start("/home", 0.5, chars), "…");
    }

    #[test]
    fn ending_the_preview_lets_its_face_go() {
        let Some([family]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        previewed(&mut fonts, &family);
        assert!(fonts.holds(&pattern(&family, 400)));
        fonts.end_preview();
        assert!(!fonts.holds(&pattern(&family, 400)));
        assert!(fonts.faces.is_empty());
    }

    /// As the family set is, which the line shows first: at once, and kept
    /// once the list closes, for the text set in it.
    #[test]
    fn a_family_already_held_previews_without_a_load() {
        let Some([family]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        fonts.choose(&font(&family));
        fonts.get(Family::Sans);
        let before = work();
        assert_eq!(fonts.preview(&family, 400), Some(family.as_str()));
        assert_eq!(work(), before);
        fonts.end_preview();
        assert!(fonts.holds(&pattern(&family, 400)));
    }

    #[test]
    fn a_face_unasked_since_the_change_before_goes_at_the_next() {
        let Some([family]) = families_apart() else {
            return;
        };
        let p = pattern(&family, 400);
        let mut fonts = Fonts::default();
        fonts.face(Face::Named(&p));
        fonts.sweep();
        assert!(fonts.holds(&p), "asked for since the sweep before");
        fonts.sweep();
        assert!(!fonts.holds(&p));
    }

    /// Asked for by a line set in it, or chosen, as at every draw.
    #[test]
    fn a_face_asked_for_between_two_changes_stays() {
        let Some([named, chosen]) = families_apart() else {
            return;
        };
        let p = pattern(&named, 400);
        let mut fonts = Fonts::default();
        fonts.face(Face::Named(&p));
        fonts.choose(&font(&chosen));
        fonts.get(Family::Sans);
        for _ in 0..3 {
            fonts.sweep();
            fonts.face(Face::Named(&p));
            fonts.choose(&font(&chosen));
        }
        assert!(fonts.holds(&p) && fonts.holds(&pattern(&chosen, 400)));
    }

    #[test]
    fn the_preview_is_never_swept() {
        let Some([family]) = families_apart() else {
            return;
        };
        let mut fonts = Fonts::default();
        previewed(&mut fonts, &family);
        for _ in 0..3 {
            fonts.sweep();
        }
        assert!(fonts.holds(&pattern(&family, 400)));
        assert_eq!(fonts.preview(&family, 400), Some(family.as_str()));
    }

    /// Chosen at the draws between two changes, it stays on its way, and a
    /// face loaded ahead that nothing chooses any more goes before it is
    /// ever drawn.
    #[test]
    fn a_face_on_its_way_goes_once_it_is_no_longer_chosen() {
        let Some([family]) = families_apart() else {
            return;
        };
        let sans = pattern(&family, 400);
        let mut fonts = Fonts::default();
        fonts.choose(&font(&family));
        fonts.sweep();
        fonts.choose(&font(&family));
        fonts.sweep();
        assert!(fonts.loading.contains_key(&sans));
        fonts.sweep();
        assert!(!fonts.loading.contains_key(&sans) && !fonts.holds(&sans));
    }

    #[test]
    fn fontconfig_s_answer_is_a_file_and_its_place_in_it() {
        let file = |path: &str, index| {
            Some(File {
                path: path.into(),
                index,
            })
        };
        assert_eq!(file_of("/f/a.ttc\t1"), file("/f/a.ttc", 1));
        assert_eq!(file_of("/f/a.otf\t0"), file("/f/a.otf", 0));
        assert_eq!(file_of("/f/a.otf"), file("/f/a.otf", 0));
        assert_eq!(file_of("/f/a.otf\t"), file("/f/a.otf", 0));
        assert_eq!(file_of(""), None);
    }

    /// The third named instance of the fifth face in a collection.
    fn packed() -> File {
        File {
            path: "/f/a.ttc".into(),
            index: 0x0003_0004,
        }
    }

    #[test]
    fn fontconfig_s_index_names_the_face_in_its_low_bits() {
        assert_eq!(packed().face(), 4);
    }

    #[test]
    fn fontconfig_s_index_names_the_instance_in_its_high_bits() {
        assert_eq!(packed().instance(), 3);
    }

    /// sans-serif and the family fontconfig stands it for, as Nimbus Sans
    /// or DejaVu Sans: one file, parsed once.
    #[test]
    fn a_generic_family_and_the_family_it_stands_for_hold_one_face() {
        let Ok(family) = shows("sans-serif") else {
            return;
        };
        let (generic, named) = (pattern("sans-serif", 400), pattern(&family, 400));
        if name(&generic)
            .ok()
            .is_none_or(|f| name(&named).ok() != Some(f))
        {
            return;
        }
        let mut fonts = Fonts::default();
        let before = work();
        assert!(fonts.face(Face::Named(&generic)).is_some());
        assert!(fonts.face(Face::Named(&named)).is_some());
        assert_eq!(work().parsed - before.parsed, 1);
        assert_eq!(fonts.faces.len(), 1);
    }

    /// Its light is its regular's file, which the load ahead brings once,
    /// and the light's pattern then arrives as held.
    #[test]
    fn a_family_without_a_lighter_weight_reads_its_file_once() {
        let Some(family) = families().iter().find(|f| {
            name(&pattern(f, 400))
                .is_ok_and(|regular| name(&pattern(f, lighter(400))).ok() == Some(regular))
        }) else {
            return;
        };
        let mut fonts = Fonts::default();
        fonts.choose(&font(family));
        let (light, _) = fonts
            .loading
            .remove(&pattern(family, lighter(400)))
            .unwrap();
        let held = light.recv().unwrap();
        assert!(fonts.get(Family::Sans).is_some());
        let regular = fonts.named[&pattern(family, 400)].clone();
        assert!(matches!(held, Arrival::Held(file) if Some(&file) == regular.as_ref()));
        assert_eq!(fonts.faces.len(), 1);
    }

    /// From the family fontconfig stands sans-serif for to sans-serif: the
    /// line shows the face it showed, which doesn't go with the name.
    #[test]
    fn a_face_the_line_shows_under_another_name_stays_with_it() {
        let Ok(family) = shows("sans-serif") else {
            return;
        };
        let generic = pattern("sans-serif", 400);
        if name(&generic).ok() != name(&pattern(&family, 400)).ok() {
            return;
        }
        let mut fonts = Fonts::default();
        previewed(&mut fonts, &family);
        previewed(&mut fonts, "sans-serif");
        assert!(fonts.holds(&generic) && fonts.faces.len() == 1);
    }

    #[test]
    fn the_family_chosen_comes_in_other_weights() {
        let mut fonts = Fonts::default();
        assert_eq!(fonts.weighted(700), pattern("sans-serif", 700));
        let font = config::Font {
            family: "Noto Sans".into(),
            size: 13.0,
            weight: 400,
        };
        fonts.choose(&font);
        assert_eq!(fonts.weighted(700), "Noto Sans:weight=bold");
    }

    /// A space stays with the run before it, and a sign the other font has
    /// too asks for no font of its own.
    #[test]
    fn a_text_is_cut_where_its_font_lacks_a_sign() {
        let mut fonts = Fonts::default();
        let Some(other) = elsewhere(&mut fonts, '五') else {
            return;
        };
        let other = Some(other);
        assert_eq!(
            fonts.runs("Workspace 五 of 9"),
            [("Workspace ", None), ("五 ", other.clone()), ("of 9", None)]
        );
        assert_eq!(fonts.runs("五"), [("五", other.clone())]);
        assert_eq!(fonts.runs("五 五"), [("五 五", other.clone())]);
        if fonts.face((&other).into()).unwrap().has('三') {
            let named = work().named;
            assert_eq!(fonts.runs("五三"), [("五三", other)]);
            assert_eq!(work().named, named);
        }
    }

    /// Without asking fontconfig for any other.
    #[test]
    fn a_text_the_font_has_whole_is_one_run() {
        let mut fonts = Fonts::default();
        fonts.get(Family::Sans);
        let before = work();
        for text in ["Workspace 5", "a\tb", " ", ""] {
            assert_eq!(fonts.runs(text), [(text, None)]);
        }
        assert_eq!(work(), before);
    }

    /// U+10FFFF is never a character, so no font has it.
    #[test]
    fn a_sign_no_font_has_stays_in_the_settings_font() {
        let mut fonts = Fonts::default();
        let text = "a\u{10ffff}b";
        assert_eq!(fonts.runs(text), [(text, None)]);
    }

    #[test]
    fn a_family_and_a_weight_are_a_pattern_fontconfig_reads() {
        assert_eq!(pattern("sans-serif", 400), "sans\\-serif:weight=regular");
        assert_eq!(pattern(" Noto Sans ", 700), "Noto Sans:weight=bold");
        assert_eq!(pattern("A:B,C", 100), "A\\:B\\,C:weight=thin");
        assert_eq!(pattern("Inter", 560), "Inter:weight=semibold");
        assert_eq!(pattern("Inter", 900), "Inter:weight=black");
    }

    #[test]
    fn descriptions_are_two_steps_lighter_but_never_below_light_nor_heavier_than_the_text() {
        assert_eq!(lighter(700), 500);
        assert_eq!(lighter(600), 400);
        assert_eq!(lighter(400), 300);
        assert_eq!(lighter(350), 300);
        assert_eq!(lighter(300), 300);
        assert_eq!(lighter(200), 200);
        assert_eq!(lighter(100), 100);
        let mut fonts = Fonts::default();
        fonts.choose(&crate::config::Font {
            family: "Inter".into(),
            size: 13.0,
            weight: 600,
        });
        assert_eq!(
            (fonts.sans.as_str(), fonts.light.as_str()),
            ("Inter:weight=semibold", "Inter:weight=regular")
        );
    }

    /// A line of `fc-list`'s listing in the format [`families`] asks for, of
    /// a face of `family` in `format`, with outlines or not, covering
    /// `langs`, in file `file`.
    fn face(family: &str, format: &str, outline: bool, langs: &str, file: &str) -> String {
        let outline = if outline { "True" } else { "False" };
        format!("{family}\t{format}\t{outline}\t{langs}\t{file}\t0\n")
    }

    /// The families for text in `listing`, after the generic names, and
    /// the others, where no face is symbolic.
    fn sorted(listing: &str) -> (Vec<String>, Vec<String>) {
        let Families { text, others } = for_text(listing, |_| false);
        assert_eq!(text[..GENERIC.len()], GENERIC);
        (text[GENERIC.len()..].to_vec(), others)
    }

    #[test]
    fn the_list_of_families_leaves_out_bitmap_fonts_and_names_each_once() {
        let listing = [
            face("Inter", "TrueType", true, "de|en", "/f/Inter.ttf"),
            face("mtx", "PCF", false, "en", "/f/mtx.pcf"),
            face("Inter", "CFF", true, "en|fr", "/f/Inter.otf"),
            face("adwaita Sans", "TrueType", true, "en", "/f/Adwaita.ttf"),
            face("", "CFF", true, "en", "/f/blank.otf"),
            face("Terminus", "TrueType", false, "en|ru", "/f/ter-u12n.otb"),
        ]
        .concat();
        let (text, others) = sorted(&listing);
        assert_eq!(text, ["adwaita Sans", "Inter"]);
        // A bitmap font in a format the renderer reads, but no outlines.
        assert_eq!(others, ["Terminus"]);
    }

    #[test]
    fn a_family_none_of_whose_faces_covers_english_is_left_out() {
        let listing = [
            // Of a symbol encoding, to which fontconfig gives no languages.
            face("Wingdings", "TrueType", true, "", "/f/wingding.ttf"),
            face(
                "Material Icons",
                "TrueType",
                true,
                "fj|ho|ia",
                "/f/Material.ttf",
            ),
            // Its first face covers no English, its second does.
            face("Noto Sans", "TrueType", true, "ja", "/f/NotoSansJP.ttf"),
            face("Noto Sans", "TrueType", true, "en|fr", "/f/NotoSans.ttf"),
            // Not "en" alone.
            face("Enish", "CFF", true, "eo|en-gb", "/f/Enish.otf"),
        ]
        .concat();
        let (text, others) = sorted(&listing);
        assert_eq!(text, ["Noto Sans"]);
        assert_eq!(others, ["Enish", "Material Icons", "Wingdings"]);
    }

    #[test]
    fn a_family_whose_first_face_for_english_is_symbolic_is_left_out() {
        let listing = [
            // The first face that counts is the symbolic one.
            face("Dingbats", "TrueType", false, "en", "/f/dingbats.otb"),
            face("Dingbats", "CFF", true, "en", "/f/D050000L.otf"),
            face("Dingbats", "TrueType", true, "en", "/f/Dingbats-Text.ttf"),
            // Its symbolic face comes after one that isn't.
            face("Mixed", "TrueType", true, "en", "/f/Mixed-Regular.ttf"),
            face("Mixed", "TrueType", true, "en", "/f/Mixed-Symbols.ttf"),
            face("Nimbus Sans", "CFF", true, "en", "/f/NimbusSans.otf"),
        ]
        .concat();
        let symbolic =
            |file: &File| file.path.ends_with("D050000L.otf") || file.path.contains("Symbols");
        let Families { text, others } = for_text(&listing, symbolic);
        assert_eq!(text[GENERIC.len()..], ["Mixed", "Nimbus Sans"]);
        assert_eq!(others, ["Dingbats"]);
    }

    /// The start of a font file as far as [`symbolic`] reads it: a face's
    /// table directory at `at` in its file, with a `head` table and, where
    /// it has a class, an OS/2 table of it right after, whose offsets count
    /// from the file's start, as a collection's do.
    fn table_directory(at: usize, class: Option<u16>) -> Vec<u8> {
        let tables: u16 = 1 + u16::from(class.is_some());
        let os2_at = at + 12 + 16 * usize::from(tables);
        let mut bytes = Vec::new();
        bytes.extend(0x0001_0000u32.to_be_bytes());
        bytes.extend(tables.to_be_bytes());
        bytes.extend([0; 6]);
        let mut record = |tag: &[u8; 4], offset: usize, length: u32| {
            bytes.extend(tag);
            bytes.extend([0; 4]);
            bytes.extend((offset as u32).to_be_bytes());
            bytes.extend(length.to_be_bytes());
        };
        record(b"head", 0, 54);
        if class.is_some() {
            record(b"OS/2", os2_at, 96);
        }
        if let Some(class) = class {
            let mut table = [0; 96];
            table[30..32].copy_from_slice(&class.to_be_bytes());
            bytes.extend(table);
        }
        bytes
    }

    #[test]
    fn a_font_of_os2_class_12_is_symbolic() {
        let folder = crate::testing::Folder::new("os2-class");
        let file = |name: &str, bytes: &[u8], index: u32| {
            let path = folder.path().join(name);
            fs::write(&path, bytes).unwrap();
            File {
                path: path.to_string_lossy().into_owned(),
                index,
            }
        };
        // IBM's class 12, Symbolic, subclass 3, as URW's Dingbats has it.
        let dingbats = file("dingbats.otf", &table_directory(0, Some(0x0C03)), 0);
        assert!(symbolic(&dingbats));
        // Class 8, Sans Serif.
        let sans = file("sans.otf", &table_directory(0, Some(0x0800)), 0);
        assert!(!symbolic(&sans));
        let bare = file("bare.ttf", &table_directory(0, None), 0);
        assert!(!symbolic(&bare), "without an OS/2 table");
        assert!(!symbolic(&file("notes.ttf", b"not a font at all", 0)));
        let gone = File {
            path: folder
                .path()
                .join("gone.ttf")
                .to_string_lossy()
                .into_owned(),
            index: 0,
        };
        assert!(!symbolic(&gone));
        // A collection of two faces, the second symbolic, by its index.
        let first = table_directory(20, Some(0x0800));
        let second = table_directory(20 + first.len(), Some(0x0C03));
        let mut collection = b"ttcf".to_vec();
        collection.extend(0x0001_0000u32.to_be_bytes());
        collection.extend(2u32.to_be_bytes());
        collection.extend(20u32.to_be_bytes());
        collection.extend((20 + first.len() as u32).to_be_bytes());
        collection.extend(first);
        collection.extend(second);
        let path = file("pair.ttc", &collection, 0).path;
        // fontconfig's index carries a variable font's instance above the
        // face, which the face's own place leaves out.
        for (index, is) in [(0, false), (1, true), (0x0002_0001, true)] {
            let face = File {
                path: path.clone(),
                index,
            };
            assert_eq!(symbolic(&face), is, "face {index:#x}");
        }
    }

    /// As the list of fonts finds them: URW's Dingbats and Standard
    /// Symbols PS left out, and Nimbus Sans, from the same foundry, listed.
    #[test]
    fn the_postscript_symbol_fonts_are_symbolic_where_fontconfig_has_them() {
        if !fontconfig_runs() {
            return;
        }
        for (family, file, is) in [
            ("D050000L", "D050000L.otf", true),
            ("Standard Symbols PS", "StandardSymbolsPS.otf", true),
            ("Nimbus Sans", "NimbusSans-Regular.otf", false),
        ] {
            let Ok(named) = name(&pattern(family, 400)) else {
                continue;
            };
            if !named.path.ends_with(file) {
                eprintln!("skipped: fontconfig has no {file}");
                continue;
            }
            assert_eq!(symbolic(&named), is, "{family}");
            assert_eq!(families().iter().any(|f| f == family), !is, "{family}");
            assert_eq!(others().iter().any(|f| f == family), is, "{family}");
        }
    }

    #[test]
    fn a_family_fontconfig_has_none_of_is_wrong_and_a_generic_one_is_some_font() {
        if !fontconfig_runs() {
            return;
        }
        assert!(shows("sans-serif").is_ok());
        let wrong = shows("No Such Family Anywhere").unwrap_err();
        assert!(
            wrong.starts_with("no font is called No Such Family Anywhere"),
            "{wrong}"
        );
        assert!(shows("  ").is_err());
    }

    /// As kitty takes them: a family fontconfig spaces as mono is
    /// monospaced, padded too; monospace is as the family fontconfig
    /// stands it for; and the one it stands sans-serif for, which a family
    /// it has none of falls back on, has no spacing.
    #[test]
    fn a_family_spaced_as_mono_is_monospaced_and_sans_serif_is_not() {
        if !fontconfig_runs() {
            return;
        }
        let Some(mono) = a_monospaced_family() else {
            return;
        };
        let padded = format!(" {mono} ");
        for family in [&mono, &padded] {
            assert_eq!(monospaced(family), Ok(true), "{family}");
        }
        let stand_in = shows("monospace").unwrap();
        assert_eq!(monospaced("monospace"), monospaced(&stand_in), "{stand_in}");
        let sans = shows("sans-serif").unwrap();
        for family in ["sans-serif", &sans, "serif", "No Such Family Anywhere"] {
            assert_eq!(monospaced(family), Ok(false), "{family}");
        }
    }
}
