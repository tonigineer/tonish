"""The system, the GPU and the disks widgets: their figures from this
machine, and their panels from the bar."""

import re

from harness import wait_for

STATS = 'return { widgets = { right = { "system", "gpu", "clock" } } }'
DISKS = 'return { widgets = { right = { "disks", "clock" } } }'
# The system alone in the middle of the bar along the top, 44 high, and its
# panel below it, 440 wide, centred on it: from 740 to 1180. Its graph's
# frame is 20 in from either side and from 74 to 142 down the panel.
SYSTEM = 'return { widgets = { left = {}, center = { "system" }, right = {} } }'
ON_SYSTEM = (960, 22)
ON_GRAPH = (960, 44 + 108)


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


def test_neither_widget_reads_anything_without_a_bar_that_holds_it(desktop):
    desktop.wait_for_panels()
    sent = desktop.run_tonish("msg", "system")
    assert sent.returncode == 1
    assert "there is no system on the bar" in sent.stderr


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
