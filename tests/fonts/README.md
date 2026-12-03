# The tests' fonts

The unit tests ask fontconfig for these fonts alone, through `fonts.conf`, which `fonts::fontconfig` in `crates/tonish/src/fonts.rs` names in `FONTCONFIG_FILE` for every `fc-list` and `fc-match` it runs under test. What fits in a line, and how long a widget is, depend on the font, and the sans-serif each machine picks differs in width: Nimbus Sans on one, DejaVu Sans on CI's Ubuntu. With these, every machine measures the same.

`fonts.conf` reads this folder and nothing else, and gives each generic name, sans-serif, serif and monospace, one family of it, so that a test that needs two families apart, through `fonts::families_apart`, finds three. The desktop tests run the release binary, which reads the machine's fonts as a user's tonish does.

| File | Family | Source | Licence |
|---|---|---|---|
| `DejaVuSans.ttf` | DejaVu Sans, Book | [DejaVu Fonts](https://github.com/dejavu-fonts/dejavu-fonts) 2.37, `dejavu-fonts-ttf-2.37.tar.bz2` | `LICENSE` |
| `DejaVuSans-Bold.ttf` | DejaVu Sans, Bold | the same | `LICENSE` |
| `DejaVuSerif.ttf` | DejaVu Serif, Book | the same | `LICENSE` |
| `DejaVuSansMono.ttf` | DejaVu Sans Mono, Book | the same | `LICENSE` |

The files are the release's own, unchanged. `LICENSE` is the release's: Bitstream Vera's licence and that of the glyphs from Arev, with DejaVu's own changes in the public domain.
