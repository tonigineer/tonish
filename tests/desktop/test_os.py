"""The OS widget: the system's name from os-release, and its panel from the
bar."""

from pathlib import Path

OS = 'return { widgets = { right = { "os", "clock" } } }'


def pretty_name():
    """As the widget reads it: /etc/os-release, or /usr/lib's where /etc has
    none, PRETTY_NAME before NAME."""
    for path in ("/etc/os-release", "/usr/lib/os-release"):
        if Path(path).exists():
            fields = dict(
                line.split("=", 1)
                for line in Path(path).read_text().splitlines()
                if "=" in line
            )
            name = fields.get("PRETTY_NAME") or fields.get("NAME") or "Linux"
            return name.strip("\"'")
    return "Linux"


def test_the_os_tells_the_system_s_name(desktop):
    desktop.configure(OS)
    assert desktop.msg("os") == pretty_name()


def test_a_message_opens_the_os_s_panel_and_closes_it(desktop):
    desktop.configure(OS)
    assert desktop.msg("os", "toggle") == "opened"
    desktop.wait_for_log("popup opened")
    assert desktop.msg("os", "toggle") == "closed"
    desktop.wait_for_log("popup closed")
