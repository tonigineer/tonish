//! What is typed and what matches it. It lives here rather than in the
//! widget, which the bar makes anew at every change of the settings, and
//! the bar's surface and the card's both draw the field.

use std::cell::Cell;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use engine::{Key, OutputId};
use tracing::debug;

use super::apps::{self, App};
use super::command::{self, Act, Hint};
use super::history::{self, Past};
use super::run::{self, Line};
use super::{Mode, Placement};
use crate::config::LauncherSettings;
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
    /// The caret or the row chosen moved, or Tab completed what is typed.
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
    pub selected: usize,
    pub apps: Arc<[App]>,
    /// The apps that match, best first, by their place in `apps`.
    pub matches: Vec<usize>,
    /// The most rows each mode shows, apps, run and command.
    pub limits: [usize; 3],
    pub run_on: bool,
    pub command_on: bool,
    /// How many commands are kept, run's and the command line's.
    pub kept: [usize; 2],
    /// What runs what wants a terminal; blank for $TERMINAL.
    pub terminal: String,
    pub placement: Placement,
    /// Whether the bar it is on runs down a side, whose position the
    /// command line sets.
    pub vertical: bool,
    /// The commands run after `!`, oldest first, and the list's rows while
    /// what is typed starts with one.
    pub history: Vec<Past>,
    pub lines: Vec<Line>,
    /// The command line's commands used, oldest first, and those it offers
    /// for what is typed.
    pub used: Vec<Past>,
    pub hints: Vec<Hint>,
    /// The profiles but the active one, as the field opened, which the
    /// command line switches to.
    pub profiles: Vec<String>,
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

/// Where the card opens, as the settings and the bar have it.
pub fn placement() -> Placement {
    state().placement
}

/// Opens the field on the bar of monitor `output`, empty, with the apps and
/// the commands kept read again where they changed, and `profiles`, but the
/// active one, to switch to.
pub fn open(output: OutputId, profiles: Vec<String>) {
    let apps = apps::all();
    let history = history::read(history::RUN);
    let used = history::read(history::USED);
    let mut s = state();
    s.profiles = profiles;
    s.open(output, apps, history, used);
}

pub fn close() {
    let mut s = state();
    if s.opened.take().is_some() {
        s.closed = Some(Instant::now());
    }
}

/// Whether the card folds into the bar for now: with nothing to show, and
/// the field on the bar, not in the card.
pub fn tucks() -> bool {
    let s = state();
    s.placement == Placement::Bar && s.rows() == 0
}

/// The monitor whose bar shows the field, opened or closing.
pub fn output() -> Option<OutputId> {
    state().output
}

/// Whether the field is opening or closing along the bar, a frame past
/// either, so that it is drawn at its end too.
pub fn moving() -> bool {
    let s = state();
    if s.placement != Placement::Bar {
        return false;
    }
    let slack = Duration::from_millis(40);
    match (s.opened, s.closed) {
        (Some(t), _) => t.elapsed() < GROW + slack,
        (None, Some(t)) => t.elapsed() < SHRINK + slack,
        _ => false,
    }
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
            let choice = s.choose(s.selected, Some(key == Key::ShiftEnter));
            Some(choice.map_or(Typed::Nothing, |c| perform(&mut s, c)))
        }
        key => s.edit(key),
    }
}

/// A click on row `row` of the list.
pub(super) fn press(row: usize) -> Pressed {
    let mut s = state();
    // A command from before runs as it ran last.
    match s.choose(row, None).map(|c| perform(&mut s, c)) {
        Some(Typed::Shell(act)) => Pressed::Shell(act),
        Some(Typed::Launched) => Pressed::Close,
        _ => Pressed::Nothing,
    }
}

/// Runs what `choice` asks, and keeps the command where it is one.
fn perform(s: &mut State, choice: Choice) -> Typed {
    match choice {
        Choice::App(i) => {
            run::launch(&s.apps[i], &s.terminal);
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
            apps: Arc::from([]),
            matches: Vec::new(),
            limits: [8; 3],
            run_on: true,
            command_on: true,
            kept: [200, 50],
            terminal: String::new(),
            placement: Placement::Bar,
            vertical: false,
            history: Vec::new(),
            lines: Vec::new(),
            used: Vec::new(),
            hints: Vec::new(),
            profiles: Vec::new(),
        }
    }

    /// What it finds and runs follows `settings` from now, the last bar's
    /// made, which every monitor's are as long as the settings ask nothing
    /// of the monitor.
    pub(super) fn configure(
        &mut self,
        settings: &LauncherSettings,
        placement: Placement,
        vertical: bool,
    ) {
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
        self.placement = placement;
        self.vertical = vertical;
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

    /// The list again, for what is typed now, its first row chosen.
    pub(super) fn refresh(&mut self) {
        let query = self.typed();
        self.matches.clear();
        self.lines.clear();
        self.hints.clear();
        match self.mode() {
            Mode::Apps => {
                let mut m = apps::matching(&self.apps, &query);
                m.truncate(self.limits[0]);
                self.matches = m;
            }
            Mode::Run => self.lines = run::lines(&self.history, query[1..].trim(), self.limits[1]),
            Mode::Command => {
                let schemes = crate::theme::schemes::all();
                let names: Vec<&str> = schemes.iter().map(|s| s.name.as_str()).collect();
                let all = command::commands(self.vertical, &names, &self.profiles);
                self.hints = command::hints(&query[1..], self.limits[2], &self.used, &all);
            }
        }
        self.selected = 0;
    }

    /// The rows the list shows, in the mode it is in.
    pub(super) fn rows(&self) -> usize {
        match self.mode() {
            Mode::Apps => self.matches.len(),
            Mode::Run => self.lines.len(),
            Mode::Command => self.hints.len(),
        }
    }

    /// What row `i` completes what is typed to, its mode's mark first.
    pub(super) fn completion(&self, i: usize) -> Option<String> {
        match self.mode() {
            Mode::Apps => self.matches.get(i).map(|&a| self.apps[a].name.clone()),
            Mode::Run => (self.lines.get(i))
                .and_then(|l| self.line_command(l))
                .map(|(c, _)| format!("!{c}")),
            Mode::Command => self.hints.get(i).map(|h| format!(":{}", h.text)),
        }
    }

    /// The command of row `line`, and whether it last ran in a terminal.
    pub(super) fn line_command(&self, line: &Line) -> Option<(String, bool)> {
        match line {
            Line::Typed(c) => Some((c.clone(), false)),
            Line::Past(i) => (self.history.get(*i)).map(|p| (p.command.clone(), p.terminal)),
        }
    }

    /// What row `row` does: in a terminal or not as `in_terminal` says, or
    /// for `None`, as it ran last.
    pub(super) fn choose(&self, row: usize, in_terminal: Option<bool>) -> Option<Choice> {
        match self.mode() {
            Mode::Apps => self.matches.get(row).map(|&i| Choice::App(i)),
            Mode::Run => {
                let (command, last) = self.line_command(self.lines.get(row)?)?;
                let terminal = in_terminal.unwrap_or(last);
                Some(Choice::Run { command, terminal })
            }
            Mode::Command => self.hints.get(row).cloned().map(Choice::Shell),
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
            Key::Home => {
                self.caret = 0;
                Typed::Moved
            }
            Key::End => {
                self.caret = n;
                Typed::Moved
            }
            Key::Down if self.selected + 1 < self.rows() => {
                self.selected += 1;
                Typed::Moved
            }
            Key::Up if self.selected > 0 => {
                self.selected -= 1;
                Typed::Moved
            }
            Key::Tab | Key::ShiftTab => self.complete(key == Key::Tab),
            _ => Typed::Nothing,
        };
        if typed == Typed::Text {
            self.refresh();
        }
        Some(typed)
    }

    /// What is typed becomes the row chosen; again, the next row, as a
    /// shell completes, or with Shift the one before. The list stays as it
    /// was, to go on through it.
    fn complete(&mut self, forward: bool) -> Typed {
        let rows = self.rows();
        if rows == 0 {
            return Typed::Nothing;
        }
        if self.completion(self.selected) == Some(self.typed()) {
            self.selected = if forward {
                (self.selected + 1) % rows
            } else {
                (self.selected + rows - 1) % rows
            };
        }
        if let Some(c) = self.completion(self.selected) {
            self.query = c.chars().collect();
            self.caret = self.query.len();
        }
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
}
