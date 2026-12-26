import re
import time

import pytest
from harness import OUTLINE, SURFACE, near

# The clock at the end of the bar along the top, 44 high, and its panel
# below it, 440 wide, which docks no nearer the bar's end than 1766.
ON_CLOCK = (1880, 22)
IN_PANEL = (1750, 300)
# The clock's hover, a badge as wide as what it says, today's date among it,
# hanging from the bar's edge at 44 down to 110. The clock is too near the
# bar's end for it to centre on, so its far side lies against the monitor's
# edge at 1920, and its concave corner curves out of the bar's edge 8 before
# its near side: just under the edge, above its text.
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
    # Its side is read from the screenshot, walked out from inside it along
    # a row under the corner and above its text, rather than taken as a
    # fixed pixel: the badge is as wide as today's date makes it.
    px = desktop.pixels()
    side = IN_HOVER[0]
    while side > 1600 and near(px.at(side - 1, 50), SURFACE):
        side -= 1
    assert side > 1600, "no side to the badge under the bar's edge"
    # From the bar's edge on, with no gap, and its concave corner filled
    # where the edge meets its side, but not a few pixels further along.
    desktop.assert_color((1880, 44), SURFACE)
    desktop.assert_color((side + 5, 44), SURFACE)
    desktop.assert_color((side - 3, 44), SURFACE)
    desktop.assert_color((side - 10, 46), SURFACE, present=False)


@pytest.mark.local
def test_an_outlined_badge_draws_its_line_round_it(desktop):
    desktop.configure("return { hover = { style = HoverStyle.Outlined, border = 3 } }")
    desktop.move(*ON_CLOCK)
    desktop.wait_for_color(IN_HOVER, SURFACE)
    desktop.wait_until_still()
    # Along its far side, outside what it holds, from 110 to 113, inside
    # which it is filled.
    desktop.assert_color((1800, 111), OUTLINE)
    desktop.assert_color((1800, 108), SURFACE)
    # Round its concave corner into the bar's edge: on the row under the
    # edge, the line curves away from the side, within the corner's 8. The
    # side is read from the screenshot, on a row where it runs straight
    # down, rather than taken as a fixed pixel, since the badge is as wide
    # as what the hover holds.
    px = desktop.pixels()
    sides = [x for x in range(1600, ON_CLOCK[0]) if near(px.at(x, 60), OUTLINE)]
    assert sides, "no side down from the edge"
    side = sides[0]
    corner = [x for x in range(side - 8, side) if near(px.at(x, 45), OUTLINE)]
    assert corner, f"no line left of the side at {side} under the edge"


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
