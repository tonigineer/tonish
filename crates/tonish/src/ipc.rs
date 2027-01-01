//! A line of text each way, so that scripts can talk to tonish with `socat`
//! or `nc -U` as well as with `tonish msg`.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

// clap turns the doc comments on the variants into `tonish msg --help`, so
// they are written for the people running tonish.

/// One enum for both ends, so that the words `tonish msg` sends and the
/// words the shell understands cannot drift apart: the shell parses a line
/// with clap too.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum Message {
    /// Close all panels and end tonish
    Quit,
    /// Draw every panel again
    Redraw,
    /// Show or hide the figures in the top left corner: frames a second, CPU, memory and the GPU
    Hud,
    /// The bar on the focused monitor: print whether it is shown, hidden or revealed, or reveal it, hide it or toggle between the two
    Bar {
        #[arg(value_enum, default_value_t)]
        action: BarAction,
    },
    /// The clock on the bar: print the time it shows, or open, close or toggle its panel
    Clock {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The traffic on the bar: print the rates it shows, or open, close or toggle its panel
    Net {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The system on the bar: print the CPU's and the memory's use, or open, close or toggle its panel
    System {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The GPU on the bar: print its use and its memory's, or open, close or toggle its panel
    Gpu {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The disks on the bar: print the fullest filesystem's share and the busiest drive's activity, or open, close or toggle its panel
    Disks {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The operating system's logo on the bar: print the system's name, or open, close or toggle its panel
    Os {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The sound on the bar: print the output's and the input's volume, or open, close or toggle its panel
    Sound {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The launcher: print what is typed in it, or open, close or toggle it, ready to type into
    Launcher {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// Open the launcher as the shell's command line, as : does in vim, with commands such as theme light
    Vim,
    /// The notifications: print how many are new, open, close or toggle the bell's panel, clear them, set Do not disturb, or send a test
    Notifications {
        #[arg(value_enum, default_value_t)]
        action: NotificationAction,
    },
    /// How Hyprland tiles the workspace in view on the focused monitor: read it again and print the layout, which shows a change on the bar at once, as Hyprland tells none
    Layout,
    /// The power menu: print the entries the machine can do, open, close or toggle the menu, or run an entry at once, without the menu or its countdown
    Power {
        #[arg(value_enum, default_value_t)]
        action: PowerAction,
    },
    /// The monitors' brightness: print every monitor's level, open, close or toggle its panel, or turn the focused monitor up or down a step
    Brightness {
        #[arg(value_enum, default_value_t)]
        action: BrightnessAction,
    },
    /// The battery on the bar: print its level and the time left or to full, or open, close or toggle its panel
    Battery {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// Bluetooth on the bar: print whether it is on and what is connected, or open, close or toggle its panel
    Bluetooth {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The updates on the bar: print how many wait, or open, close or toggle their panel
    Updates {
        #[arg(value_enum, default_value_t)]
        action: Action,
    },
    /// The power mode on the bar: print the active mode, open, close or toggle its panel, or switch to the next mode or to one by name, and print it
    Powermode {
        #[arg(value_enum, default_value_t)]
        action: PowermodeAction,
    },
    /// The NZXT cooler on the bar: print the liquid's temperature, open, close or toggle its panel, with the readings and a chip for each of its modes, or run its next mode or one by name until the power mode switches, and print it
    Nzxt {
        #[arg(value_enum, default_value_t)]
        action: NzxtAction,
    },
    /// Stay awake: print whether tonish keeps the machine awake, or turn it on, off or over
    Awake {
        #[arg(value_enum, default_value_t)]
        action: Switch,
    },
    /// The video: print the title and the time of what plays, open, close or toggle its card, play a link or a file in it, pause, resume or stop it, seek, set its volume or its speed, fill its monitor with it, or load your YouTube recommendations again
    Video {
        #[arg(value_enum, default_value_t)]
        action: VideoAction,
        /// What play plays: a page of a site yt-dlp knows, such as a YouTube video's, or a file, by its full path; how far seek goes, in seconds, back with a minus, as -10, or on, as +30; the volume, 0 to 100; or the speed, 0.25 to 3 times its own, or faster or slower
        #[arg(value_name = "WHAT", allow_negative_numbers = true)]
        what: Vec<String>,
    },
    /// What any program plays, such as a browser or Spotify: print the song, open, close or toggle the panel with its controls, pause it or play it on, or go to the next song or the one before
    Player {
        #[arg(value_enum, default_value_t)]
        action: PlayerAction,
    },
    /// Game mode: print whether it is on, turn it on, off or over, or set Hyprland's values for it again; what it does while it is on is set in the settings' Game Mode part
    Gamemode {
        #[arg(value_enum, default_value_t)]
        action: GamemodeAction,
    },
    /// The other apps' colours: write them again into every app the settings' App Colours part turns on, and take them out of the rest
    Colours {
        #[arg(value_enum)]
        action: ColoursAction,
    },
    /// The settings: print whether their window is open, or open, close or toggle it
    Settings {
        #[arg(value_enum, default_value_t)]
        action: SettingsAction,
    },
    /// Switch to the profile NAME, or print the active profile and the others
    Profile {
        /// The profile's name, which may have spaces in it
        #[arg(value_name = "NAME")]
        name: Vec<String>,
    },
}

/// What every widget on the bar answers to, as in `tonish msg clock toggle`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Action {
    /// Print what it shows on the bar
    #[default]
    Show,
    /// Open its panel, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close its panel
    Close,
    /// Open its panel, or close it if it is open
    Toggle,
}

/// What the bar answers to, as in `tonish msg bar toggle`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum BarAction {
    /// Print whether the bar is shown, hidden or revealed on the focused monitor
    #[default]
    Show,
    /// Bring the bar out: over a maximised window, until hide or toggle or the window is no longer maximised; elsewhere with its room back
    Reveal,
    /// Hide the bar into its edge, keeping no room, until reveal or toggle, or until a window is maximised or no longer
    Hide,
    /// Do whichever of reveal and hide the bar isn't, and print which
    Toggle,
}

/// What the notifications answer to, as in `tonish msg notifications dnd`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum NotificationAction {
    /// Print how many are new, or that Do not disturb holds
    #[default]
    Show,
    /// Open the bell's panel, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close the bell's panel
    Close,
    /// Open the bell's panel, or close it if it is open
    Toggle,
    /// Dismiss every notification
    Clear,
    /// Turn Do not disturb on until it is turned off, or off if it is on
    Dnd,
    /// Turn Do not disturb on, until it is turned off
    DndOn,
    /// Turn Do not disturb off
    DndOff,
    /// Send a notification of tonish's own, which comes out as an app's would with the settings as they are, Do not disturb included
    Test,
}

/// What the power menu answers to, as in `tonish msg power toggle`, and its
/// entries, as in `tonish msg power sleep`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum PowerAction {
    /// Print the entries the machine can do, by name
    #[default]
    Show,
    /// Open the menu, out of the right edge of the monitor the pointer was last on
    Open,
    /// Close the menu
    Close,
    /// Open the menu, or close it if it is open
    Toggle,
    /// Lock the screen
    Lock,
    /// Log out
    Logout,
    /// Sleep
    Sleep,
    /// Sleep, with what runs kept on the disk too, should the power go
    HybridSleep,
    /// Sleep, and hibernate after a while
    SleepThenHibernate,
    /// Hibernate
    Hibernate,
    /// Restart
    Restart,
    /// Restart into the firmware's setup
    Firmware,
    /// Power off
    PowerOff,
}

/// What the brightness answers to, as in `tonish msg brightness up`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum BrightnessAction {
    /// Print every monitor's level, by its name
    #[default]
    Show,
    /// Open the panel on the focused monitor, below the widget on its bar, or below the bar's middle without one
    Open,
    /// Close the panel
    Close,
    /// Open the panel, or close it if it is open
    Toggle,
    /// Turn the focused monitor up a step
    Up,
    /// Turn the focused monitor down a step
    Down,
}

/// What the power mode answers to, as in `tonish msg powermode next`, and
/// its modes, as in `tonish msg powermode power-saver`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum PowermodeAction {
    /// Print the active mode
    #[default]
    Show,
    /// Open its panel, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close its panel
    Close,
    /// Open its panel, or close it if it is open
    Toggle,
    /// Switch to the next mode that can be set, round from performance to the power saver
    Next,
    /// Switch to the power saver, the least power and slower
    PowerSaver,
    /// Switch to balanced, speed and power in balance
    Balanced,
    /// Switch to performance, the most speed and the most power
    Performance,
}

/// What the NZXT cooler answers to, as in `tonish msg nzxt toggle`, and
/// its modes, as in `tonish msg nzxt quiet`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum NzxtAction {
    /// Print the liquid's temperature
    #[default]
    Show,
    /// Open its panel, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close its panel
    Close,
    /// Open its panel, or close it if it is open
    Toggle,
    /// Run the cooler at the mode after the one it runs, round from full to quiet, until the power mode switches; the power mode stays as it is
    Next,
    /// Run the cooler at its quiet mode until the power mode switches; the power mode stays as it is
    Quiet,
    /// Run the cooler at its normal mode until the power mode switches; the power mode stays as it is
    Normal,
    /// Run the cooler at its full mode until the power mode switches; the power mode stays as it is
    Full,
    /// Switch the power mode to the power saver, and the cooler to the mode it names; while GameMode locks the power mode out of it, the cooler alone
    #[value(hide = true)]
    PowerSaver,
    /// Switch the power mode to balanced, and the cooler to the mode it names; while GameMode locks the power mode out of it, the cooler alone
    #[value(hide = true)]
    Balanced,
    /// Switch the power mode to performance, and the cooler to the mode it names
    #[value(hide = true)]
    Performance,
}

/// What the settings answer to, as in `tonish msg settings toggle`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum SettingsAction {
    /// Print whether their window is open or closed
    #[default]
    Show,
    /// Open their window, where the compositor places it
    Open,
    /// Close their window
    Close,
    /// Open their window, or close it if it is open, and print which
    Toggle,
}

/// What the other apps' colours answer to, as in `tonish msg colours apply`
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ColoursAction {
    /// Write the colours into every app that is on again, put back the line each app's config was given once where it lost it, have the running ones read them again, take tonish's file and line out of every app that is off where they are left, and print the apps that are on
    Apply,
}

/// What a switch of the shell's answers to, as in `tonish msg awake toggle`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Switch {
    /// Print whether it is on or off
    #[default]
    Show,
    /// Turn it on
    On,
    /// Turn it off
    Off,
    /// Turn it on if it is off, or off if it is on, and print which
    Toggle,
}

/// What the video answers to, as in `tonish msg video play <link>`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum VideoAction {
    /// Print the title and the time of what plays
    #[default]
    Show,
    /// Open its card, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close its card, which pauses the video until the card opens again
    Close,
    /// Open its card, or close it if it is open
    Toggle,
    /// Play WHAT in the card, a link or a file, in place of what plays, and open the card
    Play,
    /// Pause it
    Pause,
    /// Resume it, opening its card, or play it again from the start once it has ended
    Resume,
    /// Stop it, sound and all, and forget it, so that tonish started again does not bring it back
    Stop,
    /// Seek WHAT seconds on, or back with a minus, as -10, and print the time it seeks to
    Seek,
    /// Set its volume to WHAT, 0 to 100, and print it
    Volume,
    /// Play it at WHAT times its own speed, 0.25 to 3, or a step faster or slower, and print the speed
    Speed,
    /// Fill the card's monitor with the video, over every window and the bar, or go back to the card, and print which: fullscreen or card
    Fullscreen,
    /// Load your YouTube recommendations again, which the card shows with nothing playing; video.login names the browser they load with
    Refresh,
}

/// What the player answers to, as in `tonish msg player play-pause`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum PlayerAction {
    /// Print the title, the artist and whether it plays
    #[default]
    Show,
    /// Open its panel, below it on the bar of the monitor the pointer was last on, or below the middle of the focused monitor's bar where no bar holds it
    Open,
    /// Close its panel
    Close,
    /// Open its panel, or close it if it is open
    Toggle,
    /// Pause it if it plays, or play it on if it is paused
    PlayPause,
    /// Play it on
    Play,
    /// Pause it
    Pause,
    /// Go to the next song
    Next,
    /// Go to the previous song
    Previous,
}

/// What the game mode answers to, as in `tonish msg gamemode toggle`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum GamemodeAction {
    /// Print whether it is on or off
    #[default]
    Show,
    /// Turn it on
    On,
    /// Turn it off
    Off,
    /// Turn it on if it is off, or off if it is on, and print which
    Toggle,
    /// Read Hyprland's values again and set the game mode's over them, while it is on, as after a change of Hyprland's looks that Hyprland tells nothing of
    Reapply,
}

impl PowerAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }

    /// The menu's entry it runs, if it runs one.
    pub fn entry(self) -> Option<crate::widgets::power::Entry> {
        use crate::widgets::power::Entry;
        match self {
            PowerAction::Show | PowerAction::Open | PowerAction::Close | PowerAction::Toggle => {
                None
            }
            PowerAction::Lock => Some(Entry::Lock),
            PowerAction::Logout => Some(Entry::Logout),
            PowerAction::Sleep => Some(Entry::Sleep),
            PowerAction::HybridSleep => Some(Entry::HybridSleep),
            PowerAction::SleepThenHibernate => Some(Entry::SleepThenHibernate),
            PowerAction::Hibernate => Some(Entry::Hibernate),
            PowerAction::Restart => Some(Entry::Restart),
            PowerAction::Firmware => Some(Entry::Firmware),
            PowerAction::PowerOff => Some(Entry::PowerOff),
        }
    }
}

impl NotificationAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl BrightnessAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl PowermodeAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }

    /// The mode it switches to, where it names one.
    pub fn mode(self) -> Option<crate::widgets::powermode::Mode> {
        use crate::widgets::powermode::Mode;
        match self {
            PowermodeAction::PowerSaver => Some(Mode::PowerSaver),
            PowermodeAction::Balanced => Some(Mode::Balanced),
            PowermodeAction::Performance => Some(Mode::Performance),
            PowermodeAction::Show
            | PowermodeAction::Open
            | PowermodeAction::Close
            | PowermodeAction::Toggle
            | PowermodeAction::Next => None,
        }
    }
}

impl From<crate::widgets::powermode::Mode> for PowermodeAction {
    fn from(mode: crate::widgets::powermode::Mode) -> Self {
        use crate::widgets::powermode::Mode;
        match mode {
            Mode::PowerSaver => PowermodeAction::PowerSaver,
            Mode::Balanced => PowermodeAction::Balanced,
            Mode::Performance => PowermodeAction::Performance,
        }
    }
}

impl NzxtAction {
    /// Hidden ones too, which clap still reads.
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is skipped by clap")
            .get_name()
            .to_owned()
    }

    /// The action every widget answers to, for those that are one.
    pub fn panel(self) -> Option<Action> {
        match self {
            NzxtAction::Show => Some(Action::Show),
            NzxtAction::Open => Some(Action::Open),
            NzxtAction::Close => Some(Action::Close),
            NzxtAction::Toggle => Some(Action::Toggle),
            _ => None,
        }
    }

    /// The power mode's action, for the power modes' words, which the
    /// messages took before the cooler had modes of its own, so that a key
    /// bound to one still switches and answers as the power mode's own
    /// messages do.
    pub fn switch(self) -> Option<PowermodeAction> {
        match self {
            NzxtAction::PowerSaver => Some(PowermodeAction::PowerSaver),
            NzxtAction::Balanced => Some(PowermodeAction::Balanced),
            NzxtAction::Performance => Some(PowermodeAction::Performance),
            _ => None,
        }
    }

    /// The NZXT mode it runs, for those that name one.
    pub fn mode(self) -> Option<crate::config::NzxtMode> {
        use crate::config::NzxtMode;
        match self {
            NzxtAction::Quiet => Some(NzxtMode::Quiet),
            NzxtAction::Normal => Some(NzxtMode::Normal),
            NzxtAction::Full => Some(NzxtMode::Full),
            _ => None,
        }
    }
}

impl SettingsAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl ColoursAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl GamemodeAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl VideoAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }

    /// Whether it needs a word after it, which it answers with an error
    /// without: what to play, the seconds, the volume or the speed.
    pub fn takes_words(self) -> bool {
        matches!(
            self,
            VideoAction::Play | VideoAction::Seek | VideoAction::Volume | VideoAction::Speed
        )
    }
}

impl PlayerAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl Switch {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl BarAction {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

impl Action {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("no action is hidden from clap")
            .get_name()
            .to_owned()
    }
}

#[derive(Parser)]
#[command(no_binary_name = true)]
struct Line {
    #[command(subcommand)]
    message: Message,
}

impl Message {
    /// The line that carries it: its words, as `tonish msg` takes them.
    pub fn line(&self) -> String {
        match self {
            Message::Quit => "quit".into(),
            Message::Redraw => "redraw".into(),
            Message::Hud => "hud".into(),
            Message::Bar { action } => format!("bar {}", action.name()),
            Message::Clock { action } => format!("clock {}", action.name()),
            Message::Net { action } => format!("net {}", action.name()),
            Message::System { action } => format!("system {}", action.name()),
            Message::Gpu { action } => format!("gpu {}", action.name()),
            Message::Disks { action } => format!("disks {}", action.name()),
            Message::Os { action } => format!("os {}", action.name()),
            Message::Sound { action } => format!("sound {}", action.name()),
            Message::Launcher { action } => format!("launcher {}", action.name()),
            Message::Vim => "vim".into(),
            Message::Notifications { action } => format!("notifications {}", action.name()),
            Message::Layout => "layout".into(),
            Message::Power { action } => format!("power {}", action.name()),
            Message::Brightness { action } => format!("brightness {}", action.name()),
            Message::Battery { action } => format!("battery {}", action.name()),
            Message::Bluetooth { action } => format!("bluetooth {}", action.name()),
            Message::Updates { action } => format!("updates {}", action.name()),
            Message::Powermode { action } => format!("powermode {}", action.name()),
            Message::Nzxt { action } => format!("nzxt {}", action.name()),
            Message::Awake { action } => format!("awake {}", action.name()),
            Message::Gamemode { action } => format!("gamemode {}", action.name()),
            Message::Video { action, what } if what.is_empty() => {
                format!("video {}", action.name())
            }
            Message::Video { action, what } => {
                format!("video {} {}", action.name(), what.join(" "))
            }
            Message::Player { action } => format!("player {}", action.name()),
            Message::Colours { action } => format!("colours {}", action.name()),
            Message::Settings { action } => format!("settings {}", action.name()),
            Message::Profile { name } if name.is_empty() => "profile".into(),
            Message::Profile { name } => format!("profile {}", name.join(" ")),
        }
    }

    /// # Examples
    ///
    /// ```
    /// use tonish::ipc::{Action, Message};
    ///
    /// let toggle = Message::Clock { action: Action::Toggle };
    /// assert_eq!(Message::parse("clock  toggle"), Some(toggle.clone()));
    /// assert_eq!(toggle.line(), "clock toggle");
    /// // A widget's message without an action shows what it shows.
    /// let show = Message::Clock { action: Action::Show };
    /// assert_eq!(Message::parse("clock"), Some(show));
    /// assert_eq!(Message::parse("clock sideways"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        let line = Line::try_parse_from(text.split_whitespace()).ok()?;
        Some(line.message)
    }
}

/// Every message that does something, for the launcher's command line to
/// offer: its line, as `tonish msg` takes it, and what it does, in clap's
/// own words, the message's and its action's. Read from clap, so that a
/// message or an action added to [`Message`] is offered with it.
///
/// Left out are `vim` and `launcher`, which are the command line itself;
/// every `show`, which only prints, where the command line has nowhere to
/// print; and a message of free words alone, `profile`, which the command
/// line offers by the profiles' names itself. The video's actions come
/// without the word some of them need, and the command line leaves those
/// out.
pub fn commands() -> &'static [(String, String)] {
    static COMMANDS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
        let line = Line::command();
        let mut all = Vec::new();
        for message in line.get_subcommands() {
            let name = message.get_name();
            if matches!(name, "vim" | "launcher") {
                continue;
            }
            let about = message.get_about().map_or(String::new(), |a| a.to_string());
            let args: Vec<_> = message
                .get_arguments()
                .filter(|a| a.is_positional())
                .collect();
            if args.is_empty() {
                all.push((name.to_owned(), about));
                continue;
            }
            // A message's help names what it is about before a colon, then
            // all its actions at once, which each action's own help tells
            // apart.
            let whose = about.split_once(':').map_or(about.as_str(), |(w, _)| w);
            let actions = (args.iter()).flat_map(|a| a.get_possible_values());
            for action in actions.filter(|a| !a.is_hide_set() && a.get_name() != "show") {
                let does = action.get_help().map_or(String::new(), |h| h.to_string());
                let mut chars = does.chars();
                let does: String = (chars.next().into_iter())
                    .flat_map(char::to_lowercase)
                    .chain(chars)
                    .collect();
                all.push((
                    format!("{name} {}", action.get_name()),
                    format!("{whose}: {does}"),
                ));
            }
        }
        all
    });
    &COMMANDS
}

/// One socket per Wayland display, because every compositor, a nested one
/// included, runs a tonish of its own. `$XDG_RUNTIME_DIR` is private to the user
/// and cleared at logout, which is what a socket needs; without it there is
/// nowhere safe to put one. libwayland falls back to `wayland-0` when
/// `$WAYLAND_DISPLAY` is unset, and so does this. The variables are passed
/// in, as in `args::default_config`, so that tests need not change the
/// environment.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use tonish::ipc::socket;
///
/// let path = socket(Some("/run/user/1000".into()), Some("wayland-1".into()));
/// assert_eq!(path.as_deref(), Some(Path::new("/run/user/1000/tonish-wayland-1.sock")));
/// let nested = socket(Some("/run/user/1000".into()), Some("/tmp/sway/wayland-2".into()));
/// assert_eq!(nested.as_deref(), Some(Path::new("/run/user/1000/tonish-wayland-2.sock")));
/// assert_eq!(socket(None, Some("wayland-1".into())), None);
/// ```
pub fn socket(runtime_dir: Option<OsString>, display: Option<OsString>) -> Option<PathBuf> {
    let dir = PathBuf::from(runtime_dir?);
    let display = display.map_or_else(|| PathBuf::from("wayland-0"), PathBuf::from);
    // `$WAYLAND_DISPLAY` may be a full path to the compositor's socket.
    let name = display.file_name()?.to_string_lossy().into_owned();
    Some(dir.join(format!("tonish-{name}.sock")))
}

pub fn socket_from_env() -> Option<PathBuf> {
    socket(
        std::env::var_os("XDG_RUNTIME_DIR"),
        std::env::var_os("WAYLAND_DISPLAY"),
    )
}

/// Reads to the end of the connection, not just the reply line, because the
/// shell keeps the connection of a `quit` open until it has shut down. So
/// `tonish msg quit && tonish` starts the new one after the old is gone.
/// The shell's answer, unless it is just `ok`. An answer that starts with
/// `error:` is an error.
pub fn send(socket: &Path, message: &Message) -> Result<Option<String>, String> {
    let mut stream = UnixStream::connect(socket)
        .map_err(|e| format!("no tonish answers at {}: {e}", socket.display()))?;
    writeln!(stream, "{}", message.line()).map_err(|e| e.to_string())?;
    let mut reply = String::new();
    stream
        .read_to_string(&mut reply)
        .map_err(|e| e.to_string())?;
    match reply.trim_end() {
        "ok" => Ok(None),
        "" => Err("tonish closed the connection without a reply".into()),
        error if error.starts_with("error:") => Err(error.to_owned()),
        answer => Ok(Some(answer.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::powermode::Mode;

    /// Every message with every action, written out rather than read from
    /// clap, so that what is read from clap is checked against it.
    fn every_message() -> Vec<Message> {
        let mut messages = vec![
            Message::Quit,
            Message::Redraw,
            Message::Hud,
            Message::Vim,
            Message::Layout,
            Message::Profile { name: Vec::new() },
            Message::Profile {
                name: vec!["Profile".into(), "2".into()],
            },
        ];
        for &action in Action::value_variants() {
            messages.push(Message::Clock { action });
            messages.push(Message::Net { action });
            messages.push(Message::System { action });
            messages.push(Message::Gpu { action });
            messages.push(Message::Disks { action });
            messages.push(Message::Os { action });
            messages.push(Message::Sound { action });
            messages.push(Message::Bluetooth { action });
            messages.push(Message::Updates { action });
            messages.push(Message::Launcher { action });
        }
        for &action in NzxtAction::value_variants() {
            messages.push(Message::Nzxt { action });
        }
        for &action in NotificationAction::value_variants() {
            messages.push(Message::Notifications { action });
        }
        for &action in PowerAction::value_variants() {
            messages.push(Message::Power { action });
        }
        for &action in Switch::value_variants() {
            messages.push(Message::Awake { action });
        }
        for &action in BarAction::value_variants() {
            messages.push(Message::Bar { action });
        }
        for &action in GamemodeAction::value_variants() {
            messages.push(Message::Gamemode { action });
        }
        for &action in BrightnessAction::value_variants() {
            messages.push(Message::Brightness { action });
        }
        for &action in PowermodeAction::value_variants() {
            messages.push(Message::Powermode { action });
        }
        for &action in SettingsAction::value_variants() {
            messages.push(Message::Settings { action });
        }
        for &action in ColoursAction::value_variants() {
            messages.push(Message::Colours { action });
        }
        for &action in VideoAction::value_variants() {
            let what = Vec::new();
            messages.push(Message::Video { action, what });
        }
        messages.push(Message::Video {
            action: VideoAction::Play,
            what: vec!["/home/me/A".into(), "clip.mkv".into()],
        });
        for &action in PlayerAction::value_variants() {
            messages.push(Message::Player { action });
        }
        messages
    }

    #[test]
    fn every_message_reads_back_from_its_name() {
        for message in every_message() {
            assert_eq!(Message::parse(&message.line()), Some(message));
        }
        assert_eq!(Message::Quit.line(), "quit");
        assert_eq!(Message::parse("Quit"), None, "names are exact");
        // A widget alone shows what it shows.
        let show = Message::Clock {
            action: Action::Show,
        };
        assert_eq!(Message::parse("clock"), Some(show));
        assert_eq!(Message::parse("clock wind"), None);
        let notifications = |action| Some(Message::Notifications { action });
        assert_eq!(
            Message::parse("notifications"),
            notifications(NotificationAction::Show)
        );
        assert_eq!(
            Message::parse("notifications dnd-on"),
            notifications(NotificationAction::DndOn)
        );
    }

    /// Alone, it prints how many wait, as a widget's message shows what the
    /// widget shows.
    #[test]
    fn updates_reads_and_writes_as_a_message() {
        let updates = |action| Some(Message::Updates { action });
        assert_eq!(Message::parse("updates"), updates(Action::Show));
        for (word, action) in [
            ("open", Action::Open),
            ("close", Action::Close),
            ("toggle", Action::Toggle),
        ] {
            let line = format!("updates {word}");
            assert_eq!(Message::parse(&line), updates(action));
            assert_eq!(Message::Updates { action }.line(), line);
        }
        assert_eq!(Message::parse("updates check"), None);
    }

    /// A key bound to `tonish msg nzxt balanced` keeps switching the power
    /// mode, but neither the help nor the command line offers the power
    /// modes' words beside the NZXT modes', which would hold two kinds of
    /// mode.
    #[test]
    fn the_old_nzxt_words_are_read_but_not_listed() {
        let mut line = Line::command();
        let nzxt = line.find_subcommand_mut("nzxt").unwrap();
        let help = nzxt.render_long_help().to_string();
        let lines: Vec<&str> = commands().iter().map(|(line, _)| line.as_str()).collect();
        for action in [
            NzxtAction::PowerSaver,
            NzxtAction::Balanced,
            NzxtAction::Performance,
        ] {
            let text = Message::Nzxt { action }.line();
            assert_eq!(Message::parse(&text), Some(Message::Nzxt { action }));
            assert!(!lines.contains(&text.as_str()), "{text}");
            assert!(!help.contains(&action.name()), "{help}");
        }
        for mode in ["quiet", "normal", "full"] {
            assert!(help.contains(&format!("{mode}:")), "{help}");
            assert!(lines.contains(&format!("nzxt {mode}").as_str()), "{mode}");
        }
    }

    /// But the command line's own, `vim` and `launcher`, and a profile's
    /// switch, which takes a name, each with what it does in clap's words.
    #[test]
    fn every_message_that_does_something_is_a_command() {
        let lines: Vec<&str> = commands().iter().map(|(line, _)| line.as_str()).collect();
        for message in every_message() {
            let line = message.line();
            let prints = line.ends_with(" show");
            let left_out = matches!(
                message,
                Message::Vim | Message::Launcher { .. } | Message::Profile { .. }
            ) || matches!(&message, Message::Video { what, .. } if !what.is_empty())
                || matches!(message, Message::Nzxt { action } if action.switch().is_some());
            let offered = lines.contains(&line.as_str());
            assert_eq!(offered, !prints && !left_out, "{line}");
        }
        let about = |line: &str| (commands().iter()).find_map(|(l, a)| (l == line).then_some(a));
        assert_eq!(
            about("quit").map(String::as_str),
            Some("Close all panels and end tonish")
        );
        assert_eq!(
            about("clock toggle").map(String::as_str),
            Some("The clock on the bar: open its panel, or close it if it is open")
        );
    }

    /// The command line has nowhere to show an answer. A message that takes
    /// an action prints alone, as `clock` does, so it is offered only with
    /// one.
    #[test]
    fn what_only_prints_is_left_out() {
        for (line, _) in commands() {
            let message = Message::parse(line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(&message.line(), line);
            assert!(!line.ends_with(" show"), "{line}");
        }
    }

    /// Alone, it prints the levels, as a widget's message shows what the
    /// widget shows.
    #[test]
    fn settings_parses_its_actions() {
        let settings = |action| Some(Message::Settings { action });
        assert_eq!(Message::parse("settings"), settings(SettingsAction::Show));
        for (text, action) in [
            ("settings show", SettingsAction::Show),
            ("settings open", SettingsAction::Open),
            ("settings close", SettingsAction::Close),
            ("settings toggle", SettingsAction::Toggle),
        ] {
            assert_eq!(Message::parse(text), settings(action), "{text}");
            // As `tonish msg` sends it.
            let sent = Message::Settings { action }.line();
            assert_eq!(Message::parse(&sent), settings(action), "{sent}");
        }
        assert_eq!(Message::parse("settings float"), None);
    }

    /// Alone, it prints whether the bar is shown, hidden or revealed.
    #[test]
    fn bar_parses_its_actions() {
        let bar = |action| Some(Message::Bar { action });
        assert_eq!(Message::parse("bar"), bar(BarAction::Show));
        for (text, action) in [
            ("bar show", BarAction::Show),
            ("bar reveal", BarAction::Reveal),
            ("bar hide", BarAction::Hide),
            ("bar toggle", BarAction::Toggle),
        ] {
            assert_eq!(Message::parse(text), bar(action), "{text}");
            let sent = Message::Bar { action }.line();
            assert_eq!(Message::parse(&sent), bar(action), "{sent}");
        }
        assert_eq!(Message::parse("bar open"), None);
    }

    #[test]
    fn brightness_parses_its_actions() {
        let brightness = |action| Some(Message::Brightness { action });
        assert_eq!(
            Message::parse("brightness"),
            brightness(BrightnessAction::Show)
        );
        for (text, action) in [
            ("brightness open", BrightnessAction::Open),
            ("brightness close", BrightnessAction::Close),
            ("brightness toggle", BrightnessAction::Toggle),
            ("brightness up", BrightnessAction::Up),
            ("brightness down", BrightnessAction::Down),
        ] {
            assert_eq!(Message::parse(text), brightness(action), "{text}");
        }
        assert_eq!(Message::parse("brightness 50"), None);
    }

    /// Alone, it prints the active mode; a mode goes by
    /// power-profiles-daemon's name for it, which `tonish msg` sends back.
    #[test]
    fn powermode_messages_parse_and_print_back() {
        let powermode = |action| Some(Message::Powermode { action });
        assert_eq!(
            Message::parse("powermode"),
            powermode(PowermodeAction::Show)
        );
        for (text, action, mode) in [
            ("powermode show", PowermodeAction::Show, None),
            ("powermode open", PowermodeAction::Open, None),
            ("powermode close", PowermodeAction::Close, None),
            ("powermode toggle", PowermodeAction::Toggle, None),
            ("powermode next", PowermodeAction::Next, None),
            (
                "powermode power-saver",
                PowermodeAction::PowerSaver,
                Some(Mode::PowerSaver),
            ),
            (
                "powermode balanced",
                PowermodeAction::Balanced,
                Some(Mode::Balanced),
            ),
            (
                "powermode performance",
                PowermodeAction::Performance,
                Some(Mode::Performance),
            ),
        ] {
            assert_eq!(Message::parse(text), powermode(action), "{text}");
            assert_eq!(Message::Powermode { action }.line(), text);
            assert_eq!(action.mode(), mode, "{text}");
            if let Some(mode) = mode {
                assert_eq!(text, format!("powermode {}", mode.name()));
            }
        }
        assert_eq!(Message::parse("powermode power_saver"), None);
        assert_eq!(Message::parse("powermode turbo"), None);
    }

    /// Alone, it prints the liquid's temperature; a mode goes by
    /// power-profiles-daemon's name for it, as the power mode's own
    /// messages, whose action it switches by, and the panel's actions by the
    /// action every widget shares.
    #[test]
    fn nzxt_messages_parse_and_print_back() {
        let nzxt = |action| Some(Message::Nzxt { action });
        assert_eq!(Message::parse("nzxt"), nzxt(NzxtAction::Show));
        for (text, action, switch) in [
            ("nzxt show", NzxtAction::Show, None),
            ("nzxt open", NzxtAction::Open, None),
            ("nzxt close", NzxtAction::Close, None),
            ("nzxt toggle", NzxtAction::Toggle, None),
            ("nzxt next", NzxtAction::Next, None),
            ("nzxt quiet", NzxtAction::Quiet, None),
            ("nzxt normal", NzxtAction::Normal, None),
            ("nzxt full", NzxtAction::Full, None),
            (
                "nzxt power-saver",
                NzxtAction::PowerSaver,
                Some(PowermodeAction::PowerSaver),
            ),
            (
                "nzxt balanced",
                NzxtAction::Balanced,
                Some(PowermodeAction::Balanced),
            ),
            (
                "nzxt performance",
                NzxtAction::Performance,
                Some(PowermodeAction::Performance),
            ),
        ] {
            assert_eq!(Message::parse(text), nzxt(action), "{text}");
            assert_eq!(Message::Nzxt { action }.line(), text);
            assert_eq!(action.switch(), switch, "{text}");
            if let Some(switch) = switch {
                assert_eq!(text, format!("nzxt {}", switch.name()));
            }
        }
        for mode in Mode::ALL {
            assert_eq!(PowermodeAction::from(mode).mode(), Some(mode));
        }
        assert_eq!(Message::parse("nzxt power_saver"), None);
        assert_eq!(Message::parse("nzxt turbo"), None);
    }

    /// Alone, it prints whether it is on, as `awake` does, whose actions it
    /// has but for `reapply`.
    #[test]
    fn gamemode_messages_parse_and_print_back() {
        let gamemode = |action| Some(Message::Gamemode { action });
        assert_eq!(Message::parse("gamemode"), gamemode(GamemodeAction::Show));
        for (text, action) in [
            ("gamemode show", GamemodeAction::Show),
            ("gamemode on", GamemodeAction::On),
            ("gamemode off", GamemodeAction::Off),
            ("gamemode toggle", GamemodeAction::Toggle),
            ("gamemode reapply", GamemodeAction::Reapply),
        ] {
            assert_eq!(Message::parse(text), gamemode(action), "{text}");
            assert_eq!(Message::Gamemode { action }.line(), text);
        }
        assert_eq!(Message::parse("gamemode open"), None, "it has no panel");
    }

    /// Alone, it prints the title and the time. `play` takes the rest of
    /// the line as its link, which a file's name may hold spaces in; `seek`
    /// takes seconds with a sign, a minus that is no option's.
    #[test]
    fn video_messages_parse_and_print_back() {
        let video = |action, what: &[&str]| Message::Video {
            action,
            what: what.iter().map(|w| (*w).to_owned()).collect(),
        };
        assert_eq!(Message::parse("video"), Some(video(VideoAction::Show, &[])));
        for (text, action) in [
            ("video show", VideoAction::Show),
            ("video open", VideoAction::Open),
            ("video close", VideoAction::Close),
            ("video toggle", VideoAction::Toggle),
            ("video play", VideoAction::Play),
            ("video pause", VideoAction::Pause),
            ("video resume", VideoAction::Resume),
            ("video stop", VideoAction::Stop),
            ("video seek", VideoAction::Seek),
            ("video volume", VideoAction::Volume),
            ("video speed", VideoAction::Speed),
            ("video fullscreen", VideoAction::Fullscreen),
        ] {
            assert_eq!(Message::parse(text), Some(video(action, &[])), "{text}");
            assert_eq!(video(action, &[]).line(), text);
        }
        let link = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42";
        let play = video(VideoAction::Play, &[link]);
        assert_eq!(Message::parse(&format!("video play {link}")), Some(play));
        let file = video(VideoAction::Play, &["/home/me/A", "clip.mkv"]);
        assert_eq!(file.line(), "video play /home/me/A clip.mkv");
        assert_eq!(Message::parse(&file.line()), Some(file));
        for (text, action, what) in [
            ("video seek -10", VideoAction::Seek, "-10"),
            ("video seek +30", VideoAction::Seek, "+30"),
            ("video seek -2.5", VideoAction::Seek, "-2.5"),
            ("video volume 40", VideoAction::Volume, "40"),
            ("video speed 1.5", VideoAction::Speed, "1.5"),
            ("video speed faster", VideoAction::Speed, "faster"),
        ] {
            let message = video(action, &[what]);
            assert_eq!(Message::parse(text), Some(message.clone()), "{text}");
            assert_eq!(message.line(), text);
        }
        assert_eq!(Message::parse("video rewind"), None);
    }

    #[test]
    fn the_socket_lives_in_the_runtime_dir_named_after_the_display() {
        let at = |dir: Option<&str>, display: Option<&str>| {
            socket(dir.map(Into::into), display.map(Into::into))
        };
        let want = |p: &str| Some(PathBuf::from(p));
        assert_eq!(
            at(Some("/run/user/1000"), Some("wayland-1")),
            want("/run/user/1000/tonish-wayland-1.sock")
        );
        assert_eq!(
            at(Some("/run/user/1000"), Some("/run/user/1000/wayland-2")),
            want("/run/user/1000/tonish-wayland-2.sock")
        );
        assert_eq!(
            at(Some("/run/user/1000"), None),
            want("/run/user/1000/tonish-wayland-0.sock")
        );
        assert_eq!(at(None, Some("wayland-1")), None);
    }

    #[test]
    fn sending_without_a_tonish_names_the_socket() {
        let err = send(Path::new("/nonexistent/tonish.sock"), &Message::Quit).unwrap_err();
        assert!(
            err.starts_with("no tonish answers at /nonexistent/tonish.sock"),
            "{err}"
        );
    }
}
