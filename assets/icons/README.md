# The icon sets

The drawings here are the icons of the eighteen sets `icons.set` can pick in place of tonish's own, which tonish draws on the bar, on its panels and in their chrome, and a few tonish drew in a set's manner for what the set lacks. Each folder holds one package's drawings, one SVG for each that tonish uses, and its licence, but `tonish`, which holds tonish's own. tonish builds them into its binary, and fetches nothing at run time.

They come from [Iconify](https://iconify.design)'s `@iconify-json` packages, at the versions below. Each drawing is the package's own, written out as a whole SVG with the set's `viewBox`, and nothing in it was changed but its `style` attributes, which were dropped. `fetch.py` writes them: `just fetch-icons FOLDER NAME...` copies the drawings NAME of the set in FOLDER from its package, at the version the table gives. It refuses a drawing with anything but shapes, paints and masks in it, or with a link to anything outside it, rather than change it.

tonish scales each set round its middle so that its drawings stand as high as tonish's own: its median ink spans 18.5 of 24 units, as tonish's icons do, by the scale `IconSet::fit` gives it in `crates/tonish/src/icons/sets.rs`. Pixelarticons is scaled by whole numbers instead, and drawn unsmoothed, on whole pixels, in a box of 24 pixels or more; in a smaller box it is scaled and smoothed as the others are.

| Set | Folder | Author | Source | Package | Licence |
|---|---|---|---|---|---|
| Pixelarticons | `pixelarticons` | Gerrit Halfmann | <https://github.com/halfmage/pixelarticons>, 2.4.2 | `@iconify-json/pixelarticons` 1.2.10 | MIT |
| Pepicons Pencil | `pepicons-pencil` | CyCraft | <https://github.com/CyCraft/pepicons>, 3.1.1 | `@iconify-json/pepicons-pencil` 1.2.4 | CC BY 4.0 |
| Game Icons | `game-icons` | Lorc, Delapouite, Sbed, Skoll, Lord Berandas and PriorBlue, of GameIcons | <https://game-icons.net>, <https://github.com/game-icons/icons> | `@iconify-json/game-icons` 1.2.4 | CC BY 3.0 |
| Fluent Emoji Flat | `fluent-emoji-flat` | Microsoft Corporation | <https://github.com/microsoft/fluentui-emoji> | `@iconify-json/fluent-emoji-flat` 1.2.6 | MIT |
| IconPark TwoTone | `icon-park-twotone` | ByteDance | <https://github.com/bytedance/IconPark>, 1.4.2 | `@iconify-json/icon-park-twotone` 1.2.4 | Apache 2.0 |
| Solar Broken, Solar Bold Duotone | `solar` | 480 Design | <https://www.figma.com/community/file/1166831539721848736> | `@iconify-json/solar` 1.2.16 | CC BY 4.0 |
| Streamline Kameleon | `streamline-kameleon-color` | Streamline | <https://streamlinehq.com>, <https://github.com/webalys-hq/streamline-vectors> | `@iconify-json/streamline-kameleon-color` 1.2.3 | CC BY 4.0 |
| Streamline Plump | `streamline-plump` | Streamline | <https://streamlinehq.com>, <https://github.com/webalys-hq/streamline-vectors> | `@iconify-json/streamline-plump` 1.2.0 | CC BY 4.0 |
| Lucide | `lucide` | Lucide Contributors | <https://github.com/lucide-icons/lucide> | `@iconify-json/lucide` 1.2.169 | ISC |
| Tabler | `tabler` | Paweł Kuna | <https://github.com/tabler/tabler-icons>, 3.61.0 | `@iconify-json/tabler` 1.2.54 | MIT |
| Phosphor, Phosphor Fill, Phosphor Thin | `phosphor` | Phosphor Icons | <https://github.com/phosphor-icons/core>, 2.1.1 | `@iconify-json/ph` 1.2.2 | MIT |
| Material Symbols | `material-symbols` | Google | <https://github.com/google/material-design-icons> | `@iconify-json/material-symbols` 1.2.103 | Apache 2.0 |
| Picon | `picon` | Picon Contributors | <https://github.com/yne/picon> | `@iconify-json/picon` 1.2.0 | OFL 1.1 |
| Glyphs Poly | `glyphs-poly` | Goran Spasojevic | <https://github.com/gorango/glyphs> | `@iconify-json/glyphs-poly` 1.2.0 | MIT |
| Streamline Freehand | `streamline-freehand` | Streamline | <https://streamlinehq.com>, <https://github.com/webalys-hq/streamline-vectors> | `@iconify-json/streamline-freehand` 1.2.1 | CC BY 4.0 |

`tonish` holds drawings made for tonish in a set's manner, for an icon the set lacks, named after the set's own as `memory-broken` is after Solar Broken's. They are tonish's own, as the rest of tonish is, and `fetch.py` doesn't write them.

Game Icons are by many authors. Icons made by Lorc: `processor`, `ram`, `magnifying-glass`, `cog`, `cycle`, `interdiction`, `padlock`, `bridge`, `return-arrow`, `cross-mark`, `ringing-bell`, `moon`, `snowing`, `sun` and `falling-leaf`. Icons made by Delapouite: `computer-fan`, `cardboard-box`, `speaker`, `sound-on`, `sound-off`, `microphone`, `jack-plug`, `network-bars`, `alarm-clock`, `calendar`, `medical-thermometer`, `cloud-upload`, `cloud-download`, `headphones`, `gamepad`, `keyboard`, `chat-bubble`, `musical-notes`, `stack`, `save-arrow`, `newspaper`, `plain-square`, `cargo-crate`, `pin`, `check-mark`, `anticlockwise-rotation`, `exit-door`, `database`, `heart-beats`, `coffee-cup`, `large-paint-brush`, `info` and `speedometer`. Icons made by Sbed: `shield`, `unplugged`, `electric` and `health-normal`. Icons made by Skoll: `pc` and `smartphone`. Icons made by Lord Berandas: `power-button`. Icons made by PriorBlue: `battery-50`.

A drawing of Game Icons added later is credited here too, by the author whose folder of the set's repository holds it. A test of tonish's checks that every drawing in `game-icons` is.

Neither Solar nor Streamline publishes a licence file. Their `LICENSE` is the legal code of CC BY 4.0, from <https://creativecommons.org/licenses/by/4.0/legalcode.txt>, under a line that names the work and its author. IconPark has no `NOTICE`.

Where a set has no drawing for one of tonish's icons, tonish makes one, and the drawings here stay as they are:

- an icon that is off, such as Bluetooth off, is the set's own icon at 0.4, with a line from corner to corner over it;
- a weaker Wi-Fi or a quieter speaker is the set's strongest at a lower alpha;
- where the set has nothing near, tonish draws its own icon in the set's manner, which `IconSet::stand_in` gives: in round lines as wide as the set's, with square ends and corners for pixel art, over a faint fill for IconPark TwoTone, or as solid shapes for a set of filled shapes or one in its own colours. Two are drawn by hand instead: Solar draws no memory module, so `tonish/memory-broken` draws one as Solar would, a 1.5-unit line with round ends, Solar's corners and one break in its outline. Solar draws no graphics card either, and its chip with a bolt, which stood in for the GPU, read as its CPU at the bar's size, so `tonish/gpu-broken` draws tonish's own card with a fan in the same manner.
