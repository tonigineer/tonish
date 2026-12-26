"""The settings, which a right-click on the bar opens in a window of their
own, an xdg-toplevel that sway tiles into the room the bar leaves, as the
harness has them, rather than filling the monitor, as they ship: on the
left monitor, 1920 wide from its side. Every place below is in tonish's
pixels from the corner of what the window draws, at the shipped font size.

A sidebar, 14 to 178 across, holds the profile, 14 to 42 down, and the areas
from 52 down, in four sections, each under a heading 24 high, and 30 each,
the one that shows marked by a bar in the accent 14 to 17 across. Past it,
from 578 to 1338, is the page of the area that shows: under its name, on a
line 28 down, over which Ctrl+F brings the find bar, 748 to 1168 across and
15 to 41 down, and under the tabs of the area's parts, 52 to 80 down, one or
several, which stay as the page scrolls, each part under a heading 40 high,
and its groups one under another, each group under a title 26 high and each
row 34. A row's control ends 14 inside its group's end. The ✕ that closes
the window ends the name's line, 30 wide and 14 inside the window's edge.

After a page of several parts runs their gauge, 8 wide, its middle 1345
across, with a stretch for each part down the rows' room, the last ending
14 above the window's end, and such a page scrolls until its last part's
heading is under the tabs. A window this wide has the room after the gauge
for the parts' names, 1361 to 1538 across, each level with its stretch, and
after them for a card, 1566 to 1906, which says what the row under the
pointer does, which its label leaves out; the page stands before the middle
of the room past the sidebar to leave them theirs. A window too narrow for
the names has the page in the middle of that room, moved towards the
sidebar by what the gauge's tag lacks after it, as far as the sidebar lets
it: at 980 wide, from 196 to 956.

Only places that no font moves are named: a tab is as wide as its name, and
a row with words under its label as high as their lines, so the tests keep
to the first tab, the tab after the one marked, and rows with none of those
words above them: in a window wide enough for the card, which says them in
the rows' place, at the start of the part under the tabs, or in what the
search found. A page's parts share its gauge as they share the page, so a
place on the gauge is named only where the page's rows are the same on every
machine, or at the gauge's end.
"""

import re
import shutil
import struct
import subprocess
import time
import zlib

import pytest
from harness import PRIMARY, SETTINGS, SURFACE, near, wait_for

# The sidebar's sections, in its order, each with its areas, as `AREAS` in
# `settings/areas/mod.rs` has them.
SECTIONS = (
    ("Look", ("Appearance", "Colours", "Motion")),
    (
        "Shell",
        ("Bar", "Screen", "Panels & Hovers", "Level Indicator", "Notifications"),
    ),
    ("Widgets", ("Desktop", "Media", "Network", "System", "Power")),
    ("tonish", ("Settings & Drawing", "About")),
)
# The row of pixels the mark under the tab marked lies on, the middle of
# the first row of a part's first groups, under the tabs and the part's
# heading, at the top of the page, and that of the first row the search
# found, which shows neither.
TAB_MARK = 78
FIRST_ROW = 171
FOUND_ROW = 95
# The middle of the About area's first graph, of the frames a second: in
# Now, the second group, on the first of its two tiles, 603 to 943 across
# and 358 to 418 down.
ON_GRAPH = (773, 388)
# sway's criteria for the window.
WINDOW = f'[app_id="{SETTINGS}"]'
# Off the window, on the other monitor.
ELSEWHERE = (1920 + 960, 540)
# The launcher on the bar, which `tonish msg launcher` opens.
LAUNCHER = 'return { widgets = { left = { "launcher", "os" } } }'


def opened(desktop, at=(800, 20)):
    """The settings open, by a right-click on the bar at `at`, without the
    figures in the monitor's corner, which lie over the window's own and
    over its first tabs."""
    desktop.wait_for_panels()
    desktop.hide_hud()
    desktop.open_settings(at)


def click(desktop, x, y):
    desktop.click(*desktop.within(SETTINGS, x, y), "BTN_LEFT")


def line_of(area):
    """The middle of `area`'s line in the sidebar, down the window: 14 below
    where the areas start, past the 30 of every area before it and the 24
    of every section's heading down to its own."""
    before = 0
    for headings, (_, areas) in enumerate(SECTIONS, start=1):
        if area in areas:
            return 52 + 24 * headings + 30 * (before + areas.index(area)) + 14
        before += len(areas)
    raise ValueError(f"no area {area}")


def marked(desktop, area="Appearance"):
    """Whether the sidebar marks `area` as the one that shows, which is
    Appearance as the settings open, and none while the search has found
    something or the sidebar is folded away. A screenshot at half the
    monitor's scale rings at the mark's edges, hence the wide tolerance."""
    x, y = desktop.within(SETTINGS, 15, line_of(area))
    return near(desktop.at(x, y), PRIMARY, by=24)


def show(desktop, area):
    """Turns to `area` by a press on its line in the sidebar."""
    click(desktop, 80, line_of(area))
    assert wait_for(lambda: marked(desktop, area)), f"{area} does not show"
    desktop.wait_until_still("window")


def show_drawing(desktop, area):
    """Turns to `area`, whose page keeps the window drawing, as About's
    graphs and the motions' animation do, so that it never comes to rest as
    `show` waits for."""
    click(desktop, 80, line_of(area))
    assert wait_for(lambda: marked(desktop, area)), f"{area} does not show"


def tab_mark(desktop):
    """Where the mark under the tab marked starts and ends across the
    window, or None where no tab is marked, read with the tolerance
    `marked` reads the sidebar's with."""
    x, y = desktop.within(SETTINGS, 0, TAB_MARK)
    shot = desktop.pixels()
    lit = [i for i in range(196, 1476) if near(shot.at(x + i, y), PRIMARY, by=24)]
    return (lit[0], lit[-1] + 1) if lit else None


def next_tab(desktop):
    """Glides to the part after the one marked, by a press on its tab,
    which starts 9 past the mark under the one before it: found from the
    mark, since no tab but the first starts at the same place in every
    font."""
    before = tab_mark(desktop)
    assert before is not None, "no tab is marked"
    click(desktop, before[1] + 20, 66)
    assert wait_for(lambda: tab_mark(desktop) not in (None, before)), (
        "the same tab is marked"
    )


def motions(desktop):
    """Turns to Motion, whose first part, Springs, has the motions'
    animation right under its heading, at the top of the page."""
    show_drawing(desktop, "Motion")


def find(desktop, words):
    """`words` typed into the find bar, which Ctrl+F brings down, and what
    it found drawn: of no one area, so that none is marked."""
    desktop.key("f", control=True)
    desktop.type(words)
    assert wait_for(lambda: not marked(desktop)), "the search found nothing"
    desktop.wait_until_still("window")


def wait_for_changes(desktop, text, count=None):
    """Until changes.luau, where the settings keep what is set in them,
    holds `text`, or holds it exactly `count` times."""
    changes = desktop.settings.with_name("changes.luau")

    def kept():
        if not changes.exists():
            return False
        held = changes.read_text()
        return text in held if count is None else held.count(text) == count

    assert wait_for(kept), changes.read_text() if changes.exists() else "none"


def opens_as(desktop, mode):
    """The settings opening as `mode` says: "maximized" as they ship,
    "fullscreen", or "normal" as the harness has them. In changes.luau,
    whose settings win over config.luau's, and until tonish has read it; as
    a plain string, as the window writes it, since changes.luau runs
    without the constants."""
    desktop.wait_for_panels()
    before = desktop.logged().count("settings changed")
    desktop.settings.with_name("changes.luau").write_text(
        f'return {{ nzxt = {{ control = false }}, settings = {{ window = "{mode}" }} }}\n'
    )
    assert wait_for(lambda: desktop.logged().count("settings changed") > before), (
        desktop.logged()
    )


def picture(desktop, box):
    """Every fourth row of the box (x0, y0, x1, y1)."""
    x0, y0, x1, y1 = box
    shot = desktop.pixels()
    return b"".join(shot.row(y, x0, x1) for y in range(y0, y1, 4))


# ── The window ────────────────────────────────────────────────────────────────


def test_a_right_click_on_the_bar_opens_the_settings_in_a_window(desktop):
    # The clock alone in the bar's middle, which shows on beside the window
    # as the rest of the bar does.
    desktop.configure(
        'return { widgets = { left = {}, center = { "clock" }, right = {} } }'
    )
    clock = (940, 14, 980, 30)
    assert wait_for(lambda: not desktop.covered(clock, SURFACE)), "no clock"
    assert desktop.msg("settings") == "closed"
    # A place in the room the bar leaves, which shows nothing of tonish's
    # until the window does: 400 in and 700 down, between the sidebar and
    # the page, which starts 578 in, it has only its ground.
    in_the_room = (400, 44 + 700)
    desktop.assert_color(in_the_room, SURFACE, present=False)
    opened(desktop)
    window = desktop.window(SETTINGS)
    assert window["name"] == "tonish settings", window
    # A window as any other, tiled into that room, rather than a popup over
    # the monitor.
    assert desktop.within(SETTINGS, 0, 0) == (0, 44), window["rect"]
    desktop.assert_color(in_the_room, SURFACE)
    assert "popup opened" not in desktop.logged(), desktop.logged()
    assert not desktop.covered(clock, SURFACE), "the clock is hidden"
    assert desktop.workspaces() == [(0, 44, 1920, 1036)] * 2
    assert desktop.msg("settings") == "open"


def test_the_window_closes_when_sway_kills_it(desktop):
    opened(desktop)
    desktop.swaymsg(WINDOW, "kill")
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    desktop.wait_for_log("settings closed")
    assert desktop.msg("settings") == "closed"
    # Closed rather than only hidden: the next right-click opens another.
    desktop.open_settings()
    assert desktop.logged().count("settings opened") == 2, desktop.logged()


def test_the_settings_message_opens_closes_and_toggles_the_window(desktop):
    desktop.wait_for_panels()
    assert desktop.msg("settings") == "closed"
    # Ok, which `tonish msg` doesn't print.
    assert desktop.msg("settings", "open") == ""
    desktop.settings_ready()
    assert desktop.msg("settings") == "open"
    # Open already, they stay as they are.
    assert desktop.msg("settings", "open") == ""
    assert desktop.msg("settings", "toggle") == "closed"
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    seen = len(desktop.logged())
    assert desktop.msg("settings", "toggle") == "opened"
    desktop.settings_ready(seen)
    assert desktop.msg("settings", "close") == ""
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    assert desktop.msg("settings") == "closed"
    assert desktop.logged().count("settings opened") == 2, desktop.logged()


def test_escape_leaves_the_window_open(desktop):
    opened(desktop)
    window = desktop.window(SETTINGS)["id"]
    assert marked(desktop)
    # With nothing open in the window, it does nothing.
    desktop.key("Escape")
    # What the search finds is of no one area, so none is marked while the
    # find bar holds text. Escape empties the bar and puts it away, and
    # once more does nothing again.
    desktop.key("f", control=True)
    desktop.type("clock")
    assert wait_for(lambda: not marked(desktop)), "the search found nothing"
    desktop.key("Escape")
    assert wait_for(lambda: marked(desktop)), "the search still shows"
    desktop.key("Escape")
    time.sleep(0.5)
    assert desktop.window(SETTINGS)["id"] == window
    assert "settings closed" not in desktop.logged(), desktop.logged()
    assert desktop.msg("settings") == "open"


def test_the_quit_button_closes_the_window_and_tonish_runs_on(desktop):
    opened(desktop)
    # The ✕'s middle.
    width = desktop.window(SETTINGS)["window_rect"]["width"]
    click(desktop, width - 14 - 15, 28)
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    desktop.wait_for_log("settings closed")
    assert desktop.msg("settings") == "closed"


def test_colon_q_in_the_window_closes_it(desktop):
    """`:` typed in the window opens the shell's command line, whose card
    sway gives the keyboard over the window, and `:q` there closes the
    window as vim's closes one, while tonish runs on."""
    desktop.configure(LAUNCHER)
    opened(desktop)
    seen = len(desktop.logged())
    desktop.type(":")
    assert wait_for(lambda: desktop.msg("launcher") == ":"), desktop.msg("launcher")
    entered = "keyboard entered on=Some(Popup("
    assert wait_for(lambda: entered in desktop.logged()[seen:]), desktop.logged()
    desktop.type("q")
    assert wait_for(lambda: desktop.msg("launcher") == ":q"), desktop.msg("launcher")
    desktop.key("Return")
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    assert desktop.msg("settings") == "closed"
    assert "command line could not open" not in desktop.logged(), desktop.logged()


def test_ctrl_f_brings_the_find_bar_down_and_escape_puts_it_away(desktop):
    def page_shows():
        """Whether the title's line shows the window's ground where the find
        bar comes to rest, inside its edges, clear of the area's name at the
        page's start."""
        x0, y0 = desktop.within(SETTINGS, 768, 20)
        x1, y1 = desktop.within(SETTINGS, 1148, 37)
        return desktop.covered((x0, y0, x1, y1), SURFACE)

    opened(desktop)
    desktop.wait_until_still("window")
    assert page_shows()
    find(desktop, "clock")
    assert not page_shows()
    desktop.key("Escape")
    assert wait_for(lambda: marked(desktop)), "the search still shows"
    desktop.wait_until_still("window")
    assert page_shows()


def test_the_settings_open_as_the_setting_says(desktop):
    def mode_becomes(mode):
        assert wait_for(lambda: desktop.window(SETTINGS)["fullscreen_mode"] == mode), (
            desktop.window(SETTINGS)
        )

    def closed():
        assert desktop.msg("settings", "close") == ""
        assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()

    # As the harness has them, a window sway tiles.
    opened(desktop)
    assert desktop.window(SETTINGS)["fullscreen_mode"] == 0
    closed()
    # Maximized, as they ship, which sway ignores: a window it tiles too.
    # Asked again once the first frame is applied, since Hyprland drops a
    # maximize asked before the window maps.
    opens_as(desktop, "maximized")
    desktop.open_settings()
    desktop.wait_for_log("window asks to be maximized")
    log = desktop.logged()
    assert "window opened name=settings mode=Maximized" in log, log
    assert log.index("window asks to be maximized") > log.rindex("window opened"), log
    window = desktop.window(SETTINGS)
    assert window["fullscreen_mode"] == 0, window
    assert desktop.within(SETTINGS, 0, 0) == (0, 44), window["rect"]
    closed()
    # Fullscreen, over the bar, the whole monitor, from their first frame.
    opens_as(desktop, "fullscreen")
    desktop.open_settings()
    window = desktop.window(SETTINGS)
    assert window["fullscreen_mode"] == 1, window
    assert desktop.within(SETTINGS, 0, 0) == (0, 0), window["rect"]
    assert (window["rect"]["width"], window["rect"]["height"]) == (1920, 1080)
    # Changed while they are open, the window takes each at once. Maximized
    # after a fullscreen is asked again after a frame too, since Hyprland
    # swallows the first maximize after a fullscreen ends.
    asked = desktop.logged().count("window asks to be maximized")
    opens_as(desktop, "maximized")
    mode_becomes(0)
    desktop.wait_for_log("window asks to be maximized", count=asked + 1)
    opens_as(desktop, "fullscreen")
    mode_becomes(1)
    opens_as(desktop, "normal")
    mode_becomes(0)
    assert desktop.logged().count("window opened") == 3, desktop.logged()


def test_escape_closes_the_fullscreen_settings(desktop):
    opens_as(desktop, "fullscreen")
    opened(desktop)
    # Once it has emptied the find bar and put it away.
    desktop.key("f", control=True)
    desktop.type("clock")
    assert wait_for(lambda: not marked(desktop)), "the search found nothing"
    desktop.key("Escape")
    assert wait_for(lambda: marked(desktop)), "the search still shows"
    assert desktop.msg("settings") == "open"
    desktop.key("Escape")
    assert wait_for(lambda: desktop.window(SETTINGS) is None), desktop.logged()
    desktop.wait_for_log("settings closed")
    assert desktop.msg("settings") == "closed"


def test_clicks_on_the_bar_and_the_other_monitor_leave_the_window_open(desktop):
    opened(desktop)
    window = desktop.window(SETTINGS)["id"]
    # The bar beside the window, the other monitor's, and the empty room
    # under that one: a click there folds a panel, and leaves a window be.
    for point in [(600, 20), (1920 + 600, 20), ELSEWHERE]:
        desktop.click(*point, "BTN_LEFT")
    time.sleep(0.5)
    assert desktop.window(SETTINGS)["id"] == window
    assert "settings closed" not in desktop.logged(), desktop.logged()


def test_the_window_draws_nothing_once_it_has_opened(desktop):
    opened(desktop)
    # Opening ends with a frame or two still to come: the one at the size
    # sway tiles the window to, and the first the GPU draws once the window
    # moves to it, which Mesa's software renderer draws a few hundred
    # milliseconds later under load. Counted from before them, they read as
    # drawing on.
    desktop.wait_until_still("window")
    drawn = desktop.draws("window")
    assert drawn, desktop.logged()
    time.sleep(1.0)
    assert desktop.draws("window") == drawn, desktop.logged()


def test_the_window_resized_lays_out_again(desktop):
    opened(desktop)
    # Colours, whose first row, Mode, ends in three segments.
    show(desktop, "Colours")
    # Floating, 600 wide: narrower than 640, the sidebar folds, and the
    # page runs from the window's margin to 586. Mode has its third
    # segment, Dark, 502 to 572 across there, where the wider window had
    # the room before the page. Each size waits for the one before to be
    # drawn: sway reads a floating window's frame at its old size as the
    # window resizing itself, kitty's as much as tonish's, and drops the
    # size it was asked for meanwhile.
    seen = len(desktop.logged())
    desktop.swaymsg(WINDOW, "floating", "enable")
    desktop.settings_sized(980, 700, seen)
    desktop.swaymsg(WINDOW, "resize", "set", "600", "700")
    desktop.settings_sized(600, 700, seen)
    assert wait_for(lambda: not marked(desktop, "Colours")), "the sidebar shows"
    click(desktop, 537, FIRST_ROW)
    wait_for_changes(desktop, 'mode = "dark"')
    # The button before the area's name, 14 to 44 across and 28 down,
    # brings the sidebar out over the page, and a press beside it sends it
    # back.
    click(desktop, 29, 28)
    assert wait_for(lambda: marked(desktop, "Colours")), "the sidebar stays folded"
    click(desktop, 400, 400)
    assert wait_for(lambda: not marked(desktop, "Colours")), "the sidebar stays out"
    # 1400 wide: the sidebar beside the page again, which runs from 411 to
    # 1171, in the middle of its room, with the parts' names after its
    # gauge. Mode's second segment, Light, is 1017 to 1087 across.
    seen = len(desktop.logged())
    desktop.swaymsg(WINDOW, "resize", "set", "1400", "700")
    desktop.settings_sized(1400, 700, seen)
    assert wait_for(lambda: marked(desktop, "Colours")), "the sidebar stays folded"
    click(desktop, 1052, FIRST_ROW)
    wait_for_changes(desktop, 'mode = "light"')


# ── What is set in it ─────────────────────────────────────────────────────────


def test_a_choice_in_the_window_applies_at_once(desktop):
    opened(desktop)
    window = desktop.window(SETTINGS)["id"]
    # Found by its name in the settings file, Orientation is alone in what
    # the search found, at the top of the page, and its second segment,
    # Vertical, ends the row: 1254 to 1324 across.
    find(desktop, "bar.orientation")
    click(desktop, 1289, FOUND_ROW)
    wait_for_changes(desktop, "vertical")
    # Down the left side now, 44 wide, on both monitors, and the window,
    # the same one, in the room that leaves, laid out for it.
    desktop.wait_for_workspaces([(44, 0, 1920 - 44, 1080)] * 2)
    assert wait_for(lambda: desktop.within(SETTINGS, 0, 0) == (44, 0)), desktop.window(
        SETTINGS
    )
    desktop.wait_for_log("window configured size=(1876, 1080)")
    assert desktop.window(SETTINGS)["id"] == window
    assert desktop.logged().count("window opened") == 1, desktop.logged()
    assert "settings closed" not in desktop.logged(), desktop.logged()


def test_a_clock_format_typed_into_its_field_is_set_at_enter(desktop):
    opened(desktop)
    # The bar's format, {:%H:%M}, alone in what the search finds by its
    # name in the settings file, in a field 1038 to 1324 across and 82 to
    # 108 down. A press there takes the keys from the find bar.
    find(desktop, "clock.format")
    click(desktop, 1181, FOUND_ROW)
    # Back past the brace, and the minutes and their colon gone: {:%H}.
    for key in ["End", "Left", "BackSpace", "BackSpace", "BackSpace", "Return"]:
        desktop.key(key)
    wait_for_changes(desktop, 'format = "{:%H}"')
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d", told), told


@pytest.mark.skipif(shutil.which("wl-copy") is None, reason="needs wl-clipboard")
def test_a_text_pasted_into_a_field_is_set_at_enter(desktop):
    """What wl-copy put on the clipboard of the test's own sway, whose
    clipboard is not the desktop's the tests run on, pasted over the format
    Ctrl+A selected, without the line break it ends with."""
    opened(desktop)
    # wl-copy leaves a process of its own to serve the clipboard, which ends
    # with sway, and which would hold a pipe for its output open as long.
    subprocess.run(
        ["wl-copy"],
        input="{:%M}\n",
        text=True,
        env=desktop.env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=True,
        timeout=10,
    )
    # The bar's format, as in the test above.
    find(desktop, "clock.format")
    click(desktop, 1181, FOUND_ROW)
    desktop.key("a", control=True)
    desktop.wait_until_still("window")
    drawn = desktop.draws("window")
    desktop.key("v", control=True)
    # wl-paste answers on a thread of its own, and the field is drawn again
    # with what it gave, which Enter would otherwise come before.
    assert wait_for(lambda: desktop.draws("window") > drawn), desktop.logged()
    desktop.key("Return")
    wait_for_changes(desktop, 'format = "{:%M}"')
    told = desktop.msg("clock")
    assert re.fullmatch(r"\d\d", told), told


def test_a_family_picked_from_the_list_of_fonts_sets_the_font(desktop):
    opened(desktop)
    # Font, the first row the search finds by its name in the settings
    # file, Appearance's before every widget's, its button ending the row,
    # 1120 to 1324 across. The list hangs below it, 440 wide, its lines 26
    # each from 201 down: the family set, sans-serif, first, and serif
    # second.
    find(desktop, "font.family")
    click(desktop, 1222, FOUND_ROW)
    click(desktop, 1104, 239)
    wait_for_changes(desktop, 'family = "serif"')


def test_the_keys_through_the_list_of_fonts_set_the_family_they_stop_on(desktop):
    opened(desktop)
    # The list of fonts, opened as in the test above, on sans-serif, its
    # first line: a page down, back to the first, and Control and n for the
    # next, serif, each through sway's keymap, and no Enter. The first sets
    # its family at once, and the two after it, quicker than the rest,
    # serif once they rest.
    find(desktop, "font.family")
    click(desktop, 1222, FOUND_ROW)
    desktop.key("Next")
    desktop.key("Home")
    desktop.key("n", control=True)
    wait_for_changes(desktop, 'family = "serif"')


def test_a_family_picked_on_the_settings_sets_all_three_looks(desktop):
    opened(desktop)
    # Family, in Settings & Drawing's first part, This Window: the first
    # row of Controls, its second group, under Opening's one row, which
    # the card beside the page describes, so that no words stand under it.
    # It is 247 down, its button ending the row, 1120 to 1324 across. The
    # picker hangs below it across the page, three looks to a line: Bold,
    # the second, 837 to 1079 across and 297 to 381 down.
    show(desktop, "Settings & Drawing")
    click(desktop, 1222, 247)
    click(desktop, 958, 339)
    wait_for_changes(desktop, '= "bold"', count=3)


def test_the_wheel_scrolls_the_page_down_to_its_last_part(desktop):
    opened(desktop)
    # Floating at the size of its own, 980 by 700, the window is too
    # narrow for the card beside the page, from 196 to 956, which is longer
    # than it on Panels & Hovers. The page ends with its last part's
    # heading under the tabs, however short the part: scrolled there,
    # Hovers has its first row, Form, where a page's first row is, with
    # Pictures at its end, 872 to 942 across, which the shipped settings
    # don't pick.
    seen = len(desktop.logged())
    desktop.swaymsg(WINDOW, "floating", "enable")
    desktop.settings_sized(980, 700, seen)
    show(desktop, "Panels & Hovers")
    drawn = desktop.draws("window")
    desktop.scroll(*desktop.within(SETTINGS, 600, 400), notches=80)
    assert wait_for(lambda: desktop.draws("window") > drawn), "no frame since"
    desktop.wait_until_still("window")
    click(desktop, 907, FIRST_ROW)
    wait_for_changes(desktop, 'form = "pictures"')


def test_a_click_on_a_tab_glides_the_page_to_its_part_under_the_strip(desktop):
    opened(desktop)
    # System's page is longer than the window. A click on Disks' tab, the
    # third, glides it on over several frames until Disks' heading is
    # under the strip, which stays where it was, its mark under that tab.
    show(desktop, "System")
    x, y = desktop.within(SETTINGS, 0, 0)
    page = (x + 196, y + 100, x + 1476, y + 1000)
    before = picture(desktop, page)
    first = tab_mark(desktop)
    next_tab(desktop)
    desktop.wait_until_still("window")
    drawn = desktop.draws("window")
    next_tab(desktop)
    desktop.wait_until_still("window")
    assert desktop.draws("window") - drawn > 3, "it leapt"
    mark = tab_mark(desktop)
    assert mark is not None, "the strip went with the page"
    assert mark[0] > first[1], (first, mark)
    assert picture(desktop, page) != before


def test_the_window_stays_as_the_bar_grows_to_fill_its_frame(desktop):
    desktop.configure(
        "return { border = 3, bar = { thickness = 34, gap = 18, length = 1200 },"
        " frame = { width = 16, inverse_radius = 33 } }"
    )
    # The bar runs from 360 to 1560, 18 inside the frame's 16, down to 68.
    opened(desktop, at=(960, 50))
    window = desktop.window(SETTINGS)["id"]
    # Length, found alone by its name in the settings file, dragged from
    # the end of its track, past it, where the bar fills the frame: the
    # frame's pieces before the bar change in number, and the bar's surface
    # is made again. Full is written as 0. In the window 1888 wide that the
    # frame leaves, the page runs from 546 to 1306, and the track ends 1234
    # in.
    find(desktop, "bar.length")
    made = desktop.logged().count("surface made name=panel")
    x, y = desktop.within(SETTINGS, 1234, FOUND_ROW)
    desktop.drag([(x - 2, y), (x + 6, y)])
    wait_for_changes(desktop, "length = 0")
    assert wait_for(lambda: desktop.logged().count("surface made name=panel") > made), (
        desktop.logged()
    )
    # The window is no part of the bar, and stays as it is.
    time.sleep(0.5)
    assert desktop.window(SETTINGS)["id"] == window
    assert desktop.logged().count("window opened") == 1, desktop.logged()
    assert "settings closed" not in desktop.logged(), desktop.logged()


@pytest.mark.local
def test_a_widget_dragged_from_the_palette_onto_a_part_moves_it_on_the_bar(desktop):
    # Where the editor starts depends on how many lines the words over it
    # take in the font, and where a chip of the palette stands on how wide
    # the titles before it are: hence local.
    opened(desktop)
    # The Bar area's third part, Widgets, which the page shows from 518
    # down as the area opens: the ruler of the spacers' widths, then the
    # bar's three parts side by side from 686 down, under their headings,
    # and the palette under them, 780 down, its Spacers line first. As
    # shipped, Center is empty, its slot 845 to 1071 across and 726 to 764
    # down, and the clock, on the right, has its chip on Desktop's line of
    # the palette, 1072 to 1167 across and 928 to 958 down, under the
    # lines of the spacers and of the Notifications area.
    in_the_middle = (940, 14, 980, 30)
    assert desktop.covered(in_the_middle, SURFACE), "a widget in the middle"
    show(desktop, "Bar")
    x, y = desktop.within(SETTINGS, 0, 0)
    desktop.drag([(x + 1120, y + 943), (x + 1040, y + 850), (x + 958, y + 745)])
    wait_for_changes(desktop, 'center = { "clock" }')
    # On the real bar, beside the window.
    assert wait_for(lambda: not desktop.covered(in_the_middle, SURFACE)), (
        "no clock in the middle"
    )
    assert desktop.window(SETTINGS) is not None


# ── Beside the page ───────────────────────────────────────────────────────────


def test_the_card_describes_the_row_under_the_pointer(desktop):
    opens_as(desktop, "fullscreen")
    opened(desktop)
    # Filling the monitor, the page runs from 578 to 1338, and the card
    # stands past the parts' names, from 1566 to 1906, level with the row
    # under the pointer: on Colours, Mode, the first, then Scheme, the one
    # under it, whose card starts 188 down.
    show(desktop, "Colours")
    card = (1577, 150, 1897, 330)
    x, y = desktop.within(SETTINGS, 0, 0)
    box = (x + card[0], y + card[1], x + card[2], y + card[3])
    empty = picture(desktop, box)
    desktop.move(x + 610, y + FIRST_ROW)
    assert wait_for(lambda: picture(desktop, box) != empty), "no card"
    desktop.wait_until_still("window")
    mode = picture(desktop, box)
    desktop.move(x + 610, y + FIRST_ROW + 34)
    assert wait_for(lambda: picture(desktop, box) not in (empty, mode)), (
        "the card stays on Mode"
    )
    # Crossing to the card, it stays on the row it describes.
    desktop.wait_until_still("window")
    scheme = picture(desktop, box)
    desktop.move(x + 1700, y + 200)
    desktop.wait_until_still("window")
    assert picture(desktop, box) == scheme


def test_a_click_on_a_part_s_name_glides_the_page_to_it(desktop):
    opens_as(desktop, "fullscreen")
    opened(desktop)
    # Colours' page is longer than the window, and its rows are the same
    # on every machine, so that its parts' stretches of the gauge are too.
    # Filling the monitor, the window has each part's name after the
    # gauge, 1361 to 1538 across, level with the middle of its stretch:
    # App Colours', the second, 740 to 757 down. A click there glides the
    # page on over several frames until App Colours' heading is under the
    # strip, its tab marked.
    show(desktop, "Colours")
    first = tab_mark(desktop)
    drawn = desktop.draws("window")
    click(desktop, 1449, 749)
    assert wait_for(lambda: tab_mark(desktop) not in (None, first)), (
        "the same tab is marked"
    )
    desktop.wait_until_still("window")
    assert desktop.draws("window") - drawn > 3, "it leapt"
    assert tab_mark(desktop)[0] > first[1], (first, tab_mark(desktop))


def test_a_press_on_the_gauge_glides_the_page_to_its_stretch_s_part(desktop):
    opens_as(desktop, "fullscreen")
    opened(desktop)
    # System's page is longer than the window, and its parts' stretches
    # share the gauge as the parts the page, which differs with what the
    # machine has. The last one ends where the gauge does, 1066 down, and
    # is no shorter than 8, whatever its part: a press 1062 down, on the
    # gauge's middle, glides the page on over several frames until the
    # last part's heading is under the strip, its tab marked.
    show(desktop, "System")
    first = tab_mark(desktop)
    drawn = desktop.draws("window")
    click(desktop, 1345, 1062)
    assert wait_for(lambda: tab_mark(desktop) not in (None, first)), (
        "the same tab is marked"
    )
    desktop.wait_until_still("window")
    assert desktop.draws("window") - drawn > 3, "it leapt"
    assert tab_mark(desktop)[0] > first[1], (first, tab_mark(desktop))


# ── Its frames and its fonts ──────────────────────────────────────────────────


def test_the_motions_animation_runs_beside_their_rows(desktop):
    opened(desktop)
    motions(desktop)
    # Under Springs' heading and its setting's name, over the part's rows:
    # 578 to 1218 across and 128 to 592 down.
    x, y = desktop.within(SETTINGS, 0, 0)
    animation = (x + 578, y + 100, x + 1338, y + 1000)
    before = picture(desktop, animation)
    assert wait_for(lambda: picture(desktop, animation) != before), "it stands still"
    assert not desktop.still("window"), desktop.logged()


def test_max_fps_caps_the_frames_of_the_motions_animation(desktop):
    desktop.configure("return { animation = { max_fps = 10 } }")
    opened(desktop)
    motions(desktop)
    # It runs for as long as it shows: 20 frames in two seconds at 10 a
    # second, and 120 at the 60 it is held to without a cap.
    time.sleep(0.5)
    before = desktop.draws("window")
    time.sleep(2.0)
    assert 10 <= desktop.draws("window") - before <= 30, desktop.logged()


def test_the_level_indicator_area_plays_each_preview_as_it_comes_into_sight(desktop):
    opened(desktop)
    # The indicator's preview leads the area's first part, 154 to 590 down
    # the window as the area shows, and the line's ends its second,
    # Fullscreen Line, 1898 down the page, below the room, which ends 1022
    # down: that part's tab glides its heading up under the strip, and the
    # preview to 688 down. Each plays the indicator coming out and its
    # level moving for 0.9 s as it first shows, and then rests, the window
    # still. A change that plays nothing draws for a few hundredths of a
    # second. Timed rather than counted, since the frames in those 0.9 s
    # numbered from 29 to 46 on one machine, and 23 on CI's.
    drawn = desktop.draws("window")
    show(desktop, "Level Indicator")
    assert desktop.drawing("window", drawn) > 0.6, desktop.logged()
    drawn = desktop.draws("window")
    next_tab(desktop)
    desktop.wait_until_still("window")
    assert desktop.drawing("window", drawn) > 0.6, desktop.logged()
    # A change of what one draws from, here the line's look, plays it again.
    drawn = desktop.draws("window")
    desktop.configure("return { sound = { line = SoundLine.Sink } }")
    desktop.wait_until_still("window")
    assert desktop.drawing("window", drawn) > 0.6, desktop.logged()


def png(path, color, size=(64, 36)):
    """A PNG of `color`, as (r, g, b), `size` large, written to `path`."""
    w, h = size
    rows = b"".join(b"\x00" + bytes(color) * w for _ in range(h))

    def chunk(kind, data):
        crc = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    header = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows))
        + chunk(b"IEND", b"")
    )


def test_the_level_indicator_area_s_previews_lie_on_the_wallpaper_set(desktop):
    opened(desktop)
    # The indicator's preview, in sight as the area shows.
    show(desktop, "Level Indicator")
    x, y = desktop.within(SETTINGS, 0, 0)
    # In a colour nothing of tonish's has.
    magenta = (230, 20, 200)

    def shown():
        shot = desktop.pixels()
        return sum(
            near(shot.at(x + i, y + j), magenta)
            for j in range(80, 1000, 4)
            for i in range(196, 1476, 4)
        )

    assert shown() == 0
    # Beside the settings file, which a relative path is from. Set once the
    # previews rest, it is found, read and cut on the wallpaper's thread
    # after the draw that asked for it, so that only its arrival draws the
    # window again.
    png(desktop.settings.with_name("wall.png"), magenta)
    desktop.configure('return { theme = { wallpaper = "wall.png" } }')
    assert wait_for(lambda: shown() > 500), shown()


def test_the_about_area_s_graphs_slide_between_its_figures(desktop):
    opened(desktop)
    assert desktop.still("window"), desktop.logged()
    show_drawing(desktop, "About")
    # Ten draws a second while a graph follows now, where the figures alone
    # would draw the window twice: 20 in two seconds, not 4.
    time.sleep(0.5)
    before = desktop.draws("window")
    time.sleep(2.0)
    assert 12 <= desktop.draws("window") - before <= 30, desktop.logged()


def test_shift_and_the_wheel_zoom_a_graph_of_the_about_area(desktops, monkeypatch):
    # The zoom's lines, which are the graph's module's.
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::widgets::graph=debug,info")
    desktop = desktops()
    opened(desktop)
    # The press gives the window the keyboard, and with it the modifiers,
    # which say Shift isn't held.
    show_drawing(desktop, "About")
    desktop.wait_for_log("keyboard entered")
    desktop.scroll(*desktop.within(SETTINGS, *ON_GRAPH), notches=-1)
    desktop.assert_not_logged("graph zoomed", seconds=0.5)
    with desktop.holding_shift():
        desktop.scroll(*desktop.within(SETTINGS, *ON_GRAPH), notches=-1)
    desktop.wait_for_log("graph zoomed")
    assert "widget=about" in desktop.logged(), desktop.logged()


def lighter_family(desktop):
    """A family whose face two steps lighter than regular, in which the
    settings set what describes a setting, is a face of its own, which
    loads apart from the bar's: on sans-serif, the two are often one file.
    Neither face is one the bar has loaded already, as DejaVu Sans's are
    where it is sans-serif, the only family with a lighter face in a
    desktop with DejaVu alone. None where fontconfig finds none."""
    fc = desktop.fontconfig

    def face(family, weight):
        escaped = re.sub(r"([\\:,-])", r"\\\1", family)
        return fc(
            "fc-match", "--format=%{file}\t%{index}", f"{escaped}:weight={weight}"
        )

    def faces(family):
        return {face(family, "regular"), face(family, "light")}

    loaded = faces("sans-serif")
    families = sorted(set(fc("fc-list", "--format=%{family[0]}\n").splitlines()))
    return next(
        (f for f in families if f and len(faces(f)) == 2 and not faces(f) & loaded),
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
        pytest.skip("no family has a lighter face of its own, apart from the bar's")
    desktop.wait_for_log("font loaded")
    before = desktop.logged().count("font loaded")
    desktop.configure(f'return {{ font = {{ family = "{family}" }} }}')
    # Its regular face and its lighter one, on a thread.
    desktop.wait_for_log("font loaded", count=before + 2)
    time.sleep(0.5)
    opened(desktop)
    log = desktop.logged()
    after = log[log.rindex("button=Right") :]
    assert "font loaded" not in after, log


def test_sweeping_the_list_of_fonts_gives_its_memory_back(desktops):
    # On the CPU, since Mesa's software renderer holds memory of its own
    # for the frames it draws, which would hide the faces'.
    desktop = desktops("--disable-gpu")
    opened(desktop)
    assert desktop.msg("settings", "close") == ""
    desktop.wait_for_log("settings closed")
    time.sleep(0.5)
    before = desktop.memory()
    desktop.open_settings()
    # The list of fonts, opened as by a family picked from it, every family
    # in it under the pointer in turn, from its first line, 213 down, eight
    # lines at a time and six scrolled by six notches, a family each.
    find(desktop, "font.family")
    click(desktop, 1222, FOUND_ROW)
    desktop.wait_until_still("window")
    x, y = desktop.within(SETTINGS, 1104, 213)
    for _ in range(12):
        for line in range(8):
            desktop.move(x, y + 26 * line)
            time.sleep(0.05)
        desktop.scroll(x, y + 26 * 3, notches=6)
        time.sleep(0.1)
    # Closed with the list open, the window draws no frame without it, and
    # the faces are let go and the memory trimmed all the same, to within
    # 4 MiB: without `engine::one_arena`, the faces read on the `fonts`
    # threads would keep 5 to 33 MiB in arenas of their own.
    assert desktop.msg("settings", "close") == ""
    desktop.wait_for_log("settings closed", count=2)
    time.sleep(1.0)
    assert desktop.memory() - before < 4 * 1024, (before, desktop.memory())


# ── Beside the popups and the GPU ─────────────────────────────────────────────


def test_keys_go_to_the_launcher_while_the_settings_are_open(desktop):
    desktop.configure(LAUNCHER)
    opened(desktop)
    # The find bar typed into, which takes every key the window gets.
    desktop.key("f", control=True)
    assert desktop.msg("launcher", "toggle") == "opened"
    # sway gives the keyboard to the launcher's popup, and tonish what is
    # typed to the surface that has it.
    desktop.wait_for_log("keyboard entered on=Some(Popup(")
    desktop.type("abc")
    assert wait_for(lambda: desktop.msg("launcher") == "abc"), desktop.msg("launcher")
    desktop.key("Escape")
    desktop.wait_for_log("popup closed")
    # None of it reached the search, which would mark no area, and Escape
    # left the window open. The keyboard is the window's again.
    assert wait_for(
        lambda: desktop.logged().count("keyboard entered on=Some(Window)") == 2
    ), desktop.logged()
    assert marked(desktop)
    desktop.type("clock")
    assert wait_for(lambda: not marked(desktop)), "the search found nothing"
    assert desktop.msg("settings") == "open"


def test_the_settings_window_gets_a_new_surface_when_the_gpu_stops(desktop):
    desktop.wait_for_gpu()
    opened(desktop)
    assert wait_for(lambda: desktop.drew_lines("window", on="gpu")), desktop.logged()
    before = desktop.window(SETTINGS)["id"]
    # CPU Only, a switch of the Settings & Drawing area, alone in what the
    # search finds by its name: without tabs, the first row is 95 down,
    # and its toggle ends it, 1288 to 1324 across.
    desktop.key("f", control=True)
    desktop.type("cpu only")
    seen = len(desktop.logged())
    click(desktop, 1306, FOUND_ROW)
    # A surface EGL has drawn into takes no buffer of shared memory again,
    # so the window is made again for the CPU, still showing the settings.
    assert wait_for(
        lambda: (desktop.window(SETTINGS) or {"id": before})["id"] != before
    ), desktop.logged()
    desktop.settings_ready(seen)
    log = desktop.logged()
    drawn = desktop.drew_lines("window", text=log[log.rindex("window opened") :])
    assert drawn, log
    assert all(" on=cpu " in line for line in drawn), log
    assert log.count("window opened") == 2, log
    assert "settings closed" not in log, log
    assert desktop.msg("settings") == "open"
