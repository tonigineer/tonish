"""Each test gets a headless sway of its own, with a fresh HOME, XDG folders
and runtime folder, so that tests cannot affect each other or the real
desktop. It has two 3840×2160 monitors at scale 2, so that bugs with several
monitors or with scaling show up.
"""

import array
import contextlib
import dataclasses
import datetime
import itertools
import json
import os
import shutil
import signal
import socket
import struct
import subprocess
import tempfile
import threading
import time
from pathlib import Path
from types import MappingProxyType

import pytest

ROOT = Path(__file__).resolve().parents[2]
# Linux's input-event-codes.h.
BTN_LEFT = 0x110
TONISH = Path(os.environ.get("TONISH", ROOT / "target/release/tonish"))
OUT = Path(__file__).resolve().parent / "out"
# As `Theme::builtin` has them, which no test's settings change.
SURFACE = (0x1C, 0x1C, 0x21)
PRIMARY = (0x99, 0x98, 0xB3)
OUTLINE = (0x66, 0x67, 0x6E)
# A window's colour light enough for a shadow over it to show.
LIGHT = (0xF0, 0xF0, 0xF0)
# A window's colour far from any tonish draws, so that a pixel of it is the
# window's alone. Its green of 0 can't be shaded: use LIGHT under a shadow.
MAGENTA = (0xFF, 0x00, 0xFF)
# The class of the settings' window, as `shell/window.rs` names it behind the
# engine's prefix: users' window rules match it, so a test that finds the
# window by it also holds the name still.
SETTINGS = "tonish-settings"

SWAY = """\
output HEADLESS-2 mode 3840x2160@{refresh}Hz scale 2 position 0 0
output HEADLESS-1 mode 3840x2160@{refresh}Hz scale 2 position 1920 0
default_border none
xwayland disable
exec sh -c 'printf %s "$WAYLAND_DISPLAY" > {dir}/display'
"""


def near(a, b, by=6):
    """Scaling blurs edges by a few steps, hence the tolerance."""
    return len(a) == len(b) and all(abs(x - y) <= by for x, y in zip(a, b, strict=True))


def shaded(pixel, ground, by=8):
    """Whether a shadow over `ground` leaves `pixel` darker in every
    channel, by more than the steps scaling blurs an edge by."""
    return all(p <= g - by for p, g in zip(pixel, ground, strict=True))


def clear_of_the_minute():
    """The clock draws the bar again at the turn of each minute, which a test
    that counts the bar's draws would count as its own: near the turn, this
    waits until it has passed."""
    second = datetime.datetime.now().second
    if second >= 55:
        time.sleep(61 - second)


def in_seconds(duration):
    """A Rust `Duration` as the log writes it, such as 1.5ms or 267.029µs."""
    number = duration.rstrip("nµms")
    unit = {"ns": 1e-9, "µs": 1e-6, "ms": 1e-3, "s": 1.0}[duration[len(number) :]]
    return float(number) * unit


def stamp(line):
    """The seconds since tonish started that a line of its log was written
    at."""
    return float(line.split()[0].removesuffix("s"))


def began(line):
    """When the engine began the frame a draw's line logs, in the log's
    seconds. The GPU's thread logs a frame once it is on the screen's way,
    which may be well after the engine made it: `waited` is the time it
    waited for the thread and `took` the time it took the engine and the
    thread together."""
    fields = dict(part.split("=", 1) for part in line.split() if "=" in part)
    spent = sum(in_seconds(fields[f]) for f in ("took", "waited") if f in fields)
    return stamp(line) - spent


def wait_for(cond, seconds=3.0, step=0.02):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if cond():
            return True
        time.sleep(step)
    return bool(cond())


# ── Wayland clients ───────────────────────────────────────────────────────────


def u32(*values):
    return struct.pack(f"<{len(values)}I", *values)


def string(text):
    raw = text.encode() + b"\0"
    return u32(len(raw)) + raw + b"\0" * (-len(raw) % 4)


class Client:
    """A Wayland client that speaks the wire protocol itself, for the input
    devices the headless seat lacks, which no packaged tool makes on their
    own."""

    def __init__(self, env):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.connect(str(Path(env["XDG_RUNTIME_DIR"]) / env["WAYLAND_DISPLAY"]))
        self.ids = itertools.count(2)
        self.data = b""
        self.registry = next(self.ids)
        self.request(1, 1, u32(self.registry))  # wl_display.get_registry
        self.globals = {}
        for sender, opcode, body in self.roundtrip():
            if sender == self.registry and opcode == 0:  # wl_registry.global
                name, length = struct.unpack_from("<2I", body)
                self.globals[body[8 : 8 + length - 1].decode()] = name

    def bind(self, interface, version):
        """wl_registry.bind: a new_id without an interface of its own carries
        the interface's name and version before the id."""
        new = next(self.ids)
        body = u32(self.globals[interface]) + string(interface) + u32(version, new)
        self.request(self.registry, 0, body)
        return new

    def request(self, sender, opcode, body, fds=()):
        message = u32(sender, (8 + len(body)) << 16 | opcode) + body
        ancillary = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", fds))]
        self.sock.sendmsg([message], ancillary if fds else [])

    def read(self):
        while True:
            if len(self.data) >= 8:
                sender, word = struct.unpack_from("<2I", self.data)
                size = word >> 16
                if len(self.data) >= size:
                    body, self.data = self.data[8:size], self.data[size:]
                    return sender, word & 0xFFFF, body
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("sway closed the connection")
            self.data += chunk

    def roundtrip(self):
        """The events up to the point where sway has handled every request
        sent so far."""
        done = next(self.ids)
        self.request(1, 0, u32(done))  # wl_display.sync
        while True:
            sender, opcode, body = self.read()
            if sender == 1 and opcode == 0:  # wl_display.error
                length = struct.unpack_from("<I", body, 8)[0]
                raise RuntimeError(body[12 : 12 + length - 1].decode())
            if sender == done:
                return
            yield sender, opcode, body

    def close(self):
        self.sock.close()


class VirtualPointer(Client):
    """A pointer for the headless seat, which has no input devices and so
    offers clients none: with it, tonish binds a pointer, and sway's
    `seat - cursor` commands reach tonish."""

    def __init__(self, env):
        super().__init__(env)
        manager = self.bind("zwlr_virtual_pointer_manager_v1", 1)
        self.device = next(self.ids)
        self.request(manager, 0, u32(0, self.device))  # for the default seat
        list(self.roundtrip())

    # The layout of the two monitors side by side, which absolute motion is
    # given in.
    LAYOUT = (3840, 1080)

    def move_to(self, x, y):
        """Motion of the device itself, which sway passes on while a button
        is held, as it does not for `seat - cursor set`, a warp."""
        w, h = self.LAYOUT
        self.request(
            self.device, 1, u32(0, round(x), round(y), w, h)
        )  # motion_absolute
        self.request(self.device, 4, b"")  # frame
        list(self.roundtrip())

    def button(self, code, pressed):
        """`code` as Linux numbers buttons, such as 0x110 for the left one."""
        self.request(self.device, 2, u32(0, code, 1 if pressed else 0))
        self.request(self.device, 4, b"")
        list(self.roundtrip())

    def scroll(self, pixels=0, notches=0):
        """Down, or up where negative: by `pixels`, as two fingers on a
        touchpad do, or by a wheel's `notches`, each the 15 pixels
        compositors pass a notch on as."""
        source, value = (1, pixels) if pixels else (0, notches * 15)  # finger, wheel
        self.request(self.device, 5, u32(source))  # axis_source
        fixed = struct.pack("<i", round(value * 256))
        if notches:
            # axis_discrete, vertical, with the notches counted
            self.request(self.device, 7, u32(0, 0) + fixed + struct.pack("<i", notches))
        else:
            self.request(self.device, 3, u32(0, 0) + fixed)  # axis, vertical
        self.request(self.device, 4, b"")  # frame
        list(self.roundtrip())


class VirtualKeyboard(Client):
    """A keyboard for the headless seat, with the standard evdev keymap, so
    that a key's code is Linux's own, which tonish reads without a layout.
    wtype uploads a keymap of its own instead, which numbers keys in the
    order it types them, so that tonish would read another key."""

    KEYMAP = (
        b"xkb_keymap {"
        b' xkb_keycodes { include "evdev" };'
        b' xkb_types { include "complete" };'
        b' xkb_compat { include "complete" };'
        b' xkb_symbols { include "pc+us" };'
        b" };\0"
    )
    # Linux's input-event-codes.h.
    KEYS = MappingProxyType(
        {
            "Escape": 1,
            "BackSpace": 14,
            "Tab": 15,
            "Return": 28,
            "Home": 102,
            "Up": 103,
            "Left": 105,
            "End": 107,
            "Down": 108,
            "Next": 109,
        }
    )
    # The characters a US layout types, by their key's code, and whether
    # with Shift: its rows from the digits down, from their first key.
    ROWS = (
        ("1234567890-=", "!@#$%^&*()_+", 2),
        ("qwertyuiop", "QWERTYUIOP", 16),
        ("asdfghjkl;", "ASDFGHJKL:", 30),
        ("zxcvbnm,./", "ZXCVBNM<>?", 44),
    )
    CHARS = MappingProxyType(
        {" ": (57, False)}
        | {
            c: (first + i, shift)
            for plain, shifted, first in ROWS
            for shift, keys in ((False, plain), (True, shifted))
            for i, c in enumerate(keys)
        }
    )
    # Shift's and Control's bits in the keymap's modifiers.
    SHIFT = 1
    CONTROL = 4

    def __init__(self, env):
        super().__init__(env)
        seat = self.bind("wl_seat", 1)
        manager = self.bind("zwp_virtual_keyboard_manager_v1", 1)
        self.device = next(self.ids)
        self.request(manager, 0, u32(seat, self.device))  # create_virtual_keyboard
        # A file without a name rather than a memfd, which uv's Python
        # builds lack.
        with tempfile.TemporaryFile() as keymap:
            keymap.write(self.KEYMAP)
            keymap.flush()
            # keymap, as XKB_V1, with its file passed alongside.
            body = u32(1, len(self.KEYMAP))
            self.request(self.device, 0, body, fds=[keymap.fileno()])
            list(self.roundtrip())

    def key(self, name, shift=False, control=False):
        code = self.KEYS[name] if name in self.KEYS else self.CHARS[name][0]
        self._press(code, shift, control)
        list(self.roundtrip())

    def type(self, text):
        for c in text:
            self._press(*self.CHARS[c])
        list(self.roundtrip())

    def hold(self, mods):
        """`mods` held from now on, such as `SHIFT`, or 0 for none."""
        self._modifiers(mods)
        list(self.roundtrip())

    def _press(self, code, shift, control=False):
        mods = (self.SHIFT if shift else 0) | (self.CONTROL if control else 0)
        if mods:
            self._modifiers(mods)
        for state in (1, 0):
            self.request(self.device, 1, u32(0, code, state))  # key
        if mods:
            self._modifiers(0)

    def _modifiers(self, mods):
        # Modifiers as the compositor passes them on, which is what tonish's
        # layout state reads, rather than as keys of their own.
        self.request(self.device, 2, u32(mods, 0, 0, 0))


class IdleNotification(Client):
    """The seat's idleness as an idle daemon such as swayidle hears of it,
    through ext-idle-notify: idle `timeout` milliseconds after the last
    input, unless an idle inhibitor holds it awake."""

    def __init__(self, env, timeout):
        super().__init__(env)
        seat = self.bind("wl_seat", 1)
        notifier = self.bind("ext_idle_notifier_v1", 1)
        self.notification = next(self.ids)
        # get_idle_notification, which honours inhibitors, as
        # get_input_idle_notification would not.
        self.request(notifier, 1, u32(self.notification, timeout, seat))
        list(self.roundtrip())

    def told(self, seconds):
        """What sway tells within `seconds`, in order: "idled" and
        "resumed"."""
        told = []
        deadline = time.monotonic() + seconds
        while (left := deadline - time.monotonic()) > 0:
            self.sock.settimeout(left)
            try:
                sender, opcode, _ = self.read()
            except TimeoutError:
                break
            if sender == self.notification:
                told.append(("idled", "resumed")[opcode])
        self.sock.settimeout(None)
        return told


# ── The desktop ───────────────────────────────────────────────────────────────


@dataclasses.dataclass(frozen=True)
class Pixels:
    """A screenshot, so that a test that reads several points takes one, and
    reads them all from one frame."""

    width: int
    data: bytes

    def row(self, y, x0, x1):
        return self.data[(y * self.width + x0) * 3 : (y * self.width + x1) * 3]

    def at(self, x, y):
        return tuple(self.row(y, x, x + 1))


class Desktop:
    def __init__(self, *args, hardware=False, program=TONISH, setup=None, refresh=60):
        """`args` go to tonish, such as `--disable-gpu`. With `hardware`,
        sway composites on this machine's GPU, which makes tonish draw on it
        too: EGL takes the GPU only from a compositor that shares buffers on
        it, and Mesa's software renderer otherwise. `program` is the tonish
        to run, a copy for a test that installs over it. `setup` is called
        with the desktop before tonish starts, for what tonish finds as it
        starts, such as `session_bus` or `stand_in`. `refresh` is the frames
        a second both monitors show, fewer for a test that tells draws paced
        by the frames from draws as fast as the machine can make them."""
        self.program = program
        self.gpu = "--disable-gpu" not in args
        self.dir = Path(tempfile.mkdtemp(prefix="tonish-test-"))
        self.pointer = None
        self.keyboard = None
        # What ends what `setup` started, which close() calls after tonish
        # and sway have ended.
        self.ends = []
        home, run = self.dir / "home", self.dir / "run"
        # The shipped settings have tonish set the NZXT devices it finds by
        # their presets, which would write to the cooler of the machine the
        # tests run on, and open the settings maximized, which the tests of
        # the window's modes ask for themselves: every other test opens them
        # as a normal window. In changes.luau, which the settings' window
        # keeps as it writes, rather than in config.luau, which tests
        # replace and which tonish only writes where there is none. Its
        # values are plain, as the window writes them: it runs without the
        # constants, and tonish leaves out a file that fails, and with it
        # the NZXT's control.
        (home / ".config" / "tonish").mkdir(parents=True)
        (home / ".config" / "tonish" / "changes.luau").write_text(
            'return { nzxt = { control = false }, settings = { window = "normal" } }\n'
        )
        run.mkdir(mode=0o700)
        # A tonish built for coverage writes its profile where
        # LLVM_PROFILE_FILE names, and without it into its working folder,
        # where the report never looks. Any other tonish ignores it.
        keep = ("PATH", "LANG", "USER", "LOGNAME", "LLVM_PROFILE_FILE")
        self.env = {k: v for k, v in os.environ.items() if k in keep}
        # GTK's colours set the desktop's light or dark preference through
        # gsettings, which keeps it in memory here: dconf would keep it in
        # the dconf of whoever runs the tests, whose service a test's
        # session bus starts with their environment.
        self.env.update(
            HOME=str(home),
            XDG_CONFIG_HOME=str(home / ".config"),
            XDG_RUNTIME_DIR=str(run),
            GSETTINGS_BACKEND="memory",
        )
        (self.dir / "sway.conf").write_text(SWAY.format(dir=self.dir, refresh=refresh))
        # sway refuses NVIDIA's driver unless told otherwise, and ignores
        # the flag on any other.
        gpu = ["--unsupported-gpu"] if hardware else []
        self.sway = subprocess.Popen(
            ["sway", *gpu, "-c", str(self.dir / "sway.conf")],
            env=dict(
                self.env,
                WLR_BACKENDS="headless",
                WLR_HEADLESS_OUTPUTS="2",
                WLR_LIBINPUT_NO_DEVICES="1",
                WLR_RENDERER="gles2" if hardware else "pixman",
            ),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        display = self.dir / "display"
        if not wait_for(lambda: display.exists() and display.read_text(), 10):
            self.close()
            raise RuntimeError("sway did not start")
        self.env["WAYLAND_DISPLAY"] = display.read_text()
        socks = list(run.glob(f"sway-ipc.*.{self.sway.pid}.sock"))
        self.env["SWAYSOCK"] = str(socks[0]) if socks else ""
        # Before tonish, as a real keyboard would be: sway gives the
        # keyboard to a popup's grab when the grab starts, and a keyboard
        # that appears later never learns of it, so its keys go elsewhere.
        self.keyboard = VirtualKeyboard(self.env)
        # Open for as long as tonish runs, which outlives any `with` here;
        # close() closes it.
        self.log = open(self.dir / "tonish.log", "w")  # noqa: SIM115
        # On sway's software renderer, EGL can only be Mesa's, which tonish
        # would otherwise leave out on a machine whose GPUs are all NVIDIA's.
        vendors = {}
        mesa = sorted(Path("/usr/share/glvnd/egl_vendor.d").glob("*mesa*.json"))
        if not hardware and mesa:
            vendors["__EGL_VENDOR_LIBRARY_FILENAMES"] = str(mesa[0])
        if setup is not None:
            setup(self)
        self.tonish = subprocess.Popen(
            [str(program), *args],
            env=dict(
                self.env,
                # The engine at debug, so that tests can count draws and a
                # failure shows them, unless TONISH_LOG asks for another
                # level, such as engine=trace for every pointer motion.
                TONISH_LOG=os.environ.get("TONISH_LOG", "engine=debug,info"),
                **vendors,
            ),
            stdout=self.log,
            stderr=subprocess.STDOUT,
        )

    @property
    def settings(self):
        return self.dir / "home" / ".config" / "tonish" / "config.luau"

    @property
    def socket(self):
        return self.dir / "run" / f"tonish-{self.env['WAYLAND_DISPLAY']}.sock"

    def run_tonish(self, *args):
        """A second tonish, such as `tonish msg quit`, beside the one running."""
        return subprocess.run(
            [str(TONISH), *args],
            env=self.env,
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )

    def msg(self, *args):
        """The answer to a `tonish msg` that must succeed: `run_tonish` for
        one that may fail."""
        sent = self.run_tonish("msg", *args)
        assert sent.returncode == 0, sent.stderr
        return sent.stdout.strip()

    def configure(self, text):
        """After `wait_for_panels`, so that the watch sees the write, and
        until tonish has read it, by the count of its reloads, since an
        earlier write in the same test logged the same line."""
        self.wait_for_panels()
        before = self.logged().count("settings changed")
        self.settings.write_text(text + "\n")
        assert wait_for(lambda: self.logged().count("settings changed") > before), (
            self.logged()
        )

    def wait_for_panels(self):
        """Once the panels reserve room, the engine is past setting up its socket
        and its watch, so a message or an edit from here on cannot be missed."""

        def up(rooms):
            return len(rooms) == 2 and all(y > 0 or x > 0 for x, y, w, h in rooms)

        assert wait_for(lambda: up(self.workspaces())), (
            f"room for windows: {self.workspaces()}"
        )

    def workspaces(self):
        """Relative to each monitor, because sway reports positions in the layout of all of them."""
        run = lambda what: json.loads(
            subprocess.run(
                ["swaymsg", "-t", what, "-r"],
                env=self.env,
                capture_output=True,
                text=True,
                check=False,
            ).stdout
            or "[]"
        )
        at = {o["name"]: o["rect"] for o in run("get_outputs")}
        out = []
        for w in run("get_workspaces"):
            r, o = w["rect"], at.get(w["output"], {"x": 0, "y": 0})
            out.append((r["x"] - o["x"], r["y"] - o["y"], r["width"], r["height"]))
        return out

    def wait_for_workspaces(self, want):
        """In either order, since a message that acts on one monitor can't
        tell which sway lists first."""
        assert wait_for(lambda: sorted(self.workspaces()) == sorted(want)), (
            f"room for windows: {self.workspaces()}, wanted {want}"
        )

    def wait_for_exit(self, status=0):
        """A clean one, with 0, unless the test expects another."""
        assert wait_for(lambda: self.tonish.poll() is not None), "tonish still runs"
        assert self.tonish.returncode == status, self.logged()

    def end_sway(self):
        """Killed, as a compositor ends when it crashes, rather than ended:
        tonish must then end on its own, with 1 and the reason, and without
        leaving its socket file behind."""
        self.sway.kill()
        self.sway.wait(5)
        self.wait_for_exit(1)
        logged = self.logged()
        assert "tonish: lost the connection to the compositor" in logged, logged
        assert not self.socket.exists(), "the socket file was left behind"

    @contextlib.contextmanager
    def sway_stopped(self):
        """sway stopped, as a busy compositor falls behind: what tonish sends
        meanwhile waits in sway's socket, and sway handles it in order once
        it goes on, so that its answers come after all of it. Nothing in the
        `with` can wait for sway's answer, as `workspaces` does, which would
        wait for ever."""
        self.sway.send_signal(signal.SIGSTOP)
        try:
            yield
        finally:
            self.sway.send_signal(signal.SIGCONT)

    def _grim(self, *args, box=None):
        where = ["-g", "{},{} {}x{}".format(*box)] if box else ["-o", "HEADLESS-2"]
        return subprocess.run(
            ["grim", *where, *args],
            env=self.env,
            capture_output=True,
            check=False,
        ).stdout

    def pixels(self, scale=1, box=None):
        """Captured at scale 1, so that tests address pixels in logical
        coordinates, or at another, such as the monitor's 2, for what lies
        between two logical pixels. `box`, as (x, y, width, height), captures
        that part of the layout alone, addressed from its corner: grim takes
        a fifth of a second to scale a whole monitor down to 1, and up to
        half a second under load, against a hundredth for a pixel, which
        comes out the same."""
        ppm = self._grim("-s", str(scale), "-t", "ppm", "-", box=box)
        if not ppm.startswith(b"P6"):
            return Pixels(0, b"")
        _, rest = ppm.split(b"\n", 1)
        size, rest = rest.split(b"\n", 1)
        _, rest = rest.split(b"\n", 1)  # grim always writes 255 as the maximum value
        return Pixels(int(size.split()[0]), rest)

    def at(self, x, y):
        return self.pixels(box=(x, y, 1, 1)).at(0, 0)

    def open_window(self, color, at=(960, 540)):
        """A terminal's window, filled with `color`, as (r, g, b), from foot
        or kitty, whichever is installed, since sway brings no app of its
        own; skips the test without either. `at` is a point the window
        covers once sway has placed it, where its colour shows."""
        hex_color = "".join(f"{c:02x}" for c in color)
        if shutil.which("foot"):
            # foot 1.28 removed `[colors]`, which 1.26 replaced with
            # `[colors-dark]`, the one a foot without a theme set shows;
            # given the old name, it shows its own background.
            command = f"foot -o colors-dark.background={hex_color}"
        elif shutil.which("kitty"):
            command = (
                f"kitty --config NONE -o background=#{hex_color}"
                " -o linux_display_server=wayland"
            )
        else:
            pytest.skip("needs foot or kitty for a window")
        self.swaymsg("exec", command)
        self.wait_for_color(at, color, seconds=15)

    def window(self, app_id):
        """The window of class `app_id` as sway's tree has it, which holds a
        window once it has drawn its first frame; None while there is none."""
        return self._node(lambda node: node.get("app_id") == app_id)

    def focused(self):
        """The window sway has focused, as its tree has it, for windows of
        one class, told apart by where they are; None while none is."""
        return self._node(lambda node: node.get("focused") and node.get("app_id"))

    def _node(self, wanted):
        tree = subprocess.run(
            ["swaymsg", "-t", "get_tree", "-r"],
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        ).stdout
        nodes = [json.loads(tree or "{}")]
        while nodes:
            node = nodes.pop()
            if wanted(node):
                return node
            nodes += node.get("nodes", []) + node.get("floating_nodes", [])
        return None

    def within(self, app_id, x, y):
        """Where `x`, `y` from the top-left corner of what the window of
        class `app_id` draws are in the layout, wherever sway has put the
        window: tiled, floating, or under a title bar, should sway be set
        to draw one, which is no part of what the window draws."""
        node = self.window(app_id)
        assert node is not None, f"no window {app_id}"
        rect, inner = node["rect"], node["window_rect"]
        return rect["x"] + inner["x"] + x, rect["y"] + inner["y"] + y

    def open_settings(self, at=(800, 20)):
        """A right-click on the bar at `at`, which on the shipped bar of
        the left monitor is clear of its widgets, and the settings' window
        ready for a click or a key. With the GPU, only once it has started
        or failed, so that the window opens on it or on the CPU for good:
        opened before, it moves to the GPU as the GPU starts, in a frame that
        can come well after the window has looked still. The bars' draws
        can't tell, since with a frame they stay on the CPU."""
        self.wait_for_panels()
        if self.gpu:
            settled = ("GPU started", "cannot use the GPU")
            assert wait_for(lambda: any(s in self.logged() for s in settled)), (
                self.logged()
            )
        seen = len(self.logged())
        self.click(*at, "BTN_RIGHT")
        self.settings_ready(seen)

    def settings_ready(self, seen=0):
        """Until the settings' window is there, has the keyboard, which sway
        gives a new window a moment after it shows, so that a key before
        that goes elsewhere, and is drawn at the size sway gave it: its
        first frame is at a size of its own. `seen` is how much of the log
        was there before the settings were asked for, where a window before
        this one logged the same."""
        assert wait_for(lambda: self.window(SETTINGS) is not None), self.logged()
        entered = "keyboard entered on=Some(Window)"
        assert wait_for(lambda: entered in self.logged()[seen:]), self.logged()
        size = self.window(SETTINGS)["window_rect"]
        self.settings_sized(size["width"], size["height"], seen)

    def settings_sized(self, width, height, seen=0):
        """Until the settings' window has heard, after `seen` of the log,
        that it is `width` by `height`, and has drawn itself at that size
        and come to rest, which is the size a click then lands in."""
        told = f"window configured size=({width}, {height})"

        def drawn():
            log = self.logged()[seen:]
            at = log.rfind(told)
            return at >= 0 and self.drew_lines("window", text=log[at:])

        assert wait_for(drawn), self.logged()
        self.wait_until_still("window")

    def wait_for_color(self, point, color, present=True, seconds=3.0):
        """A failure names the pixel this saw last, rather than one from a new
        screenshot, which may show another frame."""
        pixel = None

        def shows():
            nonlocal pixel
            pixel = self.at(*point)
            return near(pixel, color) == present

        missed = "not near" if present else "near"
        assert wait_for(shows, seconds), f"at {point}: {pixel}, {missed} {color}"

    def assert_color(self, point, color, present=True):
        self.wait_for_color(point, color, present, seconds=0)

    def covered(self, box, color):
        """Whether every pixel in `box`, from its left and top to its right
        and bottom, is `color`: for what draws differently from one machine
        to another, such as an icon from the icon theme, which shows in
        some pixel there but no one pixel can be named."""
        x0, y0, x1, y1 = box
        px = self.pixels(box=(x0, y0, x1 - x0, y1 - y0))
        return all(
            near(px.at(x - x0, y - y0), color)
            for y in range(y0, y1)
            for x in range(x0, x1)
        )

    def drew_lines(self, surface=None, on=None, gpu_thread=False, text=None):
        """The draws in the log, or in `text`, a part of it: of every surface
        or of one, such as "0" for the bar, "popup" or "window", and drawn
        `on` "cpu" or "gpu". With `gpu_thread`, only those the GPU's thread
        shows, without the frames drawn into shared memory."""
        parts = ["engine::gles: drew monitor=" if gpu_thread else "drew monitor="]
        if surface is not None:
            parts.append(f" surface={surface} ")
        if on is not None:
            parts.append(f" on={on} ")
        lines = (self.logged() if text is None else text).splitlines()
        return [line for line in lines if all(part in line for part in parts)]

    def draws(self, surface=None):
        return len(self.drew_lines(surface))

    def drawing(self, surface, since):
        """Seconds from the first of the surface's draws after its `since`th
        to its last: how long an animation ran, which a count of its frames
        can't tell on a runner that draws fewer of them a second."""
        stamps = [stamp(line) for line in self.drew_lines(surface)[since:]]
        return stamps[-1] - stamps[0] if stamps else 0.0

    def still(self, surface="popup"):
        """Whether the surface draws nothing for 0.5 s, longer than any pause
        between two of its frames: with four tests at once on four cores, a
        panel opening paused 0.315 s between two."""
        before = self.draws(surface)
        time.sleep(0.5)
        return self.draws(surface) == before

    def wait_until_still(self, surface="popup", seconds=3.0):
        assert wait_for(lambda: self.still(surface), seconds), self.logged()

    def memory(self):
        """tonish's anonymous memory in kB, `RssAnon`, which holds what it
        loads, such as fonts' faces, and leaves out the shared memory it
        draws into and the files it maps."""
        status = Path(f"/proc/{self.tonish.pid}/status").read_text()
        line = next(line for line in status.splitlines() if line.startswith("RssAnon:"))
        return int(line.split()[1])

    def fontconfig(self, *args):
        """What a fontconfig tool, such as `fc-list`, answers in the desktop's
        environment, as tonish sees the fonts: its fresh `HOME` has none of
        the user's own."""
        return subprocess.run(
            args, env=self.env, capture_output=True, text=True, check=False
        ).stdout

    def hide_hud(self):
        """The figures in the top left corner change with every run and cover
        what is under them, which tests of how panels look must not see."""
        assert self.msg("hud") == "hidden"

    def swaymsg(self, *args):
        subprocess.run(
            ["swaymsg", *args], env=self.env, capture_output=True, check=True
        )

    def _pointer(self):
        if self.pointer is None:
            self.pointer = VirtualPointer(self.env)
            self.wait_for_log("pointer added")
        return self.pointer

    def click(self, x, y, button):
        """At `x`, `y` in the layout's logical pixels, with a button as Linux
        names it, such as BTN_RIGHT."""
        self._pointer()
        self.swaymsg("seat", "-", "cursor", "set", str(x), str(y))
        self.swaymsg("seat", "-", "cursor", "press", button)
        self.swaymsg("seat", "-", "cursor", "release", button)

    def move(self, x, y):
        """Moves the pointer to `x`, `y` without a button, as a hand does,
        which a warp does not: sway tells no surface of a warp."""
        self._pointer().move_to(x, y)

    def scroll(self, x, y, pixels=0, notches=0):
        """With the pointer moved to `x`, `y` first, which a scroll goes to
        the surface under, as `VirtualPointer.scroll` scrolls."""
        pointer = self._pointer()
        pointer.move_to(x, y)
        pointer.scroll(pixels, notches)

    def drag(self, points, seconds=0.5):
        """Presses the left button at the first point, moves through the
        others in even steps over `seconds`, and lets go at the last."""
        pointer = self._pointer()
        pointer.move_to(*points[0])
        pointer.button(BTN_LEFT, True)
        for x, y in points[1:]:
            time.sleep(seconds / max(len(points) - 1, 1))
            pointer.move_to(x, y)
        pointer.button(BTN_LEFT, False)

    def key(self, name, shift=False, control=False):
        """A key by its xkb name, such as Escape, or by the character it
        types on a US layout, pressed and let go, with Shift held where
        `shift` and Control where `control`."""
        self.keyboard.key(name, shift, control)

    def type(self, text):
        """`text` typed on a US layout, Shift held for the characters that
        need it."""
        self.keyboard.type(text)

    @contextlib.contextmanager
    def holding_shift(self):
        """Shift held, without a key, for what the pointer does meanwhile,
        as a hand holds it while it turns the wheel."""
        self.keyboard.hold(VirtualKeyboard.SHIFT)
        try:
            yield
        finally:
            self.keyboard.hold(0)

    def wait_for_gpu(self):
        """Until the GPU has taken over the bars of both monitors, which it
        does with a draw of each. The bars' own draws, since the figures in
        the corner draw on the GPU too, and may get there first, and each
        monitor's, since one bar can draw twice on the GPU before the other's
        first: the GPU's thread draws only a surface's latest frame, in the
        order those came, so where both bars draw again while it compiles its
        shader at its first draw, the second bar's take-over gives way to its
        new frame, which comes after the first bar's."""

        def monitors():
            return {
                line.split("monitor=")[1].split()[0]
                for line in self.drew_lines("0", on="gpu")
            }

        assert wait_for(lambda: len(monitors()) >= 2), self.logged()

    def shot(self, name):
        OUT.mkdir(exist_ok=True)
        self._grim("-s", "0.5", str(OUT / f"{name}.png"))

    def logged(self):
        self.log.flush()
        return (self.dir / "tonish.log").read_text()

    def wait_for_log(self, text, count=None, seconds=3.0):
        """With `count`, until the log holds `text` exactly that many times,
        since a test that counts, such as the grabs of one popup, would miss
        one too many otherwise."""

        def held():
            log = self.logged()
            return text in log if count is None else log.count(text) == count

        assert wait_for(held, seconds), self.logged()

    def assert_not_logged(self, text, seconds):
        """Watching for `seconds`, since tonish logs what it does some time
        after what makes it do it."""
        assert not wait_for(lambda: text in self.logged(), seconds), self.logged()

    def bus_has(self, name):
        """Whether `name` has an owner on the session bus `session_bus` made."""
        asked = subprocess.run(
            [
                "dbus-send",
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus.NameHasOwner",
                f"string:{name}",
            ],
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )
        return "boolean true" in asked.stdout

    def close(self):
        for device in (self.pointer, self.keyboard):
            if device is not None:
                device.close()
        for p in (getattr(self, "tonish", None), self.sway):
            if p is not None and p.poll() is None:
                p.terminate()
                try:
                    p.wait(5)
                except subprocess.TimeoutExpired:
                    p.kill()
        for end in self.ends:
            end()
        if hasattr(self, "log"):
            self.log.close()
        shutil.rmtree(self.dir, ignore_errors=True)


# ── What tonish finds as it starts ────────────────────────────────────────────


def session_bus(desktop):
    """A D-Bus session bus of the desktop's own, for what tonish serves on
    one, such as the tray's watcher: the fresh runtime folder has none."""
    path = desktop.dir / "run" / "bus"
    address = f"unix:path={path}"
    bus = subprocess.Popen(
        ["dbus-daemon", "--session", "--nofork", "--nopidfile", f"--address={address}"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(bus.kill)
    desktop.ends.append(bus.wait)
    desktop.env["DBUS_SESSION_BUS_ADDRESS"] = address
    assert wait_for(path.exists), "the session bus did not start"


def system_bus(desktop):
    """A D-Bus bus of the desktop's own that tonish takes for the system's,
    for a stand-in of a system service such as power-profiles-daemon:
    without it, tonish asks the machine's own, which a test must never
    switch."""
    path = desktop.dir / "run" / "system_bus"
    address = f"unix:path={path}"
    bus = subprocess.Popen(
        ["dbus-daemon", "--session", "--nofork", "--nopidfile", f"--address={address}"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(bus.kill)
    desktop.ends.append(bus.wait)
    desktop.env["DBUS_SYSTEM_BUS_ADDRESS"] = address
    assert wait_for(path.exists), "the system bus did not start"


def stand_in(desktop, name, script):
    """Program `name` first on tonish's PATH, as the shell script `script`,
    in place of the system's, which a test can't count on, or which would
    act on the machine."""
    folder = desktop.dir / "bin"
    folder.mkdir(exist_ok=True)
    program = folder / name
    program.write_text("#!/bin/sh\n" + script)
    program.chmod(0o755)
    if not desktop.env["PATH"].startswith(f"{folder}:"):
        desktop.env["PATH"] = f"{folder}:{desktop.env['PATH']}"


class Hyprland:
    """Hyprland's two sockets, as far as tonish needs them to follow it:
    every request answered with an empty list, and events held open
    without one."""

    SIGNATURE = "tonish-test"

    def __init__(self, run):
        folder = run / "hypr" / self.SIGNATURE
        folder.mkdir(parents=True)
        self.held = []
        self.requests = self._listen(folder / ".socket.sock")
        self.events = self._listen(folder / ".socket2.sock")
        threading.Thread(target=self._answer, daemon=True).start()
        threading.Thread(target=self._hold, daemon=True).start()

    @staticmethod
    def _listen(path):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.bind(str(path))
        s.listen()
        return s

    def _answer(self):
        while True:
            try:
                connection, _ = self.requests.accept()
            except OSError:
                return
            with connection:
                connection.recv(4096)
                connection.sendall(b"[]")

    def _hold(self):
        while True:
            try:
                connection, _ = self.events.accept()
            except OSError:
                return
            self.held.append(connection)

    def close(self):
        # Shut down before closed, which alone leaves a thread in accept.
        for s in (self.requests, self.events, *self.held):
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            s.close()


def hyprland(desktop):
    """tonish in Hyprland, as far as its environment and sockets go."""
    desktop.ends.append(Hyprland(desktop.dir / "run").close)
    desktop.env["HYPRLAND_INSTANCE_SIGNATURE"] = Hyprland.SIGNATURE
