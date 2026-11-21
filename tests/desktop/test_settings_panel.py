import re
import time

import pytest
from harness import SURFACE, wait_for

# The card that a right-click at (800, 20) opens, below the bar: 560 wide
# and 400 deep, centred on the click, from 520 to 1080 and down to 444.
# Inside it, the empty part of its sidebar, below the pages, 40 in from its
# side and 360 down from its top. Clear of the figures in the top left
# corner, which reach to 308.
EMPTY = (40, 360)
INSIDE = (520 + EMPTY[0], 44 + EMPTY[1])
# Pulled off by its grip to (800, 450), 9 below its top: from 441 to 841,
# out of a neck's reach of the bar and of the monitor's bottom edge, which it
# would dock to.
PULLED = (520 + EMPTY[0], 441 + EMPTY[1])
# Below the panel, which the settings cover only filling the monitor.
BELOW = (300, 900)


# Appearance, the page the card opens on, and Bar show their sections from
# 100 down below their tabs, each a heading 32 high, folded, but for those
# of the bar's parts. Unfolded in place, a section's first row lies below
# its heading and the 26 of its first group's title, and each row is 34
# high.
HEADINGS = 100
HEADING = 32
FIRST_ROW = HEADING + 26 + 17
# General's first group, the colour scheme: its title, its Mode and Scheme
# rows, and the gap to the next group.
SCHEME = 110


def unfold(desktop, i, card=(520, 44)):
    """Unfolds section `i` of the page shown by a press on its heading, on the
    card with its top left corner at `card`, with the sections above it
    folded, and returns where its first row's middle is down the card."""
    x, y = card
    top = HEADINGS + i * HEADING
    desktop.click(x + 300, y + top + HEADING / 2, "BTN_LEFT")
    return top + FIRST_ROW


def bar_page(desktop, card=(520, 44)):
    """Turns to the Bar page, the sidebar's second, 108 down the card."""
    x, y = card
    desktop.click(x + 80, y + 108, "BTN_LEFT")


def opened(desktop):
    desktop.wait_for_panels()
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_color(INSIDE, SURFACE)
    assert "popup opened" in desktop.logged(), desktop.logged()
    # The keyboard and the clicks outside, a frame after it shows.
    desktop.wait_for_log("popup grabbed")


def test_a_right_click_on_the_bar_hangs_the_settings_below_it(desktop):
    opened(desktop)
    # Once it has stopped bouncing.
    wait_until_stopped(desktop)
    # From the bar's bottom edge, 44 px down, as tall as the card, and
    # centred on the click.
    x, y = INSIDE
    desktop.assert_color((x, 440), SURFACE)
    desktop.assert_color((x, 448), SURFACE, present=False)
    desktop.assert_color((516, y), SURFACE, present=False)
    desktop.assert_color((524, y), SURFACE)
    desktop.assert_color((1076, y), SURFACE)
    desktop.assert_color((1084, y), SURFACE, present=False)


@pytest.mark.local
def test_the_settings_curve_out_of_the_bar_and_round_their_free_corners(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # The concave corner left of the card, below the bar: filled where the
    # bar's edge meets the card's side, empty further out.
    desktop.assert_color((518, 45), SURFACE)
    desktop.assert_color((508, 56), SURFACE, present=False)
    # The card's bottom-left corner, rounded with a radius of 14.
    desktop.assert_color((521, 443), SURFACE, present=False)
    desktop.assert_color((534, 440), SURFACE)


def test_a_left_click_on_the_bar_closes_the_settings(desktop):
    opened(desktop)
    desktop.click(600, 20, "BTN_LEFT")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)


def test_a_click_outside_folds_the_settings_back(desktop):
    opened(desktop)
    desktop.click(1000, 600, "BTN_LEFT")
    desktop.wait_for_log("popup dismissed")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
    # Its surface goes once it has folded back.
    desktop.wait_for_log("popup closed")


def popup_draws(desktop):
    return desktop.logged().count("surface=popup")


def test_the_settings_animate_as_they_open_and_then_stop_drawing(desktop):
    opened(desktop)
    # Opening takes about half a second, a frame every 16 ms at 60 Hz.
    assert wait_for(lambda: popup_draws(desktop) >= 10), desktop.logged()
    wait_until_stopped(desktop)


def test_max_fps_caps_the_frames_of_an_animation(desktop):
    # Opening without a bounce or a sag, which takes 0.6 s, what it holds
    # arriving by then too, so that the count depends on the cap alone.
    desktop.configure(
        "return { animation = { max_fps = 10,"
        " popout = { stiffness = 260, damping = 1 }, wobble = { amount = 0 } } }"
    )
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_color(INSIDE, SURFACE)
    wait_until_stopped(desktop, seconds=5)
    # Some 36 frames at 60 Hz, 7 at 10 a second.
    assert 3 <= popup_draws(desktop) <= 11, desktop.logged()


def stopped(desktop):
    """No draw for 0.3 s, longer than any pause between two frames."""
    before = popup_draws(desktop)
    time.sleep(0.3)
    return popup_draws(desktop) == before


def wait_until_stopped(desktop, seconds=3.0):
    assert wait_for(lambda: stopped(desktop), seconds), desktop.logged()


def wait_for_changes(desktop, text, count=None):
    """Until changes.luau, where the panel keeps what is set on it, holds
    `text`, or holds it exactly `count` times."""
    changes = desktop.settings.with_name("changes.luau")

    def kept():
        if not changes.exists():
            return False
        held = changes.read_text()
        return text in held if count is None else held.count(text) == count

    assert wait_for(kept), changes.read_text() if changes.exists() else "none"


def test_escape_closes_the_settings(desktop):
    opened(desktop)
    desktop.key("Escape")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)


def test_a_clock_format_typed_into_its_field_is_set_at_enter(desktop):
    desktop.configure('return { widgets = { right = { "clock" } } }')
    opened(desktop)
    wait_until_stopped(desktop)
    # A widget's settings show only filling the monitor, which the button
    # left of the close button does. On its Bar page, the clock's chip,
    # alone in the bar's right part, at the strip's right end, 1850 in and
    # 343 down. A press on it shows the clock's settings, their section
    # scrolled to the top, and the bar's format, {:%H:%M}, in the field of
    # their second row, under the capsule's, 855 in and 496 down.
    desktop.click(1080 - 56, 44 + 38, "BTN_LEFT")
    desktop.wait_for_color(BELOW, SURFACE)
    wait_until_stopped(desktop)
    bar_page(desktop, (0, 0))
    wait_until_stopped(desktop)
    desktop.click(1850, 343, "BTN_LEFT")
    wait_until_stopped(desktop)
    desktop.click(855, 496, "BTN_LEFT")
    # Back past the brace, and the minutes and their colon gone: {:%H}.
    for key in ["End", "Left", "BackSpace", "BackSpace", "BackSpace", "Return"]:
        desktop.key(key)
    wait_for_changes(desktop, 'format = "{:%H}"')
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d", told), told
    # Escape, with no field typed into, closes them.
    desktop.key("Escape")
    desktop.wait_for_color(BELOW, SURFACE, present=False)


# The grip lies along the middle of the card's edge at the bar, 9 px below it.
GRIP = (800, 53)


def pull_off(desktop):
    desktop.drag([GRIP, (800, 250), (800, 450)], seconds=0.6)


def put_back(desktop):
    desktop.drag([(800, 450), (800, 250), (800, 60)], seconds=0.6)


def test_pulled_off_by_its_grip_the_card_stays_where_it_is_let_go(desktop):
    opened(desktop)
    pull_off(desktop)
    # Taken 9 px below its top, the card now runs from 441 to 841.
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
    wait_until_stopped(desktop, seconds=5)


def test_docked_again_under_the_bar_it_stays_pinned(desktop):
    opened(desktop)
    pull_off(desktop)
    desktop.wait_for_color(PULLED, SURFACE)
    put_back(desktop)
    desktop.wait_for_color(INSIDE, SURFACE)
    wait_until_stopped(desktop)
    # Moved by a hand, it is pinned under the bar too: a press on its grip
    # takes no grab, and a click elsewhere leaves it.
    desktop.click(*GRIP, "BTN_LEFT")
    desktop.click(1000, 600, "BTN_LEFT")
    desktop.assert_not_logged("popup dismissed", seconds=0.5)
    desktop.assert_color(INSIDE, SURFACE)


def test_a_choice_on_the_panel_applies_at_once_and_is_kept(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # The card from 520, 44, on its Bar page, whose first section, the bar's
    # own, shows from the start, and in it the second choice of the first
    # row, Vertical, at the row's end.
    bar_page(desktop)
    orientation = HEADINGS + FIRST_ROW
    desktop.click(520 + 546 - 14 - 35, 44 + orientation, "BTN_LEFT")
    wait_for_changes(desktop, "vertical")
    # Down the left side now, 44 wide, on both monitors.
    desktop.wait_for_workspaces([(44, 0, 1920 - 44, 1080)] * 2)
    # The panel goes with the bar, hanging beside it now, where it was along
    # it, from 44, 44: the same popup, never closed and opened again.
    desktop.wait_for_color((44 + EMPTY[0], 44 + EMPTY[1]), SURFACE)
    assert desktop.logged().count("popup opened") == 1, desktop.logged()
    assert "popup closed" not in desktop.logged(), desktop.logged()


def test_the_settings_fill_the_monitor_and_go_back_to_a_panel(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # Below the panel, and then inside the settings covering the monitor,
    # under their rows, and the bar too, over the OS's logo, 18 across at
    # (23, 22), whatever this machine's distribution's looks like: its left
    # side, away from the settings' badge. The full screen button is left of
    # the close button at the card's top right, 36 down.
    below, logo = (300, 900), (14, 13, 20, 32)
    desktop.assert_color(below, SURFACE, present=False)
    assert not desktop.covered(logo, SURFACE)
    desktop.click(1080 - 56, 44 + 38, "BTN_LEFT")
    desktop.wait_for_color(below, SURFACE)
    assert wait_for(lambda: desktop.covered(logo, SURFACE))
    # Its sections folded, nothing on it moves, and it stops drawing.
    wait_until_stopped(desktop)
    # Animations unfolded, the motions' animation in the second column,
    # beside their rows in the first, from 1040 across and 230 down, keeps
    # the settings drawing.
    unfold(desktop, 3, card=(0, 0))
    animation = (1100, 300, 1850, 700)
    before = picture(desktop, animation)
    assert wait_for(lambda: picture(desktop, animation) != before), "it stands still"
    assert not stopped(desktop), desktop.logged()
    desktop.click(1920 - 56, 38, "BTN_LEFT")
    desktop.wait_for_color(below, SURFACE, present=False)
    desktop.assert_color(INSIDE, SURFACE)
    wait_until_stopped(desktop)
    assert "popup closed" not in desktop.logged(), desktop.logged()


def test_filling_the_monitor_the_settings_stay_through_a_click_elsewhere(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    below = (300, 900)
    desktop.click(1080 - 56, 44 + 38, "BTN_LEFT")
    desktop.wait_for_color(below, SURFACE)
    wait_until_stopped(desktop)
    # A click in the middle of the other monitor, right of this one, leaves
    # them open, as it would a window.
    desktop.click(1920 + 960, 540, "BTN_LEFT")
    wait_until_stopped(desktop)
    desktop.assert_color(below, SURFACE)
    assert "popup closed" not in desktop.logged(), desktop.logged()
    # Clicked again, under their rows, they have the keyboard, and Escape
    # closes them.
    desktop.click(*below, "BTN_LEFT")
    desktop.key("Escape")
    desktop.wait_for_color(below, SURFACE, present=False)


def test_a_press_on_a_tab_unfolds_its_section_and_scrolls_it_to_the_top(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # Animations and Panels unfolded, which makes the page longer than the
    # card, turned to its end, and back by a press on the first tab,
    # General, which starts the strip at 160 in, whatever the font. In
    # General at the top, the scale, below the colour scheme, at the end of
    # its track, 482 in.
    unfold(desktop, 3)
    unfold(desktop, 1)
    desktop.scroll(520 + 300, 44 + 300, notches=40)
    wait_until_stopped(desktop)
    desktop.click(520 + 160 + 12, 44 + 64 + 14, "BTN_LEFT")
    wait_until_stopped(desktop)
    scale = HEADINGS + HEADING + SCHEME + 26 + 17
    desktop.click(520 + 482 - 1, 44 + scale, "BTN_LEFT")
    wait_for_changes(desktop, "scale = 2")


def test_a_family_picked_from_the_list_of_fonts_sets_the_font(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # General unfolded, and in it the button at the end of the font's row,
    # below the colour scheme and the Scale group's 76, which opens the
    # list over the page, 86 below its top at 64, the family set,
    # sans-serif, first, and serif second, 26 each.
    font = unfold(desktop, 0) + SCHEME + 76
    desktop.click(520 + 546 - 14 - 100, 44 + font, "BTN_LEFT")
    desktop.click(520 + 300, 44 + 64 + 86 + 26 + 13, "BTN_LEFT")
    wait_for_changes(desktop, 'family = "serif"')


def picture(desktop, box):
    """Every fourth row of the box (x0, y0, x1, y1)."""
    x0, y0, x1, y1 = box
    shot = desktop.pixels()
    return b"".join(shot.row(y, x0, x1) for y in range(y0, y1, 4))


def test_a_family_picked_on_the_panel_sets_all_three_looks(desktop):
    opened(desktop)
    wait_until_stopped(desktop)
    # The card from 520, 44: its first page, Appearance, its last section,
    # Controls, unfolded, and the button at the end of its first row,
    # Family, which opens the picker over the page; in it, Bold, the second
    # look, in the middle of the first line of three.
    family = unfold(desktop, 4)
    desktop.click(520 + 546 - 14 - 100, 44 + family, "BTN_LEFT")
    desktop.click(520 + 353, 44 + 64 + 30 + 20, "BTN_LEFT")
    wait_for_changes(desktop, '= "bold"', count=3)


# A bar from 760 to 1160, too short for the card, which hangs from the
# bar's middle, from 680 to 1240, and from the bar's edge at 44 down to 444,
# the bar stretched to it.
STRETCHED = (680 + EMPTY[0], 44 + EMPTY[1])


def stretched(desktop, text=""):
    desktop.configure(f"return {{ bar = {{ length = 400, {text} }} }}")
    desktop.click(960, 20, "BTN_RIGHT")
    desktop.wait_for_color(STRETCHED, SURFACE)
    wait_until_stopped(desktop)


def test_on_a_bar_shorter_than_the_settings_they_hang_from_its_middle(desktop):
    stretched(desktop)
    x, y = STRETCHED
    desktop.assert_color((684, y), SURFACE)
    desktop.assert_color((676, y), SURFACE, present=False)
    desktop.assert_color((1236, y), SURFACE)
    desktop.assert_color((1244, y), SURFACE, present=False)
    desktop.assert_color((x, 440), SURFACE)
    desktop.assert_color((x, 448), SURFACE, present=False)


@pytest.mark.local
def test_on_a_bar_shorter_than_the_settings_the_bar_stretches_to_them(desktop):
    stretched(desktop, "radius = { bottom_left = 12, bottom_right = 12 }")
    # The bar runs on past its ends to the card's sides, and no further.
    for x in (684, 720, 1200, 1236):
        desktop.assert_color((x, 22), SURFACE)
    for x in (676, 1244):
        desktop.assert_color((x, 22), SURFACE, present=False)
    # Its corners at its old ends, round (772, 32) and (1148, 32), squared
    # off, and the card's sides straight on down from its new ends.
    desktop.assert_color((762, 42), SURFACE)
    desktop.assert_color((1158, 42), SURFACE)
    desktop.assert_color((684, 60), SURFACE)
    desktop.assert_color((676, 60), SURFACE, present=False)


def test_a_short_bar_and_its_settings_are_one_shape_inside_one_line(desktop):
    """With a thick border, square corners on the card and a frame of curves
    alone, the bar and the card are one shape with one line round it, none
    between them, and once the card has folded back the bar has its own
    line again."""
    desktop.configure(
        "return { border = 3.5, bar = { length = 400, thickness = 35,"
        " radius = { bottom_left = 16, bottom_right = 16 }, inverse_radius = 16 },"
        " panel = { radius = 0, inverse_radius = 35 },"
        " frame = { width = 0, inverse_radius = 33 } }"
    )
    desktop.click(960, 17, "BTN_RIGHT")
    desktop.wait_for_color((680 + EMPTY[0], 35 + EMPTY[1]), SURFACE)
    wait_until_stopped(desktop)
    # Where the bar's line ran along its bottom, from 32 down to 35.
    for x in (700, 800, 960, 1120, 1220):
        for y in (32, 33, 34):
            desktop.assert_color((x, y), SURFACE)
    # The line down the stretched bar's side runs on down the card's.
    for y in (20, 34, 60):
        desktop.assert_color((681, y), SURFACE, present=False)
        desktop.assert_color((686, y), SURFACE)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed", seconds=5)
    desktop.assert_color((960, 33), SURFACE, present=False)
    desktop.assert_color((960, 20), SURFACE)


def test_the_settings_stay_open_as_the_bar_grows_to_fill_its_frame(desktop):
    desktop.configure(
        "return { border = 3, bar = { thickness = 34, gap = 18, length = 1200 },"
        " frame = { width = 16, inverse_radius = 33 } }"
    )
    # The bar runs from 360 to 1560, 18 inside the frame's 16, down to 68,
    # and the card hangs below it, from 680.
    x, y = 680, 68
    inside = (x + EMPTY[0], y + EMPTY[1])
    desktop.click(960, 50, "BTN_RIGHT")
    desktop.wait_for_color(inside, SURFACE)
    desktop.wait_for_log("popup grabbed")
    wait_until_stopped(desktop)
    # On its Bar page, the bar's own section, shown from the start, and in
    # it, Length dragged from the end of its track, 474 in, past it, where
    # the bar fills the frame: the frame's pieces before the bar change in
    # number, and the bar's surface is made again.
    bar_page(desktop, (x, y))
    row = y + HEADINGS + FIRST_ROW + 2 * 34
    desktop.drag([(x + 474 - 2, row), (x + 474 + 6, row)])
    wait_for_changes(desktop, "length = 1920")
    # The grab, taken again from the bar's new surface.
    desktop.wait_for_log("popup grabbed", count=2)
    assert "popup closed" not in desktop.logged(), desktop.logged()
    desktop.assert_color(inside, SURFACE)
    # Which hears of a click outside.
    desktop.click(100, 900, "BTN_LEFT")
    desktop.wait_for_color(inside, SURFACE, present=False)
