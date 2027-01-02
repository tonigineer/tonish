# Getting started

## Tools

| Tool | For |
|---|---|
| Rust, current stable | everything; the workspace uses edition 2024 |
| A C++ compiler | Luau, which runs the settings and builds from source with tonish |
| [just](https://github.com/casey/just) | the recipes below |
| [cargo-nextest](https://nexte.st) | `just test` |
| [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), and rustup's `llvm-tools-preview` component | `just coverage` and the other recipes that measure the [coverage](testing.md#coverage) |
| sway, grim, Mesa | `just desktop`, the [tests on a headless sway](testing.md#desktop-tests). |
| A monospace font | The desktop test of the text in the figures in the corner, which is skipped without one. |
| foot 1.26 or later, or kitty | The desktop tests that need a window, such as a fullscreen one, which are skipped without either. |
| `dbus-daemon`, `gdbus`, `dbus-test-tool`, and the system's Python with PyGObject | The desktop tests that speak D-Bus, each skipped without what it needs: the tray's need `dbus-daemon`, the notifications' `gdbus` and `dbus-test-tool` too, and the power mode's, the player's, the file chooser's and one of the tray's PyGObject too, since their stand-ins run in the system's Python, and uv's has none. |
| A C compiler, as `cc` | The desktop tests of a GPU's driver that refuses frames, which build the library that stands in for one, and are skipped without it. |
| wl-clipboard | The desktop test that pastes into a field of the settings, which `wl-copy` puts the text on the clipboard for, and which is skipped without it. |
| ffmpeg, and mpv's library, libmpv, 0.38 or later | The desktop tests of [the video](../using/widgets/video.md), in `test_video.py`, which make a clip with ffmpeg and play it with libmpv, and are skipped without either. |
| [uv](https://docs.astral.sh/uv/) | The Python tools: pytest and pytest-xdist for `just desktop`, ruff for `just fmt` and `just lint`, and Python itself for `just fetch-icons`. uv installs them at the versions in `uv.lock`. |
| [mdBook](https://rust-lang.github.io/mdBook/) 0.5 | `just book`, this book |

## Recipes

`just` lists every recipe, by group:

| Recipe | What it does |
|---|---|
| `just run [args]` | Builds and runs tonish in your session. Arguments go to tonish, such as `--disable-gpu`. |
| `just build [args]` | Builds the whole workspace. Arguments go to cargo, such as `--release`. |
| `just fmt` | Formats all the code: Rust with rustfmt, Python with ruff. |
| `just install [dir]` | Builds tonish for this machine and installs it to `~/.local/bin`, or to the folder you give. |
| `just fetch-icons folder names...` | Copies the drawings `names` of the icon set in `assets/icons/folder` from the set's Iconify package, at the version the README there gives, such as `just fetch-icons solar skip-next-bold-duotone`; see [Adding an icon](drawing.md#adding-an-icon). |
| `just clean` | Removes what building and testing left behind, the book and the Python tools included. |
| `just lint` | Formatting, clippy and ruff, with warnings as errors. |
| `just test` | The [unit tests](testing.md#unit-tests). |
| `just check` | `just lint`, then `just test`: run it before calling a change done. |
| `just desktop [args]` | Runs the [desktop tests](testing.md#desktop-tests). Arguments go to pytest, such as `-k redraw`, `--lf`, or `-n auto`, which runs a test at a time on each core, as CI does. |
| `just check-all` | `just check`, then the desktop tests: everything a pull request checks in code. |
| `just coverage [args]` | Measures the [coverage](testing.md#coverage) of the unit tests and prints it by file. Arguments go to cargo-llvm-cov, such as `--open`. |
| `just coverage-all` | Measures the coverage of the unit tests and the desktop tests together, in three steps that CI runs one by one: `just coverage-tests`, `just coverage-desktop [args]` and `just coverage-report`, which writes the reports to `target/coverage`. |
| `just bench [filter]`, `just bench-save`, `just bench-compare` | [Benchmark](drawing.md#measuring) the renderer, and compare against a saved baseline. |
| `just bench-desktop [args]` | [Time drawing](drawing.md#on-the-gpu-in-a-compositor) on this machine's GPU in a headless sway: warm and cold redraws, resizes, and crossovers of the colour scheme. |
| `just doc` | Builds the [API documentation](api.md), private items included, with warnings as errors. |
| `just book` | Builds this book, with the API documentation inside it, into `book/build`. |
| `just book-serve` | Serves this book at `http://localhost:3000` and rebuilds it as you edit. The API documentation isn't part of it there. |
| `just version`, `just version-check`, `just bump patch` | Print, check and raise the version for a [release](releasing.md). |

## Where things are

| Path | What's there |
|---|---|
| `crates/renderer` | Shapes, scenes, the CPU rasteriser, the OpenGL ES backend with its shaders in `gpu/`, PNG snapshots, and the benchmarks in `benches/`. It knows nothing of Wayland. |
| `crates/engine` | The Wayland side: the `App` trait, monitors, layer surfaces, the app's window, the event loop, the socket, file watching, and EGL with the GPU's thread in `gles.rs`. |
| `crates/tonish` | The shell: panels, the widgets in `widgets/`, such as the clock, the traffic, the system, the GPU and the launcher, the colour schemes and the other apps' colours in `theme/`, settings, the settings' own window in `settings/`, the command line, messages, logging. Its `build.rs` stamps the build with its commit and time, for the settings' About area. |
| `assets/app-colours/` | The templates of the [other apps' colours](../using/app-colours.md), a folder for each app, compiled into tonish, with the manifest of Code's extension, whose themes `theme/apps/code.rs` makes, and two lists the tests check against: `code/colour-ids.txt`, the colour ids Code knows, which Code's themes may name, and `vesktop/discord-properties.txt`, the custom properties Discord declares, which Vesktop's theme may set. |
| `assets/default-config.luau` | The default settings, compiled into tonish and written on its first start. |
| `assets/icons/` | The [icon sets](../reference/settings.md#icons) tonish can draw in place of its own, one folder each, with its licence, compiled into tonish; `README.md` names where each came from, and `fetch.py` copies a drawing in. |
| `assets/tonish.d.luau` | The settings' types for luau-lsp, compiled into tonish and written beside the settings. |
| `tests/desktop/` | The desktop tests, for pytest. |
| `tests/scripts/` | The tests of CI's script that makes the [coverage](testing.md#in-ci) table, and of this book: its page of every setting, its lengths, rows and links. pytest runs them with the desktop tests. |
| `pyproject.toml`, `uv.lock` | The Python tools for the desktop tests, their versions and their settings. |
| `book/` | This book. `settings.py` cuts `assets/default-config.luau` into the page [Every setting](../reference/settings.md) at each build. |
| `README.md` | The front page on GitHub, with the words the book includes from it: what tonish needs from a compositor, the commands that install a release, and the lines that start tonish. |
| `.github/workflows/` | CI for pull requests, releases, and the book's site, with the coverage in `coverage.yml`, which pull requests and the site both run. |
| `.github/scripts/` | What CI's jobs run: `desktop-setup.sh`, which readies the Arch Linux container for the desktop tests, and `coverage.py`, which makes the coverage's table on pull requests. |
| `.cargo/config.toml` | Builds for the CPU you build on, which suits benchmarks. CI, releases included, builds for x86-64-v2 instead. |
| `.zed/settings.json` | Zed's settings for this repository: luau-lsp with the settings' types, so that Zed completes and checks `assets/default-config.luau`. |
| `.vscode/` | The same for VS Code, with its luau-lsp extension, which `extensions.json` recommends. Open the repository itself as the folder, since the extension finds the types from the workspace's first folder. |
