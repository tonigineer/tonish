# Video

Plays a video in a small card on the bar. Start one from the [launcher](launcher.md) with `:youtube LINK`, or from a terminal:

```sh
tonish msg video play LINK
```

The link can be any page yt-dlp knows, or a file with its full path. Closing the card pauses the video, and it goes on where you left it.

| Key | What it does |
|---|---|
| Space | pause or play |
| Left, Right | 5 seconds back or on |
| Up, Down | volume |
| m | mute |
| `<`, `>` | slower or faster |
| f | fill the monitor; Escape goes back |

For your YouTube recommendations, name the browser you are logged in with under YouTube Login. Right-click one to hide it.

It needs libmpv 0.38 or later, and yt-dlp for pages. Without the GPU, only the sound plays.

Its settings are under **Widgets → Media → Video**, and in the file under [`video`](../../reference/settings.md#video).
