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

use super::Mode;
use super::apps::{self, App};
use super::command::{self, Act, Hint, With};
use super::history::{self, Past};
use super::run::{self, Line};
use super::used::Used;
use crate::config::{Accept, LauncherSettings};
use crate::sync::lock;
use crate::widgets::Pressed;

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
    /// A command for the shell, from its command line.
    Shell(Act),
    Nothing,
}

/// What a row chosen does, which [`perform`] carries out, apart from the
/// state's logic, so that the logic is tested without running anything.
#[derive(Debug, PartialEq)]
pub(super) enum Choice {
    App(usize),
    Run { command: String, terminal: bool },
    Shell(Hint),
}

pub(super) struct State {
    /// The monitor whose bar shows the field.
    pub output: Option<OutputId>,
    pub opened: Option<Instant>,
    pub closed: Option<Instant>,
    pub query: Vec<char>,
    pub caret: usize,
    /// The row chosen, by its place among every row that matches.
    pub selected: usize,
    /// The first row the list shows, by its place among every row that
    /// matches.
    pub first: usize,
    pub apps: Arc<[App]>,
    /// The apps that match, best first, by their place in `apps`.
    pub matches: Vec<usize>,
    /// Each app's use, read as the field first opens, and how much each
    /// counts as it last opened, by its id: none where the settings leave
    /// the most used to come first as any other.
    pub uses: Option<Used>,
    pub counts: HashMap<String, f32>,
    pub frequent: bool,
    /// Whether an app matches by its name's letters in order.
    pub loose: bool,
    /// The most rows each mode shows at once, apps, run and command, of
    /// every row that matches, which the list holds.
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
    let first = state().uses.is_none();
    let uses = first.then(Used::read);
    let mut s = state();
    s.with = with;
    if uses.is_some() {
        s.uses = uses;
    }
    s.open(output, apps, history, used);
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
    s.query = vec![':'];
    s.caret = 1;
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
            query: Vec::new(),
            caret: 0,
            selected: 0,
            first: 0,
            apps: Arc::from([]),
            matches: Vec::new(),
            uses: None,
            counts: HashMap::new(),
            frequent: true,
            loose: true,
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
        self.query.clear();
        self.caret = 0;
        self.refresh();
    }

    /// Whether the field shows on the monitor being drawn or measured.
    pub(super) fn here(&self) -> bool {
        self.output.is_some() && ON_MONITOR.with(Cell::get) == self.output
    }

    /// The mode what is typed is in: a `!` or a `:` first, where that mode is
    /// on, or apps.
    pub(super) fn mode(&self) -> Mode {
        match self.query.first() {
            Some('!') if self.run_on => Mode::Run,
            Some(':') if self.command_on => Mode::Command,
            _ => Mode::Apps,
        }
    }

    pub(super) fn typed(&self) -> String {
        self.query.iter().collect()
    }

    /// The list again, for what is typed now, every row that matches, its
    /// first row chosen and shown first. Tab and the arrows go on past the
    /// rows the list shows at once, so it holds every one.
    pub(super) fn refresh(&mut self) {
        let query = self.typed();
        self.matches.clear();
        self.lines.clear();
        self.hints.clear();
        match self.mode() {
            Mode::Apps => {
                self.matches = apps::matching(&self.apps, &query, &self.counts, self.loose);
            }
            Mode::Run => self.lines = run::lines(&self.history, query[1..].trim(), usize::MAX),
            Mode::Command => {
                let typed = &query[1..];
                let all = usize::MAX;
                self.hints = command::offer(typed, all, &self.used, self.vertical, &self.with);
            }
        }
        self.selected = 0;
        self.first = 0;
    }

    /// How many rows match, in the mode it is in.
    pub(super) fn rows(&self) -> usize {
        match self.mode() {
            Mode::Apps => self.matches.len(),
            Mode::Run => self.lines.len(),
            Mode::Command => self.hints.len(),
        }
    }

    /// The most rows the list shows at once, in the mode it is in.
    fn limit(&self) -> usize {
        self.limits[self.mode() as usize].max(1)
    }

    /// The rows the list shows, by their places among every row that
    /// matches: as many as the mode shows at once, from the first shown.
    pub(super) fn shown(&self) -> Range<usize> {
        let end = (self.first + self.limit()).min(self.rows());
        self.first.min(end)..end
    }

    /// Row `i` becomes the one chosen, and the list moves along by the
    /// least that shows it, so that the row going past stays at its top or
    /// bottom edge rather than the list jumping round it.
    fn choose_row(&mut self, i: usize) {
        self.selected = i;
        let limit = self.limit();
        if i < self.first {
            self.first = i;
        } else if i >= self.first + limit {
            self.first = i + 1 - limit;
        }
    }

    /// Where the row chosen is among every row that matches, as `3/7`,
    /// while there are more of them than the list shows at once: none
    /// otherwise, where every row is in sight.
    pub(super) fn count(&self) -> Option<String> {
        let rows = self.rows();
        (rows > self.limit()).then(|| format!("{}/{rows}", self.selected + 1))
    }

    /// What row `i` completes what is typed to, its mode's mark first.
    pub(super) fn completion(&self, i: usize) -> Option<String> {
        match self.mode() {
            Mode::Apps => self.matches.get(i).map(|&a| self.apps[a].name.clone()),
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
        self.query = c.chars().collect();
        self.caret = self.query.len();
        self.refresh();
        Typed::Text
    }

    /// The rest of the row chosen after what is typed, which shows faint
    /// after it and which [`State::accept`] takes: none where the settings
    /// turn it off, with the caret before the end, or where the row doesn't
    /// go on from what is typed, as one found by its words doesn't.
    pub(super) fn suggestion(&self) -> Option<String> {
        let n = self.query.len();
        if !self.suggest || self.caret != n {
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

    /// What row `row` does: in a terminal or not as `in_terminal` says, or
    /// for `None`, as it ran last. Nothing for a command crossed out, so
    /// that Enter and a click on it leave the line open, and the commands
    /// used as they were.
    pub(super) fn choose(&self, row: usize, in_terminal: Option<bool>) -> Option<Choice> {
        match self.mode() {
            Mode::Apps => self.matches.get(row).map(|&i| Choice::App(i)),
            Mode::Run => {
                let (command, last) = self.line_command(self.lines.get(row)?)?;
                let terminal = in_terminal.unwrap_or(last);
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
        let n = self.query.len();
        let typed = match key {
            Key::Escape => return None,
            Key::Char(c) => {
                self.query.insert(self.caret, c);
                self.caret += 1;
                Typed::Text
            }
            Key::Backspace if self.caret > 0 => {
                self.caret -= 1;
                self.query.remove(self.caret);
                Typed::Text
            }
            Key::Delete if self.caret < n => {
                self.query.remove(self.caret);
                Typed::Text
            }
            Key::Left if self.caret > 0 => {
                self.caret -= 1;
                Typed::Moved
            }
            Key::Right if self.caret < n => {
                self.caret += 1;
                Typed::Moved
            }
            Key::Right if self.accept.right => self.accept(),
            Key::Ctrl('f') if self.accept.ctrl_f => self.take(),
            Key::Home => {
                self.caret = 0;
                Typed::Moved
            }
            Key::End => {
                self.caret = n;
                Typed::Moved
            }
            Key::Down if self.selected + 1 < self.rows() => {
                self.choose_row(self.selected + 1);
                Typed::Moved
            }
            Key::Up if self.selected > 0 => {
                self.choose_row(self.selected - 1);
                Typed::Moved
            }
            // With nothing to take, Tab chooses as it would.
            Key::Tab if self.accept.tab && self.suggestion().is_some() => self.accept(),
            Key::Tab | Key::ShiftTab => self.complete(key == Key::Tab),
            _ => Typed::Nothing,
        };
        if typed == Typed::Text {
            self.refresh();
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
        self.query = c.chars().collect();
        self.caret = self.query.len();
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
                self.query = c.chars().collect();
                self.caret = self.query.len();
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
        let rows = self.rows();
        if rows == 0 {
            return Typed::Nothing;
        }
        let i = if forward {
            (self.selected + 1) % rows
        } else {
            (self.selected + rows - 1) % rows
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
