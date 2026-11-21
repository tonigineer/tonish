import re
import subprocess
import time

import pytest
from harness import SURFACE, wait_for

# The settings, which a right-click on the bar opens over the whole monitor,
# the bar's place included. Inside them, the empty part of their sidebar,
# below the pages, 40 in and 360 down; and the page below its folded
# sections.
INSIDE = (40, 360)
BELOW = (600, 700)
# Off the settings, on the other monitor, where a click closes them.
ELSEWHERE = (1920 + 960, 540)


# Appearance, the page the settings open on, and Bar show their sections
# from 100 down below their tabs, each a heading 32 high, folded, but for
# that of the bar's parts. The groups of a section unfolded fill two
# columns, from 160 to 1028 and from 1038 to 1906 across, each group the
# shorter one so far, and under each row's label is what it does.
HEADINGS = 100
HEADING = 32


def unfold(desktop, i):
    """Unfolds section `i` of the page shown by a press on its heading, with
    the sections above it folded."""
    top = HEADINGS + i * HEADING
    desktop.click(300, top + HEADING / 2, "BTN_LEFT")


def bar_page(desktop):
    """Turns to the Bar page, the sidebar's second, 108 down."""
    desktop.click(80, 108, "BTN_LEFT")


def opened(desktop):
    desktop.wait_for_panels()
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_color(INSIDE, SURFACE)
    assert "popup opened" in desktop.logged(), desktop.logged()
    # The keyboard and the clicks on the other monitor, a frame after it
    # shows.
    desktop.wait_for_log("popup grabbed")


def test_a_right_click_on_the_bar_opens_the_settings_over_the_whole_monitor(
    desktop,
):
    # The clock alone in the bar's middle, which the settings hide under
    # the empty middle of their heading; and the monitor's corners, square
    # as shipped, as the settings' are.
    desktop.configure(
        'return { widgets = { left = {}, center = { "clock" }, right = {} } }'
    )
    clock = (940, 14, 980, 30)
    corners = [(3, 3), (1916, 3), (3, 1076), (1916, 1076)]
    assert wait_for(lambda: not desktop.covered(clock, SURFACE)), "no clock"
    opened(desktop)
    desktop.wait_until_still()
    assert desktop.covered(clock, SURFACE), "the clock shows"
    for point in [*corners, BELOW]:
        desktop.assert_color(point, SURFACE)


def time_of(line):
    """When tonish logged `line`, in seconds since it started."""
    return float(line.split()[0].rstrip("s"))


def test_the_settings_zoom_in_and_then_stop_drawing(desktop):
    opened(desktop)
    # Zooming in and what they hold arriving take about half a second, a
    # frame every 16 ms at 60 Hz.
    assert wait_for(lambda: desktop.draws("popup") >= 10), desktop.logged()
    desktop.wait_until_still()


def test_the_settings_stop_drawing_half_a_second_after_they_open(desktop):
    # Over the whole monitor, their side lies on the bar's edge, whose
    # waves and kicks would keep them drawing for a second more.
    opened(desktop)
    time.sleep(1.5)
    log = desktop.logged()
    press = next(line for line in log.splitlines() if "button=Right" in line)
    last = time_of(desktop.drew_lines("popup")[-1])
    assert last - time_of(press) < 0.6, log


def test_a_click_anywhere_on_their_monitor_keeps_the_settings_open(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # On the bar's place, the empty page, and the empty sidebar.
    for point in [(600, 20), BELOW, INSIDE]:
        desktop.click(*point, "BTN_LEFT")
    time.sleep(0.5)
    desktop.assert_color(INSIDE, SURFACE)
    assert "popup closed" not in desktop.logged(), desktop.logged()
    assert desktop.logged().count("popup opened") == 1, desktop.logged()


def test_a_click_on_the_other_monitor_closes_the_settings(desktop):
    opened(desktop)
    desktop.click(*ELSEWHERE, "BTN_LEFT")
    desktop.wait_for_log("popup dismissed")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)


def test_escape_closes_the_settings(desktop):
    opened(desktop)
    desktop.key("Escape")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)


def test_max_fps_caps_the_frames_of_an_animation(desktop):
    # Without a wobble, so that the count depends on the cap alone.
    desktop.configure(
        "return { animation = { max_fps = 10, wobble = { amount = 0 } } }"
    )
    desktop.click(800, 20, "BTN_RIGHT")
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.wait_until_still(seconds=5)
    # Some half a second as the settings zoom in and what they hold
    # arrives: some 30 frames at 60 Hz, 5 at 10 a second.
    assert 2 <= desktop.draws("popup") <= 9, desktop.logged()


def wait_for_changes(desktop, text, count=None):
    """Until changes.luau, where the settings keep what is set on them,
    holds `text`, or holds it exactly `count` times."""
    changes = desktop.settings.with_name("changes.luau")

    def kept():
        if not changes.exists():
            return False
        held = changes.read_text()
        return text in held if count is None else held.count(text) == count

    assert wait_for(kept), changes.read_text() if changes.exists() else "none"


def test_a_clock_format_typed_into_its_field_is_set_at_enter(desktop):
    desktop.configure('return { widgets = { right = { "clock" } } }')
    opened(desktop)
    desktop.wait_until_still()
    # On the Bar page, the clock's chip, alone in the bar's right part, at
    # the strip's right end, 1849 in and 333 down. A press on it shows the
    # clock's settings, their section scrolled to the top, and the bar's
    # format, {:%H:%M}, in the field of their second row, under the
    # capsule's, 855 in and 497 down.
    bar_page(desktop)
    desktop.wait_until_still()
    desktop.click(1849, 333, "BTN_LEFT")
    desktop.wait_until_still()
    desktop.click(855, 497, "BTN_LEFT")
    # Back past the brace, and the minutes and their colon gone: {:%H}.
    for key in ["End", "Left", "BackSpace", "BackSpace", "BackSpace", "Return"]:
        desktop.key(key)
    wait_for_changes(desktop, 'format = "{:%H}"')
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d", told), told
    # Escape, with no field typed into, closes them.
    desktop.key("Escape")
    desktop.wait_for_color(BELOW, SURFACE, present=False)


def test_a_choice_on_the_settings_applies_at_once_and_is_kept(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # On the Bar page, its first section, the bar's own, unfolded, and in
    # it the second choice of the first row, Vertical, at the row's end in
    # the first column, 979 in and 174 down.
    bar_page(desktop)
    unfold(desktop, 0)
    desktop.click(979, 174, "BTN_LEFT")
    wait_for_changes(desktop, "vertical")
    # Down the left side now, 44 wide, on both monitors.
    desktop.wait_for_workspaces([(44, 0, 1920 - 44, 1080)] * 2)
    # The same popup, never closed and opened again, over the monitor.
    desktop.wait_until_still()
    desktop.assert_color(INSIDE, SURFACE)
    assert desktop.logged().count("popup opened") == 1, desktop.logged()
    assert "popup closed" not in desktop.logged(), desktop.logged()


def test_the_motions_animation_runs_beside_their_rows(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # Animations unfolded, the motions' animation in the second column,
    # beside their rows in the first, from 1038 across and 232 down, keeps
    # the settings drawing.
    unfold(desktop, 3)
    animation = (1100, 300, 1600, 650)
    before = picture(desktop, animation)
    assert wait_for(lambda: picture(desktop, animation) != before), "it stands still"
    assert not desktop.still(), desktop.logged()


def test_a_press_on_a_tab_unfolds_its_section_and_scrolls_it_to_the_top(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # Controls, Frame and Panels unfolded, which makes the page longer than
    # the settings, turned to its end, and back by a press on the first tab,
    # General, which starts the strip at 160 in, whatever the font. In
    # General at the top, the scale, the first row of the second column,
    # beside the colour scheme, 174 down, at the end of its track, 1833 in.
    for i in (4, 2, 1):
        unfold(desktop, i)
    desktop.scroll(300, 300, notches=40)
    desktop.wait_until_still()
    desktop.click(160 + 12, 64 + 14, "BTN_LEFT")
    desktop.wait_until_still()
    desktop.click(1833 - 1, 174, "BTN_LEFT")
    wait_for_changes(desktop, "scale = 2")


def test_a_family_picked_from_the_list_of_fonts_sets_the_font(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # General unfolded, and in it the button at the end of the font's row,
    # in the second column under the Scale group, 1790 in and 307 down,
    # which opens the list below it, from 411 down, the family set,
    # sans-serif, first, and serif second, 26 each.
    unfold(desktop, 0)
    desktop.click(1790, 307, "BTN_LEFT")
    desktop.click(1600, 411 + 26 + 13, "BTN_LEFT")
    wait_for_changes(desktop, 'family = "serif"')


def picture(desktop, box):
    """Every fourth row of the box (x0, y0, x1, y1)."""
    x0, y0, x1, y1 = box
    shot = desktop.pixels()
    return b"".join(shot.row(y, x0, x1) for y in range(y0, y1, 4))


def lighter_family(desktop):
    """A family whose face two steps lighter than regular, in which the
    settings set what describes a setting, is a face of its own, which
    loads apart from the bar's: on sans-serif, the two are often one file.
    None where fontconfig finds none."""

    def fc(*args):
        found = subprocess.run(
            args, env=desktop.env, capture_output=True, text=True, check=False
        )
        return found.stdout

    def face(family, weight):
        escaped = re.sub(r"([\\:,-])", r"\\\1", family)
        return fc(
            "fc-match", "--format=%{file}\t%{index}", f"{escaped}:weight={weight}"
        )

    families = sorted(set(fc("fc-list", "--format=%{family[0]}\n").splitlines()))
    return next(
        (f for f in families if f and face(f, "regular") != face(f, "extralight")),
        None,
    )


def test_the_settings_first_frame_with_text_loads_no_font(desktops, monkeypatch):
    # Their faces load on a thread as soon as the bar chooses them, rather
    # than at the first frame that sets text in them, which waited for
    # fontconfig and the file.
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::fonts=debug,info")
    desktop = desktops()
    family = lighter_family(desktop)
    if family is None:
        pytest.skip("no family has a lighter face of its own")
    desktop.wait_for_log("font loaded")
    before = desktop.logged().count("font loaded")
    desktop.configure(f'return {{ font = {{ family = "{family}" }} }}')
    # Its regular face and its lighter one, on a thread.
    desktop.wait_for_log("font loaded", count=before + 2)
    time.sleep(0.5)
    opened(desktop)
    desktop.wait_until_still()
    log = desktop.logged()
    after = log[log.rindex("button=Right") :]
    assert "font loaded" not in after, log


def test_sweeping_the_list_of_fonts_gives_its_memory_back(desktops):
    # On the CPU, since Mesa's software renderer holds memory of its own
    # for the frames it draws, which would hide the faces'.
    desktop = desktops("--disable-gpu")
    opened(desktop)
    desktop.wait_until_still()
    desktop.key("Escape")
    desktop.wait_for_log("popup closed")
    time.sleep(0.5)
    before = desktop.memory()
    opened(desktop)
    desktop.wait_until_still()
    # The list of fonts, opened as by a family picked from it, every family
    # in it under the pointer in turn, from its first line at 424 down,
    # eight lines at a time and six scrolled by each two notches.
    unfold(desktop, 0)
    desktop.click(1790, 307, "BTN_LEFT")
    desktop.wait_until_still()
    for _ in range(12):
        for line in range(8):
            desktop.move(1600, 424 + 26 * line)
            time.sleep(0.05)
        desktop.scroll(1600, 500, notches=2)
        time.sleep(0.1)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed", count=2)
    # Faces are let go and the memory trimmed on a thread.
    time.sleep(1.0)
    assert desktop.memory() - before < 32 * 1024, (before, desktop.memory())


def test_a_family_picked_on_the_settings_sets_all_three_looks(desktop):
    opened(desktop)
    desktop.wait_until_still()
    # The first page, Appearance, its last section, Controls, unfolded, and
    # the button at the end of its first row, Family, 912 in and 302 down,
    # which opens the picker below it, across both columns; in it, Bold,
    # the second look, in the middle of its first line, 598 in and 395 down.
    unfold(desktop, 4)
    desktop.click(912, 302, "BTN_LEFT")
    desktop.click(598, 395, "BTN_LEFT")
    wait_for_changes(desktop, '= "bold"', count=3)


def test_the_settings_stay_open_as_the_bar_grows_to_fill_its_frame(desktop):
    desktop.configure(
        "return { border = 3, bar = { thickness = 34, gap = 18, length = 1200 },"
        " frame = { width = 16, inverse_radius = 33 } }"
    )
    # The bar runs from 360 to 1560, 18 inside the frame's 16, down to 68,
    # and the settings cover the monitor, the frame too.
    desktop.click(960, 50, "BTN_RIGHT")
    desktop.wait_for_color(INSIDE, SURFACE)
    desktop.wait_for_log("popup grabbed")
    desktop.wait_until_still()
    # On the Bar page, the bar's own section unfolded, and in it, Length,
    # 322 down, dragged from the end of its track, 956 in, past it, where
    # the bar fills the frame: the frame's pieces before the bar change in
    # number, and the bar's surface is made again.
    bar_page(desktop)
    unfold(desktop, 0)
    desktop.drag([(956 - 2, 322), (956 + 6, 322)])
    wait_for_changes(desktop, "length = 1920")
    # The grab, taken again from the bar's new surface.
    desktop.wait_for_log("popup grabbed", count=2)
    assert "popup closed" not in desktop.logged(), desktop.logged()
    desktop.assert_color(INSIDE, SURFACE)
    # Which hears of a click on the other monitor.
    desktop.click(*ELSEWHERE, "BTN_LEFT")
    desktop.wait_for_color(INSIDE, SURFACE, present=False)
