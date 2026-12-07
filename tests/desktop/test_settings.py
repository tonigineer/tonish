import os

import pytest
from harness import wait_for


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


@pytest.mark.parametrize("args", [(), ("--disable-gpu",)], ids=["gpu", "cpu"])
def test_an_edit_reshapes_the_panels_in_place(desktops, args):
    """In place rather than destroyed and made again, which blinks."""
    d = desktops(*args)
    d.wait_for_panels()
    if not args:
        d.wait_for_gpu()
    d.settings.write_text(
        "return { bar = { orientation = Orientation.Horizontal, thickness = 60 } }\n"
    )
    d.wait_for_workspaces([(0, 60, 1920, 1080 - 60)] * 2)
    # 60 high and its shadow's band of 11 below it, at the monitors' scale
    # of 2.
    assert wait_for(lambda: d.logged().count("size=(3840, 142)") >= 2), d.logged()
    log = d.logged()
    assert log.count("surface made name=panel") == 2, log
    assert log.count("surface reshaped name=panel") == 2, log
    # Only at the new size: drawn before the compositor sends it, the bar
    # would show cut to the old size for a frame.
    after = log.split("settings changed", 1)[1]
    sizes = [
        line.split("size=")[1].split(")")[0] + ")"
        for line in d.drew_lines("0", text=after)
    ]
    assert sizes == ["(3840, 142)"] * 2, after
