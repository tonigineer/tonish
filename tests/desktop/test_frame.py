from harness import MAGENTA, PRIMARY, SURFACE, near, wait_for


def test_windows_stay_inside_the_frame_and_below_the_bar(desktop):
    desktop.configure("return { frame = { width = 8 } }")
    # The bar in the frame's place along the top.
    desktop.wait_for_workspaces([(8, 44, 1920 - 16, 1080 - 44 - 8)] * 2)


def test_the_frame_runs_along_the_edges(desktop):
    desktop.configure("return { frame = { width = 8 } }")

    def drawn():
        shot = desktop.pixels()
        return near(shot.at(4, 500), SURFACE) and near(shot.at(1916, 500), SURFACE)

    assert wait_for(drawn), (desktop.at(4, 500), desktop.at(1916, 500))
    desktop.assert_color((12, 500), SURFACE, present=False)
    desktop.assert_color((900, 1076), SURFACE)


def test_a_shorter_bar_hangs_from_the_frame(desktop):
    desktop.configure(
        "return { bar = { length = 1000, inverse_radius = 14 }, frame = { width = 8 } }"
    )
    # The bar from 460 to 1460, from the monitor's edge; beside it, the
    # frame alone; and curving out into the frame at its end. One shot
    # holds all four, since the old bar spans the monitor until the
    # settings reach it, and a slower build draws it for a while: the
    # bar's middle is the same either way.
    points = {(900, 40): True, (200, 4): True, (200, 20): False, (458, 10): True}

    def hangs():
        shot = desktop.pixels()
        return all(near(shot.at(*p), SURFACE) == bar for p, bar in points.items())

    assert wait_for(hangs), {p: desktop.at(*p) for p in points}
    desktop.wait_for_workspaces([(8, 44, 1920 - 16, 1080 - 44 - 8)] * 2)


def test_with_a_gap_the_bar_sits_inside_the_frame(desktop):
    desktop.configure("return { bar = { gap = 6 }, frame = { width = 8 } }")
    inside = [(8, 8 + 6 + 44, 1920 - 16, 1080 - 8 - 6 - 44 - 8)] * 2
    desktop.wait_for_workspaces(inside)


def test_the_screen_corners_are_round(desktop):
    desktop.configure("return { corners = { radius = 20 } }")
    # Black at the monitor's very corner, over the bar; the bar's colour
    # inside the curve, at the top right, above the clock's text.
    desktop.wait_for_color((1918, 1), (0, 0, 0))
    desktop.assert_color((1908, 8), SURFACE)
    desktop.assert_color((1918, 1078), (0, 0, 0))


def test_a_fullscreen_window_covers_the_screen_corners(desktop):
    """They are on the top layer, which sway puts under a fullscreen window,
    as Hyprland does, so that nothing of tonish's lies over it; with
    over_fullscreen, on the overlay layer, over it."""
    desktop.configure("return { corners = { radius = 20 } }")
    desktop.wait_for_color((1918, 1), (0, 0, 0))
    desktop.open_window(MAGENTA)
    desktop.swaymsg("fullscreen", "enable")
    desktop.wait_for_color((1918, 1), MAGENTA)
    desktop.assert_color((1, 1078), MAGENTA)
    desktop.configure("return { corners = { radius = 20, over_fullscreen = true } }")
    desktop.wait_for_color((1918, 1), (0, 0, 0))
    desktop.assert_color((1, 1078), (0, 0, 0))


def test_an_open_panel_keeps_the_screen_corners_round(desktop):
    """A bar too short to span the monitor, from 10 to 1910, which the
    popup draws while the clock's panel hangs from its middle, over the
    corners' own surfaces."""
    desktop.configure(
        'return { widgets = { left = {}, center = { "clock" }, right = {} },'
        " corners = { radius = 40 }, bar = { length = 1900, inverse_radius = 0 } }"
    )
    desktop.wait_for_color((1908, 1), (0, 0, 0))
    desktop.click(960, 22, "BTN_LEFT")
    desktop.wait_for_color((750, 244), SURFACE)
    desktop.wait_until_still()
    for corner in [(11, 1), (1908, 1)]:
        desktop.assert_color(corner, (0, 0, 0))
    desktop.assert_color((40, 20), SURFACE)


def test_a_translucent_frame_is_drawn_once_everywhere(desktop):
    color = 'color = "#ff131899"'
    desktop.configure(
        "return { frame = { width = 10, inverse_radius = 16, " + color + " } }"
    )
    side = (3, 500)
    assert wait_for(lambda: desktop.at(*side)[0] > 100), desktop.at(*side)
    # Where two sides meet, as along either, and in the curves inside the
    # corners, below the bar and along the bottom. The screenshot is scaled
    # down from scale 2, which rings a few pixels around an edge between
    # colours, such as the bar's, so the points keep away from those.
    shot = desktop.pixels()
    for x, y in [
        (3, 1077),
        (900, 1077),
        (1916, 1077),
        (1916, 500),
        (1909, 48),
        (11, 1068),
        (1908, 1068),
    ]:
        assert shot.at(x, y) == shot.at(*side), (x, y, shot.at(x, y))


def test_a_card_pulled_off_the_bar_docks_to_the_frame_s_side_pinned(desktop):
    desktop.configure(
        'return { frame = { width = 8, color = "#ff1318" },'
        ' widgets = { left = {}, center = { "clock" }, right = {} } }'
    )
    # The bar keeps its place but is made anew behind the frame's pieces,
    # and tonish logs the change before its first frame shows: a click
    # until then lands on nothing. The shipped bar has a widget's ink at
    # its end, where this one is bare.
    desktop.wait_for_color((1880, 20), SURFACE)
    desktop.click(960, 20, "BTN_LEFT")
    desktop.wait_for_log("popup grabbed")
    # The clock's panel, 440 by 295, from 740: off the bar by the grip, 9
    # below its top, and over to the left, its left side 30 from the frame's
    # and its middle at 638, out of a bridge's reach of the frame's bottom on
    # its way. The room at its left side, 10 in and 200 down, shows the
    # card.
    desktop.drag([(960, 53), (960, 250), (960, 450)], seconds=0.6)
    desktop.wait_for_color((740 + 10, 441 + 200), SURFACE)
    # Its colour shows there while it still springs into place, and a press
    # before it rests can miss it.
    desktop.wait_until_still()
    desktop.drag([(960, 450), (600, 470), (8 + 220 + 30, 500)], seconds=0.8)

    # Docked, from the frame's side at 8 to 448, and from 491 to 838; let
    # go free, it would run from 38 to 478. All three at once, since the
    # card springs past its place on its way into it.
    def docked():
        shot = desktop.pixels()
        return (
            not near(shot.at(460, 638), SURFACE)
            and near(shot.at(12, 638), SURFACE)
            and near(shot.at(4, 638), (0xFF, 0x13, 0x18))
        )

    assert wait_for(docked), [desktop.at(x, 638) for x in (460, 12, 4)]
    # Pinned there: the pin in place of the cross, level with its band's
    # title, 26 in from its right side and 23 down, in the accent, and it
    # stays on a click elsewhere, the bar too. An icon's lines are thinner
    # than two pixels, which the screenshot scaled down from scale 2 blends
    # with the card's, so the pin is looked for over its whole box.
    pin = (448 - 26, 491 + 23)

    def pinned():
        shot = desktop.pixels()
        box = [(pin[0] + dx, pin[1] + dy) for dx in range(-9, 9) for dy in range(-9, 9)]
        return any(near(shot.at(x, y), PRIMARY) for x, y in box)

    assert wait_for(pinned), desktop.at(*pin)
    desktop.click(1500, 400, "BTN_LEFT")
    desktop.click(600, 20, "BTN_LEFT")
    desktop.assert_not_logged("popup dismissed", seconds=0.5)
    desktop.assert_color((12, 638), SURFACE)
    # A click on the pin closes it.
    desktop.click(*pin, "BTN_LEFT")
    desktop.wait_for_log("popup closed")
