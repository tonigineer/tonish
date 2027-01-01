# The icon sets

The drawings here are the icons of the seven sets `icons.set` can pick in place of tonish's own, which tonish draws on the bar, on its panels and in their chrome, and the drawings tonish made in each set's manner for the icons its authors never drew. Each folder holds one package's drawings, one SVG for each that tonish uses, and its licence, but `tonish`, which holds tonish's own. tonish builds them into its binary, and fetches nothing at run time.

There is one set for each manner that reads differently at the bar's size: an even outline, a hairline, solid shapes, blocky shapes, two strengths of one colour, pixel art, and colour. Every set draws the same 107 icons, each from a file: the nine marks of the apps in the tray (eight logos and the tile) too, which no set's authors drew, and which tonish drew for each set in its manner.

The sets' own drawings come from [Iconify](https://iconify.design)'s `@iconify-json` packages, at the versions below. Each is the package's own, written out as a whole SVG with the set's `viewBox`, and nothing in it was changed but its `style` attributes, which were dropped. `fetch.py` writes them: `just fetch-icons FOLDER NAME...` copies the drawings NAME of the set in FOLDER from its package, at the version the table gives. It refuses a drawing with anything but shapes, paints and masks in it, or with a link to anything outside it, rather than change it.

tonish scales each set round its middle so that its drawings stand as high as tonish's own: its median ink spans 18.5 of 24 units, as tonish's icons do, by the scale `IconSet::fit` gives it in `crates/tonish/src/icons/sets.rs`. Pixelarticons is scaled by whole numbers instead, and drawn unsmoothed, on whole pixels, in a box of 24 pixels or more; in a smaller box it is scaled and smoothed as the others are.

| Set | Folder | Author | Source | Package | Licence |
|---|---|---|---|---|---|
| Lucide | `lucide` | Lucide Contributors | <https://github.com/lucide-icons/lucide> | `@iconify-json/lucide` 1.2.169 | ISC |
| Phosphor Thin, Phosphor Fill | `phosphor` | Phosphor Icons | <https://github.com/phosphor-icons/core>, 2.1.1 | `@iconify-json/ph` 1.2.2 | MIT |
| Picon | `picon` | Picon Contributors | <https://github.com/yne/picon> | `@iconify-json/picon` 1.2.0 | OFL 1.1 |
| Solar Bold Duotone | `solar` | 480 Design | <https://www.figma.com/community/file/1166831539721848736> | `@iconify-json/solar` 1.2.16 | CC BY 4.0 |
| Pixelarticons | `pixelarticons` | Gerrit Halfmann | <https://github.com/halfmage/pixelarticons>, 2.4.2 | `@iconify-json/pixelarticons` 1.2.10 | MIT |
| Glyphs Poly | `glyphs-poly` | Goran Spasojevic | <https://github.com/gorango/glyphs> | `@iconify-json/glyphs-poly` 1.2.0 | MIT |

Solar publishes no licence file. Its `LICENSE` is the legal code of CC BY 4.0, from <https://creativecommons.org/licenses/by/4.0/legalcode.txt>, under a line that names the work and its author.

Where a set has no drawing for one of tonish's icons, tonish makes one, and the set's drawings stay as they are:

- an icon that is off, such as Bluetooth off, is the set's own icon at 0.4, with a line from corner to corner over it;
- a weaker Wi-Fi or a quieter speaker is the set's strongest at a lower alpha;
- where the set has nothing near, a drawing in `tonish` stands for it, made in the set's manner: an app's logo and the tile in every set, and in Glyphs Poly, whose every icon carries colour, each logo in its app's colour and the tile in the set's blue;
- the battery is an empty shell on its side, which the battery's widget fills to the level over the inside `IconSet::battery_inside` gives. Where a set's own battery stands upright or has a level drawn in, as Picon's, Solar's, Pixelarticons' and Glyphs Poly's do, a shell in `tonish` stands for it.

## Drawn by tonish

`tonish` holds the drawings made for tonish, each named `<icon>-<manner>` and drawn as its set's files are, on the set's grid and with its line, so that the same code draws it at the set's scale. They are tonish's own, under tonish's licence as the rest of tonish is, and `fetch.py` doesn't write them.

- Lucide (`-line`, a 2-unit round line on a grid of 24): `tailnet-line`, `layout-master-line`, `layout-dwindle-line`, `layout-scrolling-line`, `layout-monocle-line`, `layout-other-line`, `sleep-then-hibernate-line`, `film-line`, `nextcloud-line`, `steam-line`, `ausweisapp-line`, `vesktop-line`, `signal-line`, `spotify-line`, `protonvpn-line`, `blueman-line`, `tile-line`.
- Phosphor Thin (`-thin`, an 8-unit round line on a grid of 256): `tailnet-thin`, `layout-master-thin`, `layout-dwindle-thin`, `layout-scrolling-thin`, `layout-monocle-thin`, `layout-other-thin`, `sleep-then-hibernate-thin`, `film-thin`, `nextcloud-thin`, `steam-thin`, `ausweisapp-thin`, `vesktop-thin`, `signal-thin`, `spotify-thin`, `protonvpn-thin`, `blueman-thin`, `tile-thin`.
- Phosphor Fill (`-fill`, solid shapes on a grid of 256, their inner lines cut out 16 units wide): `tailnet-fill`, `layout-master-fill`, `layout-dwindle-fill`, `layout-scrolling-fill`, `layout-monocle-fill`, `layout-other-fill`, `sleep-then-hibernate-fill`, `film-fill`, `nextcloud-fill`, `steam-fill`, `ausweisapp-fill`, `vesktop-fill`, `signal-fill`, `spotify-fill`, `protonvpn-fill`, `blueman-fill`, `tile-fill`.
- Picon (`-block`, heavy shapes on a grid of 8, their edges on whole and half units): `tailnet-block`, `layout-master-block`, `layout-dwindle-block`, `layout-scrolling-block`, `layout-monocle-block`, `layout-other-block`, `firmware-block`, `sleep-then-hibernate-block`, `battery-block`, `nextcloud-block`, `steam-block`, `ausweisapp-block`, `vesktop-block`, `signal-block`, `spotify-block`, `protonvpn-block`, `blueman-block`, `tile-block`.
- Solar Bold Duotone (`-duotone`, filled shapes on a grid of 24, the part that leads solid and the rest at half strength): `memory-duotone`, `gpu-duotone`, `tailnet-duotone`, `droplet-duotone`, `layout-master-duotone`, `layout-dwindle-duotone`, `layout-scrolling-duotone`, `layout-monocle-duotone`, `layout-other-duotone`, `sleep-then-hibernate-duotone`, `film-duotone`, `play-duotone`, `pause-duotone`, `fullscreen-duotone`, `windowed-duotone`, `battery-duotone`, `nextcloud-duotone`, `steam-duotone`, `ausweisapp-duotone`, `vesktop-duotone`, `signal-duotone`, `spotify-duotone`, `protonvpn-duotone`, `blueman-duotone`, `tile-duotone`.
- Pixelarticons (`-pixel`, whole pixels on a grid of 24, in lines two pixels wide): `tailnet-pixel`, `layout-master-pixel`, `layout-dwindle-pixel`, `layout-scrolling-pixel`, `layout-monocle-pixel`, `layout-other-pixel`, `droplet-pixel`, `pin-pixel`, `hybrid-sleep-pixel`, `sleep-then-hibernate-pixel`, `film-pixel`, `play-pixel`, `pause-pixel`, `fullscreen-pixel`, `windowed-pixel`, `battery-pixel`, `nextcloud-pixel`, `steam-pixel`, `ausweisapp-pixel`, `vesktop-pixel`, `signal-pixel`, `spotify-pixel`, `protonvpn-pixel`, `blueman-pixel`, `tile-pixel`.
- Glyphs Poly (`-poly`, flat shapes on a grid of 80 in the set's own palette, their lines 4 units wide): `cpu-poly`, `firmware-poly`, `gpu-poly`, `bluetooth-poly`, `bluetooth-off-poly`, `tailnet-poly`, `upload-poly`, `download-poly`, `layout-master-poly`, `layout-dwindle-poly`, `layout-scrolling-poly`, `layout-monocle-poly`, `layout-other-poly`, `news-poly`, `include-poly`, `close-poly`, `chevron-left-poly`, `chevron-right-poly`, `chevron-down-poly`, `sleep-then-hibernate-poly`, `cup-poly`, `seek-skip-back-poly`, `battery-poly`, `nextcloud-poly`, `steam-poly`, `ausweisapp-poly`, `vesktop-poly`, `signal-poly`, `spotify-poly`, `protonvpn-poly`, `blueman-poly`, `tile-poly`.

Each starts from the shapes of tonish's own symbol, so that the icon reads as the same thing in every set, but `seek-skip-back-poly`, which is the set's own `seek-skip-1` in the mirror, as the set draws only the way on. A new icon of tonish's needs a drawing here for every set that has none of its own. The apps' colours in the `-poly` logos are the main colour of each app's own icon in `/usr/share/icons/hicolor` for Nextcloud, Spotify, Vesktop and Proton VPN, and the brand's own blue for the rest.
