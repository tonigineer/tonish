"""The book: the page of every setting, made by the preprocessor that mdBook
runs, and the pages' lengths, rows and links, read from their Markdown.

None of it needs mdBook, which CI's container for these tests lacks: the
preprocessor is run as mdBook runs it, and a page's addresses are worked out
here as mdBook makes them."""

import json
import re
import shutil
import subprocess
import sys
import tomllib
from functools import cache
from pathlib import Path, PurePosixPath
from posixpath import normpath

import pytest

ROOT = Path(__file__).parents[2]
BOOK = ROOT / "book"
SRC = BOOK / "src"
SHIPPED = ROOT / "assets" / "default-config.luau"
SITE = "https://tonigineer.github.io/tonish/"

# What `just book` and CI put beside the pages, so no page here makes them.
BESIDE = ("api/", "coverage/")

# The limits that conventions.md gives, in words.
WIDGET_PAGE = 200
GUIDE_PAGE = 600

# The user pages' headings before the guide and the reference replaced them,
# which links and bookmarks out there still hold.
OLD_ADDRESSES = {
    "using/installing.html": """
        from-a-release from-source starting-it-with-your-session
    """,
    "using/running.html": """
        one-per-session a-new-build ending-it the-gpu messages
        the-figures-in-the-corner environment exit-codes
    """,
    "using/logging.html": "more-or-less",
    "using/app-colours.html": """
        switching-an-app-on what-tonish-changes
        gtk-and-the-desktops-light-or-dark hyprland kitty yazi-and-lazygit
        neovim vesktop zed code zen spicetify libreoffice luciole
        switching-an-app-off writing-them-again how-the-colours-are-made
    """,
    "using/settings.html": """
        settings-for-each-monitor completion-in-your-editor the-settings
        the-colours the-bars-widgets a-widgets-own-look hovers
        zooming-a-graph icons badges-on-the-icons the-clock the-month the-os
        the-traffic the-system-and-the-gpu the-disks the-launcher apps
        open-windows sums commands-after-a- the-command-line-after-a-
        from-a-key the-sound a-ceiling-for-a-loud-device the-indicator
        the-video the-recommendations where-a-video-was-left fullscreen
        how-a-video-loads the-player the-brightness the-network
        the-connection the-vpn tailscale where-it-comes-from bluetooth
        the-power-menu staying-awake the-battery the-power-mode
        the-nzxt-cooler the-nzxt-modes the-game-mode the-tray the-updates
        the-notifications the-workspaces the-layout hyprlands-windows
        hiding-the-bar panels the-shadow changing-settings-in-tonish
        the-wallpaper-in-the-pictures how-the-controls-look
        how-the-icons-look the-drawing-part the-about-area profiles
        changes-apply-when-you-save what-counts-as-broken another-file
    """,
}


def chapter(content: str, *nested: dict) -> dict:
    return {"Chapter": {"content": content, "sub_items": list(nested)}}


def preprocess(book: Path, *items) -> subprocess.CompletedProcess:
    """Runs the folder's preprocessor on a book of these items, as mdBook
    does."""
    return subprocess.run(
        [sys.executable, "settings.py"],
        cwd=book,
        input=json.dumps([{}, {"items": items}]),
        capture_output=True,
        text=True,
        check=False,
    )


@cache
def every_setting() -> str:
    """The page of every setting, with the settings in it."""
    page = (SRC / "reference/settings.md").read_text()
    done = preprocess(BOOK, chapter(page))
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)["items"][0]["Chapter"]["content"]


def text_of(page: str) -> str:
    """A page's Markdown as mdBook renders it: with the README's parts and
    the settings in it."""
    if page == "reference/settings.md":
        return every_setting()
    path = SRC / page

    def included(found: re.Match) -> str:
        source = (path.parent / found[1]).read_text()
        part = re.search(
            rf"ANCHOR: {found[2]} -->\n(.*?)<!-- ANCHOR_END: {found[2]}",
            source,
            re.DOTALL,
        )
        assert part, f"{page} includes a part {found[1]} doesn't have: {found[2]}"
        return part[1]

    return re.sub(r"\{\{#include ([^:}]+):(\w+)\}\}", included, path.read_text())


def prose(markdown: str) -> str:
    """The Markdown without its code blocks, where # starts a comment."""
    return re.sub(r"^ *```.*?^ *```$", "", markdown, flags=re.DOTALL | re.MULTILINE)


@cache
def anchors(page: str) -> set[str]:
    """The ids mdBook gives a page's headings."""
    ids: list[str] = []
    for heading in re.findall(r"^#+ (.+)$", prose(text_of(page)), re.MULTILINE):
        words = re.sub(r"[^\w\s-]", "", heading.strip().lower())
        plain = re.sub(r"\s", "-", words)
        again = sum(1 for known in ids if re.fullmatch(rf"{plain}(-\d+)?", known))
        ids.append(f"{plain}-{again}" if again else plain)
    return set(ids)


def links(markdown: str) -> list[str]:
    return re.findall(r"\]\(([^)\s]+)\)", prose(markdown))


def pages() -> list[str]:
    return sorted(p.relative_to(SRC).as_posix() for p in SRC.rglob("*.md"))


def missing(address: str) -> str | None:
    """What is wrong with an address in the built book, such as
    `using/keys.html#bind-a-key`, if anything is."""
    path, _, anchor = address.partition("#")
    if path.startswith(BESIDE):
        return None
    page = re.sub(r"\.html$", ".md", path or "introduction.md")
    if page not in pages():
        return f"{address}: no such page"
    if anchor and anchor not in anchors(page):
        return f"{address}: no such heading"
    return None


def relative(page: str, target: str) -> str:
    """The address a link on a page leads to, from the book's root."""
    path, hash_, anchor = target.partition("#")
    joined = normpath(PurePosixPath(page).parent / path) if path else page
    return f"{joined}{hash_}{anchor}"


def redirects() -> dict[str, str]:
    """Where the book sends each old address, both from its root."""
    config = tomllib.loads((BOOK / "book.toml").read_text())
    return {
        old.lstrip("/"): relative(old.lstrip("/"), new)
        for old, new in config["output"]["html"]["redirect"].items()
    }


def rows(markdown: str) -> list[list[str]]:
    """The cells of every row of the tables."""
    return [
        [cell.strip() for cell in line.strip("|").split("|")]
        for line in markdown.splitlines()
        if line.startswith("|")
    ]


def spacers() -> list[str]:
    source = (ROOT / "crates/tonish/src/widgets/mod.rs").read_text()
    names = re.search(r"const SPACERS: [^=]+= \[(.*?)\];", source, re.DOTALL)
    return re.findall(r'"(\w+)"', names[1])


def widgets() -> dict[str, str]:
    """The title of every widget that `KINDS` names, by its name. The
    spacers, which it names through `SPACERS`, have no page."""
    source = (ROOT / "crates/tonish/src/widgets/mod.rs").read_text()
    kinds = re.search(
        r"const KINDS: \[Kind; (\d+)\] = \[(.*?)^\];", source, re.DOTALL | re.MULTILINE
    )
    found = dict(re.findall(r'name: "(\w+)",\s*title: "([^"]+)"', kinds[2]))
    assert len(found) + len(spacers()) == int(kinds[1]), "KINDS is read wrongly"
    return found


def kebab(variant: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "-", variant).lower()


def enum(source: str, name: str) -> str:
    return re.search(
        rf"^pub enum {name} \{{\n(.*?)^\}}", source, re.DOTALL | re.MULTILINE
    )[1]


def messages() -> dict[str, list[str]]:
    """The actions each message of `ipc.rs` takes that `--help` shows, by
    the message's name."""
    source = (ROOT / "crates/tonish/src/ipc.rs").read_text()
    found = {}
    for variant, fields in re.findall(
        r"^    ([A-Z]\w*)(?:,| \{\n(.*?)^    \},)$",
        enum(source, "Message"),
        re.DOTALL | re.MULTILINE,
    ):
        action = re.search(r"action: (\w+),", fields)
        actions = enum(source, action[1]) if action else ""
        actions = re.sub(r"#\[value\(hide = true\)\]\s*\w+,", "", actions)
        found[kebab(variant)] = [
            kebab(a) for a in re.findall(r"^    ([A-Z]\w*),$", actions, re.MULTILINE)
        ]
    return found


def message_rows() -> dict[str, tuple[bool, str]]:
    """Whether a message's row has the mark of a panel, and its text, by the
    message's name."""
    page = text_of("reference/messages.md")
    table = page.split("## Messages\n")[1].split("\n## ")[0]
    return {
        row[0].strip("`").split()[0]: (row[1] == "✓", row[2]) for row in rows(table)[2:]
    }


# ── The page of every setting ────────────────────────────────────────────────


def test_every_setting_shows_the_whole_shipped_file_in_its_order():
    blocks = re.findall(
        r"^```lua\n(.*?)^```$", every_setting(), re.DOTALL | re.MULTILINE
    )
    shown = [line for line in "".join(blocks).splitlines() if line.strip()]
    shipped = [line for line in SHIPPED.read_text().splitlines() if line.strip()]
    assert shown == shipped


def test_every_table_of_the_file_has_a_heading():
    tables = re.findall(r"^    (\w+) = \{", SHIPPED.read_text(), re.MULTILINE)
    under = re.findall(
        r"^## (\w+)\n\n```lua\n(.*?)^```$", every_setting(), re.DOTALL | re.MULTILINE
    )
    assert [name for name, _ in under if name != "General"] == tables
    for name, block in under:
        if name != "General":
            assert f"\n    {name} = {{\n" in f"\n{block}", name


def test_the_settings_reach_a_page_nested_in_another():
    done = preprocess(
        BOOK, "Separator", chapter("outer", chapter("before {{settings}} after"))
    )
    assert done.returncode == 0, done.stderr
    separator, outer = json.loads(done.stdout)["items"]
    assert separator == "Separator"
    assert outer["Chapter"]["content"] == "outer"
    nested = outer["Chapter"]["sub_items"][0]["Chapter"]["content"]
    assert nested.startswith("before ## General\n")
    assert nested.endswith("``` after")


def test_a_book_without_a_place_for_the_settings_fails_the_build():
    done = preprocess(BOOK, chapter("no marker"))
    assert done.returncode != 0
    assert "{{settings}}" in done.stderr


@pytest.mark.parametrize(
    ("file", "complaint"),
    [
        ("return {\n    bar = {\n", "the table bar never closes"),
        ("    bar = {\n    font = {\n    },\n", "line 2 opens a table inside bar"),
        ("    bar = {\n    },\n    },\n", "line 3 closes a table that none opened"),
        ("return {}\n", "there is no table in it"),
    ],
)
def test_a_file_it_cannot_cut_fails_the_build(tmp_path, file, complaint):
    book = tmp_path / "book"
    book.mkdir()
    shutil.copy(BOOK / "settings.py", book)
    (tmp_path / "assets").mkdir()
    (tmp_path / "assets" / "default-config.luau").write_text(file)
    done = preprocess(book, chapter("{{settings}}"))
    assert done.returncode != 0
    assert complaint in done.stderr
    assert done.stdout == ""


# ── The messages ─────────────────────────────────────────────────────────────


def test_every_message_has_a_row():
    assert list(message_rows()) == sorted(messages())


def test_a_message_s_row_names_every_action_it_takes():
    for name, actions in messages().items():
        panel, text = message_rows()[name]
        assert panel == ("open" in actions), name
        told = {"show", "open", "close", "toggle"} if panel else {"show"}
        # The first word of each piece of code, as `play LINK` for play, and
        # `colours apply` has its one action beside its name.
        named = {code.split()[0] for code in re.findall(r"`([^`]+)`", text)}
        named = {word.replace("_", "-") for word in named}
        if name == "colours":
            named.add("apply")
        assert set(actions) - told <= named, name


# ── The guide ────────────────────────────────────────────────────────────────


def test_every_widget_has_a_page_in_the_contents():
    contents = links((SRC / "SUMMARY.md").read_text())
    listed = [PurePosixPath(link) for link in contents]
    paged = [link.stem for link in listed if link.parent.name == "widgets"]
    assert paged == list(widgets())
    for name, title in widgets().items():
        page = text_of(f"using/widgets/{name}.md")
        assert page.startswith(f"# {title}\n"), name


def test_the_list_of_widgets_names_each_by_its_title_and_its_name():
    page = text_of("using/widgets.md")
    listed = [row[:2] for row in rows(page)[2:]]
    assert listed == [
        [f"[{title}](widgets/{name}.md)", f"`{name}`"]
        for name, title in widgets().items()
    ]
    for name in spacers():
        assert f"`{name}`" in page


@pytest.mark.parametrize("name", widgets())
def test_a_widget_s_page_is_short(name):
    assert len(text_of(f"using/widgets/{name}.md").split()) <= WIDGET_PAGE


@pytest.mark.parametrize(
    "page",
    ["introduction.md", *(p for p in pages() if re.fullmatch(r"using/[^/]+\.md", p))],
)
def test_a_guide_page_is_short(page):
    assert len(text_of(page).split()) <= GUIDE_PAGE


# ── Addresses ────────────────────────────────────────────────────────────────


def test_every_page_is_in_the_contents():
    contents = links((SRC / "SUMMARY.md").read_text())
    assert sorted(contents) == [page for page in pages() if page != "SUMMARY.md"]


def test_every_link_and_anchor_in_the_book_and_the_readme_leads_somewhere():
    wrong = []
    for page in pages():
        # What a page includes from the README is checked as the README's.
        for target in links((SRC / page).read_text()):
            if target.startswith(SITE):
                address = target.removeprefix(SITE)
            elif re.match(r"[a-z]+:", target):
                continue
            else:
                address = relative(page, target)
            if trouble := missing(address):
                wrong.append(f"{page}: {trouble}")
    for target in re.findall(rf"{SITE}([^)\s\"]*)", (ROOT / "README.md").read_text()):
        if trouble := missing(target):
            wrong.append(f"README.md: {trouble}")
    assert wrong == []


def test_every_old_address_leads_to_a_page_that_is_there():
    sent = redirects()
    wrong = []
    for page, headings in OLD_ADDRESSES.items():
        for old in (page, *(f"{page}#{heading}" for heading in headings.split())):
            if trouble := missing(sent.get(old, old)):
                wrong.append(f"{old} leads to {trouble}")
    assert wrong == []


def test_no_address_that_is_there_is_sent_elsewhere():
    sent = redirects()
    assert [old for old in sent if missing(old) is None] == []
    assert [new for new in sent.values() if missing(new)] == []
