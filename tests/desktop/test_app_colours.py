"""The other apps' colours, which tonish writes into the apps' configs in
the test's own config home, and keeps in step with the colour scheme."""

import json

from harness import stand_in, wait_for


def read(path):
    return path.read_text() if path.exists() else ""


def test_kitty_takes_the_scheme_and_follows_a_change(desktops):
    def setup(d):
        kitty = d.dir / "home" / ".config" / "kitty"
        kitty.mkdir(parents=True)
        (kitty / "kitty.conf").write_text("font_size 11\n")
        # The system's pkill would have the kitty of the user who runs the
        # tests read its config again.
        stand_in(d, "pkill", f'echo "$@" >> {d.dir}/pkill\n')

    desktop = desktops(setup=setup)
    kitty = desktop.dir / "home" / ".config" / "kitty"
    theme, signals = kitty / "themes" / "tonish.conf", desktop.dir / "pkill"
    apps = "apps = { kitty = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    # Nord's dark surface.
    nord = "background            #2e3440"
    assert wait_for(lambda: nord in read(theme).splitlines()), read(theme)
    # tonish includes the theme only after writing it, so that kitty never
    # reads an include of a file that isn't there yet.
    conf = "font_size 11\ninclude themes/tonish.conf\n"
    assert wait_for(lambda: read(kitty / "kitty.conf") == conf), read(
        kitty / "kitty.conf"
    )
    assert wait_for(lambda: "-USR1 -x kitty" in read(signals)), desktop.logged()
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Dark, {apps} }} }}'
    )
    # Tokyo Night's dark surface.
    tokyo = "background            #1a1b26"
    assert wait_for(lambda: tokyo in read(theme).splitlines()), read(theme)
    assert read(kitty / "kitty.conf") == conf
    assert wait_for(lambda: read(signals).count("-USR1 -x kitty") == 2), read(signals)


def test_zed_takes_the_scheme_and_follows_a_change(desktops):
    def setup(d):
        (d.dir / "home" / ".config" / "zed").mkdir(parents=True)

    desktop = desktops(setup=setup)
    zed = desktop.dir / "home" / ".config" / "zed"
    theme = zed / "themes" / "tonish.json"

    def backgrounds():
        """The solid theme's and the transparent one's, as Zed reads them."""
        try:
            themes = json.loads(read(theme))["themes"]
        except ValueError:
            return None
        return [t["style"]["background"] for t in themes]

    apps = "apps = { zed = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    # Nord's dark surface, and the transparent theme's tint of it.
    assert wait_for(lambda: backgrounds() == ["#2e3440", "#2e3440b3"]), read(theme)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Light, {apps} }} }}'
    )
    # Tokyo Night's light surface.
    assert wait_for(lambda: backgrounds() == ["#e1e2e7", "#e1e2e7b3"]), read(theme)
    assert json.loads(read(theme))["themes"][0]["appearance"] == "light"
    # Zed's settings, which name the user's own theme, are never made.
    assert sorted(p.name for p in zed.iterdir()) == ["themes"]


def test_gtk_sets_the_desktop_s_preference_to_the_side_shown(desktops):
    def setup(d):
        (d.dir / "home" / ".config" / "gtk-4.0").mkdir(parents=True)
        # gsettings keeping the preference in a file of the test's: the
        # system's, on the harness's memory backend, forgets it between two
        # runs, and has no GTK schema where GTK isn't installed, as in CI.
        held = d.dir / "color-scheme"
        held.write_text("'default'\n")
        stand_in(
            d,
            "gsettings",
            f'echo "$@" >> {d.dir}/gsettings\n'
            f'if [ "$1" = get ]; then cat {held}; else echo "\'$4\'" > {held}; fi\n',
        )

    desktop = desktops(setup=setup)
    calls = desktop.dir / "gsettings"
    get = "get org.gnome.desktop.interface color-scheme"
    set_ = "set org.gnome.desktop.interface color-scheme"
    apps = "apps = { gtk = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    assert wait_for(lambda: f"{set_} prefer-dark" in read(calls)), read(calls)
    desktop.wait_for_log('preference="prefer-dark"', count=1)
    # A scheme of the same side leaves it, after a look at it. The shipped
    # Mode.Auto looked too, as tonish started.
    looked = read(calls).count(get)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Dark, {apps} }} }}'
    )
    assert wait_for(lambda: read(calls).count(get) == looked + 1), read(calls)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Light, {apps} }} }}'
    )
    assert wait_for(lambda: f"{set_} prefer-light" in read(calls)), read(calls)
    # The stand-in logs a call before it keeps the value.
    held = desktop.dir / "color-scheme"
    assert wait_for(lambda: read(held) == "'prefer-light'\n"), read(held)
    assert read(calls).count(set_) == 2, read(calls)
    desktop.wait_for_log('preference="prefer-light"', count=1)


def test_an_app_switched_off_loses_tonish_s_colours(desktops):
    def setup(d):
        config = d.dir / "home" / ".config"
        (config / "kitty").mkdir(parents=True)
        (config / "kitty" / "kitty.conf").write_text("font_size 11\n")
        (config / "gtk-3.0").mkdir(parents=True)
        # As in the tests above: the system's pkill would reach the user's
        # kitty, and the system's gsettings would forget the preference.
        stand_in(d, "pkill", f'echo "$@" >> {d.dir}/pkill\n')
        held = d.dir / "color-scheme"
        held.write_text("'default'\n")
        stand_in(
            d,
            "gsettings",
            f'if [ "$1" = get ]; then cat {held}; else echo "\'$4\'" > {held}; fi\n',
        )

    desktop = desktops(setup=setup)
    config = desktop.dir / "home" / ".config"
    kitty, gtk = config / "kitty", config / "gtk-3.0"
    held, signals = desktop.dir / "color-scheme", desktop.dir / "pkill"
    apps = "apps = { kitty = true, gtk = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    included = "font_size 11\ninclude themes/tonish.conf\n"
    assert wait_for(lambda: read(kitty / "kitty.conf") == included), read(
        kitty / "kitty.conf"
    )
    imported = '@import url("tonish.css");\n'
    assert wait_for(lambda: read(gtk / "gtk.css") == imported), read(gtk / "gtk.css")
    assert wait_for(lambda: read(held) == "'prefer-dark'\n"), read(held)
    assert wait_for(lambda: read(signals).count("-USR1 -x kitty") == 1), read(signals)

    desktop.configure('return { theme = { scheme = "Nord", mode = Mode.Dark } }')
    assert wait_for(lambda: read(kitty / "kitty.conf") == "font_size 11\n"), read(
        kitty / "kitty.conf"
    )
    assert wait_for(lambda: not (kitty / "themes" / "tonish.conf").exists())
    assert wait_for(lambda: read(gtk / "gtk.css") == ""), read(gtk / "gtk.css")
    assert wait_for(lambda: not (gtk / "tonish.css").exists())
    assert wait_for(lambda: read(held) == "'default'\n"), read(held)
    # kitty reads its config again, without tonish's colours.
    assert wait_for(lambda: read(signals).count("-USR1 -x kitty") == 2), read(signals)
    desktop.wait_for_log("app colours taken back", count=1)
