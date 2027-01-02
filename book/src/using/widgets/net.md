# Traffic

How much your network cards send and receive, and how quickly a server answers a ping.

Click it for a graph, the ping's time and losses, and the totals since the computer started. Click the names at the top of the panel to choose which network cards count. Hold Shift and scroll over the graph to zoom.

While the widget is on the bar, tonish pings `1.1.1.1` every 5 seconds. You can name another server, or turn Ping off.

It needs `ping`, from iputils, for the ping, and `ip`, from iproute2, for the addresses in the list of cards.

Its settings are under **Widgets → Network → Traffic**, and in the file under [`net`](../../reference/settings.md#net).
