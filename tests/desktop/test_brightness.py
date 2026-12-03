"""The monitors' brightness: its message, and its panel opened by message
without the widget on the bar and by a click on the widget. sway's headless
monitors have no connector in sysfs, and so no DDC/CI, which keeps the
tests off this machine's own monitors."""

from harness import SURFACE, wait_for

# The widget alone in the middle of the bar along the top of the left
# monitor, and its panel below it, from 740 to 1180 across and from 44 to
# 234 down for two monitors: inside its edge, clear of its tile.
CENTRE = 'return { widgets = { left = {}, center = { "brightness" }, right = {} } }'
ON_WIDGET = (960, 22)
IN_PANEL = (1172, 150)


def test_the_brightness_message_names_every_monitor(desktop):
    desktop.wait_for_panels()
    assert desktop.msg("brightness") == "HEADLESS-1 none HEADLESS-2 none"


def test_a_message_opens_the_brightness_panel_without_the_widget(desktop):
    desktop.wait_for_panels()
    assert desktop.msg("brightness", "toggle") == "opened"
    desktop.wait_for_log("popup opened")
    assert desktop.msg("brightness", "toggle") == "closed"
    desktop.wait_for_log("popup closed")
    # A monitor without a level has none to turn.
    turned = desktop.run_tonish("msg", "brightness", "up")
    assert turned.returncode == 1
    assert "has no brightness tonish can set" in turned.stderr


def test_the_widget_on_the_bar_opens_its_panel(desktop):
    desktop.configure(CENTRE)
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)
    desktop.click(*ON_WIDGET, "BTN_LEFT")
    desktop.wait_for_log("popup opened")
    desktop.wait_for_color(IN_PANEL, SURFACE)
    assert wait_for(lambda: "found the monitors' brightness" in desktop.logged())
    desktop.click(*ON_WIDGET, "BTN_LEFT")
    desktop.wait_for_color(IN_PANEL, SURFACE, present=False)
