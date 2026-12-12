import time

import pytest
from harness import LIGHT, SURFACE, clear_of_the_minute, shaded, wait_for


def test_msg_redraw_draws_every_panel_once_more(desktop):
    desktop.wait_for_panels()
    # The GPU's draws when it takes over must not count as the redraw's.
    desktop.wait_for_gpu()
    # The OS widget draws the bars again every 0.1 s until its logo arrives
    # from the icons' thread, which on a slow machine is after the GPU has
    # taken over.
    desktop.wait_until_still("0")
    # The bars only: the figures in the corner draw on their own.
    clear_of_the_minute()
    before = desktop.draws("0")
    desktop.msg("redraw")
    assert wait_for(lambda: desktop.draws("0") == before + 2), (
        f"{desktop.draws('0') - before} draws after msg redraw, not one per monitor"
    )
    time.sleep(0.2)
    assert desktop.draws("0") == before + 2, "more than one draw per monitor"


@pytest.mark.local
def test_the_bar_is_44_px_high(desktop):
    desktop.wait_for_workspaces([(0, 44, 1920, 1080 - 44)] * 2)


@pytest.mark.local
def test_the_bar_is_drawn_with_the_os_logo_at_its_start(desktop):
    desktop.wait_for_color((200, 22), SURFACE)
    # The OS's logo, 18 across, its middle 8 + 15 in: this machine's
    # distribution's, from the icon theme, or a ring and a dot without one,
    # either way over the bar there.
    assert wait_for(lambda: not desktop.covered((14, 13, 33, 32), SURFACE))
    # Below the bar's 44 px, right of the figures in the corner, which start
    # below it too.
    desktop.assert_color((600, 60), SURFACE, present=False)


@pytest.mark.local
def test_the_bar_casts_its_shadow(desktop):
    """Onto the window under it, darker just below the bar at 44 than the
    window, as at strength 0 it would not be, and gone 11 below it."""
    desktop.wait_for_panels()
    desktop.open_window(LIGHT)
    shot = desktop.pixels()
    pixel = shot.at(960, 46)
    assert shaded(pixel, LIGHT), pixel
    assert shot.at(960, 56) == LIGHT


def test_a_click_on_the_bar_s_shadow_reaches_the_window_under_it(desktop):
    """Two windows side by side under the band below the bar, the right
    one focused: a click on the band over the left one, below the clock,
    focuses that window, and opens no panel."""
    desktop.configure(
        'return { widgets = { left = { "clock" }, center = {}, right = {} } }'
    )
    desktop.open_window(LIGHT)
    desktop.open_window(SURFACE, at=(1440, 540))

    def focused_at():
        node = desktop.focused()
        return node and node["rect"]["x"]

    assert wait_for(lambda: focused_at() == 960), desktop.focused()
    desktop.click(30, 49, "BTN_LEFT")
    assert wait_for(lambda: focused_at() == 0), desktop.focused()
    desktop.assert_not_logged("popup grabbed", seconds=0.5)


def test_a_click_on_a_bar_with_a_shadow_lands_where_it_is_on_the_bar(desktop):
    """A bar 600 long, from 660 to 1260, whose surface reaches 7 past its
    ends for its shadow, the clock 8 in from its start: a click 3 in finds
    nothing there, which 7 further it would, and one 12 in opens the
    clock's panel."""
    desktop.configure(
        'return { widgets = { left = { "clock" }, center = {}, right = {} },'
        " bar = { length = 600 } }"
    )
    desktop.click(663, 22, "BTN_LEFT")
    desktop.assert_not_logged("popup grabbed", seconds=0.5)
    desktop.click(672, 22, "BTN_LEFT")
    desktop.wait_for_log("popup grabbed")


def test_windows_keep_the_room_the_bar_keeps(desktop):
    """A bar 10 off the top, its shadow thrown up into that gap, which its
    surface then reaches the top through: windows still start 10 + 44
    down."""
    desktop.configure(
        "return { bar = { gap = 10 }, shadow = { direction = 180, distance = 8 } }"
    )
    desktop.wait_for_workspaces([(0, 54, 1920, 1080 - 54)] * 2)


def shaped(desktop, text):
    desktop.configure(f"return {{ bar = {{ thickness = 44, {text} }} }}")


@pytest.mark.local
def test_a_shorter_panel_hangs_from_the_top_through_concave_corners(desktop):
    shaped(desktop, "length = 600, radius = 12, inverse_radius = 12")
    # 600 px in the middle of 1920: from 660 to 1260.
    desktop.wait_for_color((100, 22), SURFACE, present=False)
    desktop.assert_color((960, 22), SURFACE)
    # Left of it, the concave corner: filled at the monitor's edge, empty below.
    desktop.assert_color((659, 0), SURFACE)
    desktop.assert_color((650, 10), SURFACE, present=False)
    # Its bottom-left corner, rounded.
    desktop.assert_color((661, 43), SURFACE, present=False)
    desktop.assert_color((672, 40), SURFACE)


@pytest.mark.local
def test_a_panel_off_its_edge_rounds_every_corner(desktop):
    shaped(desktop, "length = 600, radius = 12, gap = 10")
    # From 10 down: the gap above it shows what is behind.
    desktop.wait_for_color((960, 5), SURFACE, present=False)
    desktop.assert_color((960, 30), SURFACE)
    # Its top-left corner, rounded, with no concave corner beside it.
    desktop.assert_color((661, 11), SURFACE, present=False)
    desktop.assert_color((672, 22), SURFACE)
    desktop.assert_color((650, 12), SURFACE, present=False)


def test_draw_always_draws_far_more_often_than_the_monitor_refreshes(desktops):
    # Frames at 10 a second would pace the two bars to about 20 draws a
    # second, and twice that is still within reach of one busy core drawing
    # unpaced. At 60, twice the paced 120 asks for a speed rather than a
    # pace, which Mesa's software renderer fell short of on CI's shared
    # runner, with 227.
    refresh = 10
    d = desktops("--draw-always", refresh=refresh)
    d.wait_for_panels()
    assert wait_for(lambda: d.draws("0") > 10), d.logged()
    bars, figures = d.draws("0"), d.draws("1")
    time.sleep(1)
    bars, figures = d.draws("0") - bars, d.draws("1") - figures
    assert bars > 2 * 2 * refresh, f"{bars} draws of the bars in a second"
    # The figures keep their own few a second, which they are capped to.
    assert figures <= 8, f"{figures} draws of the figures in a second"
