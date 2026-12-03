#!/usr/bin/env python3
"""Builds the supplement: every error of the frozen build on rounds 1 to 3 that carries no label of
that round's two readers. Runs ../classification/packet.py on each round (out-073c910, the same binary
as e1a71cf) into a scratch folder, keeps the items absent from the round's key, shuffles with a fixed
seed. Usage: build.py <scratch folder>."""
import csv, json, os, random, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent; H = HERE.parent.parent; S = Path(sys.argv[1])
CHECK = {"declared twice": "XT1001", "declared nowhere": "XT1003", "key in no bibliography": "XT1005",
         "prefix against class": "XT1004", "prose word against class": "XT1020", "imported file not found": "XT1009"}

def labelled(folder):
    if folder == "corpus-200":
        return {(k["paper"], CHECK[k["check"]], k["name"]) for k in csv.DictReader(open(H / "corpus-200/X3-second-reading/key.csv")) if k["origin"] == "exacttex"}
    sub = {"corpus-heldout": "R2-classification", "corpus-round3": "R3-classification"}[folder]
    return {(k["paper"], k["code"], k["name"]) for k in csv.DictReader(open(H / folder / sub / "key.csv"))}

items = []
for folder in ("corpus-200", "corpus-heldout", "corpus-round3"):
    dest = S / f"packet-{folder}"
    subprocess.run([sys.executable, str(HERE.parent / "classification/packet.py"), str(H / folder), "out-073c910", str(dest)], check=True, capture_output=True)
    lab = labelled(folder); key = {int(k["item"]): k for k in csv.DictReader(open(dest / "key.csv"))}
    for it in map(json.loads, open(dest / "items.jsonl")):
        k = key[it["item"]]
        if (k["paper"], k["code"], k["name"]) in lab: continue
        it["source_dir"] = f"{folder}/papers/{it['paper']}"; items.append((folder, k["code"], it))
random.seed(20261202); random.shuffle(items)
with open(HERE / "items.jsonl", "w") as f, open(HERE / "key.csv", "w", newline="") as kf:
    w = csv.writer(kf); w.writerow(["item", "corpus", "paper", "check", "name", "code"])
    for i, (folder, code, it) in enumerate(items, 1):
        it["item"] = i; f.write(json.dumps(it) + "\n"); w.writerow([i, folder, it["paper"], it["check"], it["name"], code])
print(len(items), "items:", sorted((f[7:], c, it["paper"], it["name"]) for f, c, it in items))
