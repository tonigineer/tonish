# Sound

The volume, and the apps that play.

- **Scroll** over it to change the volume.
- **Click** it for the output, the microphone, each app's volume, and the devices to choose from. Click a speaker or a microphone there to mute it.

When the volume changes, it shows for a moment at the monitor's right edge. Rest the pointer on that edge to bring it out. Over a fullscreen window on Hyprland, a thin line shows instead. All of that is under **Shell → Level Indicator**.

Is a device too loud even at a low volume? Set the loudest volume you want, then press **Set as 100%** in the panel.

It needs `pactl`, and PipeWire (with pipewire-pulse) or PulseAudio.

Its settings are under **Widgets → Media → Sound**, and in the file under [`sound`](../../reference/settings.md#sound).
