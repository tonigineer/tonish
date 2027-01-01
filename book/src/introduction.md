# tonish

tonish is a desktop shell for Wayland. It puts panels on every monitor and draws them itself, with a renderer of its own.

![tonish in use](images/impression.gif)

It is early. Today there is a bar on every monitor, which holds the widgets you place on it: your operating system's logo with a panel about the system, a launcher for apps, open windows, sums, commands and tonish's own command line, Hyprland's workspaces and layout, a clock, a graph of the network's traffic, the CPU's, the memory's and the GPU's use, the disks, the sound, a video player with your YouTube recommendations, what other programs play, such as a browser or Spotify, the monitors' brightness, the network connection with its VPN and Tailscale, Bluetooth, the system's updates, the notifications, under a bell, the apps' tray icons, the power menu, the battery, power-profiles-daemon's power mode, an NZXT cooler, and the game mode. Most of them open a panel from the bar, and a right-click on the bar opens the settings in a window of their own, which also show how tonish runs. Its colours come from a colour scheme, tonish's own, one of nine more it brings, a palette of yours or the one skwd-wall makes from your wallpaper, light or dark as your desktop prefers, and tonish can colour your other apps in it too, from GTK and kitty to Zed and Zen. The groundwork beneath that is in place:
- settings that apply as soon as you save them;
- a clean shutdown;
- messages from scripts;
- logging;
- a renderer that draws with OpenGL ES on the GPU, or on the CPU, which still draws a whole 4K screen in a few milliseconds.

{{#include ../../README.md:compositors}}

This book has two parts:

- **[Using tonish](using/installing.md)**: installing it, running it, its settings, the colours it gives your other apps, and its log.
- **[Working on tonish](developing/getting-started.md)**: building and testing it, how its parts fit together, how it draws, and how a change becomes a release.
