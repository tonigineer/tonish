//! What the keys type, by the keymap the compositor sends. libxkbcommon is
//! loaded at run time rather than linked, as libEGL is, so that tonish runs
//! without it. Without it, or without a keymap it can read, the keys that
//! are in the same place on every layout still work, by their evdev codes,
//! and nothing types.

use std::ffi::{CStr, c_char};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use xkbcommon_dl::{
    XkbCommon, xkb_context, xkb_context_flags, xkb_keymap, xkb_keymap_compile_flags,
    xkb_keymap_format, xkb_state, xkb_state_component, xkbcommon_option,
};

use crate::app::Key;

// From Linux's input-event-codes.h, which wl_keyboard sends, for the keys
// whose place no layout moves.
const ESCAPE: u32 = 1;
const BACKSPACE: u32 = 14;
const ENTER: u32 = 28;
const TAB: u32 = 15;
const KEYPAD_ENTER: u32 = 96;
const HOME: u32 = 102;
const LEFT: u32 = 105;
const RIGHT: u32 = 106;
const UP: u32 = 103;
const DOWN: u32 = 108;
const END: u32 = 107;
const PAGE_UP: u32 = 104;
const PAGE_DOWN: u32 = 109;
const DELETE: u32 = 111;

/// xkb's keycodes are the evdev codes plus 8, as X's were.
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
    (0xff09, Key::Tab),
    (0xff89, Key::Tab),
    (0xfe20, Key::ShiftTab),
    (0xff52, Key::Up),
    (0xff97, Key::Up),
    (0xff54, Key::Down),
    (0xff99, Key::Down),
    (0xff50, Key::Home),
    (0xff95, Key::Home),
    (0xff57, Key::End),
    (0xff9c, Key::End),
    (0xff55, Key::PageUp),
    (0xff9a, Key::PageUp),
    (0xff56, Key::PageDown),
    (0xff9b, Key::PageDown),
];

/// The keysyms that move through a list with Control held, as Emacs and
/// readline have them: n and p, in either case, for next and previous.
const CONTROL_KEYSYMS: &[(u32, Key)] = &[
    (0x006e, Key::Down),
    (0x004e, Key::Down),
    (0x0070, Key::Up),
    (0x0050, Key::Up),
];

/// The letter of keysym `sym`, in lower case, for Control held with it:
/// xkb's keysyms of the Latin letters are their ASCII codes, the capitals'
/// with Shift.
fn control_letter(sym: u32) -> Option<char> {
    let c = char::from_u32(sym).filter(char::is_ascii_alphabetic)?;
    Some(c.to_ascii_lowercase())
}

/// A key by its evdev code alone, for when there is no keymap.
pub(super) fn raw(code: u32) -> Option<Key> {
    Some(match code {
        ESCAPE => Key::Escape,
        BACKSPACE => Key::Backspace,
        ENTER | KEYPAD_ENTER => Key::Enter,
        TAB => Key::Tab,
        HOME => Key::Home,
        LEFT => Key::Left,
        RIGHT => Key::Right,
        UP => Key::Up,
        DOWN => Key::Down,
        END => Key::End,
        PAGE_UP => Key::PageUp,
        PAGE_DOWN => Key::PageDown,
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
    /// modifiers as they are: a key that edits, Control with a letter, or
    /// the characters it types. Control characters, which Ctrl with a
    /// letter types, are left out.
    pub(super) fn press(&self, code: u32) -> Vec<Key> {
        let code = code + XKB_OFFSET;
        // SAFETY: the state lives as long as `self`.
        let sym = unsafe { (self.lib.xkb_state_key_get_one_sym)(self.state, code) };
        if self.held(c"Control") {
            if let Some(&(_, key)) = CONTROL_KEYSYMS.iter().find(|(s, _)| *s == sym) {
                return vec![key];
            }
            if let Some(letter) = control_letter(sym) {
                return vec![Key::Ctrl(letter)];
            }
        }
        if let Some(&(_, key)) = KEYSYMS.iter().find(|(s, _)| *s == sym) {
            if key == Key::Enter && self.held(c"Shift") {
                return vec![Key::ShiftEnter];
            }
            if key == Key::Tab && self.held(c"Shift") {
                return vec![Key::ShiftTab];
            }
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

    /// Whether Shift is held, as the last modifiers the compositor sent
    /// have it, which [`Modifiers`] says whether to believe.
    pub(super) fn shift(&self) -> bool {
        self.held(c"Shift")
    }

    fn held(&self, modifier: &CStr) -> bool {
        // SAFETY: the name is a C string, and the state lives as long as
        // `self`.
        unsafe {
            (self.lib.xkb_state_mod_name_is_active)(
                self.state,
                modifier.as_ptr(),
                xkb_state_component::XKB_STATE_MODS_EFFECTIVE,
            ) > 0
        }
    }

    /// Whether the key with evdev code `code` repeats while held, as the
    /// layout says: letters do, Shift does not.
    pub(super) fn repeats(&self, code: u32) -> bool {
        // SAFETY: the keymap lives as long as `self`.
        unsafe { (self.lib.xkb_keymap_key_repeats)(self.keymap, code + XKB_OFFSET) != 0 }
    }
}

/// Whether the modifiers the keymap holds are the ones held now, kept apart
/// from libxkbcommon so that it is tested without a keymap.
///
/// wl_keyboard promises them only while a surface of the app has the
/// keyboard: the compositor must send them right after `enter`, and `leave`
/// resets them to their defaults, which says nothing of the keys still
/// held. It may send them without the keyboard too, tied to the pointer,
/// and the app may then take them as true until the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Modifiers {
    known: bool,
}

impl Modifiers {
    /// The keyboard entered one of the app's surfaces.
    pub(super) fn entered(&mut self) {
        self.known = true;
    }

    /// The compositor sent the modifiers, with the keyboard or without it.
    pub(super) fn told(&mut self) {
        self.known = true;
    }

    /// The keyboard left the app's surfaces.
    pub(super) fn left(&mut self) {
        self.known = false;
    }

    pub(super) fn known(self) -> bool {
        self.known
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

    #[test]
    fn a_list_s_keys_need_no_keymap_either() {
        assert_eq!(raw(UP), Some(Key::Up));
        assert_eq!(raw(DOWN), Some(Key::Down));
        assert_eq!(raw(TAB), Some(Key::Tab));
        assert_eq!(raw(PAGE_UP), Some(Key::PageUp));
        assert_eq!(raw(PAGE_DOWN), Some(Key::PageDown));
    }

    #[test]
    fn shift_is_unknown_until_the_keyboard_enters_or_the_compositor_says() {
        assert!(!Modifiers::default().known());
        let mut entered = Modifiers::default();
        entered.entered();
        assert!(entered.known());
        let mut told = Modifiers::default();
        told.told();
        assert!(told.known());
    }

    /// wl_keyboard.leave resets the modifiers to their defaults, which
    /// says nothing of the keys held after it.
    #[test]
    fn leaving_the_keyboard_forgets_shift() {
        let mut m = Modifiers::default();
        m.entered();
        m.told();
        m.left();
        assert!(!m.known());
        m.entered();
        assert!(m.known(), "until it enters again");
    }

    /// As the compositor may send them tied to the pointer, after the
    /// keyboard has left.
    #[test]
    fn modifiers_without_the_keyboard_tell_shift_until_the_next_modifiers() {
        let mut m = Modifiers::default();
        m.entered();
        m.left();
        m.told();
        assert!(m.known());
        m.told();
        assert!(m.known());
    }

    /// The keys f, n and p, Page Up and Page Down, and the keypad's 9 and 3
    /// as they are with Num Lock off, in xkb's text form, which needs none
    /// of xkeyboard-config's files. Each key's code is its evdev code plus
    /// 8.
    const LETTERS: &str = r#"xkb_keymap {
        xkb_keycodes {
            minimum = 8; maximum = 255;
            <AD10> = 33; <AC04> = 41; <AB06> = 57;
            <PGUP> = 112; <PGDN> = 117; <KP9> = 81; <KP3> = 89;
        };
        xkb_types {
            type "ONE_LEVEL" {
                modifiers = none;
                level_name[Level1] = "Any";
            };
            type "ALPHABETIC" {
                modifiers = Shift + Lock;
                map[Shift] = Level2;
                map[Lock] = Level2;
                level_name[Level1] = "Base";
                level_name[Level2] = "Caps";
            };
        };
        xkb_compatibility { };
        xkb_symbols {
            key <AD10> { type = "ALPHABETIC", [ p, P ] };
            key <AC04> { type = "ALPHABETIC", [ f, F ] };
            key <AB06> { type = "ALPHABETIC", [ n, N ] };
            key <PGUP> { [ Prior ] };
            key <PGDN> { [ Next ] };
            key <KP9> { [ KP_Prior ] };
            key <KP3> { [ KP_Next ] };
        };
    };"#;

    const KEY_P: u32 = 25;
    const KEY_F: u32 = 33;
    const KEY_N: u32 = 49;
    const KEY_KP9: u32 = 73;
    const KEY_KP3: u32 = 81;
    const KEY_PAGEUP: u32 = 104;
    const KEY_PAGEDOWN: u32 = 109;

    /// The masks of xkb's real modifiers, whose places every keymap shares.
    const SHIFT: u32 = 1 << 0;
    const LOCK: u32 = 1 << 1;
    const CONTROL: u32 = 1 << 2;

    /// `LETTERS` as a compositor sends a keymap, in a file of test `name`'s
    /// own, since `cargo test` runs the tests side by side in one process.
    /// `None` without libxkbcommon: the tests then pass without checking
    /// anything, and the desktop tests check Control with a letter instead.
    fn letters(name: &str) -> Option<Keymap> {
        if xkbcommon_option().is_none() {
            eprintln!("skipped: no libxkbcommon");
            return None;
        }
        let path = std::env::temp_dir().join(format!("engine-{name}-{}.xkb", std::process::id()));
        let mut text = LETTERS.as_bytes().to_vec();
        text.push(0);
        std::fs::write(&path, &text).unwrap();
        let file = File::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let keymap = Keymap::new(file.into(), text.len() as u32);
        Some(keymap.unwrap_or_else(|e| panic!("the keymap does not compile: {e}")))
    }

    /// One that a field ignores where it has no use for it, rather than
    /// the control character it would type.
    #[test]
    fn control_with_a_letter_is_its_own_key() {
        let Some(mut keymap) = letters("control-letter") else {
            return;
        };
        assert_eq!(keymap.press(KEY_F), [Key::Char('f')]);
        keymap.modifiers(CONTROL, 0, 0, 0);
        assert_eq!(keymap.press(KEY_F), [Key::Ctrl('f')]);
    }

    #[test]
    fn control_with_n_and_p_still_moves_through_a_list() {
        let Some(mut keymap) = letters("control-n-p") else {
            return;
        };
        keymap.modifiers(CONTROL, 0, 0, 0);
        assert_eq!(keymap.press(KEY_N), [Key::Down]);
        assert_eq!(keymap.press(KEY_P), [Key::Up]);
        keymap.modifiers(CONTROL | SHIFT, 0, 0, 0);
        assert_eq!(keymap.press(KEY_N), [Key::Down]);
        assert_eq!(keymap.press(KEY_P), [Key::Up]);
    }

    /// The keypad's too, its 9 and 3 as they are with Num Lock off, and
    /// with Control held as without.
    #[test]
    fn page_up_and_page_down_are_keys_of_their_own() {
        let Some(mut keymap) = letters("page-up-down") else {
            return;
        };
        for modifiers in [0, CONTROL] {
            keymap.modifiers(modifiers, 0, 0, 0);
            assert_eq!(keymap.press(KEY_PAGEUP), [Key::PageUp]);
            assert_eq!(keymap.press(KEY_PAGEDOWN), [Key::PageDown]);
            assert_eq!(keymap.press(KEY_KP9), [Key::PageUp]);
            assert_eq!(keymap.press(KEY_KP3), [Key::PageDown]);
        }
    }

    /// With Shift or Caps Lock, so that neither changes what the app is
    /// asked.
    #[test]
    fn a_capital_with_control_is_the_same_key() {
        let Some(mut keymap) = letters("control-capital") else {
            return;
        };
        keymap.modifiers(SHIFT, 0, 0, 0);
        assert_eq!(keymap.press(KEY_F), [Key::Char('F')]);
        keymap.modifiers(CONTROL | SHIFT, 0, 0, 0);
        assert_eq!(keymap.press(KEY_F), [Key::Ctrl('f')]);
        keymap.modifiers(CONTROL, 0, LOCK, 0);
        assert_eq!(keymap.press(KEY_F), [Key::Ctrl('f')]);
    }

    #[test]
    fn every_keysym_s_key_has_a_keysym_of_its_own() {
        for table in [KEYSYMS, CONTROL_KEYSYMS] {
            let mut syms: Vec<u32> = table.iter().map(|(s, _)| *s).collect();
            syms.sort_unstable();
            syms.dedup();
            assert_eq!(syms.len(), table.len());
        }
    }
}
