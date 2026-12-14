//! The other apps' colours' side of the shell: their message.

use crate::ipc::ColoursAction;
use crate::theme::apps;

/// The answer to a message to the other apps' colours: the apps that are
/// on, which take the colours again on the app colours thread.
pub(super) fn colours_message(action: ColoursAction) -> String {
    match action {
        ColoursAction::Apply => {
            let apps = apps::apply_now();
            if apps.is_empty() {
                "no app is on".into()
            } else {
                apps.join(", ")
            }
        }
    }
}
