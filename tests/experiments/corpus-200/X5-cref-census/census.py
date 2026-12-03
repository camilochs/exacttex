#!/usr/bin/env python3
"""X5: cleveref use in the 200 papers (comments stripped), and how the 7 real name-against-object
records of E2 were written in the source. Reads papers/ and E2 out/; prints."""
import csv, json, re
from pathlib import Path
C = Path(__file__).resolve().parents[1]
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
loaded = used = 0; ids = []
for row in csv.DictReader(open(C / "manifest.csv")):
    t = "".join(nocomment(p.read_text(encoding="utf-8", errors="replace")) for p in (C / "papers" / row["id"]).rglob("*.tex"))
    L = bool(re.search(r"\\usepackage\s*(\[[^\]]*\])?\s*\{[^}]*\bcleveref\b", t)); U = bool(re.search(r"\\[cC]ref\s*\{", t))
    loaded += L; used += U
    if U: ids.append(row["id"])
print(f"papers loading cleveref: {loaded} / 200; papers with \\cref or \\Cref in live text: {used} / 200")
# The name-against-object records on the current build (out-7ed9eb1), read one by one in X2: six XT1020
# defects; the one XT1004 (2212.14882, `app:tab:...` cited as "Table") is a naming convention, not a defect.
print("\nname-against-object records (E2 first pass, build 7ed9eb1), and the use as written (from the diagnostic's column):")
for p in sorted((C / "E2-annotation-cost/out-7ed9eb1").glob("*.unrepaired.check.json")):
    pid = p.name.split(".unrepaired")[0]
    for d in json.load(open(p)).get("diagnostics", []):
        if d.get("code") in ("XT1004", "XT1020") and d.get("severity") == "error":
            f = C / "papers" / pid / d["span"]["file"].replace(".xtex", ".tex")
            line = f.read_text(encoding="utf-8", errors="replace").split("\n")[d["span"]["line"] - 1]
            # the annotated twin is shorter than the source on that line; find the use nearest the column
            uses = [m for m in re.finditer(r"(\S+[~ ]?)\\(\w*ref)\{" + re.escape(d["name"]) + r"\}", line)]
            best = min(uses, key=lambda m: abs(m.start() - d["span"]["column"])) if uses else None
            print(f"  {pid} {d['code']} {d['name']:30s} cleveref-in-paper={pid in ids}  {best.group(0) if best else '?'!r}  -- {d['message'][:70]}")
