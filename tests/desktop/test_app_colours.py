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

    def themes():
        """Each theme of the family, by its name, as Zed reads them."""
        try:
            return {t["name"]: t for t in json.loads(read(theme))["themes"]}
        except ValueError:
            return {}

    def backgrounds(*names):
        return [
            themes().get(name, {}).get("style", {}).get("background") for name in names
        ]

    apps = "apps = { zed = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    # Nord's dark surface, and the transparent theme's tint of it.
    pair = ("tonish Dark", "tonish Transparent Dark")
    assert wait_for(lambda: backgrounds(*pair) == ["#2e3440", "#2e3440b3"]), read(theme)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Light, {apps} }} }}'
    )
    # Tokyo Night's light surface, and its dark one, which the dark themes
    # keep whichever side tonish shows.
    pair = ("tonish Light", "tonish Transparent Light")
    assert wait_for(lambda: backgrounds(*pair) == ["#e1e2e7", "#e1e2e7b3"]), read(theme)
    assert backgrounds("tonish Dark") == ["#1a1b26"]
    assert themes()["tonish Light"]["appearance"] == "light"
    assert themes()["tonish Modern Dark"]["appearance"] == "dark"
    # Zed's settings, which name the user's own theme, are never made.
    assert sorted(p.name for p in zed.iterdir()) == ["themes"]


def test_neovim_s_scheme_is_written_and_a_running_neovim_reloads_it(desktops):
    def setup(d):
        (d.dir / "home" / ".config" / "nvim").mkdir(parents=True)
        # A Neovim's server, as Neovim names it in the runtime folder, which
        # the stand-in answers for: the system's nvim would find no server
        # there.
        (d.dir / "run" / "nvim.4242.0").write_text("")
        stand_in(d, "nvim", f'echo "$@" >> {d.dir}/nvim\n')

    desktop = desktops(setup=setup)
    scheme = desktop.dir / "home" / ".config" / "nvim" / "colors" / "tonish.lua"
    calls = desktop.dir / "nvim"
    apps = "apps = { neovim = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    assert wait_for(lambda: '"#2e3440"' in read(scheme)), read(scheme)
    assert 'vim.o.background = "dark"' in read(scheme)
    server = f"--server {desktop.dir}/run/nvim.4242.0 --remote-expr "
    assert wait_for(lambda: read(calls).count(server) == 1), read(calls)
    assert "colorscheme tonish" in read(calls)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Light, {apps} }} }}'
    )
    assert wait_for(lambda: 'vim.o.background = "light"' in read(scheme)), read(scheme)
    assert wait_for(lambda: read(calls).count(server) == 2), read(calls)


SPICETIFY = """\
[Setting]
spotify_path           = {spotify}
current_theme          = Comfy
color_scheme           = Comfy

[AdditionalOptions]
extensions             = a.js
custom_apps            = 

[Backup]
version                = 
"""


def test_spicetify_gets_its_scheme_and_is_refreshed(desktops):
    def setup(d):
        config = d.dir / "home" / ".config" / "spicetify"
        (config / "Themes" / "Comfy").mkdir(parents=True)
        (config / "Themes" / "Comfy" / "color.ini").write_text(
            "[Comfy]\ntext = ffffff\n"
        )
        xpui = d.dir / "spotify" / "Apps" / "xpui"
        (xpui / "extensions").mkdir(parents=True)
        (xpui / "index.html").write_text("<body></body>\n")
        (config / "config-xpui.ini").write_text(
            SPICETIFY.format(spotify=d.dir / "spotify")
        )
        # As spicetify's apply puts the listed extension into Spotify's page,
        # and leaves it out where it isn't listed; refresh leaves the page.
        # The system's spicetify would reach the user's Spotify.
        tag = "<script defer src='extensions/tonish.js'></script>"
        stand_in(
            d,
            "spicetify",
            f'echo "$@" >> {d.dir}/spicetify\n'
            'case "$*" in *apply*)\n'
            f"  if grep -q tonish.js {config}/config-xpui.ini; then\n"
            f"    cp {config}/Extensions/tonish.js {xpui}/extensions/\n"
            f'    echo "<body>{tag}</body>" > {xpui}/index.html\n'
            "  else\n"
            f'    echo "<body></body>" > {xpui}/index.html\n'
            "  fi;;\n"
            "esac\n",
        )

    desktop = desktops(setup=setup)
    config = desktop.dir / "home" / ".config" / "spicetify"
    colours, xpui_ini = (
        config / "Themes" / "Comfy" / "color.ini",
        config / "config-xpui.ini",
    )
    calls = desktop.dir / "spicetify"
    apps = "apps = { spicetify = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    # Nord's dark surface, bare, as spicetify reads a colour.
    assert wait_for(lambda: "main               = 2e3440\n" in read(colours)), read(
        colours
    )
    assert read(colours).startswith("[Comfy]\ntext = ffffff\n\n[tonish]\n")
    assert "color_scheme = tonish\n" in read(xpui_ini)
    assert "extensions             = a.js|tonish.js\n" in read(xpui_ini)
    assert (config / "Extensions" / "tonish.js").is_file()
    # Applied, as Spotify's page lacked the extension that is now listed.
    assert wait_for(lambda: read(calls) == "-q -n apply\n"), read(calls)
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Dark, {apps} }} }}'
    )
    # Tokyo Night's dark surface, and refreshed, as the page has it now.
    assert wait_for(lambda: "main               = 1a1b26\n" in read(colours)), read(
        colours
    )
    assert wait_for(lambda: read(calls) == "-q -n apply\n-q -n refresh\n"), read(calls)

    desktop.configure('return { theme = { scheme = "Nord", mode = Mode.Dark } }')
    assert wait_for(lambda: read(colours) == "[Comfy]\ntext = ffffff\n"), read(colours)
    assert "color_scheme" not in read(xpui_ini)
    assert "extensions             = a.js\n" in read(xpui_ini)
    assert not (config / "Extensions" / "tonish.js").exists()
    # Applied again, so that Spotify's page loses the extension's tag.
    assert wait_for(lambda: read(calls).endswith("-q -n refresh\n-q -n apply\n")), read(
        calls
    )


# Code's command line as far as tonish uses it, installing as Code's did when
# tried: the `.vsix` unpacked into the folder named by its version, and the
# list of extensions written, in place of an older entry.
CODE = """\
import json, pathlib, sys, zipfile

args = sys.argv[1:]
with open({calls!r}, "a") as calls:
    calls.write(" ".join(args) + "\\n")
folder = pathlib.Path(args[args.index("--extensions-dir") + 1])
listed = folder / "extensions.json"
entries = json.loads(listed.read_text()) if listed.exists() else []
if "--install-extension" in args:
    with zipfile.ZipFile(args[args.index("--install-extension") + 1]) as z:
        version = json.loads(z.read("extension/package.json"))["version"]
        installed = folder / f"tonish.tonish-{{version}}"
        for name in z.namelist():
            to = installed / name.removeprefix("extension/")
            to.parent.mkdir(parents=True, exist_ok=True)
            to.write_bytes(z.read(name))
    entries = [e for e in entries if e["identifier"]["id"] != "tonish.tonish"]
    entries.append(
        {{
            "identifier": {{"id": "tonish.tonish"}},
            "version": version,
            "location": {{"$mid": 1, "path": str(installed), "scheme": "file"}},
            "relativeLocation": installed.name,
        }}
    )
if "--uninstall-extension" in args:
    gone = args[args.index("--uninstall-extension") + 1]
    entries = [e for e in entries if e["identifier"]["id"] != gone]
folder.mkdir(parents=True, exist_ok=True)
listed.write_text(json.dumps(entries))
"""


def test_code_gets_tonish_s_themes_from_its_command_line(desktops):
    def setup(d):
        (d.dir / "home" / ".vscode-oss").mkdir(parents=True)
        program = d.dir / "code-oss.py"
        program.write_text(CODE.format(calls=str(d.dir / "code-oss")))
        # The system's code-oss would install into the user's own Code.
        stand_in(d, "code-oss", f'exec python3 {program} "$@"\n')

    desktop = desktops(setup=setup)
    extensions = desktop.dir / "home" / ".vscode-oss" / "extensions"
    calls = desktop.dir / "code-oss"

    def background(name):
        """The theme's editor background, read past its two lines of
        comment, as Code reads it."""
        listed = json.loads(read(extensions / "extensions.json") or "[]")
        folders = [e["relativeLocation"] for e in listed]
        if not folders:
            return None
        text = read(extensions / folders[0] / "themes" / name)
        try:
            return json.loads(text.split("\n", 2)[2])["colors"]["editor.background"]
        except (IndexError, ValueError):
            return None

    apps = "apps = { code = true }"
    desktop.configure(
        f'return {{ theme = {{ scheme = "Nord", mode = Mode.Dark, {apps} }} }}'
    )
    assert wait_for(lambda: "--install-extension" in read(calls)), desktop.logged()
    install = read(calls)
    assert f"--extensions-dir {extensions} --install-extension " in install
    assert install.endswith(" --force\n"), install
    assert wait_for(lambda: background("tonish-dark.json") == "#2e3440"), read(calls)
    assert background("tonish-modern-light.json") is not None
    desktop.configure(
        f'return {{ theme = {{ scheme = "Tokyo Night", mode = Mode.Dark, {apps} }} }}'
    )
    # Written in place, without the command line, and a second later the
    # same bytes again, through a rename, for the theme Code switched to.
    assert wait_for(lambda: background("tonish-dark.json") == "#1a1b26")
    folder = (
        extensions
        / json.loads(read(extensions / "extensions.json"))[0]["relativeLocation"]
    )
    dark = folder / "themes" / "tonish-dark.json"
    written = (dark.stat().st_ino, read(dark))
    assert wait_for(lambda: dark.stat().st_ino != written[0]), "written once"
    assert read(dark) == written[1]
    assert read(calls) == install
    desktop.configure('return { theme = { scheme = "Nord", mode = Mode.Dark } }')
    uninstall = f"--extensions-dir {extensions} --uninstall-extension tonish.tonish\n"
    assert wait_for(lambda: read(calls) == install + uninstall), read(calls)
    assert json.loads(read(extensions / "extensions.json")) == []
    desktop.wait_for_log("app colours taken back", count=1)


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
