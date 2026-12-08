use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use smithay_client_toolkit::seat::pointer::{
    AxisScroll, PointerData, PointerEvent, PointerEventKind, PointerHandler,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::{delegate_pointer, delegate_seat};
use tracing::{debug, trace, warn};
use wayland_client::protocol::{wl_keyboard, wl_pointer, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use super::{Engine, keys};
use crate::app::{Button, Cursor, Key, On, Scroll};

/// What a wheel's notch scrolls, in the pixels compositors pass on, as
/// libinput turns a notch into 15 degrees.
const NOTCH: f64 = 15.0;

/// Linux's input-event-codes.h, which wl_pointer sends.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

pub(crate) struct Pointer {
    seat: wl_seat::WlSeat,
    wl: wl_pointer::WlPointer,
    shape: Option<WpCursorShapeDeviceV1>,
    /// The serial of the pointer's last entry into a surface, which a
    /// change of cursor has to name, and the cursor shown since.
    entered: Option<(u32, Cursor)>,
    /// The surface of its last entry or motion, and where it was on it in
    /// the compositor's logical pixels, before the app's zoom.
    last: Option<(On, (f64, f64))>,
}

impl Pointer {
    /// Only when it changes: the compositor redraws the cursor for every
    /// request, and the pointer moves far more often than the cursor does.
    fn show(&mut self, cursor: Cursor) {
        let (Some(device), Some((serial, shown))) = (&self.shape, &mut self.entered) else {
            return;
        };
        if *shown == cursor {
            return;
        }
        *shown = cursor;
        device.set_shape(
            *serial,
            match cursor {
                Cursor::Default => Shape::Default,
                Cursor::Pointer => Shape::Pointer,
                Cursor::Grab => Shape::Grab,
                Cursor::Grabbing => Shape::Grabbing,
            },
        );
    }
}

impl Engine {
    /// The app's surface the pointer is on. The grab's surface takes the
    /// pointer for the popup, and lies exactly over it, so that a position
    /// on one is the same on the other.
    fn on(&self, wl: &wl_surface::WlSurface) -> Option<On> {
        if let Some(g) = self.grab.as_ref().filter(|g| g.popup.wl_surface() == wl) {
            return Some(On::Popup(g.output));
        }
        Some(self.on_of(self.target_of(wl)?))
    }

    /// Where `pointer`, entering `wl` at `at` on it, is, in the
    /// compositor's logical pixels, or none where the entry says nothing of
    /// that.
    ///
    /// As the grab starts, Hyprland gives the pointer to the grab's surface,
    /// at (0, 0) while it has no buffer, which the engine's has none of
    /// until its first configure
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/managers/SeatManager.cpp#L645-L677>),
    /// wherever the pointer is. sway enters a surface only once it has a
    /// buffer.
    fn entered_at(
        &self,
        pointer: &wl_pointer::WlPointer,
        wl: &wl_surface::WlSurface,
        at: (f64, f64),
    ) -> Option<(f64, f64)> {
        let Some(g) = self.grab.as_ref().filter(|g| g.popup.wl_surface() == wl) else {
            return Some(at);
        };
        let Some(spec) = self.spec(g.output) else {
            return Some(at);
        };
        let parent = On::Surface(spec.parent.0, spec.parent.1);
        let last = (self.pointers.iter())
            .find(|p| &p.wl == pointer)
            .and_then(|p| p.last)
            .filter(|&(on, _)| on == parent)
            .map(|(_, at)| at);
        grab_entry(at, g.mapped, g.pressed, last, spec.parent_at)
    }
}

/// Where an entry at `at` into the grab's surface is, where `last` is the
/// pointer's last place on the surface the grab hangs from, and `parent_at`
/// that surface's place on the grab's, all in the compositor's logical
/// pixels, or none where it says nothing of that. Only an entry before the
/// grab's surface has a buffer changes: the compositor can't have placed
/// that one where the pointer is. A grab a press took starts with the
/// pointer where the press left it. One the keyboard took starts with the
/// pointer anywhere, and `last` may be from long before, so the app hears
/// of the pointer only once it moves.
fn grab_entry(
    at: (f64, f64),
    mapped: bool,
    pressed: bool,
    last: Option<(f64, f64)>,
    parent_at: (i32, i32),
) -> Option<(f64, f64)> {
    match last {
        _ if mapped => Some(at),
        _ if !pressed => None,
        Some((x, y)) => Some((x + f64::from(parent_at.0), y + f64::from(parent_at.1))),
        None => Some(at),
    }
}

impl SeatHandler for Engine {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => match self.seat_state.get_pointer(qh, &seat) {
                Ok(wl) => {
                    let shape = self
                        .cursor_shapes
                        .as_ref()
                        .map(|m| m.get_shape_device(&wl, qh));
                    self.pointers.push(Pointer {
                        seat,
                        wl,
                        shape,
                        entered: None,
                        last: None,
                    });
                    debug!("pointer added");
                }
                Err(e) => warn!("cannot use the pointer, so clicks do nothing: {e}"),
            },
            // Raw, without sctk's keyboard, which links xkbcommon rather
            // than loads it.
            Capability::Keyboard => {
                let keyboard = seat.get_keyboard(qh, ());
                self.keyboards.push((seat, keyboard));
                debug!("keyboard added");
            }
            _ => {}
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => self.pointers.retain(|p| {
                if p.seat != seat {
                    return true;
                }
                if let Some(shape) = &p.shape {
                    shape.destroy();
                }
                p.wl.release();
                false
            }),
            Capability::Keyboard => self.keyboards.retain(|(s, keyboard)| {
                if *s != seat {
                    return true;
                }
                keyboard.release();
                false
            }),
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for Engine {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let button = |code| match code {
            BTN_LEFT => Button::Left,
            BTN_RIGHT => Button::Right,
            BTN_MIDDLE => Button::Middle,
            other => Button::Other(other),
        };
        for event in events {
            let mut on = self.on(&event.surface);
            let mut position = event.position;
            if let PointerEventKind::Enter { .. } = event.kind {
                match self.entered_at(pointer, &event.surface, event.position) {
                    Some(at) => position = at,
                    None => {
                        trace!("dropped an entry into the grab before it has a buffer");
                        on = None;
                    }
                }
            }
            // On its box, which the app knows the surface by. The pointer's
            // `last` place is kept on it too, since the grab's entry adds
            // the box's place on the popup to it.
            if let Some(on) = on {
                position = self.on_box(on, position);
            }
            if matches!(
                event.kind,
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. }
            ) && let Some(p) = self.pointers.iter_mut().find(|p| &p.wl == pointer)
            {
                p.last = on.map(|on| (on, position));
            }
            let zoom = on.map_or(1.0, |on| self.zoom(on));
            let at = (position.0 as f32 / zoom, position.1 as f32 / zoom);
            match event.kind {
                // The compositor leaves the cursor to the client over its
                // surfaces, and shows whatever it last had without this.
                PointerEventKind::Enter { serial } => {
                    if let Some(p) = self.pointers.iter_mut().find(|p| &p.wl == pointer) {
                        // Not what it showed elsewhere, so that the first
                        // `show` sets it.
                        p.entered = Some((serial, Cursor::Grabbing));
                        p.show(Cursor::Default);
                    }
                    // Where it comes in is where it is, as a motion would
                    // tell, which a pointer that comes in and rests there
                    // sends none of.
                    if let Some(on) = on {
                        trace!(on = ?on, at = ?at, "entered");
                        self.app.moved(on, at);
                    }
                }
                PointerEventKind::Press {
                    button: code,
                    serial,
                    ..
                } => {
                    if let Some(data) = pointer.data::<PointerData>() {
                        self.pressed = Some((data.seat().clone(), serial));
                        self.pressed_now = true;
                    }
                    let Some(on) = on else {
                        continue;
                    };
                    debug!(on = ?on, at = ?at, button = ?button(code), "pressed");
                    self.app.pressed(on, at, button(code));
                }
                PointerEventKind::Release { button: code, .. } => {
                    if let Some(on) = on {
                        trace!(on = ?on, at = ?at, button = ?button(code), "released");
                        self.app.released(on, at, button(code));
                    }
                }
                // While a button is held, the surface it was pressed on gets
                // the motion even outside it, so that a drag goes on.
                PointerEventKind::Motion { .. } => {
                    if let Some(on) = on {
                        trace!(on = ?on, at = ?at, "moved");
                        self.app.moved(on, at);
                    }
                }
                PointerEventKind::Axis {
                    vertical, source, ..
                } => {
                    if let Some(on) = on
                        && let Some(scroll) = scroll(&vertical, source, zoom)
                    {
                        let shift = self.shift();
                        trace!(on = ?on, at = ?at, scroll = ?scroll, shift = ?shift, "scrolled");
                        self.app.scrolled(on, at, scroll, shift);
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if let Some(on) = on {
                        trace!(on = ?on, "left");
                        self.app.left(on);
                    }
                }
            }
            if let Some(on) = on
                && !matches!(event.kind, PointerEventKind::Leave { .. })
            {
                let cursor = self.app.cursor(on, at);
                if let Some(p) = self.pointers.iter_mut().find(|p| &p.wl == pointer) {
                    p.show(cursor);
                }
            }
        }
    }
}

/// A wheel's notches, or a touchpad's pixels in the app's, which a
/// compositor older than wl_seat 5 sends without naming their source; a
/// wheel then says how many notches it turned.
fn scroll(axis: &AxisScroll, source: Option<wl_pointer::AxisSource>, zoom: f32) -> Option<Scroll> {
    if axis.absolute == 0.0 {
        return None;
    }
    let wheel = match source {
        Some(source) => matches!(
            source,
            wl_pointer::AxisSource::Wheel | wl_pointer::AxisSource::WheelTilt
        ),
        None => axis.discrete != 0,
    };
    Some(if wheel {
        Scroll::Steps((axis.absolute / NOTCH) as f32)
    } else {
        Scroll::Pixels(axis.absolute as f32 / zoom)
    })
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Engine {
    fn event(
        engine: &mut Self,
        keyboard: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => match keys::Keymap::new(fd, size) {
                Ok(keymap) => engine.keymap = Some(keymap),
                Err(e) => {
                    engine.keymap = None;
                    warn!("keys type nothing, as without a layout: {e}");
                }
            },
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                engine.modifiers.told();
                if let Some(k) = &mut engine.keymap {
                    k.modifiers(mods_depressed, mods_latched, mods_locked, group);
                }
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                engine.repeat_info = (rate, delay);
            }
            wl_keyboard::Event::Key {
                serial,
                key,
                state: WEnum::Value(state),
                ..
            } => {
                // A keyboard repeats the last key pressed, until it is let go.
                let pressed = state == wl_keyboard::KeyState::Pressed;
                if pressed || engine.repeating.is_some_and(|(code, _)| code == key) {
                    engine.stop_repeat();
                }
                if !pressed {
                    return;
                }
                engine.keyboard_event(keyboard, serial);
                let (keys, repeats) = match &engine.keymap {
                    Some(k) => (k.press(key), k.repeats(key)),
                    None => (keys::raw(key).into_iter().collect(), false),
                };
                // A key for a surface that went as it was typed is no one's.
                let Some(on) = engine.keys_on else {
                    trace!("dropped a key typed on no surface");
                    return;
                };
                for &k in &keys {
                    debug!(on = ?on, key = ?k, "key");
                    engine.app.key(on, k);
                }
                if repeats && !keys.is_empty() {
                    engine.repeat(key, on, keys);
                }
            }
            wl_keyboard::Event::Enter {
                serial, surface, ..
            } => {
                engine.keyboard_event(keyboard, serial);
                engine.modifiers.entered();
                engine.keys_on = engine.on(&surface);
                debug!(on = ?engine.keys_on, "keyboard entered");
            }
            wl_keyboard::Event::Leave { .. } => {
                engine.modifiers.left();
                engine.keys_on = None;
                engine.stop_repeat();
            }
            _ => {}
        }
    }
}

impl Engine {
    /// The keyboard's event with `serial`, which a grab may name: xdg-shell
    /// takes a key press for one, and a popup that takes the keyboard as it
    /// maps has its entry before its grab starts.
    fn keyboard_event(&mut self, keyboard: &wl_keyboard::WlKeyboard, serial: u32) {
        if let Some((seat, _)) = self.keyboards.iter().find(|(_, k)| k == keyboard) {
            self.keyed = Some((seat.clone(), serial));
        }
    }

    /// Whether Shift is held, or none where the engine can't know: while
    /// no surface of the app has the keyboard and the compositor tells no
    /// modifiers, or without libxkbcommon, which names them.
    fn shift(&self) -> Option<bool> {
        let keymap = self.keymap.as_ref().filter(|_| self.modifiers.known())?;
        Some(keymap.shift())
    }

    /// The keys pressed on `on` with evdev code `code` again while it is
    /// held, as the compositor's rate of repeat has it: after its delay,
    /// then that many times a second. A rate of 0 repeats none.
    fn repeat(&mut self, code: u32, on: On, keys: Vec<Key>) {
        let (rate, delay) = self.repeat_info;
        if rate <= 0 {
            return;
        }
        let every = Duration::from_secs_f64(1.0 / rate as f64);
        let first = Duration::from_millis(delay.max(0) as u64);
        let timer =
            self.handle
                .insert_source(Timer::from_duration(first), move |_, _, e: &mut Engine| {
                    for &k in &keys {
                        e.app.key(on, k);
                    }
                    TimeoutAction::ToDuration(every)
                });
        match timer {
            Ok(token) => self.repeating = Some((code, token)),
            Err(e) => warn!("cannot repeat a held key: {e}"),
        }
    }

    fn stop_repeat(&mut self) {
        if let Some((_, token)) = self.repeating.take() {
            self.handle.remove(token);
        }
    }
}

delegate_seat!(Engine);
delegate_pointer!(Engine);

#[cfg(test)]
mod tests {
    use super::super::zoom;
    use super::*;
    use crate::app::{OutputId, PopupSpec, SurfaceId};

    fn axis(absolute: f64, discrete: i32) -> AxisScroll {
        AxisScroll {
            absolute,
            discrete,
            ..AxisScroll::default()
        }
    }

    #[test]
    fn a_wheel_scrolls_in_notches_and_a_touchpad_in_the_app_s_pixels() {
        let wheel = Some(wl_pointer::AxisSource::Wheel);
        let finger = Some(wl_pointer::AxisSource::Finger);
        assert_eq!(scroll(&axis(30.0, 2), wheel, 1.5), Some(Scroll::Steps(2.0)));
        assert_eq!(
            scroll(&axis(-7.5, 0), wheel, 1.0),
            Some(Scroll::Steps(-0.5))
        );
        assert_eq!(
            scroll(&axis(12.0, 0), finger, 1.5),
            Some(Scroll::Pixels(8.0))
        );
        assert_eq!(scroll(&axis(15.0, 1), None, 1.0), Some(Scroll::Steps(1.0)));
        assert_eq!(
            scroll(&axis(15.0, 0), None, 1.0),
            Some(Scroll::Pixels(15.0))
        );
        assert_eq!(scroll(&axis(0.0, 0), finger, 1.0), None);
    }

    /// Where Hyprland enters the grab's surface while it has no buffer.
    const CORNER: (f64, f64) = (-0.0058, -0.0058);

    /// The grab's surface over a whole monitor 1422 by 800 in the app's
    /// pixels, from its top left corner, with the bar it hangs from 5 in
    /// from the left and 4 down, in the compositor's logical pixels at a
    /// zoom of 1.35, as the engine wants it.
    fn zoomed() -> PopupSpec {
        let spec = PopupSpec {
            parent: (OutputId(1), SurfaceId(0)),
            at: (0, 0),
            size: (1422, 800),
            grab: true,
            on_demand: false,
            input: vec![(0, 0, 1422, 800)],
            parent_at: (5, 4),
        };
        zoom::popup(spec, 1.35)
    }

    #[test]
    fn an_entry_into_a_grab_a_press_took_before_it_maps_is_where_the_pointer_was_on_the_bar() {
        let on_bar = (165.36, 9.02);
        let entry = grab_entry(CORNER, false, true, Some(on_bar), zoomed().parent_at);
        // The bar's corner, rounded at the zoom as the compositor places
        // the bar.
        assert_eq!(entry, Some((on_bar.0 + 7.0, on_bar.1 + 5.0)));
    }

    /// Opened from a key, the pointer may be anywhere, and its last place
    /// on the bar from long before.
    #[test]
    fn an_entry_into_a_grab_the_keyboard_took_before_it_maps_is_dropped() {
        let parent_at = zoomed().parent_at;
        assert_eq!(
            grab_entry(CORNER, false, false, Some((10.0, 9.0)), parent_at),
            None
        );
        assert_eq!(grab_entry(CORNER, false, false, None, parent_at), None);
    }

    #[test]
    fn an_entry_into_the_grab_once_it_maps_keeps_its_own_position() {
        let at = (172.4, 14.0);
        for pressed in [true, false] {
            assert_eq!(
                grab_entry(at, true, pressed, Some((10.0, 9.0)), zoomed().parent_at),
                Some(at)
            );
        }
    }

    #[test]
    fn with_the_pointer_last_elsewhere_the_entry_keeps_its_own_position() {
        let entry = grab_entry(CORNER, false, true, None, zoomed().parent_at);
        assert_eq!(entry, Some(CORNER));
    }
}
