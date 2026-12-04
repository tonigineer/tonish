"""The power mode's panel switching power-profiles-daemon, a stand-in of
which answers on a system bus of the desktop's own."""

import shutil
import subprocess
from pathlib import Path

import pytest
from harness import system_bus, wait_for


def gio_python():
    """A Python with PyGObject for the stand-in, which uv's lacks: the
    system's, where it has one."""
    for python in ("/usr/bin/python3", shutil.which("python3")):
        if python is None:
            continue
        check = [python, "-c", "import gi; gi.require_version('Gio', '2.0')"]
        if subprocess.run(check, capture_output=True, check=False).returncode == 0:
            return python
    return None


PYTHON = gio_python()

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None or PYTHON is None,
    reason="needs dbus-daemon and a Python with PyGObject",
)

STAND_IN = Path(__file__).resolve().parent / "power_profiles.py"
# The power mode alone in the middle of the bar along the top, 44 high, on
# the left monitor, and its panel hanging from the bar's edge under it, 300
# wide, from 810 to 1110: the slider's stops 54 in from either side and in
# its middle, and its track 118 under the bar's edge.
BAR = (
    'return { widgets = { left = {}, center = { "powermode" }, right = { "clock" } } }'
)
ON_WIDGET = (960, 22)
TRACK = 44 + 118
SAVER = (864, TRACK)
PERFORMANCE = (1056, TRACK)


def power_profiles(desktop):
    """The stand-in on a system bus of the desktop's own, until it has taken
    its name."""
    system_bus(desktop)
    switched = desktop.dir / "switched"
    daemon = subprocess.Popen(
        [PYTHON, str(STAND_IN), str(switched)],
        env=desktop.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(daemon.kill)
    desktop.ends.append(daemon.wait)
    assert wait_for(switched.exists, 5), "the stand-in did not start"


def switched(desktop):
    """The modes the stand-in was switched to, in order."""
    return (desktop.dir / "switched").read_text().split()


def test_a_click_on_a_stop_switches_the_mode(desktops):
    """And the widget's message names the mode the daemon then signals."""
    d = desktops(setup=power_profiles)
    d.configure(BAR)
    d.wait_for_log("power mode service found")
    assert d.msg("powermode") == "balanced"
    d.click(*ON_WIDGET, "BTN_LEFT")
    d.wait_until_still()
    d.click(*PERFORMANCE, "BTN_LEFT")
    assert wait_for(lambda: switched(d) == ["performance"]), switched(d)
    assert wait_for(lambda: d.msg("powermode") == "performance")
    d.wait_until_still()
    d.click(*SAVER, "BTN_LEFT")
    assert wait_for(lambda: switched(d) == ["performance", "power-saver"]), switched(d)
    assert wait_for(lambda: d.msg("powermode") == "power-saver")
