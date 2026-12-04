# Testing

## Unit tests

`just test` runs them with cargo-nextest, in release mode, then the doctests. They need no display. The renderer, the settings, the command line, the socket and the messages are all tested in plain processes. The shell's tests are in `crates/tonish/src/shell/tests/`, one file per topic, with the helpers they share in `mod.rs`; what tests across tonish share, such as a folder of a test's own that goes when the test ends, or a pen whose fonts load once for all the tests on a thread, is in `testing.rs`, and the edges the cards' tests hang from are in `liquid/fixtures.rs`. The sound, the brightness, Hyprland and the notifications have stand-ins for the tests, `widgets::sound::stand_in`, `widgets::brightness::stand_in`, `hyprland::stand_in` and `notifications::server::stand_in`, which keep to the test's own process, since nextest runs each test in a process of its own; under test, `pactl` runs nothing, so that no test changes your volume, the brightness's thread never starts, so that no test reads or sets your monitors, which its tests make up with their I²C buses and their sysfs in `widgets/brightness/made_up.rs`, `hyprland::refresh` reads nothing, so that no test reads your Hyprland's desktop over its own, `icons::icon` finds every app's icon missing, so that no icon read on its thread arrives between two draws a test compares, the wallpaper is found nowhere and no wallpaper program is asked, for the same reason, though a test may pretend a picture on its own thread with `wallpaper::pretend_picture`, which every piece is then cut from at once, and the notifications' server takes no bus, so that no test takes your session's notifications.

The doctests are the examples in the API documentation: a scene drawn into a picture, a shape of your own, an `App` drawn without a compositor, a message's words, the socket's path, a spring turned round halfway and the file the settings' window writes. They run with the unit tests, so that an example stays true as the code changes. The engine's example of a whole app needs a compositor, so it is only compiled (`no_run`). An example belongs where it shows what the prose can't, such as the byte order `cpu::draw` writes, rather than on every public item.

The tests measure text in fonts of their own, DejaVu Sans, Serif and Sans Mono in `tests/fonts/`, whatever fonts your machine has: under test, every `fc-list` and `fc-match` tonish runs reads `tests/fonts/fonts.conf`, which names that folder alone. What fits in a line, and how long a widget is, depend on the font, and the sans-serif machines pick differs in width, so a test of what fits passed on one machine and failed on another. A setting's description, a message, or a test of what fits, then has to hold in DejaVu Sans, which is wider than most. The desktop tests run tonish as it is installed, with the fonts the desktop has: in CI, DejaVu alone.

Five kinds of tests deserve a mention:

- **Property tests on shapes**, in `shapes/mod.rs`. Every shape belongs in `every_shape`, the list they go through. They check that `bounds` contains the shape, and that `inside`, `hole` and `sdf` agree with `distance`.
- **Property tests on icons**, in `icons/symbols.rs` and `icons/sets.rs`. Every symbol is drawn in every style, `every_symbol_draws_in_every_style`, and by every set, `every_set_draws_every_symbol`, and has ink; every drawing in `assets/icons/` is named in a set's table, `every_vendored_file_is_named_in_a_table`. A new symbol belongs in `Symbol::ALL`, which they go through, and `all_holds_every_symbol` fails until it is there; see [Adding an icon](drawing.md#adding-an-icon).
- **The reference test** in `cpu.rs`. It draws 600 random scenes both with `draw` and with the plain per-pixel algorithm, and compares every byte. The scenes come from a fixed xorshift, so a failure repeats on every run.
- **The GPU tests** in `gpu/tests.rs`. `the_gpu_draws_what_the_cpu_draws` draws 200 random scenes with OpenGL ES into a framebuffer, without a display, and allows them to differ from the CPU rasteriser's by 2 per channel. The others check that a frame the CPU drew shows unchanged, and that a shape without `sdf` leaves the frame to the CPU. Their context comes from `gpu/headless.rs`, which the GPU benchmarks share, and needs an EGL that offers Mesa's surfaceless platform, as Mesa and NVIDIA's driver do. Where there is none, the tests pass without checking anything, and the desktop tests check the GPU instead. Shaders that don't compile fail them, rather than counting as no GPU.
- **The keymap tests** in `wayland/keys.rs`, which read a keymap of their own, the keys f, n and p alone, in xkb's text form, through libxkbcommon, as the compositor's would be read: Control with a letter, Control with n and p, and Control with a capital. Where the library is missing, they pass without checking anything, and the desktop tests check Control with a letter instead. A keymap that doesn't compile fails them.

## Desktop tests

`just desktop` runs tonish on a headless sway and checks what it does there, through `swaymsg` and screenshots taken with grim. The test of a fullscreen window opens one in foot, 1.26 or later, or kitty, whichever is installed, since sway brings no app of its own, and is skipped without either. The tests are written for [pytest](https://docs.pytest.org) and live in `tests/desktop/`, one file per topic:

| File | What it tests |
|---|---|
| `test_startup.py` | Room on every monitor, the first start, the log, one tonish per session |
| `test_settings.py` | Editing the settings, broken edits, and the room a panel keeps with a gap or a shorter length |
| `test_shutdown.py` | `tonish msg quit`, Ctrl+C, and the compositor's end, which ends tonish too, the Wayland libraries' words on it in the log as its own lines; and where tonish follows Hyprland, every thread leaves SIGINT and SIGTERM to the engine, and SIGTERM ends tonish cleanly |
| `test_drawing.py` | `tonish msg redraw`, `--draw-always`, and how the bar looks: the OS's logo at its start, its rounded corners, and the concave corners of a shorter bar |
| `test_gpu.py` | The panels appear before the GPU has started, the GPU draws what the CPU draws, new panels after a settings change go to the GPU, tonish quits cleanly with the GPU running and ends when its compositor does, on Mesa and, as it draws, on this machine's GPU, and `--disable-gpu` never starts it; on the CPU the shared memory is warmed before the settings' window opens, which then touches almost no fresh pages, and with the GPU it isn't warmed, and the window is drawn on the GPU |
| `test_scale.py` | At a scale of 1.5, the bar and the settings are drawn at 1.5 rather than at 2 for sway to shrink, the settings from their first frame, and both show at their logical size; the monitor's new size reaches the shell, which lays the bar out across its new width, and settings already open fill the room sway gives their window after it; a `scale` of 1.5 in the settings makes the bar and the settings half as large again, and at 1.25 and 1.35 a widget's panel meets the bar without a seam |
| `test_restart.py` | A build installed over the program tonish runs from restarts it into the new one, in the same process, which then has no child of the old build's, nor a zombie |
| `test_tray.py` | The tray takes the StatusNotifierWatcher's name on the session bus while a bar holds it, lets it go once none does, and takes it again; skipped without `dbus-daemon` |
| `test_notifications.py` | tonish serves the notifications on a session bus of the test's own, a notification sent with `gdbus` counts as new, tonish waits while a stand-in from `dbus-test-tool` holds the name and takes it once it lets go, a notification hangs from the bar under the bell and goes back into it, with a `border` the bar's line runs round the column, its × closes it and tells the app, as `gdbus monitor` hears, and a click on the bell opens its panel; skipped without `dbus-daemon`, `dbus-test-tool` or `gdbus` |
| `test_cards.py` | How a widget's panel hangs from the bar, on the clock's: its grip pulls it off the bar and it stays where it is let go and stops drawing once it rests, and dragged back it hangs again, pinned, and stays at a click elsewhere; it curves out of the bar and rounds its free corners; it takes the place of a bar shorter than it, floating as far from the edge as the bar, the two are one shape inside one line, and the bar has its own line and its widgets again once it has folded; it stays while the pointer rests on its widget and closes once the pointer has gone from it and the bar; a click while the widget's hover shows opens it and keeps it, with its grab; and `max_fps` caps its frames as it opens |
| `test_settings_window.py` | A right-click on the bar opens the settings in a window of their own, which sway lists among its windows by its `app_id`, `tonish-settings`, and so do `tonish msg settings open` and `toggle`; the window closes when sway kills it or the message closes it, and Escape, a click on the bar and a click on the other monitor leave it open; once it has opened it draws nothing, its first frame with text loads no font, and resized, it lays the settings out again; a choice in it applies at once and is kept in `changes.luau`, a clock format typed into its field is set at Enter, a family picked on it sets the looks of all three controls, a family picked from its list of fonts sets the font, the wheel scrolls a part down to its last rows, and a widget dragged from the Bar area's palette onto a part moves it onto the bar; the motions' animation runs beside their rows and keeps it drawing, at no more frames than `max_fps` allows; the Sound area's Indicator tab brings the indicator's and the line's previews into sight, which play for a second's frames and then leave it still, and play again at a change of what they draw from, and a wallpaper set in `theme.wallpaper` once they rest shows in them as it arrives from its thread; the About area's graphs have it drawn ten times a second as they slide, and Shift and the wheel zoom one of them, which the wheel alone does not; it stays as the bar grows to fill its frame; with the launcher open beside it, the keys go to the launcher; it gets a new surface when the GPU stops; and sweeping the pointer down its list of fonts gives its memory back once it closes |
| `test_frame.py` | Windows stay inside the frame and below the bar, which takes the frame's place along its edge without a gap and sits inside it with one, the frame runs along every edge, a shorter bar hangs from it, a translucent frame is drawn once everywhere, its curved inside corners too, the monitor's corners are round, go under a fullscreen window unless `corners.over_fullscreen` keeps them over it, and stay round over a bar the popup draws while a panel is open, and the clock's panel pulled off the bar docks to the frame's side, pinned there, where a click on the bar leaves it and one on its pin closes it |
| `test_clock.py` | The clock tells the time it shows, resting the pointer on it shows its hover until the pointer leaves, on a badge that hangs from the bar with concave corners, and with `HoverStyle.Outlined` with a line round it and its corners, a click on it opens its panel in the hover's place, a click on it opens and closes its panel, `tonish msg clock open`, `toggle` and `close` do too, a format with seconds draws the bar every second, and its panel's text draws on the GPU |
| `test_net.py` | With its ping off, the traffic tells the rates it shows, a click on it opens and closes its panel, `tonish msg net open`, `toggle` and `close` do too, its messages say so when no bar holds it, the bar is drawn ten times a second while it does, and on a bar down a side every widget keeps inside the bar |
| `test_launcher.py` | The launcher answers `tonish msg launcher` and takes what is typed once it has the keyboard; Enter starts the app found, runs a command after a `!` on its own, or with Shift in the terminal set, and keeps it; `tonish msg vim` opens the command line, whose Tab completes, whose Ctrl+F takes the suggestion, with a space after a command that takes another word, whose `theme light` turns the bar light, whose `brightness` opens the brightness's panel, and whose `settings` opens the settings' window; without a launcher on the bar it opens all the same, and a short bar becomes its card; a bar shorter than the list under its field stretches to it; and its field, opened on the bar, covers the widget after it, which comes back once it closes, rather than pushing it along. The tests type on a US layout, with Shift as the modifiers the compositor passes on |
| `test_theme.py` | `theme.mode` and `theme.scheme` colour the bar |
| `test_fonts.py` | A large font costs tonish about its file's size |
| `test_os.py` | The OS tells the system's name as os-release gives it, and a message opens and closes its panel |
| `test_brightness.py` | The brightness names sway's headless monitors, which have no DDC/CI, `tonish msg brightness toggle` opens and closes its panel without the widget on the bar, and a click on the widget opens and closes it |
| `test_power.py` | The power menu opened by `tonish msg power open`, as a key binding opens it: a click on the other monitor closes it, through a grab named on the keyboard's entry into it, which shows that wlroots takes one; and with `power.idle` at 1, it closes by itself once idle |
| `test_icons.py` | On a bar of icons alone, the system's, the sound's and the launcher's, at `icons.size` 16 and 24, every icon lies inside its box on the bar's middle, and the CPU's chip, the tallest, is as high as the box's ink |
| `test_stats.py` | The system tells its CPU and memory once it has read them twice, the GPU its figures or that it has none, a message opens and closes the system's panel, and neither answers without a bar that holds it |
| `test_sound_indicator.py` | With a stand-in `pactl`, resting the pointer on the monitor's right edge brings the sound's indicator out, in the edge's middle, or under the bar with `sound.indicator_place` at the top, a pointer pushed into the top right corner stays on the bar and brings nothing out, and a drag on the output's meter that goes far off the indicator still sets the volume, which pactl hears in the server's own steps |
| `test_hud.py` | The figures in the corner show text without taking room from windows, `tonish msg hud` hides and shows them, `hud.show = false` hides them until `tonish msg hud`, and they draw a few times a second |
| `test_timing.py` | How long drawing takes on this machine's GPU: warm and cold redraws, and resizes, each within a budget |

A test asks for the `desktop` fixture from `conftest.py` and gets a sway of its own, which is gone again after the test:
- a fresh `HOME`, settings folder and runtime folder, so tests can't affect each other or your desktop;
- two 3840×2160 monitors at scale 2, so problems with several monitors or with scaling show up.

The fixture is a `Desktop` from `harness.py`, with what tests need to look at tonish:
- `workspaces()` for the room left to windows, and `wait_for_workspaces(rooms)` to wait until it is what the test expects;
- `pixels()` for a screenshot, whose `at(x, y)` gives a pixel, so that a test that reads several points takes a single screenshot, and `at(x, y)` on the desktop for one pixel;
- `wait_for_color(point, color)` to wait until a pixel shows a colour, `assert_color(point, color)` to check it at once, and `present=False` on either for a colour that must not show; a failure names the pixel it saw. `SURFACE` and `PRIMARY` are the built-in theme's colours;
- `logged()` for tonish's log, which has the engine at debug level, `wait_for_log(text)` to wait for a line in it, or with `count` for exactly that many, and `assert_not_logged(text, seconds)` to check that none comes;
- `drew_lines()` for the draws in the log and `draws()` for their number, of every surface or of one, such as `draws("0")` for the bar, and `still()` for whether a surface, the popup unless another is named, draws nothing for 0.3 s, longer than any pause between two of its frames, with `wait_until_still()` to wait until it does;
- `configure(text)` to write the settings and wait until tonish has read them;
- `hide_hud()` to hide the figures in the corner, which change with every run, for a test of how panels look;
- `memory()` for tonish's anonymous memory in kB, `RssAnon`, which holds the faces of the fonts it loads and leaves out the shared memory it draws into;
- `fontconfig(...)` for what a fontconfig tool, such as `fc-list`, answers in the desktop, whose fresh `HOME` has none of your own fonts;
- `msg(...)` for the answer to a `tonish msg` that must succeed, and `run_tonish(...)` for any second tonish, such as one that must fail;
- `wait_for_panels()` to wait until tonish is ready for messages and edits;
- `wait_for_gpu()` to wait until the GPU has taken over both monitors' panels;
- `wait_for_exit()` to wait until tonish has ended, cleanly, or with the status given;
- `end_sway()` to kill sway, as a compositor ends when it crashes, and check that tonish then ends on its own, with 1 and the reason, and without leaving its socket file;
- `click(x, y, button)` to click in the layout's logical pixels, with a button as Linux names it, such as `BTN_RIGHT`;
- `scroll(x, y, pixels, notches)` to move the pointer there and scroll down, or up for a negative amount, by a touchpad's `pixels` or a wheel's `notches`;
- `move(x, y)` to move the pointer without a button, as a hand does: sway tells no surface of a warp;
- `drag(points, seconds)` to press the left button at the first point, move through the others and let go at the last, with the virtual pointer's own motion: sway passes no motion on for its `seat - cursor` commands while a button is held;
- `key(name, shift, control)` to press a key, such as `Escape`, or `f` with Control held, and let it go;
- `holding_shift()`, a `with` block in which Shift is held without a key, as the compositor passes modifiers on, for what the pointer does meanwhile, such as Shift and the wheel;
- `bus_has(name)` for whether a name has an owner on the desktop's session bus.

`Desktop(setup=...)` calls `setup` with the desktop before tonish starts, for what tonish should find as it starts, and the harness has three: `session_bus`, a D-Bus session bus of the desktop's own, which `dbus-daemon` runs, for the tray; `hyprland`, Hyprland's two sockets and the variable that names them, enough for tonish to follow it, every request answered with an empty list; and `stand_in(desktop, name, script)`, a shell script first on tonish's `PATH` in place of a program, such as an `nmcli monitor` that needs no NetworkManager.

The headless sway has no input devices, so it offers clients no pointer or keyboard. The first `click`, `move` or `drag` gives it a pointer with a `VirtualPointer`, a Wayland client in the harness that speaks the wire protocol itself, and `click` then clicks with sway's `seat - cursor` commands. A `VirtualKeyboard` of the same kind joins as sway starts, before tonish, as a real keyboard would be: a keyboard that appears while a popup holds the grab never learns of it. It has the standard evdev keymap, so that a key's number is Linux's own, which tonish reads without a layout; wtype uploads a keymap of its own, which numbers keys in the order it types them.

The module also has `wait_for`, which polls a condition for up to three seconds, `near`, which compares colours with the tolerance that scaling needs, and `clear_of_the_minute`, which, near the turn of the minute, when the clock draws the bar again, waits until it has passed, for a test that counts the bar's draws.

A test that compares runs, such as the CPU against the GPU, or sets up what tonish finds, asks for `desktops` instead: a function that starts one desktop per call, with arguments for tonish and for `Desktop`, such as `desktops("--disable-gpu")` or `desktops(setup=session_bus)`.

The headless sway draws without a GPU, so Mesa's software renderer stands in for one, even on a machine with NVIDIA's driver: tonish's log names it as `llvmpipe`. That is enough to check the shader and the engine's EGL side, but not how fast either is. For that, `Desktop(hardware=True)` has sway composite on this machine's GPU, and tonish then draws on it too, because EGL takes the GPU only from a compositor that shares buffers on it. `timing.py` measures draws there, for the timing tests and [`just bench-desktop`](drawing.md#on-the-gpu-in-a-compositor).

The tests run `target/release/tonish`, which `just desktop` builds first. To test another binary, set `TONISH` to its path.

Tests come in three kinds:

- **Plain tests** are general: what tonish does, such as keeping room for its panels, reloading its settings, quitting on a message. CI runs these.
- **`@pytest.mark.local`** tests are exact: how panels look, down to the pixel. CI leaves them out, so that changing a panel's look needs no round trip through CI.
- **`@pytest.mark.hardware`** tests run on this machine's GPU, which CI has none of: the timing tests, and the one in `test_gpu.py` that ends sway while tonish draws, for a driver such as NVIDIA's, which leaves the GPU's thread stuck. They take half a minute, most of it idling for the cold draws, so they run only when you ask for them with `-m hardware`, and are skipped where sway finds no GPU to composite on. The timing tests' budgets leave room for a GPU busy with other work, such as a game.

Arguments to `just desktop` go to pytest:

```sh
just desktop                                # every test but those on this machine's GPU
just desktop -k redraw                      # those whose name contains "redraw"
just desktop --lf                           # those that failed last time
just desktop -m hardware                    # the tests on this machine's GPU
just desktop -m "not local and not hardware"  # what CI runs
```

When a test fails, the report ends with the last 20 lines of tonish's log for every desktop that still runs, and a screenshot of each is saved as `tests/desktop/out/<test>.png`, or `<test>-<n>.png` when the test has several.

pytest and ruff come through [uv](https://docs.astral.sh/uv/), at the versions in `uv.lock`, both on your machine and in CI. `pyproject.toml` holds their settings.

## Pull requests

A pull request into `main` runs these jobs. The others wait for "Version raised" and don't run if it fails, so that a forgotten `just bump` costs seconds instead of a full run:

| Job | What it checks |
|---|---|
| Version raised | The version is newer than on `main`, except for branches named `fix/*`. |
| Lint | Formatting, clippy and ruff, and that the API documentation and this book build. |
| Build | That `Cargo.lock` is up to date, the tests, then the release build, packaged as it would be released. |
| Desktop | The general desktop tests, in an Arch Linux container with Mesa, a monospace font and foot, with the packaged binary. When they fail, the screenshots are kept as the `desktop-screenshots` artifact. |
