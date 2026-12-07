"""A stand-in for xdg-desktop-portal's file chooser, which test_chooser.py
runs on the desktop's own session bus. It answers every OpenFile with the
files its arguments after the first name, in their order, as a portal
answers once the user has chosen them, and writes what it was asked, as
JSON, to the file its first argument names, which it makes once it has
taken its name.

It needs PyGObject, which the system's Python has and uv's has not:
`python3 portal.py FILE PATH...`, with DBUS_SESSION_BUS_ADDRESS naming the
bus.
"""

import json
import sys
from pathlib import Path

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

NAME = "org.freedesktop.portal.Desktop"
PATH = "/org/freedesktop/portal/desktop"
INTERFACE = """
<node>
  <interface name="org.freedesktop.portal.FileChooser">
    <method name="OpenFile">
      <arg type="s" name="parent_window" direction="in"/>
      <arg type="s" name="title" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="handle" direction="out"/>
    </method>
    <property name="version" type="u" access="read"/>
  </interface>
</node>
"""


def call(connection, sender, _path, _interface, _method, args, invocation):
    parent, title, options = args.unpack()
    folder = options.get("current_folder")
    asked = {
        "parent": parent,
        "title": title,
        "directory": options.get("directory", False),
        "multiple": options.get("multiple", False),
        "accept_label": options.get("accept_label"),
        # Each filter's name and its MIME types, without the 1 that marks
        # a type rather than a glob.
        "filters": [
            [name, [kind for _, kind in types]]
            for name, types in options.get("filters", [])
        ],
        # Bytes ended by a nul, as the portal takes a path.
        "current_folder": bytes(folder[:-1]).decode() if folder else None,
    }
    Path(sys.argv[1]).write_text(json.dumps(asked))
    # The request is named after the caller and its token, which the caller
    # follows before it calls, as the portal's documentation has it.
    caller = sender.lstrip(":").replace(".", "_")
    request = f"{PATH}/request/{caller}/{options['handle_token']}"
    invocation.return_value(GLib.Variant("(o)", (request,)))
    uris = [Path(path).as_uri() for path in sys.argv[2:]]
    results = {"uris": GLib.Variant("as", uris)}

    def answer():
        connection.emit_signal(
            sender,
            request,
            "org.freedesktop.portal.Request",
            "Response",
            GLib.Variant("(ua{sv})", (0, results)),
        )
        return False

    GLib.idle_add(answer)


def get(_connection, _sender, _path, _interface, _name):
    return GLib.Variant("u", 4)


def main():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    info = Gio.DBusNodeInfo.new_for_xml(INTERFACE).interfaces[0]
    bus.register_object(PATH, info, call, get, None)
    bus.call_sync(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "RequestName",
        GLib.Variant("(su)", (NAME, 0)),
        None,
        Gio.DBusCallFlags.NONE,
        -1,
    )
    Path(sys.argv[1]).touch()
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
