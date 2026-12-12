import pytest
from harness import LIGHT, SURFACE, near, shaded, stand_in, wait_for

# The headless session has no sound server: pactl's place is taken by one
# that tells of speakers at 62 % and a microphone at 80 %, and whose
# `subscribe` waits without a change.
PACTL = """\
case "$*" in
"-f json info")
    echo '{"default_sink_name": "speakers", "default_source_name": "microphone"}' ;;
"-f json list sinks")
    echo '[{"index": 1, "name": "speakers", "description": "Speakers", "mute": false,
        "volume": {"front-left": {"value": 40632}}, "properties": {}}]' ;;
"-f json list sources")
    echo '[{"index": 2, "name": "microphone", "description": "Microphone", "mute": false,
        "volume": {"mono": {"value": 52429}}, "properties": {}}]' ;;
"-f json list "*)
    echo '[]' ;;
subscribe)
    exec sleep 600 ;;
esac
"""

# The left monitor's right edge, half way down beside the bar along the top,
# 44 high: where the indicator comes out, and where it is filled, between
# its far side, some 40 in from the edge, and its output's meter, beside
# the meter rather than at the middle, where the line between the meters
# lies at a height that the font's figures decide.
ON_EDGE = (1919, 562)
IN_INDICATOR = (1884, 520)
# The bar's end, in the monitor's top right corner, where a pointer pushed
# into the corner rests.
IN_CORNER = (1919, 10)
# Where the indicator is filled as IN_INDICATOR is, at the top of the edge
# rather than in its middle, which starts under the bar, at 44.
HIGH_IN_INDICATOR = (1881, 120)


def sound(desktop):
    stand_in(desktop, "pactl", PACTL)


def test_resting_on_the_right_edge_brings_the_indicator_out(desktops):
    desktop = desktops(setup=sound)
    desktop.wait_for_panels()
    desktop.wait_for_log("sound found")
    desktop.assert_color(IN_INDICATOR, SURFACE, present=False)
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)


def test_with_its_place_at_the_top_the_edge_brings_the_indicator_out_under_the_bar(
    desktops,
):
    desktop = desktops(setup=sound)
    desktop.configure("return { sound = { indicator_place = IndicatorPlace.Top } }")
    desktop.wait_for_log("sound found")
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(HIGH_IN_INDICATOR, SURFACE)
    desktop.assert_color(IN_INDICATOR, SURFACE, present=False)


def test_the_pointer_in_the_corner_stays_on_the_bar_and_brings_nothing_out(desktops):
    desktop = desktops(setup=sound)
    desktop.wait_for_panels()
    desktop.wait_for_log("sound found")
    desktop.move(*IN_CORNER)

    def out():
        return near(desktop.at(*IN_INDICATOR), SURFACE)

    # Four times as long as the edge waits.
    assert not wait_for(out, 0.6), desktop.at(*IN_INDICATOR)
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)


def far_side(desktop, y=IN_INDICATOR[1]):
    """The first column left of the indicator on row `y`, walked out from
    inside it, rather than taken as a fixed pixel: its width is the one its
    figures take in the font the machine has. None while it isn't out."""
    px = desktop.pixels()
    x = IN_INDICATOR[0]
    if not near(px.at(x, y), SURFACE):
        return None
    while x > 1700 and near(px.at(x - 1, y), SURFACE):
        x -= 1
    return x - 1


@pytest.mark.local
def test_the_indicator_casts_its_shadow(desktops):
    """Onto the window beside it, darker than the window just left of its
    far side, as at strength 0 it would not be, and gone 7 further."""
    desktop = desktops(setup=sound)
    desktop.wait_for_log("sound found")
    desktop.open_window(LIGHT)
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)
    y = IN_INDICATOR[1]

    def cast():
        side = far_side(desktop)
        return side is not None and shaded(desktop.at(side - 2, y), LIGHT)

    assert wait_for(cast), desktop.at(far_side(desktop) - 2, y)
    assert desktop.at(far_side(desktop) - 10, y) == LIGHT


def test_a_click_on_the_indicator_s_shadow_reaches_the_window_under_it(desktops):
    """Two windows side by side, the left one focused: once the indicator
    is out over the right one, a click on the band left of it, where its
    shadow falls, reaches and focuses the window under it."""
    desktop = desktops(setup=sound)
    desktop.wait_for_log("sound found")
    desktop.open_window(SURFACE)
    desktop.open_window(LIGHT, at=(1440, 540))

    def focused_at():
        node = desktop.focused()
        return node and node["rect"]["x"]

    desktop.click(480, 540, "BTN_LEFT")
    assert wait_for(lambda: focused_at() == 0), desktop.focused()
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)
    assert focused_at() == 0, desktop.focused()
    assert wait_for(lambda: far_side(desktop) is not None)
    desktop.click(far_side(desktop) - 3, IN_INDICATOR[1], "BTN_LEFT")
    assert wait_for(lambda: focused_at() == 960), desktop.focused()


# Along the output's meter, which runs from 471 at its top, full, to 536 at
# its bottom, empty, on the indicator that comes out of the edge; and far
# off the indicator to its left.
LOW_ON_THE_METER = (1899, 520)
OFF_IT = 1500


def heard(desktop):
    """The stand-in pactl, which also writes down each volume it is told to
    set, in `pactl.log`."""
    log = desktop.dir / "pactl.log"
    sets = f'set-sink-volume*)\n    echo "$*" >> {log} ;;\nesac\n'
    stand_in(desktop, "pactl", PACTL.replace("esac\n", sets))


def test_a_drag_on_the_indicator_s_bar_follows_the_pointer_off_it(desktops):
    """The held button keeps the pointer on the indicator's surface, so the
    level follows it up while it is far to the left; and pactl hears the
    level in the server's own steps, of which 65536 are full."""
    desktop = desktops(setup=heard)
    desktop.wait_for_panels()
    desktop.wait_for_log("sound found")
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)
    x, y = LOW_ON_THE_METER
    desktop.drag([(x, y), (OFF_IT, y), (OFF_IT, y - 33)])
    log = desktop.dir / "pactl.log"

    def volumes():
        lines = log.read_text().splitlines() if log.exists() else []
        return [int(line.split()[-1]) for line in lines]

    def three_quarters():
        return volumes() and 0.6 * 65536 < volumes()[-1] < 0.9 * 65536

    assert wait_for(three_quarters), volumes()
    assert volumes()[0] < 0.4 * 65536, volumes()
