"""The player, which shows and controls what other programs play over MPRIS:
stand-ins play on a session bus of the desktop's own."""

import shutil
import subprocess
import time
from pathlib import Path

import pytest
from harness import near, session_bus, wait_for
from test_powermode import PYTHON

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None or PYTHON is None,
    reason="needs dbus-daemon and a Python with PyGObject",
)

STAND_IN = Path(__file__).resolve().parent / "player_app.py"
BAR = 'return { widgets = { left = {}, center = { "player" }, right = { "clock" } } }'
MAGENTA = (255, 0, 255)
# The middle of the bar along the top of the left monitor, 44 high, where
# the cover is.
MIDDLE = (930, 0, 60, 44)


def play(desktop, name, *args):
    """A stand-in that plays as `name`, once it is on the bus."""
    asked = desktop.dir / name
    app = subprocess.Popen(
        [PYTHON, str(STAND_IN), name, str(asked), *args],
        env=desktop.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(app.kill)
    desktop.ends.append(app.wait)
    assert wait_for(asked.exists, 5), f"{name} did not start"
    return app


def asked(desktop, name):
    """What the stand-in `name` was asked, in order."""
    return (desktop.dir / name).read_text().splitlines()


def cover(desktop):
    """The middle of the magenta cover on the bar, or None."""
    x0, y0, wide, high = MIDDLE
    pixels = desktop.pixels(box=MIDDLE)
    found = [
        (x0 + x, y0 + y)
        for y in range(high)
        for x in range(wide)
        if near(pixels.at(x, y), MAGENTA, by=8)
    ]
    return found[len(found) // 2] if found else None


def test_a_player_s_cover_shows_on_the_bar_and_goes_with_it(desktops):
    """And `tonish msg player` names its song for as long."""
    d = desktops(setup=session_bus)
    d.configure(BAR)
    assert cover(d) is None
    app = play(d, "one")
    assert wait_for(lambda: cover(d) is not None), "no cover on the bar"
    assert d.msg("player") == "Song of one, playing"
    app.kill()
    assert wait_for(lambda: cover(d) is None), "the cover stayed"
    assert d.msg("player") == "nothing plays"


def test_a_middle_click_on_the_cover_pauses_the_player(desktops):
    """Which the player says itself, and its cover fades with it."""
    d = desktops(setup=session_bus)
    d.configure(BAR)
    play(d, "one")
    assert wait_for(lambda: cover(d) is not None), "no cover on the bar"
    d.click(*cover(d), "BTN_MIDDLE")
    assert wait_for(lambda: asked(d, "one") == ["PlayPause"]), asked(d, "one")
    assert wait_for(lambda: d.msg("player") == "Song of one, paused")
    assert wait_for(lambda: cover(d) is None), "as bright as while it played"


def test_a_hung_player_holds_nothing_up(desktops):
    """One that took its name and answers nothing: the other's song shows,
    and a message and a click get through at once."""
    d = desktops(setup=session_bus)
    d.wait_for_panels()
    play(d, "hung", "--hung")
    play(d, "one")
    d.configure(BAR)
    assert wait_for(lambda: cover(d) is not None), "no cover on the bar"
    began = time.monotonic()
    assert d.msg("player") == "Song of one, playing"
    assert time.monotonic() - began < 0.4, "the answer waited for the hung one"
    d.click(*cover(d), "BTN_MIDDLE")
    assert wait_for(lambda: asked(d, "one") == ["PlayPause"]), asked(d, "one")
