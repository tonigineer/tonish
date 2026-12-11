"""The video's card playing a file with the real libmpv, which draws into a
surface of its own under the card, where the card cuts its drawing out."""

import ctypes.util
import re
import shutil
import subprocess
import time

import pytest
from harness import wait_for

pytestmark = [
    pytest.mark.local,
    pytest.mark.skipif(
        shutil.which("ffmpeg") is None or ctypes.util.find_library("mpv") is None,
        reason="needs ffmpeg to make the video, and libmpv to play it",
    ),
]

# The video alone in the middle of the bar along the top, on the left
# monitor, its card 480 wide hanging under it, with the video 440 wide,
# 16:9, 20 in from the card's sides and top.
BAR = 'return { widgets = { left = {}, center = { "video" }, right = { "clock" } } }'
WIDTH, HEIGHT = 440, 247.5
# Where the card may hang, wide of it.
AROUND = (600, 30, 1320, 500)


def green(pixel):
    """The video's one colour, as mpv converts it from YUV and back."""
    r, g, b = pixel
    return g > 200 and r < 80 and b < 80


def green_box(desktop):
    """The left, top, right and bottom of the green the screen shows, the
    right and the bottom past it, or None."""
    px = desktop.pixels()
    x0, y0, x1, y1 = AROUND
    found = [(x, y) for y in range(y0, y1) for x in range(x0, x1) if green(px.at(x, y))]
    if not found:
        return None
    xs, ys = [x for x, _ in found], [y for _, y in found]
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1


def green_clip(desktop, sound):
    """A minute of one green, with a sound track of silence or none."""
    clip = desktop.dir / ("green.mkv" if sound else "silent.mkv")
    lavfi = ["color=c=0x00ff00:size=640x360:rate=25"]
    if sound:
        lavfi.append("anullsrc=r=48000")
    inputs = [arg for source in lavfi for arg in ("-f", "lavfi", "-i", source)]
    audio = ["-c:a", "flac"] if sound else ["-an"]
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", *inputs, "-t", "60"]
        + ["-pix_fmt", "yuv420p", *audio, str(clip)],
        check=True,
    )
    return clip


def test_a_video_plays_in_its_card_through_the_cutout(desktop):
    """A file of one green fills the video's box to its rounded corners,
    and the card shows round it. With a sound track, as the test after it
    plays a file without one."""
    clip = green_clip(desktop, sound=True)
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    desktop.wait_for_log("inlay made", seconds=10)
    assert wait_for(lambda: green_box(desktop) is not None, 10), desktop.logged()
    desktop.wait_until_still()
    x0, y0, x1, y1 = green_box(desktop)
    assert abs((x1 - x0) - WIDTH) <= 2, (x0, y0, x1, y1)
    assert abs((y1 - y0) - HEIGHT) <= 2, (x0, y0, x1, y1)
    px = desktop.pixels()
    mx, my = (x0 + x1) // 2, (y0 + y1) // 2
    # Each side's middle shows the video, each corner the card's curve.
    for x, y in ((x0, my), (x1 - 1, my), (mx, y0), (mx, y1 - 1)):
        assert green(px.at(x, y)), (x, y, px.at(x, y))
    for x, y in ((x0, y0), (x1 - 1, y0), (x0, y1 - 1), (x1 - 1, y1 - 1)):
        assert not green(px.at(x, y)), (x, y, px.at(x, y))
    # The card round it, one colour where nothing is written on it.
    card = [px.at(x, y) for x, y in ((x0 - 8, my), (x1 + 8, my), (mx, y0 - 8))]
    assert not any(green(p) for p in card), card
    assert all(p == card[0] for p in card), card
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)


def test_a_video_without_sound_plays_in_its_card(desktop):
    """Its link loads only once the card has turned the video on: loaded
    with the video off, it would have nothing to play, and the card would
    say "could not play the link"."""
    clip = green_clip(desktop, sound=False)
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    desktop.wait_for_log("inlay made", seconds=10)
    assert wait_for(lambda: green_box(desktop) is not None, 10), desktop.logged()
    desktop.wait_until_still()
    x0, y0, x1, y1 = green_box(desktop)
    assert abs((x1 - x0) - WIDTH) <= 2, (x0, y0, x1, y1)
    assert abs((y1 - y0) - HEIGHT) <= 2, (x0, y0, x1, y1)
    shown = desktop.msg("video")
    assert "silent.mkv" in shown, shown
    assert shown.endswith(" / 1:00"), shown
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)


def seconds(desktop):
    """How far into the minute's clip mpv says it plays, in seconds."""
    shown = desktop.msg("video")
    found = re.search(r"(\d+):(\d\d) / 1:00$", shown)
    assert found, shown
    return int(found[1]) * 60 + int(found[2])


def test_the_card_s_keys_and_the_messages_reach_mpv(desktop):
    """mpv takes the seek, the pause and the speed as tonish asks for them,
    from a message and from the keys of the card that `video play` opened
    with the keyboard: the time it tells of moves, and the pause shows over
    the video."""
    clip = green_clip(desktop, sound=True)
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    assert wait_for(lambda: green_box(desktop) is not None, 10), desktop.logged()
    desktop.wait_until_still()
    x0, y0, x1, y1 = green_box(desktop)
    middle = ((x0 + x1) // 2, (y0 + y1) // 2)
    answer = desktop.msg("video", "seek", "+30")
    assert re.fullmatch(r"0:3\d / 1:00", answer), answer
    assert wait_for(lambda: seconds(desktop) >= 30, 5), desktop.msg("video")
    desktop.key(" ")
    assert wait_for(lambda: not green(desktop.pixels().at(*middle)), 5)
    paused_at = seconds(desktop)
    time.sleep(1.5)
    assert seconds(desktop) == paused_at
    desktop.key(" ")
    assert wait_for(lambda: green(desktop.pixels().at(*middle)), 5)
    desktop.key("Left")
    assert wait_for(lambda: seconds(desktop) < paused_at, 5), desktop.msg("video")
    # The speed mpv tells of after `>` is the one `faster` steps on from,
    # once its news has come back.
    desktop.type(">")
    time.sleep(0.5)
    assert desktop.msg("video", "speed", "faster") == "1.5×"
    assert desktop.msg("video", "volume", "40") == "40%"
    desktop.key("Escape")
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)
