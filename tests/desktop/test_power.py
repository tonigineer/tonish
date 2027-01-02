"""The power menu opened by message, as a key binding opens it: a click
outside closes it, on sway's grab named on the keyboard's entry, and it
closes by itself once idle."""

from harness import SURFACE

# The menu out of the left monitor's right edge, halfway down, from 1694 to
# 1920 across and from 381 to 744 down: inside its left side, clear of its
# rows.
IN_MENU = (1704, 562)
# On the other monitor.
ELSEWHERE = (1920 + 960, 540)


def opened(desktop, idle):
    desktop.configure(f"return {{ power = {{ idle = {idle} }} }}")
    desktop.wait_for_color(IN_MENU, SURFACE, present=False)
    desktop.msg("power", "open")
    desktop.wait_for_color(IN_MENU, SURFACE)


def test_a_click_outside_closes_the_power_menu_a_message_opened(desktop):
    opened(desktop, idle=0)
    # No press came before it, for the grab to name.
    desktop.wait_for_log("popup grabbed on=key")
    desktop.click(*ELSEWHERE, "BTN_LEFT")
    desktop.wait_for_log("popup dismissed")
    desktop.wait_for_color(IN_MENU, SURFACE, present=False)


def test_the_power_menu_a_message_opened_closes_when_idle(desktop):
    # Long enough for a slow machine to see the menu before it closes.
    opened(desktop, idle=3)
    desktop.assert_not_logged("popup closed", seconds=0.5)
    desktop.wait_for_log("popup closed", seconds=6)
    desktop.wait_for_color(IN_MENU, SURFACE, present=False)
