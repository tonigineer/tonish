"""tonish restarts into a new build of itself installed over the program
it runs from, in the same process, without a restart by hand."""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from harness import TONISH, Desktop, stand_in, wait_for

# `nmcli monitor` as NetworkManager's would follow it, without one: a line,
# then nothing until it is stopped.
NMCLI = """\
if [ "$1" = monitor ]; then echo changed; exec sleep 600; fi
exit 1
"""
NETWORK = 'return { widgets = { left = {}, center = {}, right = { "network" } } }'


def children(pid):
    """The state of each process whose parent is `pid`, by its pid."""
    found = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            text = stat.read_text()
        except OSError:
            continue
        # After the name, which may hold spaces, in parentheses.
        state, parent = text[text.rindex(")") + 2 :].split()[:2]
        if int(parent) == pid:
            found[int(stat.parent.name)] = state
    return found


def inhibitors(pid):
    """The files of logind's inhibitors that `pid` holds open, which hold
    until they are closed; none without logind."""
    found = []
    for fd in Path(f"/proc/{pid}/fd").iterdir():
        try:
            target = os.readlink(fd)
        except OSError:
            continue
        if target.startswith("/run/systemd/inhibit/"):
            found.append(target)
    return found


def installed_over(desktop, program):
    """As just install does: a new file over the one running, which the
    kernel then names deleted for the process that runs it; once the new
    build has started and drawn."""
    drawn = desktop.logged().count("drew monitor=")
    subprocess.run(["install", "-Dm755", str(TONISH), str(program)], check=True)
    desktop.wait_for_log("restarting into the new build")
    assert wait_for(lambda: desktop.logged().count("starting version") == 2), (
        desktop.logged()
    )
    assert wait_for(lambda: desktop.logged().count("drew monitor=") > drawn), (
        desktop.logged()
    )


def test_a_build_installed_over_tonish_restarts_it_into_the_new_one():
    folder = Path(tempfile.mkdtemp(prefix="tonish-program-"))
    program = folder / "tonish"
    shutil.copy(TONISH, program)
    desktop = Desktop(program=program)
    try:
        desktop.wait_for_panels()
        pid = desktop.tonish.pid
        installed_over(desktop, program)
        # The same process, running the new program.
        assert desktop.tonish.poll() is None
        assert os.readlink(f"/proc/{pid}/exe") == str(program)
    finally:
        desktop.close()
        shutil.rmtree(folder, ignore_errors=True)


def test_a_restart_leaves_no_child_of_the_old_build():
    folder = Path(tempfile.mkdtemp(prefix="tonish-program-"))
    program = folder / "tonish"
    shutil.copy(TONISH, program)
    desktop = Desktop(program=program, setup=lambda d: stand_in(d, "nmcli", NMCLI))
    try:
        desktop.configure(NETWORK)
        pid = desktop.tonish.pid
        assert wait_for(lambda: children(pid)), desktop.logged()
        before = children(pid)
        installed_over(desktop, program)
        # The new build follows the network with a child of its own.
        assert wait_for(lambda: set(children(pid)) - set(before)), desktop.logged()
        assert not set(before) & set(children(pid)), (before, children(pid))
        assert wait_for(lambda: "Z" not in children(pid).values()), children(pid)
    finally:
        desktop.close()
        shutil.rmtree(folder, ignore_errors=True)


def test_staying_awake_lasts_across_a_restart():
    folder = Path(tempfile.mkdtemp(prefix="tonish-program-"))
    program = folder / "tonish"
    shutil.copy(TONISH, program)
    desktop = Desktop(program=program)
    try:
        desktop.wait_for_panels()
        desktop.msg("awake", "on")
        installed_over(desktop, program)
        desktop.wait_for_log("staying awake kept=true")
        assert desktop.msg("awake") == "on"
        # The old build's inhibitor went with it, rather than staying
        # open in the new one.
        desktop.msg("awake", "off")
        pid = desktop.tonish.pid
        assert wait_for(lambda: not inhibitors(pid)), inhibitors(pid)
    finally:
        desktop.close()
        shutil.rmtree(folder, ignore_errors=True)
