import os

import pytest
from harness import began, stamp, wait_for


def test_editing_the_settings_moves_the_panel(desktop):
    desktop.wait_for_panels()
    path = desktop.settings
    # Most editors write a new file and rename it over the old one.
    new = path.with_name("config.luau.new")
    new.write_text(
        "return { bar = { orientation = Orientation.Vertical, thickness = 30 } }\n"
    )
    os.replace(new, path)
    desktop.wait_for_workspaces([(30, 0, 1920 - 30, 1080)] * 2)
    # Others write into the file itself.
    path.write_text(
        "return { bar = { orientation = Orientation.Horizontal, thickness = 60 } }\n"
    )
    desktop.wait_for_workspaces([(0, 60, 1920, 1080 - 60)] * 2)


def test_a_broken_edit_keeps_the_panel(desktop):
    desktop.wait_for_panels()
    before = desktop.workspaces()
    desktop.settings.write_text(
        "return { bar = { orientation = Orientation.Vertical, thickness = 0 } }\n"
    )
    desktop.wait_for_log("keeping the settings from before")
    assert desktop.tonish.poll() is None
    assert desktop.workspaces() == before


def edit(desktop, text):
    """The bar's settings, on top of the default thickness."""
    desktop.configure(f"return {{ bar = {{ thickness = 44, {text} }} }}")


def test_a_gap_keeps_the_panel_off_its_edge_and_adds_to_its_room(desktop):
    edit(desktop, "gap = 10")
    desktop.wait_for_workspaces([(0, 54, 1920, 1080 - 54)] * 2)


def test_a_shorter_panel_keeps_its_room(desktop):
    edit(desktop, "length = 600, radius = 12, inverse_radius = 12")
    desktop.wait_for_workspaces([(0, 44, 1920, 1080 - 44)] * 2)


THICKER = "return { bar = { orientation = Orientation.Horizontal, thickness = 60 } }\n"


def thicken_the_bar(d):
    d.settings.write_text(THICKER)
    return the_bars_after_the_edit(d)


def the_bars_after_the_edit(d, thickness=60):
    """Waits until both monitors' bars have drawn at `thickness` after the
    last edit. Returns the log after that edit, and the sizes of the bars'
    frames begun after its reshape: the GPU's thread may still have to draw
    a frame begun before it, of the old settings at the old size. Only the
    log after the edit counts, and the workspaces only once the bars have
    drawn: an edit back to the size the bar had before finds that size in
    the log already, and the workspaces at it."""
    # `thickness` high and its shadow's band of 11 below it, at the
    # monitors' scale of 2.
    size = f"size=(3840, {(thickness + 11) * 2})"
    d.wait_for_log("settings changed")

    def after():
        return d.logged().rsplit("settings changed", 1)[1]

    assert wait_for(
        lambda: sum(size in line for line in d.drew_lines("0", text=after())) >= 2
    ), d.logged()
    d.wait_for_workspaces([(0, thickness, 1920, 1080 - thickness)] * 2)
    log = after()
    reshaped = next(line for line in log.splitlines() if "surface reshaped" in line)
    sizes = [
        line.split("size=")[1].split(")")[0] + ")"
        for line in d.drew_lines("0", text=log)
        if began(line) > stamp(reshaped)
    ]
    return log, sizes


@pytest.mark.parametrize("args", [(), ("--disable-gpu",)], ids=["gpu", "cpu"])
def test_an_edit_reshapes_the_panels_in_place(desktops, args):
    """In place rather than destroyed and made again, which blinks."""
    d = desktops(*args)
    d.wait_for_panels()
    if not args:
        d.wait_for_gpu()
    after, sizes = thicken_the_bar(d)
    log = d.logged()
    assert log.count("surface made name=panel") == 2, log
    assert log.count("surface reshaped name=panel") == 2, log
    # Only at the new size: drawn before the compositor sends it, the bar
    # would show cut to the old size for a frame.
    assert sizes == ["(3840, 142)"] * 2, after


@pytest.mark.parametrize("args", [(), ("--disable-gpu",)], ids=["gpu", "cpu"])
def test_an_edit_with_a_card_open_reshapes_the_bar_at_its_new_size(desktops, args):
    """The card closes with the edit, and sway rearranges the monitor as
    its surface goes, from the size the bar has committed by then."""
    d = desktops(*args)
    d.wait_for_panels()
    if not args:
        d.wait_for_gpu()
    assert d.msg("os", "toggle") == "opened"
    # Drawn, and so mapped, before the edit, as an open card the user sees
    # is. sway rearranges the monitor as the card goes whether it has mapped
    # or not.
    assert wait_for(lambda: d.draws("popup") > 0), d.logged()
    after, sizes = thicken_the_bar(d)
    assert set(sizes) == {"(3840, 142)"}, after


@pytest.mark.parametrize("args", [(), ("--disable-gpu",)], ids=["gpu", "cpu"])
def test_an_edit_draws_the_bar_only_at_the_size_that_answers_it(desktops, args):
    """sway configures every layer surface on a monitor whenever one of them
    changes, from the state each has committed by then, so a configure sent
    before sway took the bar's new size carries the old one. Stopped while
    the card opens and the edit lands, sway sends the bar such a configure
    after the edit, as a busy sway does. It goes on once the reshape has
    begun: tonish reads no event from then until every bar has committed
    its new size, and the GPU's thread may need sway to commit, which
    tonish waits a second for before it leaves the thread behind."""
    d = desktops(*args)
    d.wait_for_panels()
    if not args:
        d.wait_for_gpu()
    with d.sway_stopped():
        assert d.msg("os", "toggle") == "opened"
        d.settings.write_text(THICKER)
        assert wait_for(lambda: "surface reshaped name=panel" in d.logged()), d.logged()
    after, sizes = the_bars_after_the_edit(d)
    assert set(sizes) == {"(3840, 142)"}, after


def test_an_edit_and_its_undo_draw_the_bar_only_at_its_first_size(desktops):
    """An edit undone before sway has answered it, as a slider in the
    settings' window dragged and back: the configure that answers the edit
    comes after the undo, with the edit's size, which the bar must not take.
    On the CPU alone: sway stays stopped across a whole reshape, and on the
    GPU a commit can wait for sway, for up to a second, after which tonish
    leaves the GPU's thread behind."""
    d = desktops("--disable-gpu")
    d.wait_for_panels()
    with d.sway_stopped():
        d.settings.write_text(THICKER)
        d.wait_for_log("surface reshaped name=panel", count=2)
        d.settings.write_text(THICKER.replace("thickness = 60", "thickness = 44"))
        d.wait_for_log("surface reshaped name=panel", count=4)
    after, sizes = the_bars_after_the_edit(d, 44)
    assert set(sizes) == {"(3840, 110)"}, after
