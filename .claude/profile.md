+++
project = "tonish"
main = "main"

[prose]
name = "tonish"
spelling = "british"

[commands]
fmt = "just fmt"
build = "just build"
compile = "cargo check --workspace --all-targets --release"
lint = "just lint"
test = "just test"
test_one = "cargo nextest run --workspace --release -E 'test({name})'"
check = "just check"
check_all = "just check-all"
topic = "just desktop tests/desktop/test_{topic}.py"
coverage = "just coverage"
doc = "just doc"
docs = "just book"
install = "just install"
run = "just run"
bench = "just bench"
bench_compare = "just bench-compare"
version = "just version"
bump = "just bump {level}"
version_check = "just version-check"

[git]
attribution = "none"

+++

The repo has no `CLAUDE.md`. Its own rules live in the book: [conventions](../book/src/developing/conventions.md) (comments, logging, code, the book), [architecture](../book/src/developing/architecture.md), [testing](../book/src/developing/testing.md), [drawing](../book/src/developing/drawing.md) and [releasing](../book/src/developing/releasing.md). Read the page that covers a change before making it.

## Layers

Three crates, each depending only on those before it (`architecture.md`):

1. **renderer** (`crates/renderer`): `Scene`, `Point`, `Rgba`, the shapes in `shapes/`, text in `text.rs`, the CPU rasteriser `cpu.rs`, the GPU in `gpu/`, and `snapshot::Picture` for tests. Knows nothing of Wayland.
2. **engine** (`crates/engine`): the only crate that speaks Wayland and EGL. Its interface is the `App` trait (`surfaces`, `draw`, `popups`, `window`, `key`, `to_redraw`, …) with `SurfaceSpec`, `Paint`, `Anchor`, and `wayland::run`. It re-exports `renderer`.
3. **tonish** (`crates/tonish`): `shell/` implements `App` (Shell → Monitor → Screen → Panel → Component, `panel.rs`); `widgets/` (the `Widget` trait, `KINDS` in `widgets/mod.rs`); `config/` reads the Luau settings through mlua and serde; `settings/` is the settings window; `theme/` the schemes and `theme/apps/`; `liquid/` the cards; `hyprland.rs` the compositor's state and events.

A change goes through them lowest first: a new shape in the renderer, then what the engine needs, then the widget or shell code that uses it.

## Recipes

| Kind | Steps | Copy from |
|---|---|---|
| Shape | A file in `crates/renderer/src/shapes/`, exported from `shapes/mod.rs`, with `inside`, `hole` if hollow, and `sdf`; added to `every_shape` and `random_shape` in `shapes/fixtures.rs`; `Sdf::distance` and `signed_distance` in `gpu/shape.frag` together. `drawing.md` "Adding a shape". | `shapes/rounded.rs` |
| Icon | A `Symbol` variant in `icons/symbols.rs`, in `Symbol::ALL`, with `Symbol::parts`; a line in every set's `table!` in `icons/sets.rs`; `just fetch-icons <set> <name>`; Game Icons credited in `assets/icons/README.md`. `drawing.md` "Adding an icon". | any `Symbol` |
| Setting | The type in `config/` (`look.rs`, `animation.rs`, `widgets.rs`) with its range in `config/check.rs`, its default and comment in `assets/default-config.luau`, its type in `assets/tonish.d.luau`, its row in a settings area, its line in `book/src/using/settings.md`; range tests in `config/tests.rs`; then `luau-lsp analyze --platform standard --definitions @tonish=assets/tonish.d.luau assets/default-config.luau`. `conventions.md` "Code". | `bar.hide` (0.13.0) |
| Widget | `widgets/<name>/mod.rs` (and `panel.rs`, `tests.rs` when it has them), a `Kind` in `KINDS` in `widgets/mod.rs`, its settings struct in `config/widgets.rs`, `settings/widgets/<name>.rs`, the shipped and typed settings as above, and the book's settings page. The every-widget tests catch one left out. Not written up in the book. | `widgets/clock/`, `widgets/workspaces/` |
| Settings area | `settings/areas/<name>.rs`, registered in `settings/areas/mod.rs`; `settings/tests/areas.rs` counts the areas. | `settings/areas/clock.rs` |
| App colours | `theme/apps/<app>.rs`, in `APPS` in `theme/apps/mod.rs`, its template in `assets/app-colours/<app>/` by `include_str!`, and `book/src/using/app-colours.md`. | `theme/apps/kitty.rs` |
| Message | A variant of `Message` in `ipc.rs`, `Command::Msg` in `args.rs`, and the book's running page. | `tonish msg bar` |
| Desktop test | `tests/desktop/test_<topic>.py` with the `desktop` or `desktops` fixture, and a row in `testing.md`'s table. | `tests/desktop/test_clock.py` |

## Twins

| Fact | Copies | Tied by |
|---|---|---|
| Every setting and its default | `crates/tonish/src/config/`, `assets/default-config.luau`, `assets/tonish.d.luau` | `the_shipped_file_sets_every_setting`, `the_types_name_every_setting_and_constant`, the `every_*_has_a_constant` tests in `config/tests.rs` |
| Every setting's place in the window | `crates/tonish/src/config/`, `crates/tonish/src/settings/areas/` | `every_setting_is_in_one_part_of_one_area` |
| What a setting does | `crates/tonish/src/config/`, `book/src/using/settings.md` | Nothing: by hand, in the same change |
| The signed distance | `crates/renderer/src/shapes/sdf.rs`, `crates/renderer/src/gpu/shape.frag` | `the_gpu_draws_what_the_cpu_draws`, `sdf_matches_distance_for_every_shape` |
| The CPU rasteriser's output | `crates/renderer/src/cpu.rs` fast path and its per-pixel reference | `solid_and_empty_stretches_change_no_pixel` |
| The icons | `crates/tonish/src/icons/symbols.rs`, `crates/tonish/src/icons/sets.rs`, `assets/icons/`, `assets/icons/README.md` | `all_holds_every_symbol`, `every_vendored_file_is_named_in_a_table`, `every_game_icons_drawing_is_credited_to_its_author` |
| The built-in theme's colours | `crates/tonish/src/theme/`, `tests/desktop/harness.py` | Nothing: by hand; `SURFACE`, `PRIMARY` and `OUTLINE` in the harness mirror `Theme::builtin` |
| The README's shared words | `README.md`, `book/src/introduction.md`, `book/src/using/installing.md`, `book/src/developing/conventions.md` | Nothing: mdBook passes a missing anchor; the anchors are `compositors`, `install` and `start` |

## Sources

| Topic | Source |
|---|---|
| Rust dependencies | Their source at the locked version in `~/.cargo/registry/src/`, and docs.rs for that version |
| Wayland protocols | `wayland-protocols` and `wayland-protocols-wlr` in the registry, and the XML in `/usr/share/wayland-protocols` |
| Hyprland's IPC and behaviour | Hyprland's source and wiki at the installed version (`hyprctl version`), and `hyprctl -j` output on this machine |
| Fonts | fontconfig: `fc-match`, `fc-list`, `fc-query` on this machine |
| Themed apps (kitty, Zed, Zen, VS Code, Vesktop, btop, …) | Each app's own source and docs at the version named in its `theme/apps/` comment, and `assets/app-colours/` |
| Luau | luau-lang.org and mlua's source |
| GitHub Actions | The actions' own repositories at the pinned major version |

## Tests

- Rust unit tests sit in `#[cfg(test)]` modules or a `tests.rs` beside the code, and `shell/tests/` and `settings/tests/` hold one file per topic. There are no `crates/*/tests/` folders.
- Names are sentences in snake case: `resting_on_the_clock_shows_its_hover_which_takes_no_pointer`, `the_shipped_file_sets_every_setting`.
- Helpers: `crates/tonish/src/testing.rs` (`Folder`, `until`, `near`, `png_of`, `gif_of`, `with_pen`), `shapes/fixtures.rs`, `liquid/fixtures.rs`, and the stand-ins `testing.md` lists (`hyprland::Answering`, `widgets::sound::stand_in`, …). Never the real system.
- Desktop tests: pytest in `tests/desktop/`, each in a headless sway with two 3840×2160 monitors at scale 2, through `Desktop` in `harness.py` and the fixtures in `conftest.py`. Markers in `pyproject.toml`: `local` (pixel-exact, not in CI) and `hardware` (a real GPU, off by default). One file: `just desktop tests/desktop/test_clock.py`; one test: add `-k <words>`.
- One Rust test: `cargo nextest run --workspace --release -E 'test(<name>)'`.
- No golden images: tests check pixels with `assert_color`, `covered` and `near`, and the GPU against the CPU.

## Look

- What tonish draws, in a test: `renderer::snapshot::Picture::save(path)` on a painted scene (`shell/tests/mod.rs`, `widgets/look.rs`); save into the scratchpad, never into the repo.
- On a desktop: `Desktop.shot(name)` in a desktop test writes `tests/desktop/out/<name>.png` with grim.
- A page of craft's (a prototype, a plan): `chromium --headless --disable-gpu --user-data-dir=<scratchpad>/chromium --window-size=1400,900 --screenshot=<scratchpad>/shot.png file://<page>`.
- The user's own settings: `~/.config/tonish/config.luau`, read only (scale 1, `sans-serif` 13, a horizontal bar 32 thick at 80 % of the monitor, bottom corners rounded 16, the workspaces at their defaults: names as tiles, the stretch motion). Profiles in `~/.config/tonish/profiles/`.

## Docs

- User documentation: the mdBook in `book/src/using/`; developer documentation in `book/src/developing/`; built by `just book`, which also builds the API docs into `book/build/api`. Published to GitHub Pages on every push to `main`.
- API documentation: rustdoc with private items, `just doc` with warnings as errors.
- Check a claim against the code it describes: settings against `config/` and `assets/default-config.luau`, messages against `ipc.rs`, the command line against `args.rs`, CI against `.github/workflows/`.
- Voice (`conventions.md`): plain full sentences in the present tense, describing what tonish does, British spelling (colour), sentence-case headings. The comments in `assets/default-config.luau`, `assets/tonish.d.luau`, clap's doc comments and the justfile's `[doc]` speak to the user.
- Names as their owners spell them: tonish (lower case), Hyprland, Wayland, sway, fontconfig, mdBook, Luau, kitty, Zed, Zen, Vesktop, btop, Luciole, UPower, GitHub.

## Release

- Every version that reaches `main` is released by `.github/workflows/release.yml`: once tests and the build pass, a GitHub release `v<version>` with generated notes and the x86-64-v2 package. No tag is pushed by hand.
- Every pull request into `main` raises the version (`just bump`, which also updates `Cargo.lock`), checked by the "Version raised" job. `fix/*` branches are exempt and go out with the next raise.
- Before 1.0: `minor` for new settings, widgets, messages or looks, `patch` for fixes alone; a settings file that read before must still read (the 0.13.0 commit says so).
- The notes: the raise's commit body, `tonish X.Y.Z: <what the release brings>`, and the pull request's description. There is no CHANGELOG.

## Git

- Subjects say what tonish does now, as a sentence without a full stop: "The bar thins to a strip over a tiled window that fills the screen", "Keys move through the list of fonts, which lists only fonts for text", "Auto-hide's description fits one line in any font".
- The book's changes go in commits of their own: "The book describes …". The raise: "tonish 0.13.0: three spacers, a bar that hides, keys through the fonts".
- Bodies are prose, wrapped at 72, saying how and why, with the names of the items and tests.
- Branches: `feature/<words>` and `fix/<words>`; sub-branches merge into a feature branch with "Merge feature/x into feature/y".
- Pull requests: their descriptions couldn't be read here (`gh` isn't logged in). Hold to the release notes above.

## Machine

- Leave the running bar alone: never stop or restart the user's `tonish`. The user restarts it after `just install`.
- Never edit `~/.config/tonish/` (settings, profiles, the written `tonish.d.luau`) or `~/.config/hypr/`.
- `just install` replaces `~/.local/bin/tonish`: run it only when the user asks.
- The user tries a change with `just install` and a restart of the bar, or `just run` beside it.
- This machine has no sway, so the desktop tests (`just desktop`, `just check-all`) don't run here; CI runs them in an Arch container (`.github/scripts/desktop-setup.sh`). `gh` isn't logged in.

## Budget

Measured on 20 December 2026 on this machine:

- `just check`: about 3 minutes from a cold release build, under a minute warm (clippy about 30 s, the 2820 unit tests about 20 s, the doctests a few seconds).
- `cargo check` (`compile`): about 15 s.
- One test: seconds warm, about 2.5 minutes when the release test build is cold.
- The desktop tests can't run here (no sway).
- Ruled out: mutation testing, as craft's method says.
