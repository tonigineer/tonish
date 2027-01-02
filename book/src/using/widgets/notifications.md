# Notifications

A bell with how many notifications you haven't seen. The notifications themselves come out of the bar.

- **Click a notification** to open what it is about, if its app allows that, or its × to dismiss it. The pointer on it keeps it there.
- **Click the bell** for the last ones, and for Do not disturb: for an hour, until morning, or until you stop it.

While Do not disturb is on, and over a fullscreen window on Hyprland, only critical ones come out. The others wait under the bell.

tonish shows them even without the bell on the bar. If another program, such as mako or swaync, shows your notifications already, tonish waits until it stops.

Quiet hours, a sound, and where they come out are in the settings too. A sound needs `pw-play` or `paplay`.

Its settings are under **Shell → Notifications**, and in the file under [`notifications`](../../reference/settings.md#notifications).
