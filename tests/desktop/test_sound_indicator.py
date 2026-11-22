from harness import SURFACE, near, stand_in, wait_for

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
# its far side, some 40 in from the edge, and its levels, 6 in from that.
ON_EDGE = (1919, 562)
IN_INDICATOR = (1881, 562)
# The bar's end, in the monitor's top right corner, where a pointer pushed
# into the corner rests.
IN_CORNER = (1919, 10)


def sound(desktop):
    stand_in(desktop, "pactl", PACTL)


def test_resting_on_the_right_edge_brings_the_indicator_out(desktops):
    desktop = desktops(setup=sound)
    desktop.wait_for_panels()
    desktop.wait_for_log("sound found")
    desktop.assert_color(IN_INDICATOR, SURFACE, present=False)
    desktop.move(*ON_EDGE)
    desktop.wait_for_color(IN_INDICATOR, SURFACE)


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
