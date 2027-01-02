# Brightness

Each monitor's brightness, external ones too.

- **Scroll** over it to change the monitor it is on.
- **Click** it for a slider for each monitor.

To use your brightness keys, see [Keys and scripts](../keys.md).

An external monitor needs the `i2c-dev` module and access to its bus. The `ddcutil` package sets up both. If a monitor has no slider, its row says why:

| The row says | What to do |
|---|---|
| No DDC/CI | Turn DDC/CI on in the monitor's own menu, if it has it. |
| No access to I²C | Install `ddcutil` and restart the computer. |
| i2c-dev isn't loaded | The same. |

A laptop's own screen needs none of this.

Its settings are under **Widgets → Media → Brightness**, and in the file under [`brightness`](../../reference/settings.md#brightness).
