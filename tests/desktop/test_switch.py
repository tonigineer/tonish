import json

from harness import SURFACE, near, wait_for

# The text on the bar along the top, 44 high, at the end of the left monitor.
ROWS = range(12, 33)
END = 1919


def with_switch(desktop, command):
    desktop.configure(f"return {{ switch = {{ command = {json.dumps(command)} }} }}")


def runs_of_ink(desktop):
    """The stretches along the bar's end that hold text, from the end on,
    split where they lie further apart than the glyphs of one text do."""
    shot = desktop.pixels()

    def inked(x):
        return any(not near(shot.at(x, y), SURFACE) for y in ROWS)

    runs = []
    for x in range(END, END - 300, -1):
        if not inked(x):
            continue
        if runs and runs[-1][0] - x < 8:
            runs[-1][0] = x
        else:
            runs.append([x, x])
    return runs


def on_switch(desktop):
    """The middle of the switch, which comes just before the clock."""
    assert wait_for(lambda: len(runs_of_ink(desktop)) >= 2), runs_of_ink(desktop)
    start, end = runs_of_ink(desktop)[1]
    return (start + end) // 2, 22


def test_a_click_on_the_switch_runs_its_command_and_ends_tonish(desktop):
    ran = desktop.dir / "ran"
    with_switch(desktop, f"touch '{ran}'")
    desktop.click(*on_switch(desktop), "BTN_LEFT")
    desktop.wait_for_exit()
    assert ran.exists()
    assert not desktop.socket.exists(), "the socket file was left behind"


def test_a_switch_that_fails_leaves_tonish_running(desktop):
    with_switch(desktop, "exit 3")
    desktop.click(*on_switch(desktop), "BTN_LEFT")
    desktop.wait_for_log("the switch's command failed")
    assert desktop.tonish.poll() is None
    desktop.msg("redraw")
