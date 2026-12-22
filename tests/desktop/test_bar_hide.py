"""`tonish msg bar`, which hides the bar and brings it back on any
compositor: the room sway gives windows, on the focused monitor, which
outside Hyprland and without the pointer on a monitor is the first."""

# The shipped bar's room at the top. Hidden, it keeps none.
BAR = 44


def below(top, frame=0):
    """The room sway gives windows on a monitor below `top`, inside a frame
    `frame` wide."""
    return (frame, top, 1920 - 2 * frame, 1080 - top - frame)


def test_bar_hide_gives_windows_the_whole_edge_and_reveal_gives_the_room_back(
    desktop,
):
    desktop.wait_for_panels()
    assert desktop.msg("bar") == "shown"
    assert desktop.msg("bar", "hide") == "hidden"
    desktop.wait_for_workspaces([below(0), below(BAR)])
    assert desktop.msg("bar") == "hidden"
    assert desktop.msg("bar", "reveal") == "revealed"
    desktop.wait_for_workspaces([below(BAR)] * 2)
    assert desktop.msg("bar") == "shown"
    assert desktop.msg("bar", "toggle") == "hidden"
    desktop.wait_for_workspaces([below(0), below(BAR)])
    assert desktop.msg("bar", "toggle") == "revealed"
    desktop.wait_for_workspaces([below(BAR)] * 2)


def test_the_bar_brought_out_by_the_pointer_keeps_its_room_until_it_hides(
    desktop,
):
    """Out over the window for the pointer's rest on the hidden edge, the bar
    keeps its room, and sway lays the window out below it; once the pointer
    has left and the linger has passed, the bar hides and the room goes."""
    desktop.wait_for_panels()
    assert desktop.msg("bar", "hide") == "hidden"
    desktop.wait_for_workspaces([below(0), below(BAR)])
    desktop.move(960, 1)
    desktop.wait_for_workspaces([below(BAR)] * 2)
    assert desktop.msg("bar") == "revealed"
    desktop.move(960, 540)
    desktop.wait_for_workspaces([below(0), below(BAR)])
    assert desktop.msg("bar") == "hidden"


def test_with_a_frame_bar_hide_keeps_the_frame_s_room(desktop):
    """Inside the frame, the bar hides into the frame's edge along the top,
    which anything thinner would leave a step in."""
    desktop.configure("return { frame = { width = 8 } }")
    desktop.wait_for_workspaces([below(BAR, 8)] * 2)
    assert desktop.msg("bar", "hide") == "hidden"
    desktop.wait_for_workspaces([below(8, 8), below(BAR, 8)])
    assert desktop.msg("bar", "reveal") == "revealed"
    desktop.wait_for_workspaces([below(BAR, 8)] * 2)
