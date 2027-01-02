#!/bin/sh
# Readies CI's Arch container for the desktop tests: the Desktop job runs it,
# and so does the Coverage job's container, so that the packages and their
# reasons have one home.
set -eu

# Mesa by name, because its software renderer stands in for the GPU in the
# GPU tests, and sway only asks for some OpenGL driver. A font, because sway
# brings fontconfig but none, and the figures in the corner show text only
# with one, which a test checks. foot, because sway brings no app, and a test
# needs a window to make fullscreen. wl-clipboard, which tonish pastes with,
# and a test copies with. PyGObject, because the stand-ins for
# xdg-desktop-portal, power-profiles-daemon and an app in the tray need it,
# and without it test_chooser.py, test_powermode.py and test_tray.py's test
# of an app skip. The stand-ins run in the system's Python, where pacman
# installs it, rather than in uv's environment, which can't see it. just,
# because the Coverage job's container runs the tests through its recipe,
# which knows where the instrumented tonish writes its profiles. gcc, because
# test_gpu.py builds the library that has EGL refuse frames, and skips those
# tests without a compiler.
pacman -Syu --noconfirm --needed sway grim mesa ttf-dejavu foot wl-clipboard python python-gobject uv just gcc > /dev/null

# sway carries cap_sys_nice; a container may not run a binary with a
# capability.
setcap -r /usr/bin/sway || true
