# Network

Your connection, wired or Wi-Fi. A shield shows while a VPN carries your traffic, and a mark of nine dots while Tailscale is on.

Click it for a panel with three pages:

- **The connection:** turn devices and Wi-Fi on or off, and click a network to join it.
- **The VPN:** the VPNs in NetworkManager, and Proton's countries. Click one to connect.
- **Tailscale:** turn it on or off, see your machines, and choose an exit node.

It needs NetworkManager. Proton's countries come from Proton's own app, so install that and log in once. If Tailscale refuses a change, run this once:

```sh
sudo tailscale set --operator=$USER
```

Its settings are under **Widgets → Network → Connection**, and in the file under [`network`](../../reference/settings.md#network).
