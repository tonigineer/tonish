"""A stand-in for an app with an icon in the tray, which test_tray.py runs on
the desktop's own session bus. Its StatusNotifierItem gives no title, as
Electron's give none, and its icon as pixels of its own: magenta at 16, and at
32 too few bytes for that size, so that the bar shows it only where tonish
passes the broken size over for the largest whole one. Its menu has its
entries only after AboutToShow, as many apps fill theirs in only then. It
registers with the watcher by its bus name, and writes what it was asked, a
line each, to the file its argument names, which it makes once it has
registered.

It needs PyGObject, which the system's Python has and uv's has not:
`python3 tray_app.py FILE`, with DBUS_SESSION_BUS_ADDRESS naming the bus.
"""

import sys
from pathlib import Path

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

NAME = "org.example.TrayApp"
ITEM = """
<node>
  <interface name="org.kde.StatusNotifierItem">
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <property name="IconPixmap" type="a(iiay)" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
    <method name="Activate">
      <arg type="i" direction="in"/>
      <arg type="i" direction="in"/>
    </method>
  </interface>
</node>
"""
MENU = """
<node>
  <interface name="com.canonical.dbusmenu">
    <method name="AboutToShow">
      <arg type="i" direction="in"/>
      <arg type="b" direction="out"/>
    </method>
    <method name="GetLayout">
      <arg type="i" direction="in"/>
      <arg type="i" direction="in"/>
      <arg type="as" direction="in"/>
      <arg type="u" direction="out"/>
      <arg type="(ia{sv}av)" direction="out"/>
    </method>
    <method name="Event">
      <arg type="i" direction="in"/>
      <arg type="s" direction="in"/>
      <arg type="v" direction="in"/>
      <arg type="u" direction="in"/>
    </method>
  </interface>
</node>
"""
# ARGB in network order, as the protocol has it.
MAGENTA = bytes([0xFF, 0xFF, 0x00, 0xFF]) * 16 * 16
PROPERTIES = {
    "Id": GLib.Variant("s", "tonish_test_icon_1"),
    "Title": GLib.Variant("s", ""),
    "Status": GLib.Variant("s", "Active"),
    "IconName": GLib.Variant("s", ""),
    "IconPixmap": GLib.Variant("a(iiay)", [(16, 16, MAGENTA), (32, 32, MAGENTA)]),
    "Menu": GLib.Variant("o", "/MenuBar"),
    "ItemIsMenu": GLib.Variant("b", False),
    "ToolTip": GLib.Variant("(sa(iiay)ss)", ("", [], "Test app", "")),
}
told = False


def write(line):
    with Path(sys.argv[1]).open("a") as f:
        f.write(f"{line}\n")


def layout():
    children = []
    if told:
        children = [
            (1, {"label": "_Open"}),
            (2, {"type": "separator"}),
            (3, {"label": "Quit"}),
        ]
    return (
        0,
        {},
        [
            GLib.Variant(
                "(ia{sv}av)",
                (id, {k: GLib.Variant("s", v) for k, v in props.items()}, []),
            )
            for id, props in children
        ],
    )


def menu(_connection, _sender, _path, _interface, method, args, invocation):
    global told
    if method == "AboutToShow":
        told = True
        write("about to show")
        invocation.return_value(GLib.Variant("(b)", (True,)))
    elif method == "GetLayout":
        write(f"layout of {len(layout()[2])}")
        invocation.return_value(GLib.Variant("(u(ia{sv}av))", (1, layout())))
    else:
        id, event, _, _ = args.unpack()
        write(f"{event} {id}")
        invocation.return_value(None)


def item(_connection, _sender, _path, _interface, method, _args, invocation):
    write(method)
    invocation.return_value(None)


def get(_connection, _sender, _path, _interface, name):
    return PROPERTIES[name]


def main():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    item_info = Gio.DBusNodeInfo.new_for_xml(ITEM).interfaces[0]
    bus.register_object("/StatusNotifierItem", item_info, item, get, None)
    menu_info = Gio.DBusNodeInfo.new_for_xml(MENU).interfaces[0]
    bus.register_object("/MenuBar", menu_info, menu, None, None)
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
    bus.call_sync(
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
        "RegisterStatusNotifierItem",
        GLib.Variant("(s)", (NAME,)),
        None,
        Gio.DBusCallFlags.NONE,
        -1,
    )
    Path(sys.argv[1]).touch()
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
