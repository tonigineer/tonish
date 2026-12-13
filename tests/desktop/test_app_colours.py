"""The other apps' colours, which tonish writes into the apps' configs in
the test's own config home, and keeps in step with the colour scheme."""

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
    assert read(kitty / "kitty.conf") == "font_size 11\ninclude themes/tonish.conf\n"
    assert wait_for(lambda: "-USR1 -x kitty" in read(signals)), desktop.logged()
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Dark, {apps} }} }}'
    )
    # Tokyo Night's dark surface.
    tokyo = "background            #1a1b26"
    assert wait_for(lambda: tokyo in read(theme).splitlines()), read(theme)
    assert read(kitty / "kitty.conf") == "font_size 11\ninclude themes/tonish.conf\n"
    assert wait_for(lambda: read(signals).count("-USR1 -x kitty") == 2), read(signals)
