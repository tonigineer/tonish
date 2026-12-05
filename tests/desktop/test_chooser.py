"""The Choose button of a setting that names a folder, which asks
xdg-desktop-portal's file chooser, a stand-in of which answers on a
session bus of the desktop's own, and sets what it chose as the field
would."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest
from harness import session_bus, wait_for
from test_powermode import PYTHON
from test_settings_window import FOUND_ROW, click, find, opened, wait_for_changes

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None or PYTHON is None,
    reason="needs dbus-daemon and a Python with PyGObject",
)

STAND_IN = Path(__file__).resolve().parent / "portal.py"
# The Choose button at the end of the first row the search found, in the
# first column: 84 wide, ending 14 inside the group's end at 831.
CHOOSE = (775, FOUND_ROW)


def portal(desktop):
    """Starts the stand-in on a session bus of the desktop's own, answering
    with a folder of pictures of the desktop's, and waits until it has
    taken its name."""
    session_bus(desktop)
    asked = desktop.dir / "asked"
    pictures = desktop.dir / "kraken pictures"
    pictures.mkdir()
    daemon = subprocess.Popen(
        [PYTHON, str(STAND_IN), str(asked), str(pictures)],
        env=desktop.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(daemon.kill)
    desktop.ends.append(daemon.wait)
    assert wait_for(asked.exists, 5), "the stand-in did not start"


def test_a_folder_chosen_in_the_portal_s_chooser_is_set(desktops):
    """For a folder, from the one the setting names or the nearest one
    round it that exists, here the home folder, as the field would set it
    typed."""
    d = desktops(setup=portal)
    opened(d)
    find(d, "nzxt.pictures")
    click(d, *CHOOSE)
    chosen = d.dir / "kraken pictures"
    wait_for_changes(d, f'pictures = "{chosen}"')
    asked = json.loads((d.dir / "asked").read_text())
    assert asked["title"] == "Choose a folder", asked
    assert asked["directory"] is True, asked
    assert asked["accept_label"] == "Choose", asked
    assert asked["current_folder"] == d.env["HOME"], asked
