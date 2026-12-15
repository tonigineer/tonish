"""The script that turns the coverage's summary into the table on a pull
request's run and the README's badge, run as CI runs it, on summaries in the
shape of llvm-cov's export."""

import json
import subprocess
import sys
from pathlib import Path, PurePosixPath

import pytest

SCRIPT = Path(__file__).parents[2] / ".github" / "scripts" / "coverage.py"

# Where CI checks the workspace out, as llvm-cov names the files.
CHECKOUT = "/home/runner/work/tonish/tonish"


def lines(covered: int, count: int) -> dict:
    percent = 100 * covered / count if count else 0.0
    return {"count": count, "covered": covered, "percent": percent}


def summary(path: Path, files: dict[str, tuple[int, int]], **extra) -> Path:
    """Writes a summary with the covered lines and all lines of each file,
    named by its path under the checkout unless the path is absolute, and the
    totals summed from them, as llvm-cov sums them."""
    covered = sum(c for c, _ in files.values())
    count = sum(n for _, n in files.values())
    export = {
        "data": [
            {
                "files": [
                    {
                        "filename": str(PurePosixPath(CHECKOUT, name)),
                        "summary": {"lines": lines(c, n)},
                    }
                    for name, (c, n) in files.items()
                ],
                "totals": {"lines": lines(covered, count)},
            }
        ],
        "type": "llvm.coverage.json.export",
        "version": "3.1.0",
        **extra,
    }
    path.write_text(json.dumps(export))
    return path


def run(*args: Path | str) -> str:
    done = subprocess.run(
        [sys.executable, SCRIPT, *map(str, args)],
        capture_output=True,
        text=True,
        check=False,
    )
    # The script's own error, rather than only its exit status.
    assert done.returncode == 0, done.stderr
    return done.stdout


def rows(table: str) -> dict[str, list[str]]:
    """The cells of each row of the table but its head, by the row's name."""
    found = {}
    for line in table.splitlines()[4:]:
        if not line.startswith("|"):
            break
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        found[cells[0]] = cells[1:]
    return found


THIS = {
    "crates/engine/src/app.rs": (40, 100),
    "crates/renderer/src/scene.rs": (851, 1000),
    "crates/tonish/src/main.rs": (900, 1000),
}


def test_a_crate_s_lines_add_up_from_its_files(tmp_path):
    this = summary(
        tmp_path / "this.json",
        {
            "crates/engine/src/app.rs": (3, 4),
            "crates/tonish/src/main.rs": (10, 20),
            "crates/tonish/src/shell/mod.rs": (5, 10),
            "crates/tonish/src/widgets/clock.rs": (0, 30),
        },
    )
    found = rows(run("table", this))
    assert found["tonish"] == ["15 of 60", "25.0%"]
    assert found["engine"] == ["3 of 4", "75.0%"]


def test_a_crate_is_the_folder_after_the_last_crates_wherever_the_workspace_is(
    tmp_path,
):
    this = summary(
        tmp_path / "this.json",
        {"/srv/crates/tonish/crates/engine/src/app.rs": (1, 2)},
    )
    assert list(rows(run("table", this))) == ["engine", "**Total**"]


def test_the_table_shows_each_crate_and_the_total_with_the_change_against_main(
    tmp_path,
):
    this = summary(tmp_path / "this.json", THIS)
    main = summary(
        tmp_path / "main.json",
        {
            "crates/engine/src/app.rs": (40, 100),
            "crates/renderer/src/scene.rs": (860, 1000),
            "crates/tonish/src/main.rs": (880, 1000),
        },
        commit="4b88a59c0ffee",
    )
    assert run("table", this, main) == (
        "### Coverage of the unit tests\n"
        "\n"
        "| Crate | Lines | Coverage | Change against main |\n"
        "| --- | --- | --- | --- |\n"
        "| engine | 40 of 100 | 40.0% | 0.0 |\n"
        "| renderer | 851 of 1,000 | 85.1% | −0.9 |\n"
        "| tonish | 900 of 1,000 | 90.0% | +2.0 |\n"
        "| **Total** | 1,791 of 2,100 | **85.3%** | +0.5 |\n"
        "\n"
        "Against main's figures at 4b88a59. The figures leave out the GPU tests,"
        " the doctests and the desktop tests.\n"
    )


def test_without_main_s_figures_the_table_has_no_change_column(tmp_path):
    table = run("table", summary(tmp_path / "this.json", THIS))
    assert table.splitlines()[2] == "| Crate | Lines | Coverage |"
    assert all(len(cells) == 2 for cells in rows(table).values())
    assert "Main has no figures to compare with" in table


def test_a_crate_main_lacks_shows_as_new(tmp_path):
    this = summary(tmp_path / "this.json", THIS | {"crates/panels/src/lib.rs": (1, 2)})
    main = summary(tmp_path / "main.json", THIS)
    found = rows(run("table", this, main))
    assert found["panels"] == ["1 of 2", "50.0%", "new"]
    assert found["engine"][2] == "0.0"


def test_the_badge_follows_shields_endpoint_schema(tmp_path):
    badge = json.loads(run("badge", summary(tmp_path / "this.json", THIS)))
    assert badge == {
        "schemaVersion": 1,
        "label": "coverage",
        "message": "85.3%",
        "color": "green",
    }


@pytest.mark.parametrize(
    ("covered", "colour"),
    [
        (10000, "brightgreen"),
        (9000, "brightgreen"),
        # 89.96% shows as 90.0%, and takes the colour of what it shows.
        (8996, "brightgreen"),
        (8990, "green"),
        (8000, "green"),
        (7990, "yellowgreen"),
        (7000, "yellowgreen"),
        (6990, "yellow"),
        (6000, "yellow"),
        (5990, "orange"),
        (5000, "orange"),
        (4990, "red"),
        (0, "red"),
    ],
)
def test_the_badge_s_colour_steps_at_90_80_70_60_and_50(tmp_path, covered, colour):
    this = summary(
        tmp_path / "this.json", {"crates/tonish/src/main.rs": (covered, 10000)}
    )
    assert json.loads(run("badge", this))["color"] == colour
