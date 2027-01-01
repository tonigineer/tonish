"""A stand-in for a media player, which test_player.py runs on the desktop's
own session bus: a song of four minutes that plays, over MPRIS, its cover
plain magenta. It writes what it was asked, a line each, to the file its
second argument names, which it makes once it has taken its name on the bus,
and its cover beside that file.

It needs PyGObject, which the system's Python has and uv's has not:
`python3 player_app.py NAME FILE [--hung]`, with DBUS_SESSION_BUS_ADDRESS
naming the bus. With `--hung`, it takes its name and answers nothing.
"""

import os
import signal
import struct
import sys
import zlib
from pathlib import Path

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

PATH = "/org/mpris/MediaPlayer2"
PLAYER = "org.mpris.MediaPlayer2.Player"
INTERFACES = """
<node>
  <interface name="org.mpris.MediaPlayer2">
    <property name="Identity" type="s" access="read"/>
  </interface>
  <interface name="org.mpris.MediaPlayer2.Player">
    <property name="PlaybackStatus" type="s" access="read"/>
    <property name="Metadata" type="a{sv}" access="read"/>
    <property name="Position" type="x" access="read"/>
    <property name="CanPlay" type="b" access="read"/>
    <property name="CanPause" type="b" access="read"/>
    <property name="CanControl" type="b" access="read"/>
    <method name="PlayPause"/>
  </interface>
</node>
"""
NAME, FILE = sys.argv[1], Path(sys.argv[2])
COVER = FILE.with_suffix(".png")
status = "Playing"


def png(side, rgb):
    """A square PNG, `side` pixels across, of one colour."""

    def chunk(kind, data):
        end = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", end)

    head = struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0)
    rows = (b"\0" + bytes(rgb) * side) * side
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", head)
        + chunk(b"IDAT", zlib.compress(rows))
        + chunk(b"IEND", b"")
    )


def get(_connection, _sender, _path, _interface, name):
    if name == "Identity":
        return GLib.Variant("s", NAME)
    if name == "PlaybackStatus":
        return GLib.Variant("s", status)
    if name == "Position":
        return GLib.Variant("x", 60_000_000)
    if name == "Metadata":
        song = {
            "mpris:trackid": GLib.Variant("o", "/song/1"),
            "mpris:length": GLib.Variant("x", 240_000_000),
            "mpris:artUrl": GLib.Variant("s", COVER.as_uri()),
            "xesam:title": GLib.Variant("s", f"Song of {NAME}"),
        }
        return GLib.Variant("a{sv}", song)
    return GLib.Variant("b", True)


def play_pause(connection, _sender, _path, _interface, method, _args, invocation):
    global status
    status = "Paused" if status == "Playing" else "Playing"
    with FILE.open("a") as f:
        f.write(f"{method}\n")
    invocation.return_value(None)
    changed = {"PlaybackStatus": GLib.Variant("s", status)}
    connection.emit_signal(
        None,
        PATH,
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        GLib.Variant("(sa{sv}as)", (PLAYER, changed, [])),
    )


def main():
    COVER.write_bytes(png(64, (255, 0, 255)))
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    for interface in Gio.DBusNodeInfo.new_for_xml(INTERFACES).interfaces:
        bus.register_object(PATH, interface, play_pause, get, None)
    bus.call_sync(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "RequestName",
        GLib.Variant("(su)", (f"org.mpris.MediaPlayer2.{NAME}", 0)),
        None,
        Gio.DBusCallFlags.NONE,
        -1,
    )
    FILE.touch()
    if "--hung" in sys.argv:
        # Stopped rather than asleep, as GDBus answers on a thread of its own.
        os.kill(os.getpid(), signal.SIGSTOP)
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
