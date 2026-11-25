//! The profiles as the shell changes them: from `tonish msg profile`, the
//! command line and the settings panel, each change applied at once.

use tracing::warn;

use super::Shell;
use crate::changes::Changes;
use crate::profiles::Act;

impl Shell {
    /// The answer to `tonish msg profile`: the active profile, then the
    /// others, a line each; or with a `name`, a switch to it.
    pub(super) fn profile_message(&mut self, name: &str) -> String {
        let Some(p) = &self.profiles else {
            return "error: profiles need a settings file".into();
        };
        if name.is_empty() {
            let active = format!("{} (active)", p.active());
            return std::iter::once(active)
                .chain(p.others())
                .collect::<Vec<_>>()
                .join("\n");
        }
        match self.switch_profile(name) {
            Ok(to) => format!("switched to {to}"),
            Err(e) => format!("error: {e}"),
        }
    }

    /// Switches to profile `name`, whose changes then apply, as at a change
    /// of the file: the surfaces change in place, and the colours cross
    /// over. Returns the profile's name as it is written.
    pub(super) fn switch_profile(&mut self, name: &str) -> Result<String, String> {
        let p = (self.profiles.as_mut()).ok_or("profiles need a settings file")?;
        p.switch(name)?;
        let (to, file) = (p.active().to_owned(), p.changes_file());
        // As a broken changes.luau is at a start: left out, rather than
        // the switch, which has happened.
        self.changes = Changes::read(&file).unwrap_or_else(|e| {
            warn!(profile = %to, "leaving out the profile's changes: {e}");
            Changes::default()
        });
        // The rename that brought the profile in comes back from the watch
        // as a change of the file, which these changes already are.
        if self.apply_again(&file) {
            self.reshape = true;
        }
        self.profiles_changed();
        Ok(to)
    }

    /// What the settings panel asked of the profiles. New switches to the
    /// copy it makes, so that what is changed next is the new profile, not
    /// the one copied.
    pub(super) fn profile_act(&mut self, act: Act) {
        let Some(p) = self.profiles.as_mut() else {
            return;
        };
        let switch_to = match &act {
            Act::Switch(name) => Ok(Some(name.clone())),
            Act::New => {
                let name = p.next_name();
                p.create(&name).map(|()| Some(name))
            }
            Act::Rename { from, to } => p.rename(from, to).map(|()| None),
            Act::Delete(name) => p.delete(name).map(|()| None),
        };
        let done = switch_to.and_then(|name| match name {
            Some(name) => self.switch_profile(&name).map(drop),
            None => Ok(()),
        });
        if let Err(e) = done {
            warn!(act = ?act, "cannot change the profiles: {e}");
        } else if let Act::Rename { .. } = act
            && let Some(file) = self.changes_file()
            && self.apply_again(&file)
        {
            // config.luau may branch on the active profile's name.
            self.reshape = true;
        }
        self.profiles_changed();
        self.draw_popup_again();
    }

    /// The settings panel shows the profiles as they are now.
    pub(super) fn profiles_changed(&mut self) {
        self.settings.take_profiles(self.profiles.clone());
    }
}
