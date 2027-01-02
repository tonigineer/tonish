# NZXT

The liquid's temperature in an NZXT Kraken with a screen. tonish also runs the cooler, in one of three modes: Quiet, Normal and Full. Each has its own speeds, picture on the screen and lighting.

The mode follows the [power mode](powermode.md), and the [game mode](gamemode.md) runs Full. Click the widget to choose another until the power mode changes.

tonish runs the modes even without the widget on the bar. If you use CoolerControl or liquidctl, turn off **Run the Presets**.

It needs access to the devices. liquidctl's package brings the rule for it on many distributions. If the settings say `Needs access to the devices`, see [When something is wrong](../troubleshooting.md#the-nzxt-cooler-needs-access).

Its settings are under **Widgets → System → NZXT**, and in the file under [`nzxt`](../../reference/settings.md#nzxt).
