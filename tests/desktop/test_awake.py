"""Staying awake, by message: the shell's state, kept in its runtime
folder, and the idle inhibitors sway honours."""

from harness import IdleNotification


def test_awake_turns_on_and_off_by_message(desktop):
    desktop.wait_for_panels()
    kept = desktop.dir / "run" / "tonish" / "awake"
    assert desktop.msg("awake") == "off"
    assert desktop.msg("awake", "on") == ""
    assert desktop.msg("awake") == "on"
    desktop.wait_for_log("staying awake")
    assert kept.exists(), "for a restart"
    assert desktop.msg("awake", "toggle") == "off"
    desktop.wait_for_log("no longer staying awake")
    assert not kept.exists()


def test_while_awake_sway_never_goes_idle(desktop):
    desktop.wait_for_panels()
    idle = IdleNotification(desktop.env, timeout=300)
    try:
        assert idle.told(2) == ["idled"]
        desktop.msg("awake", "on")
        assert idle.told(1) == ["resumed"], desktop.logged()
        assert idle.told(1) == [], "held awake"
        desktop.msg("awake", "off")
        assert idle.told(2) == ["idled"], desktop.logged()
    finally:
        idle.close()
