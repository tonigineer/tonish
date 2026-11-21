import signal


def ended_cleanly(desktop):
    desktop.wait_for_exit()
    assert not desktop.socket.exists(), "the socket file was left behind"
    # The panels' room, given back.
    desktop.wait_for_workspaces([(0, 0, 1920, 1080)] * 2)


def test_msg_quit_ends_tonish(desktop):
    desktop.wait_for_panels()
    desktop.msg("quit")
    # msg returns only once tonish has shut down, so the socket is gone now.
    assert not desktop.socket.exists(), "msg quit returned before tonish ended"
    ended_cleanly(desktop)
    again = desktop.run_tonish("msg", "quit")
    assert again.returncode == 1
    assert "no tonish answers" in again.stderr


def test_ctrl_c_ends_tonish_cleanly(desktop):
    desktop.wait_for_panels()
    desktop.tonish.send_signal(signal.SIGINT)
    ended_cleanly(desktop)


def test_tonish_ends_when_its_compositor_does(desktops):
    # Without the GPU's thread, which test_gpu.py's twin of this has.
    d = desktops("--disable-gpu")
    d.wait_for_panels()
    d.end_sway()
