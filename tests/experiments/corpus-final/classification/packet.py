#!/usr/bin/env python3
"""The blind packet two independent readers classify: every distinct first-pass error record.

Usage: packet.py <corpus folder> <E2 out folder> <where to write>

One item per (paper, diagnostic code, name) the compiler reported as an error at any turn of the ramp:
the records of its loop and the errors left in its last check. An item carries only what a reader
needs: the paper, the check that fired, the name, and the source lines where the name occurs (as
`../corpus-200/X3-second-reading/packet.py` extracts them). It never says how anyone classified it.
Order is shuffled with a fixed seed. Writes items.jsonl (for the readers) and key.csv (not for them)."""
import csv, json, random, re, sys
from pathlib import Path

CORPUS, OUT, DEST = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]).resolve()
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography",
         "XT1004": "prefix against class", "XT1020": "prose word against class", "XT1009": "imported file not found"}

def occurrences(pid, name, limit=6):
    """Source lines where the name occurs (.tex, .bib, .bbl), each with two lines either side."""
    src = CORPUS / "papers" / pid; out = []
    pat = re.compile(re.escape(name))
    for f in sorted(list(src.rglob("*.tex")) + list(src.rglob("*.bib")) + list(src.rglob("*.bbl"))):
        lines = f.read_text(encoding="utf-8", errors="replace").split("\n")
        for i, l in enumerate(lines):
            if pat.search(l):
                ctx = "\n".join(f"{j + 1:5d}| {lines[j][:220]}" for j in range(max(0, i - 2), min(len(lines), i + 3)))
                out.append({"file": str(f.relative_to(src)), "line": i + 1, "context": ctx})
                if len(out) >= limit: return out
    return out

items = []
for p in sorted((CORPUS / "E2-annotation-cost" / OUT).glob("*.json")):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]; seen = set()
    d = json.load(open(p))
    # The records of the ramp's loop, then the errors its last check still holds: an error that
    # first appears after the loop's last turn is in no record, and it is an error all the same.
    left = [x for x in d.get("diagnostics", []) if x.get("severity") == "error"]
    for r in d.get("defects", []) + left:
        name = r.get("name") or ""
        if (r["code"], name) in seen: continue
        seen.add((r["code"], name))
        items.append(dict(paper=pid, code=r["code"], check=CHECK.get(r["code"], f"other ({r['code']}): {r.get('message', '')[:80]}"), name=name))
random.seed(20261202); random.shuffle(items)
DEST.mkdir(parents=True, exist_ok=True)
with open(DEST / "items.jsonl", "w") as f, open(DEST / "key.csv", "w", newline="") as k:
    w = csv.writer(k); w.writerow(["item", "paper", "check", "name", "code"])
    for i, it in enumerate(items, 1):
        f.write(json.dumps(dict(item=i, paper=it["paper"], check=it["check"], name=it["name"], source_dir=f"papers/{it['paper']}", occurrences=occurrences(it["paper"], it["name"]))) + "\n")
        w.writerow([i, it["paper"], it["check"], it["name"], it["code"]])
print(len(items), "items")
