# tonish's principles

craft's twelve principles, where each shows in tonish, and the principles only tonish has. The book's [conventions](../book/src/developing/conventions.md) win where they say more.

## craft's twelve

1. **Layers keep to themselves.** renderer ← engine ← tonish; only `crates/engine` speaks Wayland and EGL, through the `App` trait. A widget never reaches into `engine::wayland`; it asks the shell, which asks the engine.
2. **Every fact has one home.** Settings live in `config/` and are written again in `assets/default-config.luau` and `assets/tonish.d.luau`, tied by the tests in the profile's **Twins**. The README's shared words live in `README.md` alone, included by the book.
3. **Modules by part, recipes by kind.** A folder per widget in `widgets/`, a file per area in `settings/areas/`, a file per app in `theme/apps/`, a file per shape in `shapes/`; tests by topic in `shell/tests/` and `settings/tests/`. The recipes are in the profile.
4. **Correct first, fast second, both measured.** The CPU rasteriser's fast path changes no byte (`solid_and_empty_stretches_change_no_pixel`); speed claims come from `just bench` or `just bench-desktop`, and the comments carry the machine (an i9-13900K) and the numbers.
5. **Nothing costs anything at rest.** `App::to_redraw` draws only what changed; widgets with a panel start nothing until opened (`every_widget_with_a_panel_is_unheld_and_starts_nothing`); Hyprland's events, inotify and D-Bus wake tonish, not timers. An animation asks for frames only while it moves.
6. **Degrade, don't die.** A broken settings file keeps the last good settings and names the line (`broken_luau_is_an_error_naming_its_line`); a failed GPU falls back to the CPU on new surfaces; a missing Hyprland, inotify or service leaves its widget doing less. Logging by `conventions.md`'s levels, fixed messages with fields.
7. **Testable without the world.** Stand-ins (`hyprland::Answering`, `widgets::sound::stand_in`) keep unit tests off the real system; the desktop tests cover only what a real compositor shows, in a headless sway.
8. **Facts from their sources.** Workarounds name the program and version they answer to, as `fonts::monospaced` names kitty 0.51's `all_fonts_map`. Sources are in the profile.
9. **The user's own setup.** Settings are checked with their ranges in `config/check.rs`, and every error names the setting; a saved settings file applies at once; files go to the XDG folders (`xdg.rs`), the binary to `~/.local/bin`.
10. **Names and words.** One name in the code, `tonish.d.luau`, the settings window and the book (Auto-hide is `bar.hide` everywhere). British spelling in prose; sizes in tonish's pixels, times in seconds, stated in the shipped settings.
11. **Comments, docs and history.** `conventions.md` "Comments" and "The book": why, never what; the book changes with the code, in a commit of its own on the same branch.
12. **Dependencies and unsafe code.** Each dependency in `Cargo.toml` has its reason in a comment (`ab_glyph` over fontdue, with the measurement); the engine's FFI to EGL and GLES is the unsafe code, kept in `crates/engine`.

## tonish's own

- **The GPU draws what the CPU draws.** To within 2 per channel, `the_gpu_draws_what_the_cpu_draws`; `signed_distance` in `gpu/shape.frag` and `Sdf::distance` change together.
- **A surface EGL has drawn into never gets a shared-memory buffer again.** Compositors with explicit sync end the connection for it (`drawing.md`, "The GPU's thread").
- **Colour channels are `u8`.** `u16` or `f32` only for the maths in between.
- **Every widget fits every bar.** Across a thin bar and down a side, larger at a larger scale (`every_widget_fits_across_a_thin_bar_and_one_down_a_side`, `every_widget_is_longer_at_a_larger_scale`).
- **A settings file that read before still reads.** A minor raise adds settings; it never breaks a file users already have.
- **Motion follows the state it shows.** What an animation draws at each frame comes from where the moving thing is at that frame, not from where it is headed, so colours and shapes move together.
