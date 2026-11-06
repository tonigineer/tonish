"""The system and the GPU widgets: their figures from this machine, and
their panels from the bar."""

import re

from harness import wait_for

STATS = 'return { widgets = { right = { "system", "gpu", "clock" } } }'


def test_the_system_tells_its_cpu_and_memory_once_it_has_read_them_twice(desktop):
    desktop.configure(STATS)
    figures = re.compile(r"cpu \d+% mem \d+%")
    assert wait_for(lambda: figures.fullmatch(desktop.msg("system")), 5), desktop.msg(
        "system"
    )


def test_the_gpu_tells_its_figures_or_that_it_has_none(desktop):
    desktop.configure(STATS)
    # NVIDIA's or amdgpu's figures where this machine has either, and
    # otherwise, as on CI's runners, none.
    told = re.compile(r"gpu \d+% vram \d+%|no figures")
    assert wait_for(lambda: told.fullmatch(desktop.msg("gpu")), 5), desktop.msg("gpu")


def test_a_message_opens_the_system_s_panel_and_closes_it(desktop):
    desktop.configure(STATS)
    assert desktop.msg("system", "toggle") == "opened"
    desktop.wait_for_log("popup opened")
    assert desktop.msg("system", "toggle") == "closed"
    desktop.wait_for_log("popup closed")


def test_neither_widget_reads_anything_without_a_bar_that_holds_it(desktop):
    desktop.wait_for_panels()
    sent = desktop.run_tonish("msg", "system")
    assert sent.returncode == 1
    assert "there is no system on the bar" in sent.stderr
