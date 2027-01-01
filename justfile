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

# Where the desktop tests' tonish writes its profiles, in the folder that
# `cargo llvm-cov report` reads. %4m pools each binary's profiles into four
# files that the processes merge into as they end, rather than a file of
# 1.5 MB for each of the 500 processes a run starts (%p), which a process
# whose id came again, as ids do in a fresh container, would overwrite.
coverage_profiles := "target/llvm-cov-target/tonish-desktop-%4m.profraw"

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

# Without a format, cargo-llvm-cov prints a line per file and the total.
# --summary-only, which looks as if it asked for that, goes only with --json,
# --lcov or --cobertura.
[doc("Measure the unit tests' coverage; ARGS go to cargo-llvm-cov.")]
[group("check")]
[positional-arguments]
coverage *args:
    cargo llvm-cov nextest --workspace --release --no-tests=pass -E '{{ coverage_tests }}' \
        --ignore-filename-regex '{{ coverage_ignore }}' "$@"

# Three recipes rather than one, since CI runs the desktop tests in a
# container of their own, between the other two.
[doc("Measure the unit and desktop tests' coverage.")]
[group("check")]
coverage-all: coverage-tests coverage-desktop coverage-report
    cargo llvm-cov report --release --ignore-filename-regex '{{ coverage_ignore }}'

# A run with --no-report cleans nothing, so that runs can be merged: without
# the clean, the report also counts the profiles and the binaries of earlier
# runs, of other commits too, and their lines with them. `cargo llvm-cov run`
# builds tonish instrumented into the folder the report reads, beside the
# test binaries, compiling only what the tests didn't need; it runs what it
# builds, so it asks for the version alone.
[doc("Run the unit tests for coverage, and build tonish for the desktop tests.")]
[group("check")]
coverage-tests:
    cargo llvm-cov clean --workspace
    cargo llvm-cov nextest --workspace --release --no-tests=pass -E '{{ coverage_tests }}' --no-report
    cargo llvm-cov run --release --no-report -p tonish -- --version

# The tests that failed run once more, since the instrumentation slows every
# draw, and on a loaded machine a timing test can miss by a frame: the about
# area's graphs drew 11 times in 2 s where their test wants 12. A flake would
# turn the Coverage job red and, on main, hold back the new report. A test
# that fails again still fails the recipe, and CI's Desktop job, which gates
# the tests, runs them once. The second run finds the failures in pytest's
# cache, which lives in the checkout and so in the container's mount too, and
# its tonish merges into the same pooled profiles. Only status 1, pytest's
# for failed tests, runs them again: an interrupt is meant to stop, and a
# wrong option or a selection of no tests would only fail again. conftest.py
# exits with 1 too when tonish isn't built, and the second run then ends with
# the same message.
[doc("Run the desktop tests for coverage, and the failed ones again; ARGS go to pytest.")]
[group("check")]
[positional-arguments]
[script("bash", "-euo", "pipefail")]
coverage-desktop *args:
    export TONISH='{{ justfile_directory() / "target/llvm-cov-target/release/tonish" }}'
    export LLVM_PROFILE_FILE='{{ justfile_directory() / coverage_profiles }}'
    status=0
    uv run pytest "$@" || status=$?
    [ "$status" -eq 1 ] || exit "$status"
    echo "Running the failed tests once more" >&2
    uv run pytest --last-failed "$@"

# Two reports from the profiles the runs left: the summary for a pull
# request's table and the README's badge, and the HTML for the book's site.
# The folder is emptied first, so that the report keeps no page of a file that
# is gone. cargo-llvm-cov merges every profile again for each report, and the
# unit tests leave one for each of their 3000 processes. The first report's
# merge therefore takes their place, under a profile's name, so that the
# second has one file to read and a later run's profiles still add to it.
[doc("Write the coverage reports to target/coverage.")]
[group("check")]
coverage-report:
    rm -rf target/coverage
    mkdir -p target/coverage
    cargo llvm-cov report --release --ignore-filename-regex '{{ coverage_ignore }}' \
        --json --summary-only --output-path target/coverage/summary.json
    mv target/llvm-cov-target/*.profdata target/llvm-cov-target/merged.profraw
    find target/llvm-cov-target -maxdepth 1 -name '*.profraw' ! -name merged.profraw -delete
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
