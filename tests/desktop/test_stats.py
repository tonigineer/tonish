"""The system, the GPU and the disks widgets: their figures from this
machine, and their panels from the bar."""

import re
import time

import pytest
from harness import SURFACE, near, wait_for

STATS = 'return { widgets = { right = { "system", "gpu", "clock" } } }'
DISKS = 'return { widgets = { right = { "disks", "clock" } } }'
# The system alone in the middle of the bar along the top, 44 high, and its
# panel below it, 440 wide, centred on it: from 740 to 1180. Its graph's
# frame is 20 in from either side and from 74 to 142 down the panel.
SYSTEM = 'return { widgets = { left = {}, center = { "system" }, right = {} } }'
ON_SYSTEM = (960, 22)
ON_GRAPH = (960, 44 + 108)
# The disks alone in the same place, the first drive's line 200 down their
# panel, level with the button back of a page turned to from it.
DISKS_ALONE = 'return { widgets = { left = {}, center = { "disks" }, right = {} } }'
ON_DISKS = (960, 22)
ON_FIRST_DRIVE = (800, 44 + 200)
ON_BACK = (771, 44 + 200)


def test_the_system_tells_its_cpu_and_memory_once_it_has_read_them_twice(desktop):
    desktop.configure(STATS)
    figures = re.compile(r"cpu \d+% mem \d+%")
    assert wait_for(lambda: figures.fullmatch(desktop.msg("system")), 5), desktop.msg(
        "system"
    )


def test_the_gpu_tells_its_figures_or_that_it_has_none(desktop):
    desktop.configure(STATS)
    # NVIDIA's or amdgpu's figures where this machine has either, and
    # otherwise, as on CI's runners, none.
    told = re.compile(r"gpu \d+% vram \d+%|no figures")
    assert wait_for(lambda: told.fullmatch(desktop.msg("gpu")), 5), desktop.msg("gpu")


def test_a_message_opens_the_system_s_panel_and_closes_it(desktop):
    desktop.configure(STATS)
    assert desktop.msg("system", "toggle") == "opened"
    desktop.wait_for_log("popup opened")
    assert desktop.msg("system", "toggle") == "closed"
    desktop.wait_for_log("popup closed")


def test_the_disks_tell_their_fullest_filesystem_and_busiest_drive(desktop):
    desktop.configure(DISKS)
    # The filesystems on this machine's drives, or, in a container without
    # drives, none.
    told = re.compile(r"disk \d+% i/o \d+%|no disks")
    assert wait_for(lambda: told.fullmatch(desktop.msg("disks")), 5), desktop.msg(
        "disks"
    )


def test_a_message_opens_the_disks_panel_and_closes_it(desktop):
    desktop.configure(DISKS)
    assert desktop.msg("disks", "toggle") == "opened"
    desktop.wait_for_log("popup opened")
    assert desktop.msg("disks", "toggle") == "closed"
    desktop.wait_for_log("popup closed")


def test_the_system_reads_nothing_without_a_bar_or_its_panel(desktop):
    """Two of its readings a second apart, which it would have taken by
    then, until a message opens its panel without the widget on the bar."""
    desktop.wait_for_panels()
    time.sleep(2.5)
    assert desktop.msg("system") == "reading"
    assert desktop.msg("system", "open") == ""
    figures = re.compile(r"cpu \d+% mem \d+%")
    assert wait_for(lambda: figures.fullmatch(desktop.msg("system")), 5), desktop.msg(
        "system"
    )


def test_shift_and_the_wheel_zoom_the_system_s_graph(desktops, monkeypatch):
    # The zoom's lines, which are the graph's module's.
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::widgets::graph=debug,info")
    desktop = desktops()
    desktop.configure(SYSTEM)
    desktop.click(*ON_SYSTEM, "BTN_LEFT")
    # The keyboard, and with it the modifiers, which say Shift isn't held.
    desktop.wait_for_log("popup grabbed")
    desktop.wait_for_log("keyboard entered")
    desktop.scroll(*ON_GRAPH, notches=-1)
    desktop.assert_not_logged("graph zoomed", seconds=0.5)
    with desktop.holding_shift():
        desktop.scroll(*ON_GRAPH, notches=-1)
    desktop.wait_for_log("graph zoomed")
    assert "widget=system" in desktop.logged(), desktop.logged()


def card_bottom(desktop):
    """Where the disks' card ends down the monitor, by its fill a few pixels
    in from its left side, where nothing is drawn on it."""
    px = desktop.pixels()
    filled = [y for y in range(44, 1080) if near(px.at(746, y), SURFACE)]
    return filled[-1] if filled else None


def settled_bottom(desktop):
    """Where the card ends once two screenshots a moment apart agree: its
    graph slides on, so the panel is never still."""
    seen = []

    def settled():
        seen.append(card_bottom(desktop))
        return len(seen) > 1 and seen[-1] is not None and seen[-1] == seen[-2]

    assert wait_for(settled, step=0.1), seen
    return seen[-1]


def test_a_click_on_a_drive_resizes_the_panel_to_what_it_holds(desktop):
    desktop.configure(DISKS_ALONE)
    told = re.compile(r"disk \d+% i/o \d+%|no disks")
    assert wait_for(lambda: told.fullmatch(desktop.msg("disks")), 5)
    if desktop.msg("disks") == "no disks":
        pytest.skip("no filesystem on a drive here, as in a container")
    desktop.click(*ON_DISKS, "BTN_LEFT")
    desktop.wait_for_log("popup opened")
    drives = settled_bottom(desktop)
    # The count fills the pie in as it goes, and the card follows its lines.
    desktop.click(*ON_FIRST_DRIVE, "BTN_LEFT")
    assert wait_for(lambda: card_bottom(desktop) not in (drives, None)), drives
    desktop.click(*ON_BACK, "BTN_LEFT")
    assert wait_for(lambda: card_bottom(desktop) == drives), drives
