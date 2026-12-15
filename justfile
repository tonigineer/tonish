set shell := ["bash", "-euo", "pipefail", "-c"]

just := just_executable()

# `grep .` fails on empty input, so that a missing version stops a recipe
# instead of comparing as an empty string.
read_version := "sed -n 's/^version *= *\"\\(.*\\)\"/\\1/p' | grep ."

# Under coverage's instrumentation the GPU tests draw other colours than the
# CPU, and three of them crash with SIGSEGV (seen on 6 December 2026).
coverage_tests := "not test(/^gpu::tests::/)"

# The files that only the tests compile, so that the figures are about the
# code tonish runs. A test module inside a file of code still counts, since
# llvm-cov splits the figures by file.
coverage_ignore := '(^|/)(tests?|testing|fixtures|made_up|stand_in)(\.rs|/)'

[doc("List the recipes.")]
default:
    @just --list --unsorted

# ── Develop ───────────────────────────────────────────────────────────────────

[doc("Build and run tonish.")]
[group("develop")]
run *args:
    cargo run --release -- {{ args }}

[doc("Build the workspace.")]
[group("develop")]
build *args:
    cargo build --workspace {{ args }}

# A copy of the release build rather than `cargo install`, so that installing
# right after `just desktop` compiles nothing, and the binary goes to
# ~/.local/bin, the user's place for programs in the XDG layout, instead of
# ~/.cargo/bin.
[doc("Install tonish to DIR, or ~/.local/bin.")]
[group("develop")]
install dir="":
    cargo build --release --locked -p tonish
    install -Dm755 target/release/tonish "{{ if dir == "" { home_directory() / ".local" / "bin" } else { dir } }}/tonish"

[doc("Format the Rust and Python code.")]
[group("develop")]
fmt:
    cargo fmt --all
    uv run ruff format

[doc("Copy icons NAMES into assets/icons/FOLDER.")]
[group("develop")]
[positional-arguments]
fetch-icons folder +names:
    uv run python assets/icons/fetch.py "$@"

[doc("Remove what building and testing left.")]
[group("develop")]
clean:
    cargo clean
    rm -rf tests/desktop/out book/build .venv .pytest_cache .ruff_cache

# ── Check ─────────────────────────────────────────────────────────────────────

[doc("Check formatting, clippy and ruff.")]
[group("check")]
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --release -- -D warnings
    uv run ruff format --check
    uv run ruff check

[doc("Run the unit tests and the doctests.")]
[group("check")]
test:
    cargo nextest run --workspace --release --no-tests=pass
    cargo test --workspace --release --doc

[doc("Lint, then test.")]
[group("check")]
check: lint test

[doc("Run the desktop tests; ARGS go to pytest.")]
[group("check")]
[positional-arguments]
desktop *args:
    cargo build --release -p tonish
    uv run pytest "$@"

[doc("Check, then run the desktop tests.")]
[group("check")]
check-all: check desktop

# Without a format, cargo-llvm-cov prints a line per file and the total, as
# --summary-only would; that flag can't go with --open, so it is left out.
[doc("Measure the unit tests' coverage; ARGS go to cargo-llvm-cov.")]
[group("check")]
[positional-arguments]
coverage *args:
    cargo llvm-cov nextest --workspace --release --no-tests=pass -E '{{ coverage_tests }}' \
        --ignore-filename-regex '{{ coverage_ignore }}' "$@"

# One run, and three reports from its data: lcov for Codecov, the summary
# for a pull request's table and the badge, and the HTML for the book's site.
# The folder is emptied first, so that the report keeps no page of a file
# that is gone. A run with --no-report cleans nothing, so that runs can be
# merged: without the clean, the report also counts the profiles and the
# binaries of earlier runs, of other commits too, and their lines with them.
[doc("Write the coverage reports to target/coverage.")]
[group("check")]
coverage-report:
    rm -rf target/coverage
    mkdir -p target/coverage
    cargo llvm-cov clean --workspace
    cargo llvm-cov nextest --workspace --release --no-tests=pass -E '{{ coverage_tests }}' --no-report
    cargo llvm-cov report --release --ignore-filename-regex '{{ coverage_ignore }}' \
        --lcov --output-path target/coverage/lcov.info
    cargo llvm-cov report --release --ignore-filename-regex '{{ coverage_ignore }}' \
        --json --summary-only --output-path target/coverage/summary.json
    cargo llvm-cov report --release --ignore-filename-regex '{{ coverage_ignore }}' \
        --html --output-dir target/coverage

# ── Bench ─────────────────────────────────────────────────────────────────────

[doc("Benchmark drawing; FILTER picks cases.")]
[group("bench")]
bench filter="":
    cargo bench -p renderer --bench draw -- {{ filter }}

[doc("Time drawing on this machine's GPU.")]
[group("bench")]
[positional-arguments]
bench-desktop *args:
    cargo build --release -p tonish
    uv run python tests/desktop/bench.py "$@"

[doc("Benchmark and save it as baseline NAME.")]
[group("bench")]
bench-save name="before":
    cargo bench -p renderer --bench draw -- --save-baseline {{ name }}

[doc("Benchmark against baseline NAME.")]
[group("bench")]
bench-compare name="before":
    cargo bench -p renderer --bench draw -- --baseline {{ name }}

# ── Docs ──────────────────────────────────────────────────────────────────────

# Private items too, because most of the engine is private and that is the
# part a developer reads the API documentation for.
[doc("Build the API documentation.")]
[group("docs")]
doc *args:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items {{ args }}

[doc("Build the book with the API documentation.")]
[group("docs")]
book: doc
    mdbook build book
    rm -rf book/build/api
    cp -r target/doc book/build/api

[doc("Serve the book, rebuilt as it changes.")]
[group("docs")]
book-serve:
    mdbook serve book --open

# ── Release ───────────────────────────────────────────────────────────────────

[doc("Print the version, or the one at REF.")]
[group("release")]
version ref="":
    @{{ if ref == "" { "cat Cargo.toml" } else { "git show " + ref + ":Cargo.toml" } }} | {{ read_version }}

[doc("Raise major, minor or patch, or set X.Y.Z.")]
[group("release")]
[no-exit-message]
[script("bash", "-euo", "pipefail")]
bump level:
    old=$({{ just }} version)
    IFS=. read -r x y z <<< "${old%%[-+]*}"
    case {{ level }} in
        major) new=$((x + 1)).0.0 ;;
        minor) new=$x.$((y + 1)).0 ;;
        patch) new=$x.$y.$((z + 1)) ;;
        *) new={{ level }} ;;
    esac
    {{ just }} _newer "$old" "$new"
    sed -i "s/^version *= *\".*\"/version = \"$new\"/" Cargo.toml
    cargo update --workspace --quiet

[doc("Check the version is newer than at REF.")]
[group("release")]
[no-exit-message]
version-check ref="origin/main":
    @old=$({{ just }} version {{ ref }}) && new=$({{ just }} version) && {{ just }} _newer "$old" "$new"

# sort -V puts a pre-release such as 1.0.0-rc.1 after 1.0.0, so this would
# pass 1.0.0 to 1.0.0-rc.1 as a raise: it holds for plain X.Y.Z alone.
[private]
[no-exit-message]
_newer old new:
    @[ "{{ old }}" != "{{ new }}" ] && [ "$(printf '%s\n' {{ old }} {{ new }} | sort -V | tail -n 1)" = "{{ new }}" ] \
        || { echo "{{ new }} is not newer than {{ old }}" >&2; exit 1; }
    @echo "{{ old }} -> {{ new }}"
