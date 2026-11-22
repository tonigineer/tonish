import re
import time

import pytest
from harness import OUTLINE, SURFACE

# The clock at the end of the bar along the top, 44 high, and its panel
# below it, 280 wide, which docks no nearer the bar's end than 1766.
ON_CLOCK = (1880, 22)
IN_PANEL = (1750, 300)
# The clock's hover, a badge from 1723 to 1912 hanging from the bar's edge
# at 44 down to 110, its concave corners curving out of the edge 8 either
# side of it: just under the edge, above its text.
IN_HOVER = (1850, 47)


def on_the_left_monitor(desktop):
    """Messages open a widget's panel on the monitor the pointer was last
    on: this one, where the screenshots are."""
    desktop.drag([(900, 20), (901, 20)], seconds=0.05)


def test_the_clock_tells_the_time_it_shows(desktop):
    desktop.wait_for_panels()
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d:\d\d", told), told


def test_a_click_on_the_clock_opens_its_panel_and_another_closes_it(desktop):
    desktop.wait_for_panels()
    desktop.assert_color(IN_PANEL, SURFACE, present=False)
    desktop.click(*ON_CLOCK, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    desktop.click(*ON_CLOCK, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)


def test_messages_open_toggle_and_close_its_panel(desktop):
    desktop.wait_for_panels()
    on_the_left_monitor(desktop)
    desktop.msg("clock", "open")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    assert desktop.msg("clock", "toggle") == "closed"
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)
    assert desktop.msg("clock", "toggle") == "opened"
    desktop.wait_for_color(IN_PANEL, SURFACE)
    desktop.msg("clock", "close")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)


def test_resting_on_the_clock_shows_its_hover_until_the_pointer_leaves(desktop):
    desktop.wait_for_panels()
    desktop.assert_color(IN_HOVER, SURFACE, present=False)
    desktop.move(*ON_CLOCK)
    desktop.wait_for_color(IN_HOVER, SURFACE)
    desktop.assert_color(IN_PANEL, SURFACE, present=False)
    desktop.move(900, 20)
    desktop.wait_for_color(IN_HOVER, SURFACE, present=False)


@pytest.mark.local
def test_resting_on_the_clock_hangs_a_badge_from_the_bar(desktop):
    desktop.wait_for_panels()
    desktop.move(*ON_CLOCK)
    desktop.wait_for_color(IN_HOVER, SURFACE)
    desktop.wait_until_still()
    # From the bar's edge on, with no gap, and its concave corner filled
    # where the edge meets its side, but not a few pixels further along.
    desktop.assert_color((1880, 44), SURFACE)
    desktop.assert_color((1720, 44), SURFACE)
    desktop.assert_color((1705, 46), SURFACE, present=False)


@pytest.mark.local
def test_an_outlined_badge_draws_its_line_round_it(desktop):
    desktop.configure("return { hover = { style = HoverStyle.Outlined, border = 3 } }")
    desktop.move(*ON_CLOCK)
    desktop.wait_for_color(IN_HOVER, SURFACE)
    desktop.wait_until_still()
    # Along its far side, from 107 to 110, inside which it is filled, and
    # round its concave corner, 8 round (1715, 52), into the bar's edge.
    desktop.assert_color((1800, 108), OUTLINE)
    desktop.assert_color((1800, 104), SURFACE)
    desktop.assert_color((1721, 45), OUTLINE)


def test_a_click_on_the_clock_opens_its_panel_in_its_hover_s_place(desktop):
    desktop.wait_for_panels()
    desktop.move(*ON_CLOCK)
    desktop.wait_for_color(IN_HOVER, SURFACE)
    desktop.click(*ON_CLOCK, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    assert desktop.logged().count("popup opened") == 1, desktop.logged()
    desktop.click(*ON_CLOCK, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)


def test_with_seconds_the_bar_is_drawn_every_second(desktop):
    desktop.configure('return { clock = { format = "{:%H:%M:%S}" } }')
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d:\d\d:\d\d", told), told
    # The bar is surface 0 of each monitor: a draw at every second's turn,
    # which comes twice at the least in the 2.5 s this waits.
    before = desktop.draws("0")
    time.sleep(2.5)
    assert desktop.draws("0") - before >= 4, desktop.logged()


def test_its_panel_draws_its_text_on_the_gpu(desktop):
    desktop.wait_for_panels()
    desktop.wait_for_gpu()
    on_the_left_monitor(desktop)
    desktop.msg("clock", "open")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    # The GPU's thread draws a scene it has no form for on the CPU, and
    # says so.
    popup = desktop.drew_lines("popup", gpu_thread=True)
    assert popup, desktop.logged()
    assert all("on=gpu" in line for line in popup), "\n".join(popup)
