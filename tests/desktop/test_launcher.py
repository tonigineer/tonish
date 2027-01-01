"""The launcher, on the bar and off it: apps found by their names, commands
after a !, and the shell's command line after a :, which `tonish msg vim`
opens."""

import pytest
from harness import SURFACE, near, wait_for

LAUNCHER = 'return { widgets = { left = { "launcher", "os" } } }'
# The Tonish scheme's light surface, as `tonish.json` has it.
LIGHT = (0xE4, 0xE3, 0xE8)
# On the bar along the top of the left monitor, clear of its widgets.
BAR = (900, 30)
# In the brightness's panel, which the command line opens in the monitor's
# top left corner, docked to the left edge under the bar: inside its side
# there and clear of its tile.
IN_BRIGHTNESS = (8, 150)
# The launcher at the bar's start, the sound's speaker three of the widest
# spacers after it, where the middle of the field comes once it opens, and
# the system's chips, the CPU's and the memory's, at the bar's end, as
# pictures alone, so that each stretch of ink along the bar is one picture.
# The empty field says nothing, or its words would lie where the speaker was
# and pass for it.
COVERED = """return {
    launcher = { placeholder = "" },
    system = { label = Label.Icon, meter = Meter.None, values = false },
    sound = { percent = false },
    spacer = { width = 40 },
    widgets = {
        left = { "launcher", "spacer", "spacer", "spacer", "sound" },
        center = {},
        right = { "system" },
    },
}"""
# The shipped `launcher.width`.
WIDTH = 340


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

    def taken(*keys):
        """The row the keys choose from the list's top, as Ctrl+F takes it,
        then what was typed again, for the next. `tonish msg` prints what is
        typed without the space after it."""
        for key, control in keys:
            desktop.key(key, control=control)
        desktop.key("f", control=True)
        assert wait_for(lambda: typed(desktop) != ":theme"), typed(desktop)
        row = typed(desktop)
        for _ in row[len(":theme ") :]:
            desktop.key("BackSpace")
        assert wait_for(lambda: typed(desktop) == ":theme"), typed(desktop)
        return row

    assert taken(("n", True)) == ":theme dark"
    assert taken(("n", True), ("n", True), ("p", True)) == ":theme dark"
    assert taken(("Down", False), ("Down", False)) == ":theme auto"


def test_control_f_accepts_the_suggestion(desktop):
    """Control with a letter reaches tonish through the compositor's keymap,
    and a command that takes another word takes a space with it."""
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.type("theme l")
    desktop.key("f", control=True)
    assert wait_for(lambda: typed(desktop) == ":theme light"), typed(desktop)
    for _ in "theme light":
        desktop.key("BackSpace")
    desktop.type("tog")
    desktop.key("f", control=True)
    desktop.type("x")
    assert wait_for(lambda: typed(desktop) == ":toggle x"), typed(desktop)
    # A row found by a word inside it shows no suggestion: Ctrl+F takes it,
    # the first in the settings' order, which is Motion's before the Bar's.
    for _ in "toggle x":
        desktop.key("BackSpace")
    desktop.type("set thick")
    desktop.key("f", control=True)
    assert wait_for(lambda: typed(desktop) == ":set animation.detaching.thickness"), (
        typed(desktop)
    )


def test_vim_opens_the_command_line_whose_command_changes_the_shell(desktop):
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    # Ok, which `tonish msg` doesn't print.
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    assert typed(desktop) == ":"
    desktop.type("theme l")
    # Tab chooses the one match, and Ctrl+F takes it.
    desktop.key("Tab")
    desktop.key("f", control=True)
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


def test_tab_goes_past_the_rows_shown_and_control_f_takes_the_row(desktop):
    """Two rows shown of the NZXT's seven: Tab goes on past them, and what is
    typed stays as it is until Ctrl+F takes the row chosen."""
    desktop.configure(
        'return { widgets = { left = { "launcher", "os" } },'
        " launcher = { command = { results = 2 } } }"
    )
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.type("nzxt")
    assert wait_for(lambda: typed(desktop) == ":nzxt"), typed(desktop)
    for _ in range(4):
        desktop.key("Tab")
    desktop.key("f", control=True)
    assert wait_for(lambda: typed(desktop) == ":nzxt quiet"), typed(desktop)


def test_enter_on_a_crossed_out_row_keeps_the_line_open(desktop):
    """`layout` answers to Hyprland alone, which sway isn't: its row is
    crossed out, and Enter on it runs nothing, so that its reason can be
    read."""
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.type("layout")
    assert wait_for(lambda: typed(desktop) == ":layout"), typed(desktop)
    desktop.key("Return")
    # Typed on after, which the line takes only while it is open.
    desktop.type("x")
    assert wait_for(lambda: typed(desktop) == ":layoutx"), typed(desktop)
    kept = home(desktop) / ".local/state/tonish/command-line"
    assert not kept.exists() or "layout" not in kept.read_text()


def test_the_command_line_s_settings_opens_their_window(desktop):
    desktop.configure(LAUNCHER)
    desktop.wait_for_color(BAR, SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    assert desktop.msg("settings") == "closed"
    desktop.type("settings")
    desktop.key("Return")
    # The keyboard goes from the launcher's popup, which closes, to the
    # window, which sway gives it as to any new one.
    desktop.settings_ready()
    assert typed(desktop) == "closed"
    assert desktop.msg("settings") == "open"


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


def test_vim_without_a_launcher_on_the_bar_opens_it(desktop):
    desktop.wait_for_panels()
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.type("hud")
    assert wait_for(lambda: typed(desktop) == ":hud"), typed(desktop)
    desktop.key("Escape")
    desktop.wait_for_log("popup closed")


def test_off_a_short_bar_the_launcher_becomes_the_bar(desktop):
    """The bar, from 860 to 1060 and 44 deep, grows to the launcher's card,
    340 wide, from 790 to 1130 and 58 deep with the field alone, and on down
    with its list."""
    desktop.configure("return { bar = { length = 200 } }")
    beside, below = (795, 22), (795, 200)
    # The shipped bar covers `beside` as well as (1000, 5), and tonish logs
    # the change before the bar has moved: only `beside` turning bare tells
    # that the short bar shows.
    desktop.wait_for_color(beside, SURFACE, present=False)
    desktop.wait_for_color((1000, 5), SURFACE)
    assert desktop.msg("launcher", "toggle") == "opened"
    has_keys(desktop)
    desktop.wait_for_color(beside, SURFACE)
    # Hung from the bar's edge, it would reach down to 102.
    desktop.wait_for_color((795, 54), SURFACE)
    desktop.assert_color((795, 64), SURFACE, present=False)
    desktop.type(":")
    desktop.wait_for_color(below, SURFACE)
    desktop.key("Escape")
    desktop.wait_for_color(beside, SURFACE, present=False)
    desktop.assert_color((1000, 5), SURFACE)


@pytest.mark.local
def test_a_bar_shorter_than_the_list_under_its_field_stretches_to_it(desktop):
    """The bar from 860 to 1060, its launcher's list 340 wide: from 790 to
    1130."""
    desktop.configure(
        'return { widgets = { left = { "launcher" }, center = {}, right = {} },'
        " bar = { length = 200, radius = { bottom_left = 12, bottom_right = 12 } } }"
    )
    desktop.wait_for_color((1000, 5), SURFACE)
    assert desktop.msg("vim") == ""
    has_keys(desktop)
    desktop.wait_for_color((794, 100), SURFACE)
    desktop.wait_until_still()
    # The bar runs on past its ends to the list's sides, and no further.
    for x in (794, 810, 1110, 1126):
        desktop.assert_color((x, 22), SURFACE)
    for x in (786, 1134):
        desktop.assert_color((x, 22), SURFACE, present=False)
    # Its corners at its old ends, round (872, 32) and (1048, 32), squared
    # off, and the list's sides straight on down from its new ends.
    desktop.assert_color((862, 42), SURFACE)
    desktop.assert_color((1058, 42), SURFACE)
    desktop.assert_color((794, 60), SURFACE)
    desktop.assert_color((786, 60), SURFACE, present=False)


def inks(desktop):
    """The first and last column of each stretch of ink along the bar, 44
    high, split where two lie more than a column apart. The field's fill, a
    tint of the bar's colour, counts as none."""
    shot = desktop.pixels()
    runs = []
    for x in range(1920):
        if all(near(shot.at(x, y), SURFACE, by=40) for y in range(44)):
            continue
        if runs and x - runs[-1][1] <= 2:
            runs[-1] = (runs[-1][0], x)
        else:
            runs.append((x, x))
    return runs


def test_the_open_field_hides_the_widget_after_it_rather_than_pushing_it(desktop):
    desktop.configure(COVERED)
    assert wait_for(lambda: len(inks(desktop)) == 4), inks(desktop)
    glass, speaker, *system = inks(desktop)
    assert desktop.msg("launcher", "toggle") == "opened"
    has_keys(desktop)

    def covered():
        found = inks(desktop)
        # Pushed, the speaker would show past the field's end, `width` from
        # the launcher's start, a little before the glass's ink.
        shown = found[:-2]
        return (
            found[-2:] == system
            and all(x1 < glass[0] + WIDTH for _, x1 in shown)
            and all(x1 < speaker[0] or x0 > speaker[1] for x0, x1 in shown)
        )

    assert wait_for(covered), (glass, speaker, system, inks(desktop))
    desktop.key("Escape")
    desktop.wait_for_log("popup closed")
    assert wait_for(lambda: inks(desktop) == [glass, speaker, *system]), inks(desktop)
