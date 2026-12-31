"""Makes the scripts of the text page from the files of the site (posta-webui): they are changed there, not here.

First, in its `webui` folder:  npx tsc -p web/tsconfig.json --noEmit false --rootDir . --outDir OUT
Then, here:                    python3 packaging/from_site.py OUT
"""
import re
import sys
from pathlib import Path

OUT = Path(sys.argv[1])
HERE = Path("src/writing")
# File: its parts, and what the rest of the page sees of them. Without a name, everything.
MADE = {
    "formatting.js": (["writing/formatting"], ""),
    "pictures.js": (["writing/pictures", "writing/photo", "writing/pictureFrame"], "Pictures"),
    "signatures.js": (["signatures/networks", "signatures/social", "signatures/layouts"], "Signatures"),
    "assistant.js": (["writing/assistant"], "Assistant"),
}
# What those files take from the site: the words come from the program, already in its language.
WORDS = "const tr = (t) => window.postaWords?.[t[0]] ?? t[0];\nconst escapeHtml = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\"/g, '&quot;');\n"


def compiled(name: str) -> str:
    found = [x for x in OUT.rglob(Path(name).name + ".js") if x.as_posix().endswith(name + ".js")]
    if len(found) != 1:
        sys.exit(f"{name}: {len(found)} files in {OUT}")
    return found[0].read_text(encoding="utf-8")


for file, (parts, name) in MADE.items():
    text = "\n".join(re.sub(r"^import [^;]*;\n", "", compiled(p), flags=re.M) for p in parts)
    seen = re.findall(r"^export (?:async )?(?:const|class|function) (\w+)", text, re.M)
    text = re.sub(r"^export (\{\};?\n)?", "", text, flags=re.M).strip()
    if name:
        text = f"const {name} = (() => {{\n{WORDS if file in ('signatures.js', 'assistant.js') else ''}{text}\nreturn {{ {', '.join(seen)} }};\n}})();"
    head = f"// Made from {', '.join(f'`{p}.ts`' for p in parts)} of posta-webui by `packaging/from_site.py`: changed there, not here (see CLAUDE.md).\n"
    (HERE / file).write_text(head + text + "\n", encoding="utf-8")
    print(file, len(text.splitlines()))
