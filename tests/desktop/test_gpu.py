"""In the headless sway, Mesa's software renderer stands in for a GPU,
which is enough to check the shader and the engine's EGL side, though not
how fast either is, nor what only a real driver does, which the test marked
hardware checks on this machine's GPU.
"""

import shutil
import subprocess
from pathlib import Path

import pytest
import timing
from harness import wait_for


def drawn(desktop):
    """Waits for two equal screenshots in a row as well, because the
    compositor shows a frame some time after tonish logs that it drew it.
    At the monitors' own scale of 2, which grim takes in under a tenth of a
    second: scaled down to 1, a screenshot takes up to half a second under
    load, and two in a row rarely fall between two redraws of the corner's
    figures, which redraw twice a second."""
    desktop.wait_for_panels()
    assert wait_for(lambda: desktop.draws() >= 2), "the panels were never drawn"
    shots = [desktop.pixels(scale=2)]

    def settled():
        shots.append(desktop.pixels(scale=2))
        return shots[-1] == shots[-2]

    assert wait_for(settled), "the screen keeps changing"
    return shots[-1].data


def test_disable_gpu_never_starts_the_gpu(desktops):
    d = desktops("--disable-gpu")
    drawn(d)
    # A second, because starting the GPU takes Mesa's software renderer a
    # quarter of that.
    d.assert_not_logged("EGL started", seconds=1.0)
    assert "on=gpu" not in d.logged(), d.logged()


def test_the_panels_appear_before_the_gpu_has_started(desktop):
    desktop.wait_for_gpu()
    log = desktop.logged()
    first = log.index("drew monitor=")
    assert "on=cpu" in log[first : log.index("\n", first)], log
    assert first < log.index("GPU started"), log


# The year rather than the time on the clock, which would differ between
# the two runs whenever a minute turns between them.
STILL = 'return { clock = { format = "{:%Y}" } }'


def test_the_gpu_draws_the_panels_as_the_cpu_does(desktops):
    cpu = desktops("--disable-gpu")
    cpu.configure(STILL)
    drawn(cpu)
    cpu.hide_hud()
    want = drawn(cpu)
    cpu.close()
    gpu = desktops()
    gpu.wait_for_gpu()
    gpu.configure(STILL)
    gpu.hide_hud()
    got = drawn(gpu)
    assert len(got) == len(want), "the screenshots differ in size"
    # Rounding in the blending, which the renderer's own test bounds by 2
    # per channel.
    worst = max((abs(a - b) for a, b in zip(want, got, strict=True)), default=0)
    assert worst <= 2, f"a channel differs by {worst} between the CPU and the GPU"


def test_new_panels_go_to_the_gpu_after_a_settings_change(desktop):
    desktop.wait_for_gpu()
    before = desktop.logged().count("on=gpu")
    desktop.settings.write_text(
        "return { bar = { orientation = Orientation.Vertical, thickness = 30 } }\n"
    )
    desktop.wait_for_workspaces([(30, 0, 1920 - 30, 1080)] * 2)
    assert wait_for(lambda: desktop.logged().count("on=gpu") >= before + 2), (
        desktop.logged()
    )


@pytest.fixture(scope="module")
def refuse_swaps(tmp_path_factory):
    """The library that has EGL refuse frames, built from its source beside
    this file, and a function that has a desktop's tonish load it."""
    cc = shutil.which("cc")
    if cc is None:
        pytest.skip("no C compiler")
    library = tmp_path_factory.mktemp("egl") / "refuse_swaps.so"
    source = Path(__file__).with_name("refuse_swaps.c")
    subprocess.run([cc, "-shared", "-fPIC", "-o", library, source, "-ldl"], check=True)

    def refusing(times):
        def setup(desktop):
            desktop.env["LD_PRELOAD"] = str(library)
            desktop.env["REFUSED_SWAPS"] = str(times)

        return setup

    return refusing


def test_a_frame_the_driver_refuses_without_a_reason_keeps_the_gpu(
    desktops, refuse_swaps
):
    # As NVIDIA's did 27 seconds after tonish started, on an RTX 4090 with
    # the 620 driver.
    d = desktops(setup=refuse_swaps(1))
    d.wait_for_log("refused a frame")
    before = d.logged().count("on=gpu")
    d.configure("return { bar = { thickness = 40 } }")
    assert wait_for(lambda: d.logged().count("on=gpu") >= before + 2), d.logged()
    assert "the GPU failed" not in d.logged(), d.logged()


def test_a_driver_that_refuses_every_frame_leaves_the_panels_to_the_cpu(
    desktops, refuse_swaps
):
    d = desktops(setup=refuse_swaps(1000))
    d.wait_for_log("the GPU failed")
    assert "panicked" not in d.logged(), d.logged()
    d.wait_for_panels()


def test_quitting_with_the_gpu_running_ends_cleanly(desktop):
    desktop.wait_for_gpu()
    desktop.msg("quit")
    desktop.wait_for_exit()


def test_with_the_gpu_tonish_ends_when_its_compositor_does(desktop):
    desktop.wait_for_gpu()
    desktop.end_sway()
    # Mesa's swap returns once the compositor has gone.
    assert "leaves it behind" not in desktop.logged(), desktop.logged()


@pytest.mark.hardware
def test_on_this_machine_s_gpu_tonish_ends_when_its_compositor_does_mid_frame():
    # Drawing all the time, so that sway goes while the GPU's thread is in
    # eglSwapBuffers, where NVIDIA's driver then waits for good, for a
    # release point only the compositor could signal. Within its first
    # frames on the GPU, the thread was there only one time in three, and
    # after 200, every time in six, on an RTX 4090 with the 620 driver.
    d = timing.gpu_desktop("--draw-always")
    if d is None:
        pytest.skip("sway has no GPU to composite on here")
    try:
        assert wait_for(lambda: len(d.drew_lines("0", on="gpu")) > 200)
        d.end_sway()
    finally:
        d.close()


def faults(desktop):
    """The minor page faults tonish has taken, each a page of memory it
    wrote to for the first time: `minflt`, the tenth field of
    /proc/<pid>/stat, counted after the name, which may hold spaces."""
    stat = Path(f"/proc/{desktop.tonish.pid}/stat").read_text()
    return int(stat.rsplit(")", 1)[1].split()[7])


def test_on_the_cpu_the_settings_window_touches_no_new_memory(desktops):
    # Without the pool warmed, the settings' first opening, then over the
    # whole monitor, wrote to some 25,000 fresh pages, three frames of the
    # monitor, and its first frames waited for them. Their window's two
    # first frames, at its own size and at the one sway tiles it to, are
    # some 10,000 pages.
    d = desktops("--disable-gpu")
    d.wait_for_panels()
    d.wait_for_log("pool warmed")
    before = faults(d)
    d.open_settings()
    assert faults(d) - before < 2000, (before, faults(d))


def test_with_the_gpu_the_pool_is_not_warmed(desktop):
    # EGL draws into buffers of its own.
    desktop.wait_for_gpu()
    desktop.open_settings()
    assert desktop.drew_lines("window", on="gpu"), desktop.logged()
    assert "pool warmed" not in desktop.logged(), desktop.logged()
