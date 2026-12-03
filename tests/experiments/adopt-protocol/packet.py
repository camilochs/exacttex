#!/usr/bin/env python3
"""The blind packet two independent readers classify, for a run of the adoption protocol.

Usage: packet.py <corpus folder> <output name of run.py> <where to write>

One item per (paper, check, name) the compiler reported after `xtex adopt`, as an error or as an
advisory that names one identifier or key (XT2004, XT2005, XT2006, XT2007). The readers judge the same
question for both: does the document have the problem? An item carries the paper, the check, the name
and the source lines where the name occurs, as the packets of the earlier batches do. It never says
whether the compiler stopped the build for it, nor how anyone classified it. Order is shuffled with a
fixed seed. Writes items.jsonl (for the readers) and key.csv (not for them)."""
import csv, json, random, re, sys
from pathlib import Path

CORPUS, OUT, DEST = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]).resolve()
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography",
         "XT1020": "prose word against class", "XT1009": "imported file not found",
         "XT2004": "declared nowhere", "XT2006": "declared nowhere", "XT2005": "key in no bibliography",
         "XT2007": "prefix against class"}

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

items = []; unread = []
for p in sorted((CORPUS / "A1-adopt" / OUT).glob("*.json")):
    d = json.load(open(p)); seen = set()
    for severity, records in (("error", d.get("errors", [])), ("advisory", d.get("advisory_items", []))):
        for r in records:
            name = r.get("name") or ""
            if r["code"] not in CHECK: unread.append((d["paper"], r["code"], name, r.get("message", "")[:100])); continue
            if (CHECK[r["code"]], name) in seen: continue
            seen.add((CHECK[r["code"]], name))
            items.append(dict(paper=d["paper"], code=r["code"], severity=severity, check=CHECK[r["code"]], name=name))
random.seed(20261202); random.shuffle(items)
DEST.mkdir(parents=True, exist_ok=True)
with open(DEST / "items.jsonl", "w") as f, open(DEST / "key.csv", "w", newline="") as k:
    w = csv.writer(k); w.writerow(["item", "paper", "check", "name", "code", "severity"])
    for i, it in enumerate(items, 1):
        f.write(json.dumps(dict(item=i, paper=it["paper"], check=it["check"], name=it["name"], source_dir=f"papers/{it['paper']}", occurrences=occurrences(it["paper"], it["name"]))) + "\n")
        w.writerow([i, it["paper"], it["check"], it["name"], it["code"], it["severity"]])
print(len(items), "items:", sum(i["severity"] == "error" for i in items), "errors,", sum(i["severity"] == "advisory" for i in items), "advisories")
for u in unread: print("  not sent to the readers (no check of the brief):", *u)
