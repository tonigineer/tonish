import time

import pytest
from harness import LIGHT, SURFACE, shaded, wait_for

# The clock alone in the middle of the bar along the top, 44 high, and its
# panel below it, 440 wide and 295 deep, centred on the clock: from 740 to
# 1180 and down to 339. Inside it, the room at its left side, 10 in from it
# and 200 down from its top.
CLOCK = 'return { widgets = { left = {}, center = { "clock" }, right = {} } }'
ON_CLOCK = (960, 22)
EMPTY = (10, 200)
INSIDE = (740 + EMPTY[0], 44 + EMPTY[1])
# Pulled off by its grip to (960, 450), 9 below its top: from 441 to 736, out
# of a bridge's reach of the bar and of the monitor's bottom edge, which it
# would dock to.
PULLED = (740 + EMPTY[0], 441 + EMPTY[1])
# The grip lies along the middle of the card's edge at the bar, 9 px below it.
GRIP = (960, 53)
# The clock's panel as in CLOCK, closing 0.3 s after the pointer has gone
# from it and from the bar.
CLOSING = (
    'return { widgets = { left = {}, center = { "clock" }, right = {} },'
    " panel = { close_after = 0.3 } }"
)


def opened(desktop, settings=CLOCK, clock=ON_CLOCK, inside=INSIDE, moved=None):
    """`moved`, for settings that move the bar, is a point on the shipped
    bar that the new one leaves bare, and a point on the new bar clear of
    its widgets. tonish logs the change before the bar has taken its new
    place, which may be a surface made anew that shows only once its first
    frame is drawn: a click until then lands on the shipped bar, or on
    nothing, and the pointer left resting on the clock brings up its hover
    instead."""
    desktop.configure(settings)
    if moved:
        bare, bar = moved
        desktop.wait_for_color(bare, SURFACE, present=False)
        desktop.wait_for_color(bar, SURFACE)
    desktop.click(*clock, "BTN_LEFT")
    desktop.wait_for_color(inside, SURFACE)
    # The keyboard and the clicks outside, a frame after it shows.
    desktop.wait_for_log("popup grabbed")


def pull_off(desktop):
    desktop.drag([GRIP, (960, 250), (960, 450)], seconds=0.6)


def put_back(desktop):
    # From where the card rests: its colour shows at the point it is pulled
    # to while it still springs into place, and a press there before it
    # rests can miss it.
    desktop.wait_until_still()
    desktop.drag([(960, 450), (960, 250), (960, 60)], seconds=0.6)


def test_pulled_off_by_its_grip_the_card_stays_where_it_is_let_go(desktop):
    opened(desktop)
    pull_off(desktop)
    desktop.wait_for_color(PULLED, SURFACE)
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
    # Free, it holds no grab, so a click elsewhere leaves it be.
    desktop.click(1500, 400, "BTN_LEFT")
    desktop.assert_not_logged("popup dismissed", seconds=0.5)
    desktop.assert_color(PULLED, SURFACE)


def test_dragged_back_to_the_bar_the_card_hangs_from_it_again(desktop):
    opened(desktop)
    pull_off(desktop)
    desktop.wait_for_color(PULLED, SURFACE)
    put_back(desktop)
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.wait_for_color(PULLED, SURFACE, present=False)


def test_pulled_off_the_card_stops_drawing_once_it_rests(desktop):
    opened(desktop)
    pull_off(desktop)
    # The drop the liquid leaves on the bar sinks back into it, and the
    # waves it sends out run for 1.1 s as shipped.
    desktop.wait_until_still(seconds=5)


def test_docked_again_under_the_bar_it_stays_pinned(desktop):
    opened(desktop)
    pull_off(desktop)
    desktop.wait_for_color(PULLED, SURFACE)
    put_back(desktop)
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.wait_until_still()
    # Moved by a hand, it is pinned under the bar too: a press on its grip
    # takes no grab, and a click elsewhere leaves it.
    desktop.click(*GRIP, "BTN_LEFT")
    desktop.click(1000, 600, "BTN_LEFT")
    desktop.assert_not_logged("popup dismissed", seconds=0.5)
    desktop.assert_color(INSIDE, SURFACE)


@pytest.mark.local
def test_a_panel_curves_out_of_the_bar_and_rounds_its_free_corners(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # The concave corner left of the card, below the bar: filled where the
    # bar's edge meets the card's side, empty further out.
    desktop.assert_color((738, 45), SURFACE)
    desktop.assert_color((728, 56), SURFACE, present=False)
    # The card's bottom-left corner, rounded with a radius of 14.
    desktop.assert_color((741, 338), SURFACE, present=False)
    desktop.assert_color((754, 335), SURFACE)


@pytest.mark.local
def test_an_open_panel_casts_its_shadow(desktop):
    """Over a window, darker than the window just past the panel's bottom
    at 339 and its left side at 740, as at strength 0 it would not be."""
    desktop.open_window(LIGHT)
    opened(desktop)
    desktop.wait_until_still()
    shot = desktop.pixels()
    assert shot.at(960, 800) == LIGHT
    for point in [(960, 341), (737, 200)]:
        pixel = shot.at(*point)
        assert shaded(pixel, LIGHT), (point, pixel)


@pytest.mark.local
def test_a_hover_casts_its_shadow(desktop):
    """Over a window, darker than the window just under the clock's hover,
    which hangs from the bar's edge at 44 down to 110, filled at 47 above
    its text, as at a `hover.shadow` of 0 it is not."""
    desktop.open_window(LIGHT)
    under = (960, 112)
    for share in [1, 0]:
        desktop.configure(
            'return { widgets = { left = {}, center = { "clock" }, right = {} },'
            f" hover = {{ shadow = {share} }} }}"
        )
        desktop.move(*ON_CLOCK)
        desktop.wait_for_color((960, 47), SURFACE)
        desktop.wait_until_still()
        pixel = desktop.at(*under)
        assert shaded(pixel, LIGHT) == (share == 1), (share, pixel)
        desktop.move(960, 800)
        desktop.wait_for_color((960, 47), SURFACE, present=False)


# A bar from 860 to 1060, with the clock at its start, 30 in, and too short
# for the clock's panel, which it becomes, from 740 to 1180: the bar's row,
# 44 deep with the clock on it, at its top, and the panel's 295 below it.
# BESIDE_SHORT, left of it, is bare once the short bar shows, and on the
# shipped bar clear of its widgets, as the settings window's tests count on
# where they right-click.
ON_SHORT_CLOCK = (860 + 30, 22)
BESIDE_SHORT = (800, 20)


@pytest.mark.parametrize("gap", [0, 8])
def test_a_panel_takes_the_place_of_a_bar_shorter_than_it(desktop, gap):
    """Along the monitor's edge, or where a gap has the bar float, floating
    as far from the edge as the bar."""
    opened(
        desktop,
        'return { widgets = { left = { "clock" }, center = {}, right = {} },'
        f" bar = {{ length = 200, gap = {gap} }} }}",
        ON_SHORT_CLOCK,
        moved=(BESIDE_SHORT, (1040, gap + 22)),
    )
    desktop.wait_until_still()
    x, y = INSIDE
    desktop.assert_color((744, y), SURFACE)
    desktop.assert_color((736, y), SURFACE, present=False)
    desktop.assert_color((1176, y), SURFACE)
    desktop.assert_color((1184, y), SURFACE, present=False)
    # Clear of its round corners.
    desktop.assert_color((x + 20, gap + 2), SURFACE)
    if gap:
        desktop.assert_color((x + 20, gap - 2), SURFACE, present=False)
    desktop.assert_color((x + 20, gap + 44 + 293), SURFACE)
    desktop.assert_color((x + 20, gap + 44 + 299), SURFACE, present=False)


def test_a_short_bar_and_its_panel_are_one_shape_inside_one_line(desktop):
    """With a thick border, square corners on the card and a frame of curves
    alone, the bar, which hangs from the monitor's edge, becomes the card,
    one shape with one line round it and none where the bar's edge was, and
    once the card has folded back the bar has its own line again."""
    opened(
        desktop,
        "return { widgets = { left = { 'clock' }, center = {}, right = {} },"
        " border = 3.5, bar = { length = 200, thickness = 35,"
        " radius = { bottom_left = 16, bottom_right = 16 }, inverse_radius = 16 },"
        " panel = { radius = 0, inverse_radius = 35 },"
        " frame = { width = 0, inverse_radius = 33 } }",
        (ON_SHORT_CLOCK[0], 17),
        (740 + EMPTY[0], 38 + EMPTY[1]),
        (BESIDE_SHORT, (1000, 17)),
    )
    desktop.wait_until_still()
    # Where the bar's line ran along its bottom, outside its 35, from 34.5
    # down to its surface's edge at 38, on whole pixels: clear of the
    # panel's heading, which starts below it.
    for x in (900, 1010, 1080):
        for y in (35, 36, 37):
            desktop.assert_color((x, y), SURFACE)
    # The line down its side, outside what it holds from 740, below its
    # concave corner of 35 into the monitor's edge.
    for y in (40, 60, 150):
        desktop.assert_color((738, y), SURFACE, present=False)
        desktop.assert_color((742, y), SURFACE)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed", seconds=5)
    desktop.assert_color((960, 36), SURFACE, present=False)
    desktop.assert_color((960, 20), SURFACE)


# A user's own bar, at a scale of 1.25 on a monitor at scale 2, where the
# pocket showed: 1422.222 of tonish's pixels long on a monitor 1536 wide, 57
# short of either side, 22 thick, hanging from a frame 6 wide, with the
# system's figures at its start. Their panel opens in the corner between the
# bar and the frame's left side, from 7.5 to 557.5 on the monitor, and down
# from the bar's edge at 27.5. Between the bar's end at 71, the frame's top
# and side at 7.5 and the panel's top lies a pocket of the wallpaper unless
# the bar runs on to the side.
SHORT_BAR = (
    "return { scale = 1.25, border = 0.5,"
    ' widgets = { left = { "system" }, center = {}, right = { "clock" } },'
    " bar = { length = 1422.222, thickness = 22, inverse_radius = 10, radius = 10 },"
    " frame = { width = 6, inverse_radius = 17 } }"
)
POCKET = ((12, 12), (30, 18), (50, 10), (68, 24))


@pytest.mark.local
def test_a_panel_docked_beside_a_short_bar_leaves_no_pocket(desktop):
    opened(desktop, SHORT_BAR, (110, 14), (100, 250), (POCKET[1], (1000, 17)))
    for point in POCKET:
        desktop.wait_for_color(point, SURFACE)


# A bar 400 long, from 760 to 1160, which hangs from a frame 8 wide, with the
# clock at its start and the system's figures at its end, the memory's last.
# The system's panel, 440 wide and 246 deep, is too long for the bar, which
# becomes it: from 740 to 1180, and from the frame's inside at 8, beside the
# bar's ends as well as under it. At its top it keeps the bar's row, down to
# the bar's edge at 44, with the clock and the system's figures on it where
# they were on the bar, the memory's icon and meter last, in MEMORY; what the
# panel holds starts below the row and runs down to 290.
ISLAND = (
    'return { widgets = { left = { "clock" }, center = {}, right = { "system" } },'
    " bar = { length = 400, inverse_radius = 14 },"
    " frame = { width = 8, inverse_radius = 16 } }"
)
ON_SYSTEM = (1054, 22)
# 200 down from the island's top, 164 into what the panel holds.
IN_ISLAND = (740 + EMPTY[0], 8 + EMPTY[1])
# For `opened`: left of the bar, on the shipped one's plain surface, and the
# bar's middle, between the clock and the system's figures.
ISLAND_MOVED = ((700, 20), (960, 30))
MEMORY = (1060, 14, 1120, 24)


def test_on_a_bar_shorter_than_a_panel_the_bar_becomes_the_panel(desktop):
    """The system's panel draws as its readings come, so it is never still:
    each pixel is waited for, until the panel has settled."""
    opened(desktop, ISLAND, ON_SYSTEM, IN_ISLAND, ISLAND_MOVED)
    # Down to 290, the bar's row of 36 below the frame's 8 and the panel's
    # 246 under the row.
    desktop.wait_for_color((960, 286), SURFACE)
    desktop.wait_for_color((960, 298), SURFACE, present=False)
    # Beside the bar's ends, where the frame's top runs, and down its sides.
    for y in (20, 40, 100):
        desktop.wait_for_color((744, y), SURFACE)
        desktop.wait_for_color((1176, y), SURFACE)
    desktop.wait_for_color((736, 100), SURFACE, present=False)
    desktop.wait_for_color((1184, 100), SURFACE, present=False)


def test_the_bar_s_widgets_stay_on_the_island_s_row(desktop):
    """What the bar holds stays where it was while the island is open, on
    the bar's row at the island's top, and as the island folds back into
    the bar."""
    opened(desktop, ISLAND, ON_SYSTEM, IN_ISLAND, ISLAND_MOVED)
    assert not wait_for(lambda: desktop.covered(MEMORY, SURFACE), 1.0), (
        "the memory's figure"
    )
    desktop.key("Escape")
    desktop.wait_for_log("popup closed", seconds=5)
    assert not desktop.covered(MEMORY, SURFACE)


def test_a_panel_stays_while_the_pointer_rests_on_its_widget(desktop):
    opened(desktop, CLOSING)
    time.sleep(0.6)
    desktop.assert_color(INSIDE, SURFACE)
    desktop.assert_not_logged("popup closed", seconds=0.1)


def test_a_panel_closes_once_the_pointer_has_gone_from_it_and_the_bar(desktop):
    opened(desktop, CLOSING)
    desktop.move(960, 900)
    desktop.wait_for_log("popup closed")


def test_max_fps_caps_the_frames_of_a_panel_as_it_opens(desktop):
    # Without a wobble, so that the count depends on the cap alone.
    opened(
        desktop,
        'return { widgets = { left = {}, center = { "clock" }, right = {} },'
        " animation = { max_fps = 10, wobble = { amount = 0 } } }",
    )
    desktop.wait_until_still(seconds=5)
    # A second as the panel grows out and comes to rest: some 30 frames
    # at 60 Hz, 10 at 10 a second.
    assert 3 <= desktop.draws("popup") <= 15, desktop.logged()


def test_a_click_while_the_hover_shows_opens_the_panel_and_keeps_it(desktop):
    """The popup that showed the hover takes the keyboard for the panel,
    and the grab waits until the compositor has that change."""
    desktop.configure(
        'return { widgets = { left = {}, center = { "clock" }, right = {} },'
        " hover = { delay = 0.1 } }"
    )
    desktop.move(*ON_CLOCK)
    desktop.wait_for_log("popup opened")
    desktop.wait_until_still()
    desktop.click(*ON_CLOCK, "BTN_LEFT")
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.wait_for_log("popup grabbed")
    desktop.assert_not_logged("popup dismissed", seconds=0.5)
    desktop.assert_color(INSIDE, SURFACE)


# The clock in the middle of the bar and the traffic at its end, without its
# ping: the clock's panel as in CLOCK, and the traffic's 440 wide, from 1480
# to the monitor's side. Inside the traffic's panel, the room at its left
# side, 10 in from it and 150 down from its top.
CLOCK_AND_NET = (
    'return { widgets = { left = {}, center = { "clock" }, right = { "net" } },'
    " net = { ping = false } }"
)
ON_NET = (1880, 22)
IN_NET = (1480 + 10, 44 + 150)


def test_a_click_on_another_widget_moves_the_open_panel_there(desktops, monkeypatch):
    """On sway, the press reaches the bar's own surface while the popup
    keeps the grab, which the card goes on holding. The move is told by
    its log line rather than caught on its way, which would tie the test to
    how long the move takes."""
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::shell::place=debug,info")
    desktop = desktops()
    opened(desktop, CLOCK_AND_NET)
    desktop.click(*ON_NET, "BTN_LEFT")
    desktop.wait_for_log("panel moved to another widget")
    desktop.wait_for_color(IN_NET, SURFACE)
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
    desktop.assert_not_logged("popup dismissed", seconds=0.3)


def test_on_a_bar_down_a_side_a_panel_opens_in_the_top_corner_away_from_it(desktop):
    # The clock alone in the middle of a bar down the left, 44 thick: as
    # `panel.opens` ships, its panel opens docked to the monitor's top edge
    # at its right end, from 1480 to 1920 and down to 295, rather than beside
    # the clock.
    opened(
        desktop,
        "return { bar = { orientation = Orientation.Vertical },"
        ' widgets = { left = {}, center = { "clock" }, right = {} } }',
        clock=(22, 540),
        inside=(1480 + EMPTY[0], EMPTY[1]),
        moved=((960, 22), (22, 300)),
    )
    desktop.wait_for_color((44 + EMPTY[0], 540), SURFACE, present=False)


def test_a_message_hangs_a_panel_without_its_widget_from_the_bar(desktop):
    """From the middle of the bar of the monitor the pointer is on, as it
    would from the clock in CLOCK. A message comes from a key, so the panel
    takes no grab, and a click elsewhere on the bar folds it, as it does any
    panel on the bar."""
    desktop.configure(
        'return { widgets = { left = { "os" }, center = {}, right = {} } }'
    )
    desktop.move(100, 22)
    assert desktop.msg("clock", "open") == ""
    desktop.wait_for_log("popup opened")
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.assert_not_logged("popup grabbed", seconds=0.5)
    # On the bar, clear of the os widget's logo at its start.
    desktop.click(1500, 22, "BTN_LEFT")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
