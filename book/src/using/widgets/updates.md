# Updates

For Arch Linux: how many packages have updates. A dot shows while there is news from Arch you haven't read.

Click it for the list, sorted by how much each update changes, and the news. In the panel:

- **Update** installs them, in a terminal on the panel where you can type your password.
- **Leave out**, at the end of a package's row under the pointer, skips it. **Take back** undoes that.

tonish checks every 30 minutes while the widget is on the bar.

It needs `checkupdates`, from pacman-contrib. The AUR's packages need paru or yay, and the news needs `curl`.

Its settings are under **Widgets → System → Updates**, and in the file under [`updates`](../../reference/settings.md#updates).
