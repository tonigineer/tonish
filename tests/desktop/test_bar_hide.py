"""`tonish msg bar`, which thins the bar to its strip and brings it back on
any compositor: the room sway gives windows, on the focused monitor, which
outside Hyprland and without the pointer on a monitor is the first."""

# The shipped bar's room at the top, and its strip's.
BAR = 44
STRIP = 6


def below(top, frame=0):
    """The room sway gives windows on a monitor below `top`, inside a frame
    `frame` wide."""
    return (frame, top, 1920 - 2 * frame, 1080 - top - frame)


def test_bar_hide_gives_windows_all_but_the_strip_and_reveal_gives_the_room_back(
    desktop,
):
    desktop.wait_for_panels()
    assert desktop.msg("bar") == "shown"
    assert desktop.msg("bar", "hide") == "hidden"
    desktop.wait_for_workspaces([below(STRIP), below(BAR)])
    assert desktop.msg("bar") == "hidden"
    assert desktop.msg("bar", "reveal") == "revealed"
    desktop.wait_for_workspaces([below(BAR)] * 2)
    assert desktop.msg("bar") == "shown"
    assert desktop.msg("bar", "toggle") == "hidden"
    desktop.wait_for_workspaces([below(STRIP), below(BAR)])
    assert desktop.msg("bar", "toggle") == "revealed"
    desktop.wait_for_workspaces([below(BAR)] * 2)


def test_with_a_frame_bar_hide_keeps_the_frame_s_room(desktop):
    """The strip is the frame's edge along the top, which a thinner strip
    would leave a step in."""
    desktop.configure("return { frame = { width = 8 } }")
    desktop.wait_for_workspaces([below(BAR, 8)] * 2)
    assert desktop.msg("bar", "hide") == "hidden"
    desktop.wait_for_workspaces([below(8, 8), below(BAR, 8)])
    assert desktop.msg("bar", "reveal") == "revealed"
    desktop.wait_for_workspaces([below(BAR, 8)] * 2)
