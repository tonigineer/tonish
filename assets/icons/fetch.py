"""Copy drawings of one of the icon sets here from its Iconify package.

    uv run python assets/icons/fetch.py FOLDER NAME...

writes FOLDER/NAME.svg for each NAME, from the package and version that the
README's table gives for FOLDER, so that a set gains a drawing at the version
its others came from. A drawing that holds anything resvg could fetch or run,
or anything but shapes, paints and masks, is refused rather than cleaned, so
that every drawing here is the package's own but for its `style` attributes.
"""

import json
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).parent

# Gradients and clip paths are paints and masks as the others are, so they
# pass, though none of the drawings tonish uses has one.
ALLOWED = {
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "mask",
    "clipPath",
    "linearGradient",
    "radialGradient",
    "stop",
}


def package(folder: str) -> tuple[str, str]:
    """The package and its version, from the row of the README's table that
    names `folder`, which is where they are written down for the licences."""
    readme = (HERE / "README.md").read_text()
    for row in readme.splitlines():
        cells = [c.strip() for c in row.split("|")]
        if len(cells) > 2 and cells[2] == f"`{folder}`":
            found = re.search(r"`(@iconify-json/[a-z0-9-]+)` ([0-9.]+)", row)
            if found:
                return found[1], found[2]
    raise SystemExit(f"README.md names no package for the folder {folder}")


def drawing(icons: dict, name: str) -> dict:
    if name in icons["icons"]:
        return icons["icons"][name]
    alias = icons.get("aliases", {}).get(name)
    if alias is None:
        raise SystemExit(f"the package has no drawing {name}")
    # A turned or mirrored alias would need its transform written out,
    # which none of the drawings tonish uses has needed.
    if set(alias) - {"parent"}:
        raise SystemExit(f"{name} is {alias['parent']} turned or mirrored")
    return icons["icons"][alias["parent"]]


def cleaned(name: str, body: str) -> str:
    # A style attribute could hold anything CSS can. The only one in the
    # sets' drawings is IconPark's mask-type, and the sets were chosen as
    # they look without it.
    body = re.sub(r'\sstyle="[^"]*"', "", body)
    try:
        root = ET.fromstring(f'<svg xmlns="http://www.w3.org/2000/svg">{body}</svg>')
    except ET.ParseError as error:
        raise SystemExit(f"{name} is no SVG resvg reads: {error}") from error
    ids = {el.get("id") for el in root.iter() if el.get("id")}
    for el in root.iter():
        tag = el.tag.split("}")[-1]
        if tag not in ALLOWED:
            raise SystemExit(f"{name} has a <{tag}>")
        for attribute, value in el.attrib.items():
            attribute = attribute.split("}")[-1]
            if attribute.startswith("on"):
                raise SystemExit(f"{name} has an {attribute} handler")
            if attribute == "href" and not (value[:1] == "#" and value[1:] in ids):
                raise SystemExit(f"{name} links to {value}")
            for target in re.findall(r"url\(\s*([^)]*?)\s*\)", value):
                if not target.startswith("#") or target[1:] not in ids:
                    raise SystemExit(f"{name} links to {target}")
    return body


def main() -> None:
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    folder, names = sys.argv[1], sys.argv[2:]
    if not (HERE / folder).is_dir():
        raise SystemExit(f"there is no set in assets/icons/{folder}")
    name, version = package(folder)
    url = f"https://cdn.jsdelivr.net/npm/{name}@{version}/icons.json"
    with urllib.request.urlopen(url) as response:
        icons = json.load(response)
    for icon in names:
        found = drawing(icons, icon)
        width = found.get("width", icons.get("width", 16))
        height = found.get("height", icons.get("height", 16))
        body = cleaned(icon, found["body"])
        svg = (
            '<svg xmlns="http://www.w3.org/2000/svg" '
            f'viewBox="0 0 {width} {height}">{body}</svg>\n'
        )
        (HERE / folder / f"{icon}.svg").write_text(svg)
        print(f"{folder}/{icon}.svg")


if __name__ == "__main__":
    main()
