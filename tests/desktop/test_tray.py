"""The tray, which serves the apps' icons on the session's bus."""

import shutil

import pytest
from harness import session_bus, wait_for

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None, reason="needs dbus-daemon"
)

WATCHER = "org.kde.StatusNotifierWatcher"
TRAY = 'return { widgets = { left = {}, center = {}, right = { "tray", "clock" } } }'
NO_TRAY = 'return { widgets = { left = {}, center = {}, right = { "clock" } } }'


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
