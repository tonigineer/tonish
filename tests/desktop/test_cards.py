import time

import pytest
from harness import SURFACE

# The clock alone in the middle of the bar along the top, 44 high, and its
# panel below it, 440 wide and 295 deep, centred on the clock: from 740 to
# 1180 and down to 339. Inside it, the room at its left side, 10 in from it
# and 200 down from its top.
CLOCK = 'return { widgets = { left = {}, center = { "clock" }, right = {} } }'
ON_CLOCK = (960, 22)
EMPTY = (10, 200)
INSIDE = (740 + EMPTY[0], 44 + EMPTY[1])
# Pulled off by its grip to (960, 450), 9 below its top: from 441 to 736, out
# of a neck's reach of the bar and of the monitor's bottom edge, which it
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


def opened(desktop, settings=CLOCK, clock=ON_CLOCK, inside=INSIDE):
    desktop.configure(settings)
    desktop.click(*clock, "BTN_LEFT")
    desktop.wait_for_color(inside, SURFACE)
    # The keyboard and the clicks outside, a frame after it shows.
    desktop.wait_for_log("popup grabbed")


def pull_off(desktop):
    desktop.drag([GRIP, (960, 250), (960, 450)], seconds=0.6)


def put_back(desktop):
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
    # The waves the break leaves run for 1.5 s.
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


# A bar from 860 to 1060, with the clock at its start, 30 in, and too short
# for the clock's panel, which hangs from the bar's middle rather than from
# the clock, from 740 to 1180, and from the bar's edge at 44 down to 339, the
# bar stretched to it.
ON_SHORT_CLOCK = (860 + 30, 22)


def stretched(desktop, text=""):
    settings = (
        'return { widgets = { left = { "clock" }, center = {}, right = {} },'
        f" bar = {{ length = 200, {text} }} }}"
    )
    opened(desktop, settings, ON_SHORT_CLOCK)
    desktop.wait_until_still()


def test_on_a_bar_shorter_than_a_panel_it_hangs_from_its_middle(desktop):
    stretched(desktop)
    x, y = INSIDE
    desktop.assert_color((744, y), SURFACE)
    desktop.assert_color((736, y), SURFACE, present=False)
    desktop.assert_color((1176, y), SURFACE)
    desktop.assert_color((1184, y), SURFACE, present=False)
    desktop.assert_color((x, 335), SURFACE)
    desktop.assert_color((x, 343), SURFACE, present=False)


@pytest.mark.local
def test_on_a_bar_shorter_than_a_panel_the_bar_stretches_to_it(desktop):
    stretched(desktop, "radius = { bottom_left = 12, bottom_right = 12 }")
    # The bar runs on past its ends to the card's sides, and no further.
    for x in (744, 760, 1160, 1176):
        desktop.assert_color((x, 22), SURFACE)
    for x in (736, 1184):
        desktop.assert_color((x, 22), SURFACE, present=False)
    # Its corners at its old ends, round (872, 32) and (1048, 32), squared
    # off, and the card's sides straight on down from its new ends.
    desktop.assert_color((862, 42), SURFACE)
    desktop.assert_color((1058, 42), SURFACE)
    desktop.assert_color((744, 60), SURFACE)
    desktop.assert_color((736, 60), SURFACE, present=False)


def test_a_short_bar_and_its_panel_are_one_shape_inside_one_line(desktop):
    """With a thick border, square corners on the card and a frame of curves
    alone, the bar and the card are one shape with one line round it, none
    between them, and once the card has folded back the bar has its own
    line again."""
    opened(
        desktop,
        "return { widgets = { left = { 'clock' }, center = {}, right = {} },"
        " border = 3.5, bar = { length = 200, thickness = 35,"
        " radius = { bottom_left = 16, bottom_right = 16 }, inverse_radius = 16 },"
        " panel = { radius = 0, inverse_radius = 35 },"
        " frame = { width = 0, inverse_radius = 33 } }",
        (ON_SHORT_CLOCK[0], 17),
        (740 + EMPTY[0], 35 + EMPTY[1]),
    )
    desktop.wait_until_still()
    # Where the bar's line ran along its bottom, from 32 down to 35.
    for x in (840, 900, 960, 1020, 1080):
        for y in (32, 33, 34):
            desktop.assert_color((x, y), SURFACE)
    # The line down the stretched bar's side runs on down the card's.
    for y in (20, 34, 60):
        desktop.assert_color((741, y), SURFACE, present=False)
        desktop.assert_color((746, y), SURFACE)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed", seconds=5)
    desktop.assert_color((960, 33), SURFACE, present=False)
    desktop.assert_color((960, 20), SURFACE)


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
    keeps the grab, which the card goes on holding. A screenshot takes a
    third of a second here, as long as the move, so the move is told by
    its log line rather than caught on its way."""
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::shell::place=debug,info")
    desktop = desktops()
    opened(desktop, CLOCK_AND_NET)
    desktop.click(*ON_NET, "BTN_LEFT")
    desktop.wait_for_log("panel moved to another widget")
    desktop.wait_for_color(IN_NET, SURFACE)
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
    desktop.assert_not_logged("popup dismissed", seconds=0.3)
