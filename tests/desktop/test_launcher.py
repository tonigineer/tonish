"""The launcher on the bar: apps found by their names, commands after a !,
and the shell's command line after a :, which `tonish msg vim` opens."""

from harness import SURFACE, wait_for

LAUNCHER = 'return { widgets = { left = { "launcher", "os" } } }'
# The Tonish scheme's light surface, as `tonish_light` has it.
LIGHT = (0xF1, 0xEE, 0xE8)
# On the bar along the top of the left monitor, clear of its widgets.
BAR = (900, 30)
# In the brightness's panel, which opens from the bar's middle without its
# widget, inside its edge and clear of its tile.
IN_BRIGHTNESS = (1172, 150)


def home(desktop):
    return desktop.dir / "home"


def opened(desktop, settings=LAUNCHER):
    desktop.configure(settings)
    assert desktop.msg("launcher", "toggle") == "opened"
    has_keys(desktop)


def has_keys(desktop):
    """Until the card has the keyboard, which it takes a frame or so after
    it opens: a key before that goes elsewhere."""
    desktop.wait_for_log("keyboard entered on=Some(Popup(")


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


def test_control_n_and_p_go_down_and_up_the_list(desktop):
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.type("theme ")

    def completed(*keys):
        before = typed(desktop)
        for key, control in keys:
            desktop.key(key, control=control)
        desktop.key("Tab")
        assert wait_for(lambda: typed(desktop) != before), typed(desktop)
        return typed(desktop)

    # Tab completes to the row chosen, and the list stays as it was.
    assert completed(("n", True)) == ":theme dark"
    assert completed(("p", True)) == ":theme light"
    assert completed(("Down", False)) == ":theme dark"


def test_vim_opens_the_command_line_whose_command_changes_the_shell(desktop):
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    # Ok, which `tonish msg` doesn't print.
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    assert typed(desktop) == ":"
    desktop.type("theme l")
    # Tab completes to the first match.
    desktop.key("Tab")
    assert wait_for(lambda: typed(desktop) == ":theme light"), typed(desktop)
    desktop.key("Return")
    changes = desktop.settings.with_name("changes.luau")
    assert wait_for(
        lambda: changes.exists() and 'mode = "light"' in changes.read_text()
    )
    desktop.wait_for_color(BAR, LIGHT)
    kept = home(desktop) / ".local/state/tonish/command-line"
    assert wait_for(
        lambda: kept.exists() and kept.read_text().endswith("\t-\ttheme light\n")
    )


def test_the_command_line_s_brightness_opens_its_panel(desktop):
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.assert_color(IN_BRIGHTNESS, SURFACE, present=False)
    desktop.type("brightness")
    desktop.key("Return")
    desktop.wait_for_color(IN_BRIGHTNESS, SURFACE)
    assert typed(desktop) == "closed"
    assert desktop.msg("brightness", "close") == ""
    desktop.wait_for_color(IN_BRIGHTNESS, SURFACE, present=False)


def test_vim_without_a_launcher_says_so(desktop):
    desktop.wait_for_panels()
    sent = desktop.run_tonish("msg", "vim")
    assert sent.returncode == 1
    assert "there is no launcher on the bar" in sent.stderr
