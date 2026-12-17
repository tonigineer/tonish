"""The video's card playing a file with the real libmpv, which draws into a
surface of its own under the card, where the card cuts its drawing out; and
YouTube links, through a fake yt-dlp whose answers name the same kind of
file, served over HTTP."""

import ctypes.util
import functools
import http.server
import json
import re
import shutil
import subprocess
import threading
import time

import pytest
from harness import stand_in, wait_for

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


# A fake yt-dlp that answers as YouTube does: the feed with the login, a
# refusal that asks for the login without it, and with it the answer for a
# video, whose stream is the test's clip. Every call is noted, with whether
# it took the login, before it answers.
YT_DLP = """\
login=no; link=
for a in "$@"; do [ "$a" = --cookies-from-browser ] && login=yes; link=$a; done
echo "login=$login $link" >> '{dir}/calls.log'
case "$link" in
  :ytrec) cat '{dir}/feed.json'; exit 0;;
esac
id=${{link##*v=}}
if [ $login = no ]; then
  echo "ERROR: [youtube] $id: {refusal} Use --cookies-from-browser or --cookies for the authentication." >&2
  exit 1
fi
sed "s/@ID@/$id/g" '{dir}/answer.json'
"""

# YouTube's refusals, as yt-dlp prints them: from this machine for a while,
# and for one video.
BOT_CHECK = "Sign in to confirm you’re not a bot."
AGE_CHECK = (
    "Sign in to confirm your age. This video may be inappropriate for some users."
)

# As BAR, with the login the feed and the resolves go with.
LOGGED_IN = BAR[:-2] + ', video = { login = "firefox" } }'
# Four rows, the last below the three the feed's load resolves.
ROWS = ["firstrow000", "secondrow00", "thirdrow000", "fourthrow00"]
# The box of rows starts where the video would, 20 in from the card's side
# and top, under the bar 44 high, each row 73 high.
FOURTH_ROW = (740 + 200, 64 + 3 * 73 + 36)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def youtube(desktops, refusal):
    """A desktop whose yt-dlp is `YT_DLP`, refusing without the login with
    `refusal`, with the feed of `ROWS`, and the clip its answers name
    served over HTTP; and the server, to shut down."""

    def fakes(d):
        stand_in(d, "yt-dlp", YT_DLP.format(dir=d.dir, refusal=refusal))
        # A curl that fetches nothing, as the thumbnails' fetch would reach
        # YouTube.
        stand_in(d, "curl", "exit 0\n")

    desktop = desktops(setup=fakes)
    clip = green_clip(desktop, sound=True)
    handler = functools.partial(Quiet, directory=str(desktop.dir))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_address[1]}/{clip.name}"
    entries = [
        {
            "ie_key": "Youtube",
            "id": id,
            "url": f"https://www.youtube.com/watch?v={id}",
            "title": f"Video {id}",
            "channel": "Made up",
            "duration": 60,
        }
        for id in ROWS
    ]
    (desktop.dir / "feed.json").write_text(json.dumps({"entries": entries}))
    answer = {
        "id": "@ID@",
        "title": "Green @ID@",
        "url": url,
        "ext": "mkv",
        "protocol": "http",
        "extractor": "youtube",
        "webpage_url": "https://www.youtube.com/watch?v=@ID@",
        "cookies": "SID=madeupcookie; Domain=.youtube.com; Path=/",
    }
    (desktop.dir / "answer.json").write_text(json.dumps(answer))
    (desktop.dir / "calls.log").touch()
    return desktop, server


def called(desktop):
    """The fake yt-dlp's calls so far."""
    return (desktop.dir / "calls.log").read_text().splitlines()


def test_a_row_resolved_ahead_plays_without_yt_dlp_at_the_click(desktops):
    """The pointer resting on a row has yt-dlp resolve it, with the login, as
    the top rows' bot check made it the rule; the click on it hands mpv that
    answer through the shim, and no yt-dlp runs. The answer's cookies rest
    in no file."""
    desktop, server = youtube(desktops, BOT_CHECK)
    try:
        desktop.configure(LOGGED_IN)
        assert desktop.msg("video", "open") == ""
        top = [f"login=yes https://www.youtube.com/watch?v={id}" for id in ROWS[:3]]
        assert wait_for(lambda: all(c in called(desktop) for c in top), 15), called(
            desktop
        )
        assert not any(ROWS[3] in c for c in called(desktop))
        # Once the card has grown to its size: the pointer that came while it
        # grew is on no row, and stays so until it moves.
        desktop.wait_until_still()
        desktop.move(*FOURTH_ROW)
        fourth = f"login=yes https://www.youtube.com/watch?v={ROWS[3]}"
        assert wait_for(lambda: fourth in called(desktop), 10), called(desktop)
        before = called(desktop)
        desktop.click(*FOURTH_ROW, "BTN_LEFT")
        assert wait_for(lambda: green_box(desktop) is not None, 15), desktop.logged()
        assert called(desktop) == before
        held = [
            f
            for f in (desktop.dir / "run").rglob("*")
            if f.is_file() and b"madeupcookie" in f.read_bytes()
        ]
        assert held == []
        assert desktop.msg("video", "stop") == ""
        desktop.wait_for_log("inlay gone", seconds=5)
    finally:
        server.shutdown()


def test_a_link_yt_dlp_wants_the_login_for_plays_again_with_it(desktops):
    """mpv's ytdl hook runs yt-dlp without the login first, which asks for
    it, as for an age-restricted video: tonish reads that in the hook's
    result, and the same core loads the link again with the login, which
    plays, once, with no failure shown between."""
    desktop, server = youtube(desktops, AGE_CHECK)
    try:
        desktop.configure(LOGGED_IN)
        link = f"https://www.youtube.com/watch?v={ROWS[0]}"
        assert desktop.msg("video", "play", link) == ""
        assert wait_for(lambda: green_box(desktop) is not None, 15), desktop.logged()
        assert called(desktop) == [f"login=no {link}", f"login=yes {link}"]
        assert "video needs the login" in desktop.logged()
        assert "video could not play" not in desktop.logged()
        assert desktop.msg("video", "stop") == ""
        desktop.wait_for_log("inlay gone", seconds=5)
    finally:
        server.shutdown()


def test_a_fullscreen_video_fills_its_monitor(desktop):
    """From the same player, with no reload: the green fills the left
    monitor, over the bar, and goes back into the card's box."""
    clip = green_clip(desktop, sound=True)
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    assert wait_for(lambda: green_box(desktop) is not None, 10), desktop.logged()
    desktop.wait_until_still()
    assert desktop.msg("video", "fullscreen") == "fullscreen"
    corners = ((2, 2), (1917, 2), (2, 1077), (1917, 1077), (960, 22))

    def filled():
        px = desktop.pixels()
        return all(green(px.at(x, y)) for x, y in corners)

    assert wait_for(filled, 10), [desktop.pixels().at(x, y) for x, y in corners]
    assert desktop.msg("video", "fullscreen") == "card"
    assert wait_for(lambda: not green(desktop.pixels().at(2, 2)), 5)
    desktop.wait_until_still()
    x0, y0, x1, y1 = green_box(desktop)
    assert abs((x1 - x0) - WIDTH) <= 2, (x0, y0, x1, y1)
    assert abs((y1 - y0) - HEIGHT) <= 2, (x0, y0, x1, y1)
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)


def pauses_with_its_card_and_plays_on(desktop, clip):
    """Plays `clip`, closes the card a second in and opens it again: mpv's
    time stands still while no card shows the video, and moves on from
    there once one does again."""
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    assert wait_for(lambda: green_box(desktop) is not None, 10), desktop.logged()
    assert wait_for(lambda: seconds(desktop) >= 1, 5), desktop.msg("video")
    assert desktop.msg("video", "close") == ""
    time.sleep(0.5)
    closed_at = seconds(desktop)
    time.sleep(1.5)
    assert seconds(desktop) == closed_at
    assert desktop.msg("video", "open") == ""
    assert wait_for(lambda: seconds(desktop) > closed_at, 5), desktop.msg("video")
    assert wait_for(lambda: green_box(desktop) is not None, 10)
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)


def test_closing_the_card_pauses_the_video_and_opening_it_plays_on(desktop):
    pauses_with_its_card_and_plays_on(desktop, green_clip(desktop, sound=True))


def test_a_video_without_sound_pauses_with_its_card_and_plays_on(desktop):
    """Without sound, the video is all mpv plays: the card's closing takes
    the video away from a file that then still has its place, rather than
    ending it as one that could not play."""
    pauses_with_its_card_and_plays_on(desktop, green_clip(desktop, sound=False))


def test_a_link_held_back_when_the_card_closes_waits_for_the_opening(desktop):
    """Closed before the card showed the video, the link doesn't load with
    the video off, to play its sound alone: mpv knows no length of it until
    the card opens again."""
    clip = green_clip(desktop, sound=True)
    desktop.configure(BAR)
    assert desktop.msg("video", "play", str(clip)) == ""
    assert desktop.msg("video", "close") == ""
    time.sleep(2)
    shown = desktop.msg("video")
    assert "green.mkv" in shown, shown
    assert "/ 1:00" not in shown, shown
    assert desktop.msg("video", "open") == ""
    assert wait_for(lambda: desktop.msg("video").endswith(" / 1:00"), 10), (
        desktop.logged()
    )
    assert wait_for(lambda: green_box(desktop) is not None, 10)
    assert desktop.msg("video", "stop") == ""
    desktop.wait_for_log("inlay gone", seconds=5)
