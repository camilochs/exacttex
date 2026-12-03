#!/usr/bin/env python3
"""X0a: where each of the 647 .tex files of the corpus stands relative to the E2 ramp.
Classes: converted by the ramp (E2 out/<id>.json converted_files), reached from the main file only
through a nested \\input/\\include, a file that itself has \\documentclass (another root), or a file
nothing reaches. Reads papers/ and E2-annotation-cost/out/; writes nothing but stdout."""
import csv, json, re
from pathlib import Path

C = Path(__file__).resolve().parents[1]
RX_IN = re.compile(r"\\(?:input|include|subfile)\s*\{([^{}]+)\}")

def strip_comments(s):
    return re.sub(r"(?<!\\)%.*", "", s)

def resolve(base_dir, name, files):
    for cand in (name, name + ".tex"):
        p = (base_dir / cand).resolve()
        if p in files: return p
    return None

tot = {"converted": 0, "nested": 0, "other root": 0, "unreached": 0}
per = []
for row in csv.DictReader(open(C / "manifest.csv")):
    pid = row["id"]; src = C / "papers" / pid
    files = {p.resolve() for p in src.rglob("*.tex")}
    e2 = json.load(open(C / "E2-annotation-cost/out" / f"{pid}.json"))
    conv = {(src / f["file"]).resolve() for f in e2["files"]}
    main = (src / row["main_file"]).resolve()
    # everything reachable from main, transitively; paths resolve against the main file's directory (TeX's rule)
    seen, todo = {main}, [main]
    while todo:
        f = todo.pop()
        try: t = strip_comments(f.read_text(encoding="utf-8", errors="replace"))
        except Exception: continue
        for m in RX_IN.finditer(t):
            r = resolve(main.parent, m.group(1).strip(), files)
            if r and r not in seen: seen.add(r); todo.append(r)
    counts = {"converted": 0, "nested": 0, "other root": 0, "unreached": 0}
    for f in files:
        if f in conv: k = "converted"
        elif f in seen: k = "nested"
        elif re.search(r"\\documentclass", strip_comments(f.read_text(encoding="utf-8", errors="replace"))): k = "other root"
        else: k = "unreached"
        counts[k] += 1
    for k in tot: tot[k] += counts[k]
    per.append((pid, len(files), counts))

print(f"papers {len(per)}, .tex files {sum(n for _, n, _ in per)}")
for k, v in tot.items(): print(f"  {k:12s} {v}")
print(f"  sum          {sum(tot.values())}")
