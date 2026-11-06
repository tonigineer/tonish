"""tonish restarts into a new build of itself installed over the program
it runs from, in the same process, without a restart by hand."""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from harness import TONISH, Desktop, wait_for


def test_a_build_installed_over_tonish_restarts_it_into_the_new_one():
    folder = Path(tempfile.mkdtemp(prefix="tonish-program-"))
    program = folder / "tonish"
    shutil.copy(TONISH, program)
    desktop = Desktop(program=program)
    try:
        desktop.wait_for_panels()
        pid = desktop.tonish.pid
        drawn = desktop.logged().count("drew monitor=")
        # As just install does: a new file over the one running, which the
        # kernel then names deleted for the process that runs it.
        subprocess.run(["install", "-Dm755", str(TONISH), str(program)], check=True)
        desktop.wait_for_log("restarting into the new build")
        assert wait_for(lambda: desktop.logged().count("starting version") == 2), (
            desktop.logged()
        )
        assert wait_for(lambda: desktop.logged().count("drew monitor=") > drawn), (
            desktop.logged()
        )
        # The same process, running the new program.
        assert desktop.tonish.poll() is None
        assert os.readlink(f"/proc/{pid}/exe") == str(program)
    finally:
        desktop.close()
        shutil.rmtree(folder, ignore_errors=True)
