# Conventions

## Comments

Comments are for the developers who will change the code later, not for the reader of the moment and not for the user. The rules apply to every comment: doc comments, inline comments, and comments in the justfile, the workflows and scripts.

- Say why something is done the way it is, never what it does: the code already says that.
- Leave out what the names, the types or the code make obvious. A comment that only restates them goes, and so does commented-out code.
- Keep a comment for a non-obvious constraint, a trap, a rejected alternative, or a reason found outside the code, such as a spec, a compositor's behaviour or a measurement.
- Describe the code as it is, never the change that made it so, with words such as "now" or "no longer": history belongs in git.
- Write plain prose, in full sentences.
- Section headers, `// ── Name ───…` in the file's own comment syntax, with the name in sentence case and `─` (U+2500) to column 80, group long files. They are the one kind of "what" comment that stays.

Some comments are for users instead, and the rules above don't apply to them:
- the doc comments that clap turns into `--help`;
- the `[doc(...)]` attributes in the justfile;
- the comments in `assets/default-config.luau` and `assets/tonish.d.luau`.

## Logging

Log with `tracing`'s macros, never `println!` or `eprintln!`. The exceptions are the fatal error that `main` prints, and everything `tonish msg` prints: a user reads those in the terminal.

| Level | For |
|---|---|
| `error` | Something tonish needs failed, and a panel is wrong or missing until it recovers. |
| `warn` | Something the user did or the system lacks, which tonish works around, such as a broken settings file or no inotify. |
| `info` | What happens once or rarely: starting, settings, monitors, the socket, the GPU, shutting down. A normal run stays a screenful at this level. |
| `debug` | Every event: draws with their timing, messages, file changes. |

Keep the message a fixed text, and put what varies in fields, as in `info!(monitor = %name, "monitor added")`, so that a message can be searched for. An error's own text goes at the end of the message. Use `%` for text and `?` for everything else.

## Code

- Colour channels are stored as `u8`. Use `u16` or `f32` only for the maths in between.
- A new shape gets its own file in `crates/renderer/src/shapes/`, and joins the every-shape tests in `shapes/mod.rs`. It implements `inside`, and `hole` if it is hollow, unless it is always small, and `sdf`. See [Adding a shape](drawing.md#adding-a-shape).
- The CPU rasteriser must not change a byte of its output for the sake of speed. `solid_and_empty_stretches_change_no_pixel` compares it with a plain per-pixel reference, and `just bench` measures it. See [The CPU rasteriser](drawing.md#the-cpu-rasteriser).
- The GPU draws what the CPU rasteriser draws, to within 2 per channel: `the_gpu_draws_what_the_cpu_draws` compares them. `signed_distance` in `gpu/shape.frag` and `Sdf::distance` are one function, written twice, and change together. See [The GPU](drawing.md#the-gpu).
- A surface that EGL has drawn into never gets a shared-memory buffer again: compositors with explicit sync end the connection for it. The GPU shows what the CPU draws as a texture instead, and a failed GPU gets new surfaces. See [The GPU's thread](drawing.md#the-gpus-thread).
- A setting changes in `config/`, `assets/default-config.luau` and `assets/tonish.d.luau` together: the shipped file sets every setting, and the types name every setting and constant, which `the_shipped_file_sets_every_setting` and `the_types_name_every_setting_and_constant` check. Run `luau-lsp analyze --platform standard --definitions @tonish=assets/tonish.d.luau assets/default-config.luau` after a change to either file.

## The book

A change to anything this book describes updates the book in the same change: the command line, messages, settings, logging, recipes, CI or the release flow.

The pages under Using tonish are a guide for people who only use tonish, and stay short: a widget's page has at most 200 words, any other at most 600. The pages under Reference are for looking one thing up. A detail goes to the first of these that fits:

1. **A regular user needs it to use the thing:** its guide page, in a sentence. Where the page is full, something less needed goes.
2. **It says what a setting does, takes or needs:** the setting's comment in `assets/default-config.luau`, in a sentence or two. `book/settings.py` makes the page [Every setting](../reference/settings.md) from that file, so nothing is written twice.
3. **It says what a message does or answers:** the message's row in [Messages and command line](../reference/messages.md).
4. **It says what to do when something is missing or wrong:** [When something is wrong](../using/troubleshooting.md).
5. **It says how tonish works inside, and a developer needs it:** the page here that covers it.
6. **Otherwise** it is left out. Git and the code keep it.

A new widget gets a page in `book/src/using/widgets/`, a line in `widgets.md` and one in `SUMMARY.md`. A page or a heading that goes, or changes its name, gets a line in `[output.html.redirect]` in `book/book.toml`, so that old links still lead somewhere. `tests/scripts/test_book.py` holds the limits, a page for every widget, a row for every message, and every link and old address.

The words the README and the book both show live in `README.md` alone, between the anchors `compositors`, `install` and `start`, and the book includes them with `{{#include}}`. They hold no links, since the README's links have to be the site's addresses and the book's have to be relative. mdBook builds the book without complaint when an anchor is missing, which the same tests catch.
