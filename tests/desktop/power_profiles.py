"""A stand-in for power-profiles-daemon, which test_powermode.py runs on the
desktop's own system bus. It answers as power-profiles-daemon 0.30 does,
with the three modes through the platform's driver alone, so that the
machine's CPU governor, which tonish reads, can't lock them. It writes each
mode it is switched to, a line each, to the file its argument names, which
it makes once it has taken its name.

It needs PyGObject, which the system's Python has and uv's has not:
`python3 power_profiles.py FILE`, with DBUS_SYSTEM_BUS_ADDRESS naming the bus.
"""

import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

NAME = "org.freedesktop.UPower.PowerProfiles"
PATH = "/org/freedesktop/UPower/PowerProfiles"
INTERFACE = f"""
<node>
  <interface name="{NAME}">
    <property name="ActiveProfile" type="s" access="readwrite"/>
    <property name="Profiles" type="aa{{sv}}" access="read"/>
    <property name="PerformanceDegraded" type="s" access="read"/>
    <property name="ActiveProfileHolds" type="aa{{sv}}" access="read"/>
    <property name="BatteryAware" type="b" access="readwrite"/>
    <property name="Version" type="s" access="read"/>
  </interface>
</node>
"""
MODES = ("power-saver", "balanced", "performance")
TYPES = {"ActiveProfile": "s", "BatteryAware": "b"}

state = {"ActiveProfile": "balanced", "BatteryAware": True}


def profile(mode):
    driver = GLib.Variant("s", "platform_profile")
    return {
        "Profile": GLib.Variant("s", mode),
        "PlatformDriver": driver,
        "Driver": driver,
    }


def get(_connection, _sender, _path, _interface, name):
    if name in TYPES:
        return GLib.Variant(TYPES[name], state[name])
    return {
        "Profiles": GLib.Variant("aa{sv}", [profile(m) for m in MODES]),
        "PerformanceDegraded": GLib.Variant("s", ""),
        "ActiveProfileHolds": GLib.Variant("aa{sv}", []),
        "Version": GLib.Variant("s", "0.30"),
    }[name]


def set_(connection, _sender, _path, _interface, name, value):
    state[name] = value.unpack()
    if name == "ActiveProfile":
        with open(sys.argv[1], "a") as switched:
            switched.write(f"{state[name]}\n")
    changed = GLib.Variant("(sa{sv}as)", (NAME, {name: value}, []))
    connection.emit_signal(
        None, PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged", changed
    )
    return True


def main():
    bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)
    info = Gio.DBusNodeInfo.new_for_xml(INTERFACE).interfaces[0]
    bus.register_object(PATH, info, None, get, set_)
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
    open(sys.argv[1], "a").close()
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
