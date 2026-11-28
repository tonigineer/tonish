//! The power menu's entries, each with everything said of it in one
//! place: its name in the settings and in messages, its label, its key,
//! its picture and its group.

use crate::icons::symbols::Symbol;

/// An entry of the menu, which `tonish msg power` runs by its name too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Lock,
    Logout,
    Sleep,
    HybridSleep,
    SleepThenHibernate,
    Hibernate,
    Restart,
    Firmware,
    PowerOff,
}

/// What an entry does to the session, which the menu keeps apart from the
/// others with a divider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Session,
    Sleep,
    Power,
}

impl Entry {
    /// In the order the shipped settings list them.
    pub const ALL: [Entry; 9] = [
        Entry::Lock,
        Entry::Logout,
        Entry::Sleep,
        Entry::HybridSleep,
        Entry::SleepThenHibernate,
        Entry::Hibernate,
        Entry::Restart,
        Entry::Firmware,
        Entry::PowerOff,
    ];

    /// As `power.entries` and `tonish msg power` name it.
    pub fn name(self) -> &'static str {
        match self {
            Entry::Lock => "lock",
            Entry::Logout => "logout",
            Entry::Sleep => "sleep",
            Entry::HybridSleep => "hybrid_sleep",
            Entry::SleepThenHibernate => "sleep_then_hibernate",
            Entry::Hibernate => "hibernate",
            Entry::Restart => "restart",
            Entry::Firmware => "firmware",
            Entry::PowerOff => "power_off",
        }
    }

    pub fn from_name(name: &str) -> Option<Entry> {
        Entry::ALL.into_iter().find(|e| e.name() == name)
    }

    /// As the menu shows it.
    pub fn label(self) -> &'static str {
        match self {
            Entry::Lock => "Lock",
            Entry::Logout => "Log out",
            Entry::Sleep => "Sleep",
            Entry::HybridSleep => "Hybrid sleep",
            Entry::SleepThenHibernate => "Sleep, then hibernate",
            Entry::Hibernate => "Hibernate",
            Entry::Restart => "Restart",
            Entry::Firmware => "Firmware",
            Entry::PowerOff => "Power off",
        }
    }

    /// The letter that runs it while the menu is out: its first, but E for
    /// log out, whose L is Lock's, and Y for hYbrid and T for Then, whose S
    /// and H are Sleep's and Hibernate's.
    pub fn key(self) -> char {
        match self {
            Entry::Lock => 'L',
            Entry::Logout => 'E',
            Entry::Sleep => 'S',
            Entry::HybridSleep => 'Y',
            Entry::SleepThenHibernate => 'T',
            Entry::Hibernate => 'H',
            Entry::Restart => 'R',
            Entry::Firmware => 'F',
            Entry::PowerOff => 'P',
        }
    }

    pub fn symbol(self) -> Symbol {
        match self {
            Entry::Lock => Symbol::Lock,
            Entry::Logout => Symbol::LogOut,
            Entry::Sleep => Symbol::Moon,
            Entry::HybridSleep => Symbol::HybridSleep,
            Entry::SleepThenHibernate => Symbol::SleepThenHibernate,
            Entry::Hibernate => Symbol::Hibernate,
            Entry::Restart => Symbol::Restart,
            Entry::Firmware => Symbol::Firmware,
            Entry::PowerOff => Symbol::Power,
        }
    }

    pub fn group(self) -> Group {
        match self {
            Entry::Lock | Entry::Logout => Group::Session,
            Entry::Sleep | Entry::HybridSleep | Entry::SleepThenHibernate | Entry::Hibernate => {
                Group::Sleep
            }
            Entry::Restart | Entry::Firmware | Entry::PowerOff => Group::Power,
        }
    }
}
