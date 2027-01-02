# Player

Shows the song that plays in any program, such as Spotify or your browser, and controls it. While nothing plays or is paused, it takes no room.

It isn't on the bar at first: add Player in the settings, under **Shell → Bar → Widgets**.

- **Click** it to open its panel, with the buttons, the timeline and the other programs that play.
- **Middle-click** it to pause or play.
- **Scroll** over it for the next song or the one before.

To use your media keys, bind them to `tonish msg player play-pause`, `next` and `previous`. See [Keys and scripts](../keys.md).

Covers from the web need `curl`. mpv needs its MPRIS script to show here.

Its settings are under **Widgets → Media → Player**, and in the file under [`player`](../../reference/settings.md#player).
