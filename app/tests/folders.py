"""The order of the code: a folder for each component, its README, and no file too long to read. Run it from the root of the repo.

What must hold: no code file over MAX lines; in SOURCES only folders (apart from LOOSE); every folder has a README that names each of
its files in both languages, English first and Italian below; the main README links every folder, and the table in CLAUDE.md names every file.
"""
import re
import sys
from pathlib import Path

MAX = 500
SOURCES = Path("src")
LOOSE = ["main.rs"]
CODE = ["src", "ui", "tests", "packaging"]

wrong = []


def pieces(d: Path) -> list[str]:
    """The files of a component; a module split in files is told file by file, its tests aside."""
    out = []
    for x in d.iterdir():
        if x.is_dir():
            out += [f"{x.name}/{y.name}" for y in x.iterdir() if y.name != "tests.rs"]
        elif x.name != "README.md":
            out.append(x.name)
    return sorted(out)


for root in CODE:
    for f in sorted(Path(root).rglob("*")):
        if f.suffix in (".kt", ".rs", ".slint", ".js", ".mjs", ".py", ".sh", ".ps1"):
            n = len(f.read_text(encoding="utf-8").splitlines())
            if n > MAX:
                wrong.append(f"{f}: {n} lines, at most {MAX}. Split it by subject")

folders = [x for x in sorted(SOURCES.iterdir()) if x.is_dir()]
loose = sorted(x.name for x in SOURCES.iterdir() if x.is_file())
if loose != LOOSE:
    wrong.append(f"{SOURCES}: outside the folders there should be only {LOOSE}, there is {loose}")
main, rules = (Path(p).read_text(encoding="utf-8") for p in ("README.md", "CLAUDE.md"))
for d in folders:
    readme = d / "README.md"
    if not readme.exists():
        wrong.append(f"{readme} is missing")
        continue
    halves = readme.read_text(encoding="utf-8").split("\n---\n")
    if len(halves) != 2:
        wrong.append(f"{readme}: one half in English and one in Italian, with --- between them")
    for h, language in zip(halves, ("English", "Italian")):
        named = sorted(re.findall(r"^\| `([^`]+)` \|", h, re.M))
        if named != pieces(d):
            wrong.append(f"{readme}, {language}: to add {sorted(set(pieces(d)) - set(named))}, to remove {sorted(set(named) - set(pieces(d)))}")
    if main.count(f"({readme.as_posix()})") != 2:
        wrong.append(f"README.md must link {readme.as_posix()} in both languages")
    row = re.search(rf"^\| `{re.escape(d.name)}/` \| (.+) \|$", rules, re.M)
    if sorted(re.findall(r"`([^`]+)`", row[1] if row else "")) != pieces(d):
        wrong.append(f"CLAUDE.md: the row of `{d.name}/` must name {pieces(d)}")

entry = (SOURCES / "main.rs").read_text(encoding="utf-8")
declared = dict(re.findall(r'#\[path = "([^"]+)"\]\nmod (\w+);', entry))
found = {f.relative_to(SOURCES).as_posix() for f in SOURCES.rglob("*.rs")} - {"main.rs"}
split = {f.rsplit("/", 1)[0] for f in found if f.endswith("/mod.rs")}
modules = {f for f in found if f.endswith("/mod.rs") or f.rsplit("/", 1)[0] not in split}
if set(declared) != modules:
    wrong.append(f"src/main.rs: modules to declare {sorted(modules - set(declared))}, no longer there {sorted(set(declared) - modules)}")
for f in sorted(SOURCES.rglob("*.rs")):
    for x in re.findall(r'include_(?:str|bytes)!\("([^"]+)"\)', f.read_text(encoding="utf-8")):
        if not (f.parent / x).exists():
            wrong.append(f"{f} includes {x}, which isn't there")

for w in wrong:
    print("NO:", w)
if wrong:
    sys.exit(1)
print(f"{len(folders)} folders in order, no file over {MAX} lines")
