import re
import signal
from pathlib import Path

from harness import hyprland

# A line of tonish's log: the seconds since it started, and the level.
LOGGED = re.compile(r"^\s*\d+\.\d+s\s+(TRACE|DEBUG|INFO|WARN|ERROR) ")
# SIGINT's and SIGTERM's bits in a mask of signals.
QUITS = 1 << (signal.SIGINT - 1) | 1 << (signal.SIGTERM - 1)


def ended_cleanly(desktop):
    desktop.wait_for_exit()
    assert not desktop.socket.exists(), "the socket file was left behind"
    # The panels' room, given back.
    desktop.wait_for_workspaces([(0, 0, 1920, 1080)] * 2)


def test_msg_quit_ends_tonish(desktop):
    desktop.wait_for_panels()
    desktop.msg("quit")
    # msg returns only once tonish has shut down, so the socket is gone now.
    assert not desktop.socket.exists(), "msg quit returned before tonish ended"
    ended_cleanly(desktop)
    again = desktop.run_tonish("msg", "quit")
    assert again.returncode == 1
    assert "no tonish answers" in again.stderr


def test_ctrl_c_ends_tonish_cleanly(desktop):
    desktop.wait_for_panels()
    desktop.tonish.send_signal(signal.SIGINT)
    ended_cleanly(desktop)


def test_tonish_ends_when_its_compositor_does(desktops):
    # Without the GPU's thread, which test_gpu.py's twin of this has.
    d = desktops("--disable-gpu")
    d.wait_for_panels()
    d.end_sway()
    # The Wayland libraries' own words on the lost connection, as lines of
    # the log rather than bare beside it.
    lines = d.logged().splitlines()
    bare = [line for line in lines if not LOGGED.match(line)]
    assert bare == [line for line in bare if line.startswith("tonish: ")], bare
    libraries = re.compile(r" ERROR (wayland_backend|calloop_wayland_source)")
    assert any(libraries.search(line) for line in lines), lines[-5:]


def blocked(task):
    """The signals thread `task` of /proc blocks, as a mask."""
    status = (task / "status").read_text().splitlines()
    return int(next(s for s in status if s.startswith("SigBlk:")).split()[1], 16)


def test_sigterm_ends_tonish_cleanly_where_it_follows_hyprland(desktops):
    d = desktops(setup=hyprland)
    d.wait_for_panels()
    d.wait_for_log("following Hyprland's monitors and workspaces")
    # Every thread leaves the two to the engine's signalfd: one that took
    # them would end tonish at once, by their default action.
    for task in Path(f"/proc/{d.tonish.pid}/task").iterdir():
        name = (task / "comm").read_text().strip()
        assert blocked(task) & QUITS == QUITS, name
    d.tonish.send_signal(signal.SIGTERM)
    ended_cleanly(d)
