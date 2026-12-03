#!/usr/bin/env python3
"""X6 on another build, written beside X6's own results and never over them.

Usage: BUILD=<commit> python3 rerun.py. Needs E2's out-<commit> and work-<commit> of that build.
Writes out-<commit>/results.csv. Everything else is `run.py`, imported unchanged."""
import csv, importlib.util
from pathlib import Path

H = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("x6", H / "run.py"); x6 = importlib.util.module_from_spec(spec); spec.loader.exec_module(x6)
x6.WORK = H / f"work-{x6.BUILD}"; out = H / f"out-{x6.BUILD}"
out.mkdir(exist_ok=True); x6.WORK.mkdir(exist_ok=True)
ids = [r["id"] for r in csv.DictReader(open(x6.C / "E3-spike-in" / "subsample.csv"))]
rows = [r for pid in ids for r in x6.process(pid)]
keys = ["paper", "cls", "planted", "sites", "note", "skip", "xtex", "xtex_codes", "xtex_new", "naive", "naive_kinds", "naive_new"]
with open(out / "results.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=keys); w.writeheader(); w.writerows(rows)
x6.WORK.rmdir()
print("rows:", len(rows))
