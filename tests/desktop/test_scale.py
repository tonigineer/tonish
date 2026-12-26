"""A monitor at a scale that is not whole, as sway offers it through
fractional scaling: tonish draws at that scale, rather than at the next whole
one for sway to shrink.

At 1.5, HEADLESS-2's 3840 by 2160 pixels are 2560 by 1440 logical ones, which
would reach under HEADLESS-1, since sway lets monitors overlap: HEADLESS-1
moves out of their way first.
"""

import math
import re

import pytest
from harness import LIGHT, MAGENTA, PRIMARY, SETTINGS, SURFACE, shaded, wait_for

SIZE = re.compile(r" size=\((\d+), (\d+)\)")


def at_one_and_a_half(desktop):
    desktop.swaymsg("output", "HEADLESS-1", "position", "2560", "0")
    desktop.swaymsg("output", "HEADLESS-2", "scale", "1.5")


def sizes(desktop, surface, on=None):
    """The sizes the surface on HEADLESS-2 was drawn at, in physical pixels."""
    return [
        tuple(int(n) for n in SIZE.search(line).groups())
        for line in desktop.drew_lines(surface, on=on)
        if "monitor=HEADLESS-2 " in line
    ]


@pytest.mark.parametrize("args", [(), ("--disable-gpu",)], ids=["gpu", "cpu"])
def test_the_bar_is_drawn_at_its_monitors_fractional_scale(desktops, args):
    d = desktops(*args)
    d.wait_for_panels()
    if not args:
        d.wait_for_gpu()
    at_one_and_a_half(d)
    d.wait_for_log("scale changed monitor=HEADLESS-2 surface=0 scale=1.5")
    # As many pixels along it as the monitor has, and across it 44 and the
    # 11 of its shadow's band below it, 55 × 1.5 rounded, where drawn at 2
    # for sway to shrink it would be 5120 by 110.
    on = "cpu" if args else "gpu"
    assert wait_for(lambda: sizes(d, "0", on)[-1:] == [(3840, 83)]), d.logged()
    # Still 44 logical pixels high, both in the room it keeps and as it
    # shows, which only a viewport stretched over its logical size gives.
    assert wait_for(
        lambda: sorted(d.workspaces()) == [(0, 44, 1920, 1036), (0, 44, 2560, 1396)]
    ), d.workspaces()
    d.wait_for_color((1280, 22), SURFACE)
    d.assert_color((1280, 50), SURFACE, present=False)


def test_the_settings_are_drawn_at_the_fractional_scale_from_their_start(desktop):
    desktop.wait_for_panels()
    at_one_and_a_half(desktop)
    desktop.wait_for_log("scale changed monitor=HEADLESS-2 surface=0 scale=1.5")
    desktop.open_settings()
    # Their window opens 980 by 700 logical pixels, and sway tiles it under
    # the bar over the monitor's 2560 by 1440. From its first frame at 1.5:
    # a new surface starts at the scale its monitor has, rather than at 2
    # until sway tells it.
    drawn = sizes(desktop, "window")
    assert drawn, desktop.logged()
    assert set(drawn) <= {(1470, 1050), (3840, 2094)}, desktop.logged()
    assert drawn[-1] == (3840, 2094), desktop.logged()
    filling(desktop)


def filling(desktop):
    """The settings' window in the room the bar leaves on HEADLESS-2 at
    1.5, 2560 by 1396 logical pixels: the empty part of its sidebar, 40 in
    and 600 down, and near its far corner."""
    assert desktop.within(SETTINGS, 0, 0) == (0, 44), desktop.window(SETTINGS)
    desktop.wait_for_color((40, 44 + 600), SURFACE)
    desktop.assert_color((2520, 1400), SURFACE)


def test_after_a_change_of_scale_the_settings_run_again_for_the_new_size(desktop):
    # A bar 1800 long, but 1000 on a monitor wider than 2000 logical pixels,
    # which HEADLESS-2 is at 1.5 but not at 2. The compositor centres the
    # bar on the monitor's new width by itself: from 380 to 2180 as it was,
    # and from 780 to 1780 once the settings have run again.
    desktop.configure(
        "return { bar = { length = if monitor.width > 2000 then 1000 else 1800 } }"
    )
    on_the_long_bar_only = (500, 22)
    desktop.wait_for_color(on_the_long_bar_only, SURFACE)
    at_one_and_a_half(desktop)
    desktop.wait_for_log("monitor changed monitor=HEADLESS-2 size=(2560.0, 1440.0)")
    desktop.wait_for_color(on_the_long_bar_only, SURFACE, present=False)
    desktop.assert_color((1280, 22), SURFACE)


def test_settings_open_before_a_change_of_scale_fill_their_room_after_it(desktop):
    desktop.open_settings()
    at_one_and_a_half(desktop)
    desktop.wait_for_log("monitor changed monitor=HEADLESS-2")
    assert wait_for(lambda: sizes(desktop, "window")[-1:] == [(3840, 2094)]), (
        desktop.logged()
    )
    filling(desktop)
    assert desktop.logged().count("window opened") == 1, desktop.logged()
    assert "settings closed" not in desktop.logged(), desktop.logged()


def test_the_scale_setting_grows_the_bar_and_the_settings(desktop):
    desktop.configure("return { scale = 1.5 }")
    # The bar's 44 pixels take 66 logical ones, and its shadow's band of 11
    # below it 17, rounded; the buffer twice that, at the monitors' own
    # scale of 2.
    desktop.wait_for_workspaces([(0, 66, 1920, 1014)] * 2)
    assert wait_for(lambda: sizes(desktop, "0")[-1:] == [(3840, 166)]), desktop.logged()
    desktop.wait_for_color((960, 60), SURFACE)
    # A right-click opens the settings in a window, which sway tiles under
    # the bar: 1280 by 676 of tonish's pixels, laid out half as large
    # again. The mark of the area they show, Appearance, 14 to 17 of their
    # pixels in and 83 to 97 down, under its section's heading, is 21 to 25
    # and 125 to 145 of the monitor's from the window's corner, rather than
    # where it would be at a scale of 1. Without the figures in the corner, which grow too,
    # over it.
    desktop.hide_hud()
    desktop.open_settings()
    assert desktop.within(SETTINGS, 0, 0) == (0, 66), desktop.window(SETTINGS)
    desktop.wait_for_color((23, 66 + 135), PRIMARY)
    desktop.assert_color((15, 66 + 90), PRIMARY, present=False)


@pytest.mark.parametrize(
    ("orientation", "thickness", "scale", "shadow"),
    [
        ("Horizontal", 22, 1.25, False),
        ("Horizontal", 45, 1.35, False),
        ("Vertical", 22, 1.25, False),
        ("Horizontal", 22, 1.25, True),
    ],
)
def test_at_a_scale_a_window_meets_the_bar_without_a_seam(
    desktop, orientation, thickness, scale, shadow
):
    # 22 of tonish's pixels at 1.25 end at 27.5 logical pixels, and 45 at
    # 1.35 at 60.75, but the room the bar keeps for windows ends at a whole
    # pixel, 28 or 61, where the window starts: the bar fills up to it,
    # rather than leave half a pixel, or a quarter, of what lies behind both
    # between them, a whole row or half of one at the monitors' scale of 2.
    # Without the shadow, the window's edge keeps its own colour. The seam
    # was found with the shadow on, which darkens the window's edge under
    # it, and the bar's last row has to be the bar's all the same.
    off = "" if shadow else " shadow = { strength = 0 },"
    desktop.configure(
        f"return {{ scale = {scale},{off}"
        f" bar = {{ orientation = Orientation.{orientation}, thickness = {thickness} }},"
        " widgets = { left = {}, center = {}, right = {} } }"
    )
    # As the engine rounds it, half up, which Python's round, to the even
    # number, isn't.
    edge = math.floor(thickness * scale + 0.5)
    horizontal = orientation == "Horizontal"
    room = (0, edge, 1920, 1080 - edge) if horizontal else (edge, 0, 1920 - edge, 1080)
    desktop.wait_for_workspaces([room] * 2)
    desktop.open_window(LIGHT if shadow else MAGENTA)
    shot = []

    def meets():
        pixels = desktop.pixels(scale=2)
        across = [
            pixels.at(1920, d) if horizontal else pixels.at(d, 1080)
            for d in range(2 * edge - 3, 2 * edge + 3)
        ]
        shot[:] = across
        bar, window = across[:3], across[3:]
        if shadow:
            under = all(shaded(p, LIGHT) for p in window)
        else:
            under = window == [MAGENTA] * 3
        return bar == [SURFACE] * 3 and under

    assert wait_for(meets), f"across the edge at {2 * edge}: {shot}"


@pytest.mark.parametrize("scale", [1.25, 1.35])
def test_at_a_scale_a_panel_meets_the_bar_without_a_seam(desktop, scale):
    # A bar down the left side 45 of tonish's pixels thick, which at 1.25
    # ends at 56.25 logical pixels, rounded to 56, and at 1.35 at 60.75,
    # rounded to 61: the clock's panel, from the clock alone in the bar's
    # middle, hangs from there, rather than leave the quarter between them
    # clear, half a pixel at the monitors' scale of 2.
    desktop.configure(
        f"return {{ scale = {scale},"
        " bar = { orientation = Orientation.Vertical, thickness = 45 },"
        " panel = { opens = Opens.Widget },"
        ' widgets = { left = {}, center = { "clock" }, right = {} } }'
    )
    desktop.wait_for_panels()
    # On the bar down the side, below the shipped one along the top: tonish
    # logs the change before the bar has moved, and a click on the clock
    # before the bar shows down the side lands on nothing.
    desktop.wait_for_color((40, 300), SURFACE)
    desktop.click(20, 540, "BTN_LEFT")
    desktop.wait_for_log("popup grabbed")
    edge = round(45 * scale) * 2
    shot = []

    def even():
        pixels = desktop.pixels(scale=2)
        across = [pixels.at(x, 1080) for x in range(edge - 4, edge + 4)]
        shot[:] = across
        return all(p == SURFACE for p in across)

    assert wait_for(even), f"across the edge at {edge}: {shot}"
