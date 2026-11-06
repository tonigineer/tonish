"""A monitor at a scale that is not whole, as sway offers it through
fractional scaling: tonish draws at that scale, rather than at the next whole
one for sway to shrink.

At 1.5, HEADLESS-2's 3840 by 2160 pixels are 2560 by 1440 logical ones, which
would reach under HEADLESS-1, since sway lets monitors overlap: HEADLESS-1
moves out of their way first.
"""

import re

import pytest
from harness import SURFACE, wait_for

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
    # As many pixels along it as the monitor has, and 44 × 1.5 across it,
    # where drawn at 2 for sway to shrink it would be 5120 by 88.
    on = "cpu" if args else "gpu"
    assert wait_for(lambda: sizes(d, "0", on)[-1:] == [(3840, 66)]), d.logged()
    # Still 44 logical pixels high, both in the room it keeps and as it
    # shows, which only a viewport stretched over its logical size gives.
    assert wait_for(
        lambda: sorted(d.workspaces()) == [(0, 44, 1920, 1036), (0, 44, 2560, 1396)]
    ), d.workspaces()
    d.wait_for_color((1280, 22), SURFACE)
    d.assert_color((1280, 50), SURFACE, present=False)


def test_the_settings_panel_is_drawn_at_the_fractional_scale_from_its_start(
    desktop,
):
    desktop.wait_for_panels()
    at_one_and_a_half(desktop)
    desktop.wait_for_log("scale changed monitor=HEADLESS-2 surface=0 scale=1.5")
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_log("popup grabbed")
    opened = re.search(r"popup opened monitor=HEADLESS-2 .*", desktop.logged())
    assert opened, desktop.logged()
    w, h = (int(n) for n in SIZE.search(opened.group(0)).groups())
    want = (round(w * 1.5), round(h * 1.5))
    # Its first frame too: a new surface starts at the scale its monitor
    # has, rather than at 2 until sway tells it.
    drawn = sizes(desktop, "popup")
    assert drawn, desktop.logged()
    assert set(drawn) == {want}, desktop.logged()
    # The card where it was asked to be, centred below the click: below the
    # bar, from 520 to 1080.
    desktop.wait_for_color((560, 404), SURFACE)
    desktop.assert_color((516, 404), SURFACE, present=False)


def test_the_scale_setting_grows_the_bar_and_the_settings_panel(desktop):
    desktop.configure("return { scale = 1.5 }")
    # The bar's 44 pixels take 66 logical ones, and the buffer twice that,
    # at the monitors' own scale of 2.
    desktop.wait_for_workspaces([(0, 66, 1920, 1014)] * 2)
    assert wait_for(lambda: sizes(desktop, "0")[-1:] == [(3840, 132)]), desktop.logged()
    desktop.wait_for_color((960, 60), SURFACE)
    # A right-click at 800, which is 533⅓ of tonish's pixels, hangs the card,
    # 560 by 400 of them, centred there: from 380 to 1220, and from the
    # bar's edge at 66 down to 666. Inside it, the empty part of its sidebar,
    # 40 and 360 of its pixels in.
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_log("popup grabbed")
    desktop.wait_for_color((380 + 60, 66 + 540), SURFACE)
    desktop.assert_color((376, 66 + 540), SURFACE, present=False)
    desktop.assert_color((380 + 60, 672), SURFACE, present=False)


@pytest.mark.parametrize("scale", [1.25, 1.35])
def test_at_a_scale_the_settings_meet_the_bar_without_a_seam(desktop, scale):
    # A bar down the left side 45 of tonish's pixels thick, which at 1.25
    # ends at 56.25 logical pixels, rounded to 56, and at 1.35 at 60.75,
    # rounded to 61: the card hangs from there, rather than leave the
    # quarter between them clear, half a pixel at the monitors' scale of 2.
    desktop.configure(
        f"return {{ scale = {scale},"
        " bar = { orientation = Orientation.Vertical, thickness = 45 } }"
    )
    desktop.wait_for_panels()
    desktop.click(20, 540, "BTN_RIGHT")
    desktop.wait_for_log("popup grabbed")
    edge = round(45 * scale) * 2
    shot = []

    def even():
        pixels = desktop.pixels(scale=2)
        across = [pixels.at(x, 1080) for x in range(edge - 4, edge + 4)]
        shot[:] = across
        return all(p == SURFACE for p in across)

    assert wait_for(even), f"across the edge at {edge}: {shot}"
