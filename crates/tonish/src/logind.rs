//! logind's names on the system bus, and the session tonish runs in, which
//! the power menu locks or ends and the brightness sets a laptop's
//! backlight through.

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

pub(crate) const LOGIND: &str = "org.freedesktop.login1";
pub(crate) const PATH: &str = "/org/freedesktop/login1";
pub(crate) const MANAGER: &str = "org.freedesktop.login1.Manager";
pub(crate) const SESSION: &str = "org.freedesktop.login1.Session";

/// The session tonish runs in. `auto` is tonish's own session, or the
/// user's graphical one where tonish runs outside any, as when started
/// from a terminal, whose scope belongs to no session.
pub(crate) fn session(c: &Connection) -> zbus::Result<Proxy<'static>> {
    let manager = Proxy::new(c, LOGIND, PATH, MANAGER)?;
    let path: OwnedObjectPath = manager.call("GetSession", &("auto",))?;
    Proxy::new(c, LOGIND, path, SESSION)
}
