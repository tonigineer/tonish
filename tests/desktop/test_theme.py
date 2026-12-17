"""The colour schemes: tonish's own, in GTA VI's colours, the schemes it
brings, in their light or dark sides, and skwd-wall's, from its cache."""

import json

from harness import SURFACE

# On the bar along the top of the left monitor, clear of its widgets.
BAR = (900, 30)


def test_light_turns_the_bar_light(desktop):
    desktop.wait_for_color(BAR, SURFACE)
    desktop.configure("return { theme = { mode = Mode.Light } }")
    desktop.wait_for_color(BAR, (0xE4, 0xE3, 0xE8))


def test_a_scheme_tonish_brings_colours_the_bar(desktop):
    desktop.configure('return { theme = { scheme = "Nord", mode = Mode.Dark } }')
    # Nord's dark surface.
    desktop.wait_for_color(BAR, (0x2E, 0x34, 0x40))


def skwd_wall_scheme(surface):
    """The wallpaper's scheme as skwd-wall writes it, with the roles the bar
    shows, alike on both sides."""
    roles = {"surface": surface, "on_surface": "#e8e2d6", "primary": "#e1c55a"}
    colors = {
        r: {"dark": {"color": c}, "light": {"color": c}} for r, c in roles.items()
    }
    return json.dumps({"colors": colors})


def test_skwd_wall_s_scheme_colours_the_bar_and_follows_the_wallpaper(desktops):
    """skwd-wall writes the scheme into its cache by a rename at every
    wallpaper, and tonish takes it up as it lands."""

    def cache(d):
        folder = d.dir / "home" / ".cache" / "skwd-wall-v2"
        folder.mkdir(parents=True)
        (folder / "scheme.json").write_text(skwd_wall_scheme("#15130c"))

    desktop = desktops(setup=cache)
    desktop.configure('return { theme = { scheme = "skwd-wall", mode = Mode.Dark } }')
    desktop.wait_for_color(BAR, (0x15, 0x13, 0x0C))
    folder = desktop.dir / "home" / ".cache" / "skwd-wall-v2"
    written = folder / "scheme.json.tmp"
    written.write_text(skwd_wall_scheme("#203040"))
    written.rename(folder / "scheme.json")
    desktop.wait_for_color(BAR, (0x20, 0x30, 0x40))
