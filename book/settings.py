"""Puts the shipped settings file on the book's page "Every setting".

mdBook runs this as a preprocessor, in the book's folder: it writes its
context and the book as JSON to stdin and takes the book back from stdout.
Every table of settings gets a heading and a code block of its own, since
mdBook's search finds a page by its headings, and a link leads to one.
"""

import json
import re
import sys
from pathlib import Path

SETTINGS = Path(__file__).resolve().parent.parent / "assets/default-config.luau"
MARKER = "{{settings}}"

OPENS = re.compile(r"    (\w+) = \{$")
CLOSES = "    },"


class Uncut(Exception):
    """The settings file has a shape this script can't cut into tables."""


def sections(text):
    """Cuts the file into pairs of a heading and its lines, which joined are
    the file again. What follows the last table has no heading."""
    cut = []
    lead = []
    table = None
    for number, line in enumerate(text.splitlines(), 1):
        opens = OPENS.match(line)
        if table is not None:
            if opens:
                raise Uncut(f"line {number} opens a table inside {table}")
            lead.append(line)
            if line == CLOSES:
                cut.append((table, lead))
                lead, table = [], None
        elif opens:
            table = opens[1]
            alone, own = split_lead(lead)
            if alone:
                cut.append(("General", alone))
            lead = [*own, line]
        elif line == CLOSES:
            raise Uncut(f"line {number} closes a table that none opened")
        else:
            lead.append(line)
    if table is not None:
        raise Uncut(f"the table {table} never closes")
    if not any(heading != "General" for heading, _ in cut):
        raise Uncut("there is no table in it")
    cut.append((None, lead))
    return cut


def split_lead(lines):
    """Splits what stands before a table into the settings that stand alone
    and the comment that belongs to the table."""
    for at in range(len(lines), 0, -1):
        line = lines[at - 1].strip()
        if line and not line.startswith("--"):
            return lines[:at], lines[at:]
    return [], lines


def page(text):
    """The settings file as the Markdown of its page."""
    parts = []
    for heading, lines in sections(text):
        if heading:
            parts.append(f"## {heading}")
        block = "\n".join(lines).strip("\n")
        if block:
            parts.append(f"```lua\n{block}\n```")
    return "\n\n".join(parts)


def fill(items, markdown):
    """Replaces the marker in every chapter, and returns how often."""
    filled = 0
    for item in items:
        # Separators and the titles of parts are items too.
        if not isinstance(item, dict) or "Chapter" not in item:
            continue
        chapter = item["Chapter"]
        filled += chapter["content"].count(MARKER)
        chapter["content"] = chapter["content"].replace(MARKER, markdown)
        filled += fill(chapter["sub_items"], markdown)
    return filled


def main():
    # mdBook asks first whether a renderer is supported. Every one is.
    if sys.argv[1:2] == ["supports"]:
        return
    _, book = json.load(sys.stdin)
    try:
        markdown = page(SETTINGS.read_text(encoding="utf-8"))
    except (OSError, Uncut) as error:
        sys.exit(f"{SETTINGS}: {error}")
    if not fill(book["items"], markdown):
        sys.exit(f"no page of the book holds {MARKER}")
    json.dump(book, sys.stdout)


if __name__ == "__main__":
    main()
