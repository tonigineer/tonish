"""The notifications tonish serves on the session's bus, the bell on the
bar, and the column they come out of the bar in."""

import re
import shutil
import subprocess

import pytest
from harness import LIGHT, OUTLINE, SURFACE, near, session_bus, shaded, wait_for

pytestmark = pytest.mark.skipif(
    any(shutil.which(p) is None for p in ("dbus-daemon", "dbus-test-tool", "gdbus")),
    reason="needs dbus-daemon, dbus-test-tool and gdbus",
)

NAME = "org.freedesktop.Notifications"
PATH = "/org/freedesktop/Notifications"

# The bell alone in the middle of the bar along the top, 44 high, on the
# left monitor, and the column hanging from the bar's edge under it, 380
# wide, from 770 to 1150: inside it, under a section's text, and beside it,
# where only the desktop shows; its × at the end of its head; and the
# bell's panel, deeper than one section, in its margin beside its tiles,
# which shows the panel's own colour whatever the tiles hold.
WIDGETS = 'widgets = { left = {}, center = { "notifications" }, right = { "clock" } }'
BELL = f"return {{ {WIDGETS} }}"
ON_BELL = (960, 22)
IN_COLUMN = (800, 100)
BESIDE_COLUMN = (740, 100)
ON_X = (1128, 64)
IN_PANEL = (750, 200)
# Do not disturb's buttons on the bell's panel, 440 wide from 740 and from
# the bar down: For 1 hour, the first of the three while it is off, and
# End, at the tile's right while it is on.
FOR_AN_HOUR = (833, 159)
END = (1114, 159)


def call(desktop, method, *args):
    """`method` of the notifications' interface, answered as gdbus prints
    it, such as `(uint32 1,)`."""
    done = subprocess.run(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            NAME,
            "--object-path",
            PATH,
            "--method",
            f"{NAME}.{method}",
            *args,
        ],
        env=desktop.env,
        capture_output=True,
        text=True,
        timeout=10,
        check=False,
    )
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


def notify(desktop, summary, timeout=-1):
    """A notification from Mail that says `summary`, and its id. The
    numbers are typed, since gdbus reads a bare -1 as an option of its own."""
    answer = call(
        desktop,
        "Notify",
        "Mail",
        "uint32 0",
        "",
        summary,
        "",
        "[]",
        "{}",
        f"int32 {timeout}",
    )
    return int(re.fullmatch(r"\(uint32 (\d+),\)", answer).group(1))


def serving(desktops, settings=None):
    """tonish serving the notifications on a session bus of its own, the
    pointer on the left monitor, where a notification comes out."""
    desktop = desktops(setup=session_bus)
    if settings is not None:
        desktop.configure(settings)
    desktop.wait_for_log("serving notifications")
    desktop.move(900, 20)
    return desktop


def test_tonish_serves_notifications_on_the_session_bus(desktops):
    d = serving(desktops)
    assert d.bus_has(NAME)
    told = re.fullmatch(
        r"\('(.*)', '(.*)', '(.*)', '(.*)'\)", call(d, "GetServerInformation")
    )
    name, vendor, _, spec = told.groups()
    assert (name, vendor, spec) == ("tonish", "tonish", "1.3")
    assert "'actions'" in call(d, "GetCapabilities")


def test_sound_is_among_the_capabilities_only_while_one_is_found(desktops):
    """An app told the server plays sounds may stop playing its own, so
    only while `notifications.sound` finds one: a file that is there, and
    not one that isn't. No notification comes, so nothing plays on the
    machine."""
    d = serving(desktops)
    assert "'sound'" not in call(d, "GetCapabilities")
    ding, gone = d.dir / "ding.oga", d.dir / "gone.oga"
    ding.write_bytes(b"")
    d.configure(f'return {{ notifications = {{ sound = "{ding}" }} }}')
    assert wait_for(lambda: "'sound'" in call(d, "GetCapabilities"))
    d.configure(f'return {{ notifications = {{ sound = "{gone}" }} }}')
    assert wait_for(lambda: "'sound'" not in call(d, "GetCapabilities"))


def test_a_notification_counts_as_new(desktops):
    d = serving(desktops)
    assert d.msg("notifications") == "nothing new"
    notify(d, "Hello")
    assert d.msg("notifications") == "1 new"


def test_tonish_waits_while_another_program_serves(desktops):
    """Until the other program lets the name go, which tonish takes then."""
    others = []

    def another_daemon(desktop):
        session_bus(desktop)
        other = subprocess.Popen(
            ["dbus-test-tool", "echo", f"--name={NAME}"],
            env=desktop.env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        others.append(other)
        desktop.ends.append(other.kill)
        assert wait_for(lambda: desktop.bus_has(NAME))

    d = desktops(setup=another_daemon)
    d.wait_for_log("waiting to serve notifications while another program does")
    assert d.msg("notifications") == "another program shows notifications"
    others[0].terminate()
    others[0].wait()
    d.wait_for_log("serving notifications")
    assert call(d, "GetServerInformation").startswith("('tonish',")
    assert d.msg("notifications") == "nothing new"


def test_a_click_on_the_bell_opens_its_panel_with_the_notification(desktops):
    """Which marks it seen, and folds the column away."""
    d = serving(desktops, BELL)
    notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_COLUMN, SURFACE)
    d.click(*ON_BELL, "BTN_LEFT")
    d.wait_for_color(IN_PANEL, SURFACE)
    assert wait_for(lambda: d.msg("notifications") == "nothing new")


def test_a_press_on_the_panel_starts_do_not_disturb_and_end_ends_it(desktops):
    d = serving(desktops, BELL)
    d.click(*ON_BELL, "BTN_LEFT")
    d.wait_until_still()
    d.click(*FOR_AN_HOUR, "BTN_LEFT")
    assert wait_for(lambda: d.msg("notifications") == "do not disturb, 0 held back")
    d.click(*END, "BTN_LEFT")
    assert wait_for(lambda: d.msg("notifications") == "nothing new")


def test_a_notification_hangs_from_the_bar_under_the_bell(desktops):
    """And goes back into it after the five seconds tonish gives it."""
    d = serving(desktops, BELL)
    d.assert_color(IN_COLUMN, SURFACE, present=False)
    notify(d, "Hello")
    d.wait_for_color(IN_COLUMN, SURFACE)
    d.assert_color(BESIDE_COLUMN, SURFACE, present=False)
    d.wait_for_color(IN_COLUMN, SURFACE, present=False, seconds=8)


# Left of the column's side at 770, where its shadow falls, and where it is
# gone.
IN_SHADOW = (767, 100)
PAST_SHADOW = (760, 100)


@pytest.mark.local
def test_a_notification_casts_its_shadow(desktops):
    """Onto the window under it, darker than the window just left of the
    column, as at strength 0 it would not be, and gone 7 past its side."""
    d = serving(desktops, BELL)
    d.open_window(LIGHT)
    notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_COLUMN, SURFACE)
    assert wait_for(lambda: shaded(d.at(*IN_SHADOW), LIGHT)), d.at(*IN_SHADOW)
    assert d.at(*PAST_SHADOW) == LIGHT


def test_a_click_on_a_notification_s_shadow_reaches_the_window_under_it(desktops):
    """Two windows side by side, the right one focused: a click on the band
    under the column, over the left one, where its shadow falls, focuses
    that window, and leaves the notification out. Beside the column, its
    surface's box holds the concave corners' room, which takes clicks."""
    d = serving(desktops, BELL)
    d.open_window(LIGHT)
    d.open_window(SURFACE, at=(1440, 540))

    def focused_at():
        node = d.focused()
        return node and node["rect"]["x"]

    assert wait_for(lambda: focused_at() == 960), d.focused()
    notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_COLUMN, SURFACE)
    x = IN_COLUMN[0]

    def lower():
        """Its lower edge, walked down to from inside it, under its text."""
        px, y = d.pixels(), IN_COLUMN[1]
        while y < 400 and near(px.at(x, y + 1), SURFACE):
            y += 1
        return y

    # Come to rest, which two screenshots in turn agree on.
    assert wait_for(lambda: lower() == lower())
    d.click(x, lower() + 4, "BTN_LEFT")
    assert wait_for(lambda: focused_at() == 0), d.focused()
    d.assert_color(IN_COLUMN, SURFACE)


def test_the_x_closes_it_and_tells_the_app(desktops):
    d = serving(desktops, BELL)
    heard = d.dir / "monitor.txt"
    with heard.open("w") as out:
        monitor = subprocess.Popen(
            ["gdbus", "monitor", "--session", "--dest", NAME],
            env=d.env,
            stdout=out,
            stderr=subprocess.DEVNULL,
        )
    d.ends.append(monitor.kill)
    assert wait_for(lambda: f"{NAME} is owned by" in heard.read_text())
    sent = notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_COLUMN, SURFACE)
    d.click(*ON_X, "BTN_LEFT")
    d.wait_for_color(IN_COLUMN, SURFACE, present=False)
    closed = f"NotificationClosed (uint32 {sent}, uint32 2)"
    assert wait_for(lambda: closed in heard.read_text()), heard.read_text()


# A bar 1536 long, from 192 to 1728, whose ends lie far from the bell in
# its middle and well inside the monitor, so that the column at the bar's
# end can't be taken for one under the bell or at the monitor's side. Its
# far corners are rounded and curve out into the monitor's edge at its
# ends. From the bar's end, the column hangs short of the bar's round
# corner, its concave corner curving into the straight edge before it:
# inside it near its end, and past the bar's end, beside the round corner,
# where only the desktop shows.
SHORT_BAR = (
    "bar = { length = 1536, radius = { bottom_left = 16, bottom_right = 16 }, "
    "inverse_radius = 16 }"
)
FROM_END = f"return {{ {WIDGETS}, {SHORT_BAR}, notifications = {{ from = From.End }} }}"
AT_THE_END = (1600, 100)
PAST_THE_BAR = (1740, 60)


def test_notifications_come_out_from_the_bar_s_end(desktops):
    """However far from it the bell is."""
    d = serving(desktops, FROM_END)
    notify(d, "Hello", timeout=0)
    d.wait_for_color(AT_THE_END, SURFACE)
    d.wait_until_still()
    d.assert_color(IN_COLUMN, SURFACE, present=False)
    d.assert_color(PAST_THE_BAR, SURFACE, present=False)


# A bar down the left, and the notifications from the end of the top edge:
# the column, 380 wide, lies in the monitor's top right corner, from 1540
# to 1920 and from 0 down, against both edges. In its padding 4 from the
# monitor's right edge, and where it hangs under a bar along the top.
TOP_RIGHT = (
    "return { bar = { orientation = Orientation.Vertical }, "
    "notifications = { edge = Edge.Top, from = From.End } }"
)
IN_THE_CORNER = (1916, 40)
LEFT_OF_IT = (1500, 40)


def test_notifications_come_out_at_the_top_right_with_the_bar_down_the_left(desktops):
    """From the monitor's own edge, in its corner, off the bar."""
    d = serving(desktops, TOP_RIGHT)
    # Until the bar along the top, which the settings replace, is gone from
    # the corner: `configure` returns once tonish has read them, which is
    # before it has drawn them.
    d.wait_for_color(IN_THE_CORNER, SURFACE, present=False)
    notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_THE_CORNER, SURFACE)
    d.wait_until_still()
    d.assert_color(LEFT_OF_IT, SURFACE, present=False)
    d.assert_color(IN_COLUMN, SURFACE, present=False)


# In the test notification's column, in the room before its picture, which
# covers IN_COLUMN.
BEFORE_PICTURE = (776, 100)


def test_a_test_notification_comes_out_of_the_bar(desktops):
    """Sent through tonish's own server, under the bell as an app's is."""
    d = serving(desktops, BELL)
    assert d.msg("notifications", "test") == "sent"
    d.wait_for_color(BEFORE_PICTURE, SURFACE)
    assert d.msg("notifications") == "1 new"


# The bell's bar with the line round the bar and what hangs from it 3 wide,
# so that a pixel captured at the scale of 1 lies wholly on it, outside the
# bar's 44, from 44 down to the bar's edge at 47. One section that stays
# holds from the edge down to 112, with no line of its time along its lower
# edge: the line runs outside it, down its sides, from 767 to 770 and from
# 1150 to 1153, and along its far side, from 112 to 115.
BORDERED_SIDES = (
    ((768, 83), (773, 83)),
    ((1151, 83), (1147, 83)),
    ((960, 113), (960, 109)),
)


@pytest.mark.local
def test_the_bar_s_line_runs_round_the_column(desktops):
    """Round its fill, which covers the bar's line where the two join, while
    the bar's line runs on beside it."""
    d = serving(desktops, f"return {{ border = 3, {WIDGETS} }}")
    notify(d, "Hello", timeout=0)
    d.wait_for_color(IN_COLUMN, SURFACE)
    d.wait_until_still()
    for line, inside in BORDERED_SIDES:
        d.assert_color(line, OUTLINE)
        d.assert_color(inside, SURFACE)
    d.assert_color((900, 45), SURFACE)
    d.assert_color((740, 45), OUTLINE)
