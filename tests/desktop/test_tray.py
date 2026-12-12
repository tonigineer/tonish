"""The tray, which serves the apps' icons on the session's bus."""

import shutil
import subprocess
from pathlib import Path

import pytest
from harness import near, session_bus, wait_for
from test_powermode import PYTHON

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None, reason="needs dbus-daemon"
)

WATCHER = "org.kde.StatusNotifierWatcher"
TRAY = 'return { widgets = { left = {}, center = {}, right = { "tray", "clock" } } }'
NO_TRAY = 'return { widgets = { left = {}, center = {}, right = { "clock" } } }'
# The apps' own icons, so that the stand-in's magenta shows rather than a
# letter on a tile, which it would get for want of a logo.
OWN_ICONS = """return { tray = { app_icons = TrayLook.Own },
    widgets = { left = {}, center = {}, right = { "tray", "clock" } } }"""
STAND_IN = Path(__file__).resolve().parent / "tray_app.py"
MAGENTA = (255, 0, 255)
# The middle of the first entry's row in the menu, under the bar's edge at
# 44: the menu's padding of 8, the switch's row of 32, the line under it
# of 13, and half a row.
FIRST_ENTRY = 44 + 8 + 32 + 13 + 16


def test_the_tray_lets_its_watcher_name_go_at_rest(desktops):
    d = desktops(setup=session_bus)
    d.wait_for_panels()
    assert not d.bus_has(WATCHER), "no bar holds the tray as shipped"
    d.configure(TRAY)
    d.wait_for_log("tray watcher started")
    assert wait_for(lambda: d.bus_has(WATCHER))
    d.configure(NO_TRAY)
    d.wait_for_log("tray let go")
    assert wait_for(lambda: not d.bus_has(WATCHER)), "for another bar to take"
    d.configure(TRAY)
    d.wait_for_log("tray watcher started", count=2)
    assert wait_for(lambda: d.bus_has(WATCHER))


def asked(desktop):
    """What the stand-in app was asked, in order."""
    return (desktop.dir / "asked").read_text().splitlines()


def icon(desktop):
    """The middle of the stand-in's magenta icon on the bar, or None."""
    pixels = desktop.pixels()
    found = [
        (x, y)
        for y in range(44)
        for x in range(960, 1920)
        if near(pixels.at(x, y), MAGENTA, by=8)
    ]
    if not found:
        return None
    xs, ys = [x for x, _ in found], [y for _, y in found]
    return (min(xs) + max(xs)) // 2, (min(ys) + max(ys)) // 2


@pytest.mark.skipif(PYTHON is None, reason="needs a Python with PyGObject")
def test_an_app_s_icon_and_menu_come_over_the_bus_and_its_entry_hears_a_click(
    desktops,
):
    """The app registers by its bus name; its icon is its own pixels at the
    largest size that is whole; its menu, which it fills in once told it is
    about to show, opens at a right-click on the icon; and a click on an
    entry tells the app."""
    d = desktops(setup=session_bus)
    d.wait_for_panels()
    d.configure(OWN_ICONS)
    assert wait_for(lambda: d.bus_has(WATCHER))
    app = subprocess.Popen(
        [PYTHON, str(STAND_IN), str(d.dir / "asked")],
        env=d.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    d.ends.append(app.kill)
    d.ends.append(app.wait)
    assert wait_for((d.dir / "asked").exists, 5), "the stand-in did not start"
    assert wait_for(lambda: icon(d) is not None), "no magenta icon on the bar"
    x, y = icon(d)
    d.click(x, y, "BTN_RIGHT")
    assert wait_for(lambda: "layout of 3" in asked(d)), asked(d)
    assert asked(d).index("about to show") < asked(d).index("layout of 3")
    d.wait_until_still()
    d.click(x, FIRST_ENTRY, "BTN_LEFT")
    assert wait_for(lambda: "clicked 1" in asked(d)), asked(d)
