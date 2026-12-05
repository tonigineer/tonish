import re
import time

from harness import SURFACE, wait_for

# The traffic alone at the end of the bar along the top, 44 high, without
# its ping, which would reach out of the machine; and its panel below it,
# 440 wide and 222 deep without the ping's line, from 1480: inside it, 189
# down, between the rule under its graph at 180 and the line of the totals
# at 200. A pixel below the panel would pass only in a frame the opening
# card overshoots in, which a screenshot may not catch.
NET = 'return { widgets = { right = { "net" } }, net = { ping = false } }'
ON_NET = (1880, 22)
IN_PANEL = (1750, 44 + 189)


def on_the_left_monitor(desktop):
    """Messages open a widget's panel on the monitor the pointer was last
    on: this one, where the screenshots are."""
    desktop.drag([(900, 20), (901, 20)], seconds=0.05)


def test_the_traffic_tells_the_rates_it_shows(desktop):
    desktop.configure(NET)
    rate = r"\d+(\.\d)? [KMGT]?B/s"
    told = desktop.msg("net")
    assert re.fullmatch(f"down {rate} up {rate}", told), told


def test_a_click_on_the_traffic_opens_its_panel_and_another_closes_it(desktop):
    desktop.configure(NET)
    desktop.assert_color(IN_PANEL, SURFACE, present=False)
    desktop.click(*ON_NET, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    desktop.click(*ON_NET, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)


def test_messages_open_toggle_and_close_its_panel(desktop):
    desktop.configure(NET)
    on_the_left_monitor(desktop)
    desktop.msg("net", "open")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    assert desktop.msg("net", "toggle") == "closed"
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)
    assert desktop.msg("net", "toggle") == "opened"
    desktop.wait_for_color(IN_PANEL, SURFACE)
    desktop.msg("net", "close")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)


def test_without_the_traffic_on_the_bar_a_message_opens_its_panel_all_the_same(desktop):
    """From the middle of the bar, 440 wide from 740, its ping off still."""
    desktop.configure(
        'return { widgets = { right = { "clock" } }, net = { ping = false } }'
    )
    on_the_left_monitor(desktop)
    assert desktop.msg("net", "toggle") == "opened"
    desktop.wait_for_color((740 + 10, IN_PANEL[1]), SURFACE)
    assert desktop.msg("net", "toggle") == "closed"
    desktop.wait_for_color((740 + 10, IN_PANEL[1]), SURFACE, present=False)


def test_the_traffic_draws_the_bar_ten_times_a_second_as_its_columns_scroll(desktop):
    desktop.configure(NET)
    # The bar is surface 0 of each monitor, both drawn at every tenth.
    before = desktop.draws("0")
    time.sleep(1.0)
    assert desktop.draws("0") - before >= 10, desktop.logged()


def test_on_a_bar_down_a_side_every_widget_keeps_inside_it(desktop):
    desktop.configure(
        "return { bar = { orientation = Orientation.Vertical, thickness = 28 },"
        ' widgets = { left = { "os" }, right = { "net", "clock" } },'
        " net = { ping = false } }"
    )
    desktop.wait_for_workspaces([(28, 0, 1920 - 28, 1080)] * 2)
    desktop.hide_hud()
    # Beside the bar, from 2 past its edge, everything is the background,
    # as far from the bar as any widget could reach, 40 at the most; clear
    # of the monitor's round corners, 14 round. Once the figures in the
    # corner have gone, which sway may show for a frame after the answer.
    stray = []

    def clear():
        shot = desktop.pixels()
        ground = shot.at(600, 600)
        rows = (
            (y, [shot.at(x, y) for x in range(30, 70, 2)])
            for y in range(16, 1080 - 16, 4)
        )
        stray[:] = [(y, row) for y, row in rows if any(p != ground for p in row)][:1]
        return not stray

    assert wait_for(clear), f"at {stray}"
