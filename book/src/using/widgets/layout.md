# Layout

A picture of how Hyprland tiles the workspace you see, such as master or scrolling. When the layout changes, its name comes out of the bar for a moment. On other compositors it shows nothing.

On a scrolling workspace with columns out of view, a small tab under the picture shows where you are in the row.

A click does nothing. Hyprland doesn't tell tonish about a new layout at once. If a key of yours changes the layout, have it run this too:

```sh
tonish msg layout
```

Its settings are under **Widgets → Desktop → Layout**, and in the file under [`layout`](../../reference/settings.md#layout).
