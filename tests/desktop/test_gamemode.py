"""The game mode on the bar under sway, which a click turns on and off,
with what it does that the desktop shows. Outside Hyprland it changes none
of Hyprland's looks, and without power-profiles-daemon it holds no mode.
The right click opens the settings, as a right click anywhere on the bar
does, and only the unit tests tell the part it opens at."""

from harness import system_bus, wait_for

# The gamepad alone in the middle of the bar along the top, 44 high, on the
# left monitor.
ON_WIDGET = (960, 22)


def gamepad(desktop):
    """The gamepad on the bar, with commands that leave a file each as they
    run, which the test reads them by. The system bus is the desktop's own,
    with no power-profiles-daemon on it, so that the game mode never asks
    the machine's for a hold."""
    system_bus(desktop)
    on, off = desktop.dir / "on", desktop.dir / "off"
    desktop.configure(
        'return { widgets = { left = {}, center = { "gamemode" }, right = { "clock" } },'
        f' gamemode = {{ on_command = "touch {on}", off_command = "touch {off}" }} }}'
    )
    return on, off


def test_a_click_on_the_gamepad_turns_the_game_mode_on_and_off(desktop):
    """Staying awake with it, and the commands run, which need no Hyprland."""
    on, off = gamepad(desktop)
    assert desktop.msg("gamemode") == "off"
    desktop.click(*ON_WIDGET, "BTN_LEFT")
    desktop.wait_for_log("game mode on")
    assert desktop.msg("gamemode") == "on"
    assert desktop.msg("awake") == "on"
    assert wait_for(on.exists), desktop.logged()
    assert not off.exists()
    desktop.click(*ON_WIDGET, "BTN_LEFT")
    desktop.wait_for_log("game mode off")
    assert desktop.msg("gamemode") == "off"
    assert desktop.msg("awake") == "off"
    assert wait_for(off.exists), desktop.logged()
