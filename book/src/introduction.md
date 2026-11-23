# tonish

tonish is a desktop shell for Wayland. It puts panels on every monitor and draws them itself, with a renderer of its own.

It is early. Today there is a bar on every monitor, which holds the widgets you place on it: your operating system's logo with a panel about the system, a launcher for apps, commands and tonish's own command line, Hyprland's workspaces, a clock, a graph of the network's traffic, the CPU's, the memory's and the GPU's use, the sound, the network connection, the VPN, Bluetooth, the system's updates, the notifications, under a bell, the apps' tray icons, and a button that switches to another shell. All but the switch open panels from the bar, and a right-click on it opens the settings over the whole monitor, which also show how tonish runs. Its colours come from a colour scheme, tonish's own or one of Noctalia's, light or dark as your desktop prefers. The groundwork beneath that is in place:
- settings that apply as soon as you save them;
- a clean shutdown;
- messages from scripts;
- logging;
- a renderer that draws with OpenGL ES on the GPU, or on the CPU, which still draws a whole 4K screen in a few milliseconds.

tonish needs a compositor that supports the wlr-layer-shell protocol, such as sway, Hyprland, niri, river or KDE's KWin. GNOME's Mutter does not support it.

This book has two parts:

- **[Using tonish](using/installing.md)**: installing it, running it, its settings and its log.
- **[Working on tonish](developing/getting-started.md)**: building and testing it, how its parts fit together, how it draws, and how a change becomes a release.
