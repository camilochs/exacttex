#!/usr/bin/env python3
"""X3: the blind packet two independent readers classify.

Items: every distinct error record ExactTeX raised on the first pass (build 7ed9eb1, E2 out-7ed9eb1),
and a stratified random sample of the naive checker's errors that are not among them (X4), 16 per
kind (all, where a kind has fewer). Each item carries only what a reader needs: the paper, the check
that fired, the name, and the source lines where that name occurs. It never says which tool raised
it or how anyone classified it. Order is shuffled with a fixed seed.

Writes items.jsonl (for the readers) and key.csv (item -> origin and original label; not for readers)."""
import csv, json, random, re
from pathlib import Path

HERE = Path(__file__).resolve().parent; C = HERE.parent
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography",
         "XT1004": "prefix against class", "XT1020": "prose word against class"}
NOT = {("2212.14882", "app:tab:questionnaire_answers")}

def occurrences(pid, kind, name, limit=6):
    """Source lines where the name occurs (.tex, .bib, .bbl), each with two lines either side."""
    src = C / "papers" / pid; out = []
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
for p in sorted((C / "E2-annotation-cost/out-7ed9eb1").glob("*.json")):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]; seen = set()
    for r in json.load(open(p)).get("defects", []):
        if (r["code"], r["name"]) in seen: continue
        seen.add((r["code"], r["name"]))
        ok = (pid, r["name"]) not in NOT if r["code"] in ("XT1004", "XT1020") else r["classification"].startswith("real")
        items.append(dict(origin="exacttex", paper=pid, check=CHECK[r["code"]], name=r["name"], original="defect" if ok else "not a defect", message=r.get("message", "")))
random.seed(20261202)
naive = list(csv.DictReader(open(C / "X4-naive-baseline/out/naive-unmatched.csv")))
for kind in sorted({n["kind"] for n in naive}):
    pool = [n for n in naive if n["kind"] == kind]
    for n in random.sample(pool, min(16, len(pool))):
        items.append(dict(origin="naive", paper=n["paper"], check=kind, name=n["name"], original="", message=""))
random.shuffle(items)
with open(HERE / "items.jsonl", "w") as f, open(HERE / "key.csv", "w", newline="") as k:
    w = csv.writer(k); w.writerow(["item", "origin", "paper", "check", "name", "original"])
    for i, it in enumerate(items, 1):
        occ = occurrences(it["paper"], it["check"], it["name"])
        f.write(json.dumps(dict(item=i, paper=it["paper"], check=it["check"], name=it["name"], source_dir=f"papers/{it['paper']}", occurrences=occ)) + "\n")
        w.writerow([i, it["origin"], it["paper"], it["check"], it["name"], it["original"]])
print(len(items), "items:", sum(i["origin"] == "exacttex" for i in items), "ExactTeX,", sum(i["origin"] == "naive" for i in items), "naive")
