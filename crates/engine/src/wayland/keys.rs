//! What the keys type, by the layout the compositor sends as a keymap, with
//! libxkbcommon loaded at run time rather than linked, as libEGL is. Without
//! the library, or a keymap it reads, the keys that are in the same place on
//! every layout still work, by their evdev codes, and nothing types.

use std::ffi::c_char;
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use xkbcommon_dl::{
    XkbCommon, xkb_context, xkb_context_flags, xkb_keymap, xkb_keymap_compile_flags,
    xkb_keymap_format, xkb_state, xkbcommon_option,
};

use crate::app::Key;

/// Linux's input-event-codes.h, which wl_keyboard sends, for the keys whose
/// place no layout moves.
const ESCAPE: u32 = 1;
const BACKSPACE: u32 = 14;
const ENTER: u32 = 28;
const KEYPAD_ENTER: u32 = 96;
const HOME: u32 = 102;
const LEFT: u32 = 105;
const RIGHT: u32 = 106;
const END: u32 = 107;
const DELETE: u32 = 111;

/// xkb numbers keys from 8 up, the evdev codes 8 on, as X did.
const XKB_OFFSET: u32 = 8;

/// The keysyms of keys that edit rather than type, from xkbcommon-keysyms.h.
const KEYSYMS: &[(u32, Key)] = &[
    (0xff1b, Key::Escape),
    (0xff0d, Key::Enter),
    (0xff8d, Key::Enter),
    (0xff08, Key::Backspace),
    (0xffff, Key::Delete),
    (0xff9f, Key::Delete),
    (0xff51, Key::Left),
    (0xff96, Key::Left),
    (0xff53, Key::Right),
    (0xff98, Key::Right),
    (0xff50, Key::Home),
    (0xff95, Key::Home),
    (0xff57, Key::End),
    (0xff9c, Key::End),
];

/// A key by its evdev code alone, for when there is no keymap.
pub(super) fn raw(code: u32) -> Option<Key> {
    Some(match code {
        ESCAPE => Key::Escape,
        BACKSPACE => Key::Backspace,
        ENTER | KEYPAD_ENTER => Key::Enter,
        HOME => Key::Home,
        LEFT => Key::Left,
        RIGHT => Key::Right,
        END => Key::End,
        DELETE => Key::Delete,
        _ => return None,
    })
}

/// A keymap and the state of its modifiers, which say what a key types.
pub(super) struct Keymap {
    lib: &'static XkbCommon,
    context: *mut xkb_context,
    keymap: *mut xkb_keymap,
    state: *mut xkb_state,
}

impl Keymap {
    /// From the file `fd`, `size` bytes of a keymap in xkb's text form,
    /// which ends in a NUL.
    pub(super) fn new(fd: OwnedFd, size: u32) -> Result<Self, String> {
        let lib = xkbcommon_option().ok_or("no libxkbcommon")?;
        let mut text = vec![0u8; size as usize];
        File::from(fd)
            .read_exact_at(&mut text, 0)
            .map_err(|e| format!("cannot read the keymap: {e}"))?;
        let len = text.iter().position(|&b| b == 0).unwrap_or(text.len());
        // SAFETY: the context is checked before use and owned by the
        // keymap from then on, which `Drop` gives back.
        let context = unsafe { (lib.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS) };
        if context.is_null() {
            return Err("libxkbcommon made no context".into());
        }
        // SAFETY: `text` outlives the call, which copies what it needs, and
        // `len` stops short of its NUL.
        let keymap = unsafe {
            (lib.xkb_keymap_new_from_buffer)(
                context,
                text.as_ptr() as *const c_char,
                len,
                xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
            )
        };
        if keymap.is_null() {
            // SAFETY: made above and used nowhere else.
            unsafe { (lib.xkb_context_unref)(context) };
            return Err("libxkbcommon cannot read the compositor's keymap".into());
        }
        // SAFETY: the keymap was checked above.
        let state = unsafe { (lib.xkb_state_new)(keymap) };
        if state.is_null() {
            // SAFETY: made above and used nowhere else.
            unsafe {
                (lib.xkb_keymap_unref)(keymap);
                (lib.xkb_context_unref)(context);
            }
            return Err("libxkbcommon made no state for the keymap".into());
        }
        Ok(Self {
            lib,
            context,
            keymap,
            state,
        })
    }

    /// The modifiers as the compositor says they are now, which it sends
    /// rather than leaving them to the presses of the modifier keys.
    pub(super) fn modifiers(&mut self, depressed: u32, latched: u32, locked: u32, group: u32) {
        // SAFETY: the state lives as long as `self`.
        unsafe {
            (self.lib.xkb_state_update_mask)(self.state, depressed, latched, locked, 0, 0, group);
        }
    }

    /// What pressing the key with evdev code `code` does with the
    /// modifiers as they are: a key that edits, or the characters it types,
    /// which with Ctrl held are none.
    pub(super) fn press(&self, code: u32) -> Vec<Key> {
        let code = code + XKB_OFFSET;
        // SAFETY: the state lives as long as `self`.
        let sym = unsafe { (self.lib.xkb_state_key_get_one_sym)(self.state, code) };
        if let Some(&(_, key)) = KEYSYMS.iter().find(|(s, _)| *s == sym) {
            return vec![key];
        }
        let mut buffer = [0u8; 64];
        // SAFETY: the buffer is as long as said, and the state lives as long
        // as `self`.
        let n = unsafe {
            (self.lib.xkb_state_key_get_utf8)(
                self.state,
                code,
                buffer.as_mut_ptr() as *mut c_char,
                buffer.len(),
            )
        };
        let n = (n.max(0) as usize).min(buffer.len() - 1);
        std::str::from_utf8(&buffer[..n])
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .map(Key::Char)
            .collect()
    }

    /// Whether the key with evdev code `code` repeats while held, as the
    /// layout says: letters do, Shift does not.
    pub(super) fn repeats(&self, code: u32) -> bool {
        // SAFETY: the keymap lives as long as `self`.
        unsafe { (self.lib.xkb_keymap_key_repeats)(self.keymap, code + XKB_OFFSET) != 0 }
    }
}

impl Drop for Keymap {
    fn drop(&mut self) {
        // SAFETY: each was made in `new` and is given back once, here.
        unsafe {
            (self.lib.xkb_state_unref)(self.state);
            (self.lib.xkb_keymap_unref)(self.keymap);
            (self.lib.xkb_context_unref)(self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_keymap_the_keys_no_layout_moves_still_work() {
        assert_eq!(raw(ESCAPE), Some(Key::Escape));
        assert_eq!(raw(ENTER), Some(Key::Enter));
        assert_eq!(raw(KEYPAD_ENTER), Some(Key::Enter));
        assert_eq!(raw(BACKSPACE), Some(Key::Backspace));
        assert_eq!(raw(LEFT), Some(Key::Left));
        // The A key, which types what the layout says.
        assert_eq!(raw(30), None);
    }
}
