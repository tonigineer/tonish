"""What the system's fonts cost tonish."""

import re
import time
from pathlib import Path

import pytest
from harness import wait_for

LOADED = re.compile(r"font loaded file=(.*?) index=")


def largest_family(desktop):
    """The family of the largest file among the fonts with outlines, which
    tonish draws: an emoji font of bitmaps can be larger. None where
    fontconfig lists none."""
    listed = desktop.fontconfig(
        "fc-list", ":outline=true", "--format=%{file}\t%{family[0]}\n"
    )
    fonts = [line.split("\t") for line in listed.splitlines() if "\t" in line]
    if not fonts:
        return None
    return max(fonts, key=lambda font: Path(font[0]).stat().st_size)[1]


def test_a_large_font_costs_about_its_file(desktops, monkeypatch):
    # The files tonish loads, which the fonts' debug lines name.
    monkeypatch.setenv("TONISH_LOG", "engine=debug,tonish::fonts=debug,info")
    # On the CPU, since Mesa's software renderer holds memory of its own
    # for the frames it draws, which would hide the faces'.
    desktop = desktops("--disable-gpu")
    family = largest_family(desktop)
    if family is None:
        pytest.skip("fontconfig lists no font with outlines")
    desktop.wait_for_log("font loaded")
    time.sleep(0.5)
    before, start = desktop.memory(), len(desktop.logged())
    loaded = desktop.logged().count("font loaded")
    desktop.configure(f'return {{ font = {{ family = "{family}" }} }}')
    # Its regular face, and the lighter one the settings describe their
    # rows in, which may be the same, on a thread; then the bar drawn in
    # them.
    assert wait_for(lambda: desktop.logged().count("font loaded") > loaded), (
        desktop.logged()
    )
    time.sleep(1.0)
    files = LOADED.findall(desktop.logged()[start:])
    size = sum(Path(file).stat().st_size for file in files)
    rise = desktop.memory() - before
    # Room for the glyphs the bar draws, and what its draws allocate.
    assert rise < (size >> 10) + 16 * 1024, (family, files, rise)
