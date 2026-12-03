#!/usr/bin/env python3
"""Time of one `xtex check` per paper: the first 100 papers of batch six and of batch seven, each converted by
`xtex adopt --in-place` with the frozen build in a fresh copy, then checked once with a wall-clock timer.
Additional, not registered (2026-12-03). Usage: python3 check_time_b67.py <xtex binary> (writes check_time_b67.out)"""
import glob, json, shutil, statistics, subprocess, sys, time
from pathlib import Path
X = Path(__file__).resolve().parents[1]; B = str(Path(sys.argv[1]).resolve()); W = X / "adopt-protocol" / "work-check-time"
W.mkdir(exist_ok=True); ts = []
for c in ("corpus-6", "corpus-7"):
    for f in sorted(glob.glob(str(X / c / "A1-adopt/out/*.json")))[:100]:
        d = json.load(open(f))
        if not d.get("main"): continue
        wd = W / d["paper"]
        if wd.exists(): shutil.rmtree(wd)
        shutil.copytree(X / c / "papers" / d["paper"], wd); rd = (wd / d["main"]).parent
        subprocess.run([B, "adopt", "--in-place", Path(d["main"]).name], cwd=rd, capture_output=True)
        t = time.perf_counter(); subprocess.run([B, "check", Path(d["main"]).name[:-4] + ".xtex"], cwd=rd, capture_output=True); ts.append(time.perf_counter() - t)
        shutil.rmtree(wd)
shutil.rmtree(W, ignore_errors=True); ts.sort()
(X / "adopt-protocol" / "check_time_b67.out").write_text(f"papers timed: {len(ts)}\nmedian seconds: {statistics.median(ts):.3f}\np95 seconds: {ts[int(0.95 * len(ts)) - 1]:.3f}\nmax seconds: {ts[-1]:.3f}\n")
