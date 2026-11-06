"""The launcher on the bar: apps found by their names, and commands after
a !."""

from harness import wait_for

LAUNCHER = 'return { widgets = { left = { "launcher", "logo" } } }'


def home(desktop):
    return desktop.dir / "home"


def opened(desktop, settings=LAUNCHER):
    desktop.configure(settings)
    assert desktop.msg("launcher", "toggle") == "opened"
    has_keys(desktop)


def has_keys(desktop):
    """Until the card has the keyboard, which it takes a frame or so after
    it opens: a key before that goes elsewhere."""
    desktop.wait_for_log("keyboard entered on=Some(Popup)")


def typed(desktop):
    return desktop.msg("launcher")


def test_what_is_typed_shows_in_the_field_and_escape_closes_it(desktop):
    desktop.configure(LAUNCHER)
    assert typed(desktop) == "closed"
    assert desktop.msg("launcher", "toggle") == "opened"
    has_keys(desktop)
    assert typed(desktop) == "open"
    desktop.type("Hello!")
    assert wait_for(lambda: typed(desktop) == "Hello!"), typed(desktop)
    desktop.key("BackSpace")
    assert wait_for(lambda: typed(desktop) == "Hello"), typed(desktop)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed")


def test_an_app_found_by_its_name_starts_on_enter(desktop):
    apps = home(desktop) / ".local/share/applications"
    apps.mkdir(parents=True)
    entry = (
        "[Desktop Entry]\nType=Application\nName=Zebra Writer\nExec=touch launched %U\n"
    )
    (apps / "zebra.desktop").write_text(entry)
    opened(desktop)
    desktop.type("zebra w")
    desktop.key("Return")
    # In the home folder, where it starts, without the field code.
    assert wait_for(lambda: (home(desktop) / "launched").exists(), 5), desktop.logged()
    desktop.wait_for_log("popup closed")


def test_a_command_after_a_bang_runs_on_its_own_and_is_kept(desktop):
    opened(desktop)
    desktop.type("!touch ran")
    desktop.key("Return")
    assert wait_for(lambda: (home(desktop) / "ran").exists(), 5), desktop.logged()
    kept = home(desktop) / ".local/state/tonish/commands"
    assert wait_for(kept.exists)
    assert kept.read_text().endswith("\t-\ttouch ran\n")


def test_shift_enter_runs_a_command_in_the_terminal_set(desktop):
    terminal = home(desktop) / "terminal"
    terminal.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$HOME/terminal-args"\n')
    terminal.chmod(0o755)
    run = f'launcher = {{ run = {{ terminal = "{terminal}" }} }}'
    opened(desktop, f'return {{ widgets = {{ left = {{ "launcher" }} }}, {run} }}')
    desktop.type("!echo hi")
    desktop.key("Return", shift=True)
    args = home(desktop) / "terminal-args"
    assert wait_for(args.exists, 5), desktop.logged()
    # The command, then a shell that stays to read what it said.
    lines = args.read_text().splitlines()
    assert lines[:4] == ["-e", "bash", "-c", "echo hi"], lines
    kept = home(desktop) / ".local/state/tonish/commands"
    assert wait_for(lambda: kept.exists() and "\tt\techo hi" in kept.read_text())
