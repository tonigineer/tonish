"""The colour schemes: tonish's own, Noctalia's built in, in their light or
dark sides."""

from harness import SURFACE

# On the bar along the top of the left monitor, clear of its widgets.
BAR = (900, 30)


def test_light_turns_the_bar_light(desktop):
    desktop.wait_for_color(BAR, SURFACE)
    desktop.configure("return { theme = { mode = Mode.Light } }")
    desktop.wait_for_color(BAR, (0xF1, 0xEE, 0xE8))


def test_a_scheme_of_noctalia_s_colours_the_bar(desktop):
    desktop.configure('return { theme = { scheme = "Nord", mode = Mode.Dark } }')
    # Nord's dark surface.
    desktop.wait_for_color(BAR, (0x2E, 0x34, 0x40))
