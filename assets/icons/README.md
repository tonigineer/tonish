# The icon sets

The drawings here are the icons of the eight sets `icons.set` can pick in place of tonish's own, which tonish draws on the bar, on its panels and in their chrome. Each folder holds one set's drawings, one SVG for each that tonish uses, and the set's licence. tonish builds them into its binary, and fetches nothing at run time.

They come from [Iconify](https://iconify.design)'s `@iconify-json` packages, at the versions below. Each drawing is the package's own, written out as a whole SVG with the set's `viewBox`, and nothing in it was changed but its `style` attributes, which were dropped. `fetch.py` writes them: `just fetch-icons FOLDER NAME...` copies the drawings NAME of the set in FOLDER from its package, at the version the table gives. It refuses a drawing with anything but shapes, paints and masks in it, or with a link to anything outside it, rather than change it.

tonish scales each set round its middle so that its drawings stand as high as tonish's own: its median ink spans 18.5 of 24 units, as tonish's icons do, by the scale `IconSet::fit` gives it in `crates/tonish/src/icons/sets.rs`. Pixelarticons is scaled by whole numbers instead, and drawn unsmoothed, on whole pixels, in a box of 24 pixels or more; in a smaller box it is scaled and smoothed as the others are.

| Set | Folder | Author | Source | Package | Licence |
|---|---|---|---|---|---|
| Pixelarticons | `pixelarticons` | Gerrit Halfmann | <https://github.com/halfmage/pixelarticons>, 2.4.2 | `@iconify-json/pixelarticons` 1.2.10 | MIT |
| Pepicons Pencil | `pepicons-pencil` | CyCraft | <https://github.com/CyCraft/pepicons>, 3.1.1 | `@iconify-json/pepicons-pencil` 1.2.4 | CC BY 4.0 |
| Game Icons | `game-icons` | Lorc, Delapouite, Sbed and Skoll, of GameIcons | <https://game-icons.net>, <https://github.com/game-icons/icons> | `@iconify-json/game-icons` 1.2.4 | CC BY 3.0 |
| Fluent Emoji Flat | `fluent-emoji-flat` | Microsoft Corporation | <https://github.com/microsoft/fluentui-emoji> | `@iconify-json/fluent-emoji-flat` 1.2.6 | MIT |
| IconPark TwoTone | `icon-park-twotone` | ByteDance | <https://github.com/bytedance/IconPark>, 1.4.2 | `@iconify-json/icon-park-twotone` 1.2.4 | Apache 2.0 |
| Solar Broken | `solar` | 480 Design | <https://www.figma.com/community/file/1166831539721848736> | `@iconify-json/solar` 1.2.16 | CC BY 4.0 |
| Streamline Kameleon | `streamline-kameleon-color` | Streamline | <https://streamlinehq.com>, <https://github.com/webalys-hq/streamline-vectors> | `@iconify-json/streamline-kameleon-color` 1.2.3 | CC BY 4.0 |
| Streamline Plump | `streamline-plump` | Streamline | <https://streamlinehq.com>, <https://github.com/webalys-hq/streamline-vectors> | `@iconify-json/streamline-plump` 1.2.0 | CC BY 4.0 |

Game Icons are by many authors. Icons made by Lorc: `processor`, `ram`, `trade`, `magnifying-glass`, `cog`, `cycle`, `interdiction`, `padlock`, `bridge`, `return-arrow`, `cross-mark`, `ringing-bell` and `moon`. Icons made by Delapouite: `computer-fan`, `cardboard-box`, `speaker`, `sound-on`, `sound-off`, `microphone`, `jack-plug`, `network-bars`, `alarm-clock`, `calendar`, `medical-thermometer`, `cloud-upload`, `cloud-download`, `headphones`, `gamepad`, `keyboard`, `chat-bubble`, `musical-notes`, `stack`, `save-arrow`, `newspaper`, `plain-square`, `cargo-crate`, `pin`, `check-mark` and `anticlockwise-rotation`. Icons made by Sbed: `shield`, `unplugged`, `electric` and `health-normal`. Icons made by Skoll: `pc` and `smartphone`.

A drawing of Game Icons added later is credited here too, by the author whose folder of the set's repository holds it. A test of tonish's checks that every drawing in `game-icons` is.

Neither Solar nor Streamline publishes a licence file. Their `LICENSE` is the legal code of CC BY 4.0, from <https://creativecommons.org/licenses/by/4.0/legalcode.txt>, under a line that names the work and its author. IconPark has no `NOTICE`.

Where a set has no drawing for one of tonish's icons, tonish makes one, and the drawings here stay as they are:

- an icon that is off, such as Bluetooth off, is the set's own icon at 0.4, with a line from corner to corner over it;
- a weaker Wi-Fi or a quieter speaker is the set's strongest at a lower alpha;
- where the set has nothing near, tonish's own icon stands in.
