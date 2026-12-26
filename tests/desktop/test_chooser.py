"""The + after the NZXT screen's cells, which asks xdg-desktop-portal's
file chooser for pictures, a stand-in of which answers on a session bus of
the desktop's own, and adds every one it chose to the list."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest
from harness import session_bus, wait_for
from test_powermode import PYTHON
from test_settings_window import click, find, opened, wait_for_changes

pytestmark = pytest.mark.skipif(
    shutil.which("dbus-daemon") is None or PYTHON is None,
    reason="needs dbus-daemon and a Python with PyGObject",
)

STAND_IN = Path(__file__).resolve().parent / "portal.py"
# The middle of the + cell, the third after the liquid's and black's with no
# pictures yet: 64 square, 8 apart, from 591 across in the column, which
# starts 578 across in a window this wide, under the two lines of the row's
# words.
PLUS = (767, 132)
# What the stand-in answers, in the order chosen, a GIF before a still.
CHOSEN = ("kraken pictures/b.gif", "kraken pictures/a.png")


def portal(desktop):
    """Starts the stand-in on a session bus of the desktop's own, answering
    with two pictures of the desktop's, and waits until it has taken its
    name."""
    session_bus(desktop)
    asked = desktop.dir / "asked"
    (desktop.dir / "kraken pictures").mkdir()
    daemon = subprocess.Popen(
        [PYTHON, str(STAND_IN), str(asked), *(str(desktop.dir / c) for c in CHOSEN)],
        env=desktop.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    desktop.ends.append(daemon.kill)
    desktop.ends.append(daemon.wait)
    assert wait_for(asked.exists, 5), "the stand-in did not start"


def test_pictures_chosen_in_the_portal_s_chooser_join_the_list(desktops):
    """Several at once, in the order chosen, from a chooser for PNGs, JPEGs
    and GIFs."""
    d = desktops(setup=portal)
    opened(d)
    find(d, "screen.show")
    click(d, *PLUS)
    files = ", ".join(f'"{d.dir / c}"' for c in CHOSEN)
    wait_for_changes(d, f"pictures = {{ {files} }}")
    asked = json.loads((d.dir / "asked").read_text())
    # The window's handle from xdg-foreign, which sway exports.
    assert asked["parent"].startswith("wayland:"), asked
    assert asked["title"] == "Add pictures", asked
    assert asked["multiple"] is True, asked
    assert asked["directory"] is False, asked
    assert asked["accept_label"] == "Add", asked
    kinds = ["image/png", "image/jpeg", "image/gif"]
    assert asked["filters"] == [["Pictures", kinds]], asked
