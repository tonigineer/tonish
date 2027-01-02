# When something is wrong

Start with [the log](#the-log): it names most of these.

## There is no bar

Run `tonish` in a terminal and read what it prints.

- **Another tonish is running:** end it with `tonish msg quit`.
- **The compositor has no layer shell**, as GNOME: tonish can't run there.
- **The settings file has a mistake:** the message names the line or the setting. Mend it, or move the file away.
- **It runs from the terminal but not with your session:** give the [full path](installing.md#starting-it-with-your-session).

## There is no text

Install fontconfig and a font, such as Noto Sans. If the text is there but in the wrong font, check that `fc-list` knows the name you set.

## Apps have no icons

They come from your desktop's icon theme. Install one, such as Papirus or Adwaita, and choose it in your desktop's settings. Restart tonish after you change it.

## A change in the settings file does nothing

tonish keeps the last settings that worked while the file has a mistake, and logs the line or the setting. If the log is silent, you may have changed the same setting in the settings window, which wins: press the arrow beside it there.

## A widget is empty

It may lack a program or a service. The widget's [page](widgets.md) says what it needs, and its panel often says what it misses.

## The picture flickers or is wrong

Draw on the CPU to see whether the GPU is the cause: in the settings, turn on **tonish → Settings & Drawing → Drawing → CPU Only**. To keep it so, start tonish with `--disable-gpu`.

## The NZXT cooler needs access

`Needs access to the devices` means that your user may not write to the cooler. Put this into `/etc/udev/rules.d/71-nzxt.rules`:

```text
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1e71", ATTRS{idProduct}=="3008", TAG+="uaccess"
```

`3008` is the Kraken Z. Use the number that `lsusb` shows after `1e71:` for yours, with a line for each device. Then run:

```sh
sudo udevadm control --reload && sudo udevadm trigger
```

## The log

tonish writes its log to the terminal it runs in. Started with your session, it writes to the log of your compositor or of systemd, such as `journalctl --user`.

To see more, end tonish and start it from a terminal:

```sh
tonish msg quit
TONISH_LOG=debug tonish
```

The levels are `error`, `warn`, `info`, `debug` and `trace`. For less noise, set one for a single part, such as `TONISH_LOG=engine=debug,info` for the Wayland side.

## Report it

Open an [issue](https://github.com/tonigineer/tonish/issues) with what you did, what you saw, and the log. Look through the log first: it can name your networks, devices and folders.
