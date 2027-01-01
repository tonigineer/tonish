"""Turns the summary that `just coverage-report` writes into what CI shows.

    python3 .github/scripts/coverage.py table SUMMARY [MAIN]
    python3 .github/scripts/coverage.py badge SUMMARY

`table` prints the line coverage of each crate and the total as Markdown, for
a pull request's run summary, with the change against MAIN, the summary that
main published, where it is given.

`badge` prints the total as the JSON that shields.io draws a badge from
(https://shields.io/badges/endpoint-badge), for the README's, which reads it
from the book's site.

SUMMARY is target/coverage/summary.json, llvm-cov's export as cargo-llvm-cov
writes it with --json --summary-only. Main's copy also has the commit it was
measured at, under "commit", which book.yml adds.

Python's standard library alone, so that CI's runners run it with the python3
they come with.
"""

import json
import sys
from pathlib import Path, PurePosixPath

# The minus sign of typesetting rather than the hyphen, so that a fall is as
# wide as a rise in the table's column.
MINUS = "−"

TOTAL = "Total"

# The badge's colours, each from the percentage it starts at.
COLORS = [(90, "brightgreen"), (75, "green"), (60, "yellow"), (0, "red")]

LEFT_OUT = (
    "The figures leave out the GPU unit tests, the doctests, and the desktop"
    " tests marked local or hardware."
)


def crate(filename: str) -> str:
    """The crate a file is in. llvm-cov names files by their absolute paths,
    so the crate is the folder after the last `crates`, wherever the
    workspace is checked out."""
    parts = PurePosixPath(filename).parts
    found = [at for at, part in enumerate(parts[:-2]) if part == "crates"]
    if not found:
        raise SystemExit(f"{filename} is in no crate under crates/")
    return parts[found[-1] + 1]


def crates(summary: dict) -> dict[str, tuple[int, int]]:
    """The covered lines and all lines of each crate, by name, summed from
    its files, since llvm-cov sums up the whole run alone."""
    lines: dict[str, tuple[int, int]] = {}
    for file in summary["data"][0]["files"]:
        name = crate(file["filename"])
        covered, count = lines.get(name, (0, 0))
        figures = file["summary"]["lines"]
        lines[name] = (covered + figures["covered"], count + figures["count"])
    return dict(sorted(lines.items()))


def total(summary: dict) -> tuple[int, int]:
    figures = summary["data"][0]["totals"]["lines"]
    return figures["covered"], figures["count"]


def percent(covered: int, count: int) -> float:
    return 100 * covered / count if count else 0.0


def change(now: float, before: float) -> str:
    """The change in percentage points, to a tenth, with no sign where it
    rounds to nothing."""
    points = f"{abs(now - before):.1f}"
    if points == "0.0":
        return points
    return ("+" if now > before else MINUS) + points


def cells(row: list[str]) -> str:
    return "| " + " | ".join(row) + " |"


def table(summary: dict, main: dict | None = None) -> str:
    rows = [*crates(summary).items(), (TOTAL, total(summary))]
    before = crates(main) | {TOTAL: total(main)} if main is not None else {}
    head = ["Crate", "Lines", "Coverage"]
    if main is not None:
        head.append("Change against main")
    lines = [
        "### Coverage of the unit and desktop tests",
        "",
        cells(head),
        cells(["---"] * len(head)),
    ]
    for name, (covered, count) in rows:
        figure = percent(covered, count)
        row = [name, f"{covered:,} of {count:,}", f"{figure:.1f}%"]
        if main is not None:
            row.append(
                change(figure, percent(*before[name])) if name in before else "new"
            )
        if name == TOTAL:
            row[0], row[2] = f"**{row[0]}**", f"**{row[2]}**"
        lines.append(cells(row))

    if main is None:
        note = "Main has no figures to compare with, so there is no change column."
    elif "commit" in main:
        note = f"Against main's figures at {main['commit'][:7]}."
    else:
        note = "Against main's figures."
    lines += ["", f"{note} {LEFT_OUT}"]
    return "\n".join(lines) + "\n"


def badge(summary: dict) -> str:
    figure = percent(*total(summary))
    color = next(color for least, color in COLORS if figure >= least)
    return json.dumps(
        {
            "schemaVersion": 1,
            "label": "coverage",
            "message": f"{figure:.1f}%",
            "color": color,
        }
    )


def read(path: str) -> dict:
    return json.loads(Path(path).read_text())


def main() -> None:
    match sys.argv[1:]:
        case ["table", summary]:
            print(table(read(summary)), end="")
        case ["table", summary, on_main]:
            print(table(read(summary), read(on_main)), end="")
        case ["badge", summary]:
            print(badge(read(summary)))
        case _:
            raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
