//! What is typed and what matches it. It lives here rather than in the
//! widget, which the bar makes anew at every change of the settings, and
//! the bar's surface and the card's both draw the field.

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use engine::{Key, OutputId};
use tracing::debug;

use super::apps::{self, App};
use super::command::{self, Act, Hint, With};
use super::history::{self, Past};
use super::run::{self, Line};
use super::used::Used;
use super::windows::{self, OpenWindow};
use super::{Mode, sum};
use crate::clipboard::{self, To};
use crate::config::{
    Accept, Decimals, LauncherSettings, MOST_RESULTS, SumShow, SumsMode, WindowLine, WindowList,
    WindowMark, WindowsMode,
};
use crate::hyprland::{self, Client};
use crate::sync::lock;
use crate::typing::{Keyed, Typing};
use crate::widgets::Pressed;

/// The most rows the list shows at once, windows under their app too, which
/// `results` doesn't count.
const MOST_ROWS: usize = MOST_RESULTS as usize;

/// How long the field takes to open along the bar, and to close.
const GROW: Duration = Duration::from_millis(240);
const SHRINK: Duration = Duration::from_millis(160);

/// What a key did.
#[derive(Debug, PartialEq)]
pub enum Typed {
    /// What is typed changed, and with it what matches.
    Text,
    /// The caret or the row chosen moved.
    Moved,
    Launched,
    /// What the shell does, a command of its command line or going to a
    /// window.
    Shell(Act),
    Nothing,
}

/// What a row chosen does, which [`perform`] carries out, apart from the
/// state's logic, so that the logic is tested without running anything.
#[derive(Debug, PartialEq)]
pub(super) enum Choice {
    App(usize),
    /// Goes to the window.
    Window(Client),
    /// Puts a sum's result on the clipboard.
    Copy(String),
    Run {
        command: String,
        terminal: bool,
    },
    Shell(Hint),
}

/// A row of the list where it finds apps, windows or a sum.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found {
    /// An app, by its place in [`State::apps`].
    App(usize),
    /// A window, by its place in [`State::windows`], and whether it lies
    /// under its app's row.
    Window { at: usize, under: bool },
    /// A sum's result, as it is copied.
    Sum(String),
    /// Over a group. It can't be chosen, and nothing counts it.
    Heading(&'static str),
}

pub(super) struct State {
    /// The monitor whose bar shows the field.
    pub output: Option<OutputId>,
    pub opened: Option<Instant>,
    pub closed: Option<Instant>,
    pub typing: Typing,
    /// The row chosen, by its place among every row that matches.
    pub selected: usize,
    /// The first row the list shows, by its place among every row that
    /// matches.
    pub first: usize,
    pub apps: Arc<[App]>,
    /// The windows open as the field opened, the one used last first: a list
    /// that followed them would move under the keys, and send Enter
    /// elsewhere.
    pub windows: Vec<OpenWindow>,
    /// The rows of what matches, best first.
    pub found: Vec<Found>,
    /// The result was copied, which shows until the next key.
    pub copied: bool,
    /// Each app's use, read as the field first opens, and how much each
    /// counts as it last opened, by its id: none where the settings leave
    /// the most used to come first as any other.
    pub uses: Option<Used>,
    pub counts: HashMap<String, f32>,
    pub frequent: bool,
    /// Whether an app matches by its name's letters in order.
    pub loose: bool,
    pub find_windows: WindowsMode,
    pub sums: SumsMode,
    /// The most rows each mode shows at once, apps, run and command, of
    /// every row that matches, which the list holds. The windows are among
    /// the apps.
    pub limits: [usize; 3],
    pub run_on: bool,
    pub command_on: bool,
    /// How many commands are kept, run's and the command line's.
    pub kept: [usize; 2],
    /// What runs what wants a terminal; blank for $TERMINAL.
    pub terminal: String,
    /// Whether the bar it is on runs down a side, whose position the
    /// command line sets.
    pub vertical: bool,
    /// Whether the rest of the row chosen shows faint after what is typed,
    /// and the keys that take it.
    pub suggest: bool,
    pub accept: Accept,
    /// The commands run after `!`, oldest first, and the list's rows while
    /// what is typed starts with one.
    pub history: Vec<Past>,
    pub lines: Vec<Line>,
    /// The command line's commands used, oldest first, and those it offers
    /// for what is typed.
    pub used: Vec<Past>,
    pub hints: Vec<Hint>,
    /// What the command line offers beyond its own commands, as the field
    /// opened.
    pub with: With,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::new()));

thread_local! {
    /// The monitor whose surfaces are being drawn or pressed: the field
    /// shows, and covers the widgets in its room, only where it was opened.
    static ON_MONITOR: Cell<Option<OutputId>> = const { Cell::new(None) };
}

pub(super) fn state() -> MutexGuard<'static, State> {
    lock(&STATE)
}

/// What is drawn or pressed next is on monitor `output`.
pub fn on_monitor(output: OutputId) {
    ON_MONITOR.with(|d| d.set(Some(output)));
}

/// Opens the field on the bar of monitor `output`, empty, with the apps and
/// the commands kept read again where they changed, and what the command
/// line offers `with` them.
pub fn open(output: OutputId, with: With) {
    let apps = apps::all();
    let history = history::read(history::RUN);
    let used = history::read(history::USED);
    let (first, finds) = {
        let s = state();
        (s.uses.is_none(), s.find_windows.enabled)
    };
    let uses = first.then(Used::read);
    let desktop = finds.then(hyprland::desktop).flatten();
    let windows = desktop.map_or_else(Vec::new, |d| windows::read(&d, &apps));
    debug!(windows = windows.len(), "windows found");
    let mut s = state();
    s.with = with;
    s.windows = windows;
    if uses.is_some() {
        s.uses = uses;
    }
    s.open(output, apps, history, used);
}

/// `text` pasted into the field, where it is still open, as though it were
/// typed: the list follows it. Returns whether it was.
pub fn paste(text: &str) -> bool {
    let mut s = state();
    if s.opened.is_none() {
        return false;
    }
    s.typing.insert(text);
    s.refresh();
    true
}

pub fn close() {
    let mut s = state();
    if s.opened.take().is_some() {
        s.closed = Some(Instant::now());
    }
}

/// The monitor whose bar shows the field, opened or closing.
pub fn output() -> Option<OutputId> {
    state().output
}

/// The command line: the field holds a `:`, and the list the commands used
/// before, then the rest, which typing narrows. `false` where the settings
/// leave the command line off.
pub fn start_command() -> bool {
    let mut s = state();
    if !s.command_on {
        return false;
    }
    s.typing = Typing::new(vec![':']);
    s.refresh();
    true
}

/// A key while the field is open, or `None` for one it leaves to the
/// shell, Escape.
pub fn key(key: Key) -> Option<Typed> {
    let mut s = state();
    match key {
        Key::Enter | Key::ShiftEnter => {
            let chosen = s.selected;
            if s.lacks_word(chosen) {
                return Some(s.take_row(chosen));
            }
            let choice = s.choose(s.selected, Some(key == Key::ShiftEnter));
            Some(choice.map_or(Typed::Nothing, |c| perform(&mut s, c)))
        }
        key => s.edit(key),
    }
}

/// A click on row `row` of the list.
pub(super) fn press(row: usize) -> Pressed {
    let mut s = state();
    if s.lacks_word(row) {
        s.take_row(row);
        return Pressed::Redraw;
    }
    // A command from before runs as it ran last.
    match s.choose(row, None).map(|c| perform(&mut s, c)) {
        Some(Typed::Shell(act)) => Pressed::Shell(act),
        Some(Typed::Launched) => Pressed::Close,
        Some(Typed::Moved) => Pressed::Redraw,
        _ => Pressed::Nothing,
    }
}

/// Runs what `choice` asks, and keeps the command where it is one.
pub(super) fn perform(s: &mut State, choice: Choice) -> Typed {
    match choice {
        Choice::App(i) => {
            run::launch(&s.apps[i], &s.terminal);
            let id = s.apps[i].id.clone();
            let uses = s.uses.get_or_insert_with(Used::default);
            uses.start(&id, history::now());
            uses.write();
            Typed::Launched
        }
        Choice::Window(client) => Typed::Shell(Act::Show(client)),
        Choice::Copy(text) => {
            clipboard::copy(text);
            if s.sums.close {
                return Typed::Launched;
            }
            s.copied = true;
            Typed::Moved
        }
        Choice::Run { command, terminal } => {
            run::run(&command, terminal, &s.terminal);
            let now = history::now();
            history::remember(&mut s.history, s.kept[0], &command, terminal, now);
            history::write(history::RUN, &s.history);
            Typed::Launched
        }
        Choice::Shell(h) => {
            debug!(command = %h.text, "shell command");
            history::remember(&mut s.used, s.kept[1], &h.text, false, history::now());
            history::write(history::USED, &s.used);
            Typed::Shell(h.act)
        }
    }
}

impl State {
    pub(super) fn new() -> Self {
        Self {
            output: None,
            opened: None,
            closed: None,
            typing: Typing::empty(),
            selected: 0,
            first: 0,
            apps: Arc::from([]),
            windows: Vec::new(),
            found: Vec::new(),
            copied: false,
            uses: None,
            counts: HashMap::new(),
            frequent: true,
            loose: true,
            find_windows: WindowsMode {
                enabled: true,
                list: WindowList::Under,
                first: true,
                recent: true,
                mark: WindowMark::Workspace,
                line: WindowLine::Title,
                current: false,
                another: true,
                label: String::new(),
                color: String::new(),
            },
            sums: SumsMode {
                enabled: true,
                show: SumShow::Row,
                sign: false,
                decimals: Decimals::Typed,
                close: true,
                label: String::new(),
                color: String::new(),
            },
            limits: [8; 3],
            run_on: true,
            command_on: true,
            kept: [200, 50],
            terminal: String::new(),
            vertical: false,
            suggest: true,
            accept: Accept {
                ctrl_f: true,
                right: true,
                tab: false,
            },
            history: Vec::new(),
            lines: Vec::new(),
            used: Vec::new(),
            hints: Vec::new(),
            with: With::default(),
        }
    }

    /// What it finds and runs follows `settings` from now, those of the
    /// monitor whose screen was made last, which are every monitor's as long
    /// as the settings ask nothing of the monitor.
    pub(super) fn configure(&mut self, settings: &LauncherSettings, vertical: bool) {
        self.limits = [
            settings.apps.results as usize,
            settings.run.results as usize,
            settings.command.results as usize,
        ];
        self.run_on = settings.run.enabled;
        self.command_on = settings.command.enabled;
        self.kept = [
            settings.run.history as usize,
            settings.command.history as usize,
        ];
        self.terminal = settings.run.terminal.trim().to_owned();
        self.vertical = vertical;
        self.suggest = settings.suggest;
        self.accept = settings.accept;
        self.frequent = settings.apps.frequent;
        self.loose = settings.apps.loose;
        self.find_windows = settings.windows.clone();
        self.sums = settings.sums.clone();
    }

    pub(super) fn open(
        &mut self,
        output: OutputId,
        apps: Arc<[App]>,
        history: Vec<Past>,
        used: Vec<Past>,
    ) {
        self.apps = apps;
        self.history = history;
        self.used = used;
        self.counts = match (&self.uses, self.frequent) {
            (Some(uses), true) => uses.counts(history::now()),
            _ => HashMap::new(),
        };
        self.output = Some(output);
        self.opened = Some(Instant::now());
        self.closed = None;
        self.typing = Typing::empty();
        self.refresh();
    }

    /// Whether the field shows on the monitor being drawn or measured.
    pub(super) fn here(&self) -> bool {
        self.output.is_some() && ON_MONITOR.with(Cell::get) == self.output
    }

    /// The mode what is typed is in: its sign's first, where that mode is
    /// on, a sum's where it is one, or apps.
    pub(super) fn mode(&self) -> Mode {
        let apart = self.find_windows.enabled && self.find_windows.list == WindowList::Sign;
        match self.typing.text.first() {
            Some('!') if self.run_on => Mode::Run,
            Some(':') if self.command_on => Mode::Command,
            Some('@') if apart => Mode::Windows,
            Some('=') if self.sums.enabled => Mode::Sum,
            _ if matches!(self.found.first(), Some(Found::Sum(_))) => Mode::Sum,
            _ => Mode::Apps,
        }
    }

    pub(super) fn typed(&self) -> String {
        self.typing.text()
    }

    /// The list again, for what is typed now, every row that matches, its
    /// first row chosen and shown first. Tab and the arrows go on past the
    /// rows the list shows at once, so it holds every one.
    pub(super) fn refresh(&mut self) {
        let query = self.typed();
        self.copied = false;
        // Before the mode, which it decides.
        self.found = self.work_out(&query).map(Found::Sum).into_iter().collect();
        self.lines.clear();
        self.hints.clear();
        match self.mode() {
            Mode::Apps => self.found = self.find(&query),
            Mode::Windows => {
                let q = query[1..].trim().to_lowercase();
                let found = self.match_windows(&q);
                self.found = self.lay_out(&found, &[]);
            }
            Mode::Sum => {}
            Mode::Run => self.lines = run::lines(&self.history, query[1..].trim(), usize::MAX),
            Mode::Command => {
                let typed = &query[1..];
                let all = usize::MAX;
                self.hints = command::offer(typed, all, &self.used, self.vertical, &self.with);
            }
        }
        self.first = 0;
        // Under its app, the window comes second.
        let start = match self.under(1) && self.find_windows.first {
            true => Some(1),
            false => (0..self.listed()).find(|&i| self.can_choose(i)),
        };
        self.choose_row(start.unwrap_or(0));
    }

    /// The result of `typed`, where it is a sum and the settings have it
    /// worked out.
    fn work_out(&self, typed: &str) -> Option<String> {
        let text = match typed.strip_prefix('=') {
            Some(text) => text,
            None if self.sums.sign => return None,
            None => typed,
        };
        let v = sum::of(text).filter(|_| self.sums.enabled)?;
        let comma = match self.sums.decimals {
            Decimals::Typed => text.contains(',') || !text.contains('.'),
            Decimals::Comma => true,
            Decimals::Point => false,
        };
        Some(sum::text(v, comma))
    }

    /// The apps and the windows that match `query`; for an empty one, the
    /// windows used last, where the settings ask.
    fn find(&self, query: &str) -> Vec<Found> {
        let q = query.trim().to_lowercase();
        let on = match q.is_empty() {
            true => self.find_windows.recent,
            false => self.find_windows.list != WindowList::Sign,
        };
        let windows = if on {
            self.match_windows(&q)
        } else {
            Vec::new()
        };
        let apps: Vec<(u32, usize)> = (apps::matching(&self.apps, &q, &self.counts, self.loose))
            .into_iter()
            .filter_map(|i| Some((self.apps[i].rank(&q, self.loose)?, i)))
            .collect();
        self.lay_out(&windows, &apps)
    }

    /// The windows that match `q`, as [`windows::matching`] has them.
    fn match_windows(&self, q: &str) -> Vec<(u32, usize)> {
        if !self.find_windows.enabled {
            return Vec::new();
        }
        windows::matching(&self.windows, q, self.loose, self.find_windows.current)
    }

    fn lay_out(&self, windows: &[(u32, usize)], apps: &[(u32, usize)]) -> Vec<Found> {
        let set = &self.find_windows;
        windows::rows(set.list, set.first, &self.windows, windows, apps)
    }

    /// How many rows the list has in the mode it is in, headings too.
    fn listed(&self) -> usize {
        match self.mode() {
            Mode::Apps | Mode::Sum | Mode::Windows => self.found.len(),
            Mode::Run => self.lines.len(),
            Mode::Command => self.hints.len(),
        }
    }

    /// Whether row `i` is one to choose, as a heading isn't.
    pub(super) fn can_choose(&self, i: usize) -> bool {
        !matches!(self.found.get(i), Some(Found::Heading(_)))
    }

    /// How many rows match, in the mode it is in.
    pub(super) fn rows(&self) -> usize {
        (0..self.listed()).filter(|&i| self.can_choose(i)).count()
    }

    /// The most rows the list shows at once, in the mode it is in, windows
    /// under their app left out.
    fn limit(&self) -> usize {
        let limit = match self.mode() {
            Mode::Apps | Mode::Sum | Mode::Windows => self.limits[0],
            Mode::Run => self.limits[1],
            Mode::Command => self.limits[2],
        };
        limit.max(1)
    }

    /// The rows the list shows, by their places among every row that
    /// matches: as many as the mode shows at once, from the first shown,
    /// and the headings between them. The windows under an app come with it
    /// beyond that number, or a low one would show a single app and no more
    /// than its first windows; yet no more than [`MOST_ROWS`] in all.
    pub(super) fn shown(&self) -> Range<usize> {
        let listed = self.listed();
        let first = self.first.min(listed);
        let (mut end, mut counted, mut rows) = (first, 0, 0);
        for i in (first..listed).filter(|&i| self.can_choose(i)) {
            counted += usize::from(!self.under(i));
            rows += 1;
            if counted > self.limit() || rows > MOST_ROWS {
                break;
            }
            end = i + 1;
        }
        first..end
    }

    /// Whether row `i` is a window under its app.
    fn under(&self, i: usize) -> bool {
        matches!(self.found.get(i), Some(Found::Window { under: true, .. }))
    }

    /// Whether a line sets row `i` apart from the one over it: an app after
    /// another app's windows, where both are in sight.
    pub(super) fn separated(&self, i: usize) -> bool {
        i > self.shown().start && self.under(i - 1) && !self.under(i)
    }

    /// Row `i` becomes the one chosen, and the list moves along by the
    /// least that shows it, so that the row going past stays at its top or
    /// bottom edge rather than the list jumping round it.
    fn choose_row(&mut self, i: usize) {
        self.selected = i;
        if i < self.first {
            // With the heading over it, which can't be stepped to.
            let headed = i > 0 && !self.can_choose(i - 1);
            self.first = i - usize::from(headed);
        }
        while self.first < i && !self.shown().contains(&i) {
            self.first += 1;
        }
    }

    /// The next row to choose after the one chosen, or before it where not
    /// `forward`.
    fn step(&self, forward: bool) -> Option<usize> {
        match forward {
            true => (self.selected + 1..self.listed()).find(|&i| self.can_choose(i)),
            false => (0..self.selected).rev().find(|&i| self.can_choose(i)),
        }
    }

    /// Where the row chosen is among every row that matches, as `3/7`,
    /// while there are more of them than the list shows at once: none
    /// otherwise, where every row is in sight.
    pub(super) fn count(&self) -> Option<String> {
        let rows = self.rows();
        let seen = self.shown().filter(|&i| self.can_choose(i)).count();
        (rows > seen).then(|| {
            let at = (0..=self.selected).filter(|&i| self.can_choose(i)).count();
            format!("{at}/{rows}")
        })
    }

    /// What row `i` completes what is typed to, its mode's mark first.
    pub(super) fn completion(&self, i: usize) -> Option<String> {
        match self.mode() {
            mode @ (Mode::Apps | Mode::Sum | Mode::Windows) => {
                let text = match self.found.get(i)? {
                    Found::App(a) => &self.apps[*a].name,
                    Found::Window { at, under } => {
                        self.windows[*at].lines(self.window_line(*under)).0
                    }
                    Found::Sum(result) => result,
                    Found::Heading(_) => return None,
                };
                let sign = match (mode, self.typing.text.first()) {
                    (Mode::Windows, _) => "@",
                    (Mode::Sum, Some('=')) => "=",
                    _ => "",
                };
                Some(format!("{sign}{text}"))
            }
            Mode::Run => (self.lines.get(i))
                .and_then(|l| self.line_command(l))
                .map(|(c, _)| format!("!{c}")),
            // With the space that moves the list on to the next word.
            Mode::Command => (self.hints.get(i)).map(|h| {
                let space = if h.more { " " } else { "" };
                format!(":{}{space}", h.text)
            }),
        }
    }

    /// What a window's row says first: its title under its app, whose row
    /// says the rest.
    pub(super) fn window_line(&self, under: bool) -> WindowLine {
        match under {
            true => WindowLine::Title,
            false => self.find_windows.line,
        }
    }

    /// Whether row `i` is a command that still lacks a word, which Enter
    /// and a click complete rather than run.
    pub(super) fn lacks_word(&self, i: usize) -> bool {
        self.mode() == Mode::Command && self.hints.get(i).is_some_and(|h| h.more)
    }

    /// What is typed becomes row `i`, and the list follows it.
    fn take_row(&mut self, i: usize) -> Typed {
        let Some(c) = self.completion(i) else {
            return Typed::Nothing;
        };
        self.typing = Typing::new(c.chars().collect());
        self.refresh();
        Typed::Text
    }

    /// The rest of the row chosen after what is typed, which shows faint
    /// after it and which [`State::accept`] takes: none where the settings
    /// turn it off, with nothing typed, where the placeholder shows, with the
    /// caret before the end, or where the row doesn't go on from what is
    /// typed, as one found by its words doesn't.
    pub(super) fn suggestion(&self) -> Option<String> {
        let n = self.typing.text.len();
        if !self.suggest || n == 0 || self.typing.caret != n {
            return None;
        }
        let c = self.completion(self.selected)?;
        let typed = self.typed();
        let goes_on = c.chars().count() > n
            && (c.chars().zip(typed.chars())).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
        goes_on.then(|| c.chars().skip(n).collect())
    }

    /// The command of row `line`, and whether it last ran in a terminal.
    pub(super) fn line_command(&self, line: &Line) -> Option<(String, bool)> {
        match line {
            Line::Typed(c) => Some((c.clone(), false)),
            Line::Past(i) => (self.history.get(*i)).map(|p| (p.command.clone(), p.terminal)),
        }
    }

    /// What row `row` does with Enter, with Shift or not as `shift` says, or
    /// for `None`, with a click. Shift runs a command in a terminal, which a
    /// click does as it ran last, and starts a window's app. Nothing for a
    /// command crossed out, so that Enter and a click on it leave the line
    /// open, and the commands used as they were.
    pub(super) fn choose(&self, row: usize, shift: Option<bool>) -> Option<Choice> {
        match self.mode() {
            Mode::Apps | Mode::Sum | Mode::Windows => match self.found.get(row)? {
                Found::App(i) => Some(Choice::App(*i)),
                Found::Window { at, .. } => {
                    let w = &self.windows[*at];
                    let another = shift == Some(true) && self.find_windows.another;
                    let app = w.app.filter(|_| another);
                    Some(app.map_or_else(|| Choice::Window(w.client.clone()), Choice::App))
                }
                Found::Sum(result) => Some(Choice::Copy(result.clone())),
                Found::Heading(_) => None,
            },
            Mode::Run => {
                let (command, last) = self.line_command(self.lines.get(row)?)?;
                let terminal = shift.unwrap_or(last);
                Some(Choice::Run { command, terminal })
            }
            Mode::Command => (self.hints.get(row))
                .filter(|h| h.barred.is_none())
                .cloned()
                .map(Choice::Shell),
        }
    }

    /// A key that edits what is typed or moves through the list. `None`
    /// for Escape, which the shell closes the card for.
    pub(super) fn edit(&mut self, key: Key) -> Option<Typed> {
        let copied = std::mem::take(&mut self.copied);
        let typed = match self.typing.key(key) {
            Keyed::Text => Typed::Text,
            Keyed::Moved => Typed::Moved,
            Keyed::Paste => {
                clipboard::paste(To::Launcher);
                Typed::Nothing
            }
            Keyed::Other => match key {
                Key::Escape => return None,
                // At the end of what is typed, where the caret has nowhere
                // to go.
                Key::Right if self.accept.right => self.accept(),
                Key::Ctrl('f') if self.accept.ctrl_f => self.take(),
                Key::Down | Key::Up => match self.step(key == Key::Down) {
                    Some(i) => {
                        self.choose_row(i);
                        Typed::Moved
                    }
                    None => Typed::Nothing,
                },
                // With nothing to take, Tab chooses as it would.
                Key::Tab if self.accept.tab && self.suggestion().is_some() => self.accept(),
                Key::Tab | Key::ShiftTab => self.complete(key == Key::Tab),
                _ => Typed::Nothing,
            },
        };
        match typed {
            Typed::Text => self.refresh(),
            // What said it was copied goes.
            Typed::Nothing if copied => return Some(Typed::Moved),
            _ => {}
        }
        Some(typed)
    }

    /// What is typed goes on to the end of the row chosen, as its
    /// suggestion shows, and the list follows it.
    fn accept(&mut self) -> Typed {
        let taken = self.suggestion().and(self.completion(self.selected));
        let Some(c) = taken else {
            return Typed::Nothing;
        };
        self.typing = Typing::new(c.chars().collect());
        Typed::Text
    }

    /// The suggestion where one shows, or else the row chosen, whole: a
    /// row found by its words shows no suggestion, and Ctrl+F doing nothing
    /// on it, after Tab chose it, read as broken.
    fn take(&mut self) -> Typed {
        if self.suggestion().is_some() {
            return self.accept();
        }
        match self.completion(self.selected) {
            Some(c) if c != self.typed() => {
                self.typing = Typing::new(c.chars().collect());
                Typed::Text
            }
            _ => Typed::Nothing,
        }
    }

    /// The next row becomes the one chosen, or with Shift the one before,
    /// round from the last to the first, past the rows the list shows at
    /// once. What is typed stays as it is, so that every Tab goes on to
    /// another row, and typing on narrows what was typed rather than the
    /// row: the suggestion follows the row, for Ctrl+F to take, and Enter
    /// runs it.
    fn complete(&mut self, forward: bool) -> Typed {
        let round = || {
            let mut rows = (0..self.listed()).filter(|&i| self.can_choose(i));
            if forward {
                rows.next()
            } else {
                rows.next_back()
            }
        };
        let Some(i) = self.step(forward).or_else(round) else {
            return Typed::Nothing;
        };
        self.choose_row(i);
        Typed::Moved
    }

    /// How far the field is open along the bar, from 0 to 1.
    pub(super) fn openness(&self) -> f32 {
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        match (self.opened, self.closed) {
            (Some(t), _) => ease(t.elapsed().as_secs_f32() / GROW.as_secs_f32()),
            (None, Some(t)) => 1.0 - ease(t.elapsed().as_secs_f32() / SHRINK.as_secs_f32()),
            _ => 0.0,
        }
    }

    /// Whether the field is opening or closing, a frame past either, so
    /// that it is drawn at its end too.
    pub(super) fn unrolling(&self) -> bool {
        let slack = Duration::from_millis(40);
        match (self.opened, self.closed) {
            (Some(t), _) => t.elapsed() < GROW + slack,
            (None, Some(t)) => t.elapsed() < SHRINK + slack,
            _ => false,
        }
    }
}
