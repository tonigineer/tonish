"""The harness's own promises to the tests and the recipes that run them."""

from pathlib import Path


def environment(pid):
    """A process's environment as it started, from /proc."""
    raw = Path(f"/proc/{pid}/environ").read_bytes()
    return dict(entry.split("=", 1) for entry in raw.decode().split("\0") if entry)


def test_a_profile_file_named_by_the_caller_reaches_tonish(
    desktops, monkeypatch, tmp_path
):
    profile = str(tmp_path / "tonish-%p.profraw")
    monkeypatch.setenv("LLVM_PROFILE_FILE", profile)
    monkeypatch.setenv("TONISH_TEST_LEFT_OUT", "1")
    desktop = desktops()
    # Once tonish is up, so that a tonish that ended at once fails here
    # rather than as an empty environment.
    desktop.wait_for_panels()
    found = environment(desktop.tonish.pid)
    assert found.get("LLVM_PROFILE_FILE") == profile
    assert "TONISH_TEST_LEFT_OUT" not in found
