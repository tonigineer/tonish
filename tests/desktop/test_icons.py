"""The icons on the bar, each in the box the settings give it."""

from harness import SURFACE, near, wait_for

# Pictures alone, so that each stretch of ink along the bar is one icon: the
# CPU's and the memory's, the speaker, the launcher's glass and the
# switch's arrows.
ICONS = """return {{
    icons = {{ size = {size} }},
    system = {{ label = Label.Icon, meter = Meter.None, values = false }},
    sound = {{ percent = false }},
    switch = {{ command = "true" }},
    widgets = {{
        left = {{ "system", "sound", "launcher", "switch" }}, center = {{}}, right = {{}},
    }},
}}"""

# The bar along the top, 44 high.
MIDDLE = 22

# The CPU's chip, the tallest of the five, spans 20.2 of its box's 24 units,
# its line counted.
CHIP = 20.2 / 24


def icons(desktop):
    """The top and bottom row of each stretch of ink along the bar's start,
    split where two lie more than a column apart."""
    shot = desktop.pixels()
    runs = []
    for x in range(400):
        rows = [y for y in range(44) if not near(shot.at(x, y), SURFACE, by=40)]
        if not rows:
            continue
        if runs and x - runs[-1][0] <= 2:
            last = runs[-1]
            runs[-1] = (x, min(last[1], rows[0]), max(last[2], rows[-1]))
        else:
            runs.append((x, rows[0], rows[-1]))
    return [(top, bottom) for _, top, bottom in runs]


def test_the_bar_s_icons_stand_as_high_as_their_box(desktop):
    for size in (16, 24):
        desktop.configure(ICONS.format(size=size))

        def shown(size=size):
            found = icons(desktop)
            tallest = max((b - t + 1 for t, b in found), default=0)
            return len(found) == 5 and abs(tallest - size * CHIP) <= 1.5

        assert wait_for(shown), (size, icons(desktop))
        for top, bottom in icons(desktop):
            assert MIDDLE - size / 2 - 1 <= top, (size, top)
            assert bottom <= MIDDLE + size / 2 + 1, (size, bottom)
