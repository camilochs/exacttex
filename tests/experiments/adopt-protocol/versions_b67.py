#!/usr/bin/env python3
"""The earlier arXiv versions of the papers of batches six and seven: real revisions by the papers' own authors.

An additional analysis, not registered (2026-12-03). The papers are those of the two registered batches; what is
downloaded is their earlier versions (v1, v2, ...), which the batches did not hold: the registered run read the
latest version of each paper. Each step from one version to the next is a revision its authors made.

  fetch     asks arXiv's metadata interface for the latest version number of each paper (four requests), then
            downloads the source of every earlier version, one request every three seconds, into
            corpus-versions/raw/<id>v<n>.bin, and unpacks it to corpus-versions/papers/<id>v<n>/ as the harvester
            unpacks a paper. The latest version is the paper of the batch, linked as <id>v<latest>.
  check     for every version of a paper that has more than one: `xtex adopt --in-place` on the root the batch used
            (the same file name, or, where the version has no file of that name, the root the harvester's rule
            picks in it), then `xtex check --json`, with the
            measured build; writes corpus-versions/checks.json.
  score     the first version of each paper against the latest: the errors the latest has and the first lacks
            (brought in by the authors' revisions), those the first has and the latest lacks (taken out by them),
            and, for each defect of the registered run, whether the first version already held it. The same with
            only the names in use annotated. By default fetch takes the first version alone; ALL_VERSIONS=1 takes
            the ones between as well.

Usage: python3 versions_b67.py fetch | python3 versions_b67.py check <xtex binary> | python3 versions_b67.py score > versions_b67.out
"""
import collections, csv, gzip, io, json, os, re, shutil, subprocess, sys, tarfile, time, urllib.error, urllib.request, xml.etree.ElementTree as ET
from pathlib import Path

X = Path(__file__).resolve().parents[1]; V = X / "corpus-versions"; MODE = sys.argv[1]
ONLY_FIRST = os.environ.get("ALL_VERSIONS") != "1"    # the analysis compares the first version of a paper with the latest
UA = "exacttex-experiments/1.0 (research on LaTeX sources; polite: one request per 3 s)"
_last = [0.0]


def get(url, timeout=120):
    """One request, at most one every three seconds; a 503 with Retry-After gets its wait, twice."""
    for attempt in range(3):
        wait = 3.0 - (time.time() - _last[0])
        if wait > 0: time.sleep(wait)
        _last[0] = time.time()            # three seconds between the starts of two requests
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=timeout) as r:
                return r.read(), r.headers.get("Content-Type", "")
        except urllib.error.HTTPError as e:
            if e.code == 503 and attempt < 2: time.sleep(min(int(e.headers.get("Retry-After", "20") or 20), 120)); continue
            raise


def unpack(dest, data, ctype):
    if data[:4] == b"%PDF": return "pdf-only"
    raw = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
    dest.mkdir(parents=True, exist_ok=True)
    if raw[257:262] == b"ustar" or ctype.endswith("x-tar") or (b"\0" in raw[:512] and len(raw) > 1024):
        try:
            with tarfile.open(fileobj=io.BytesIO(raw)) as tf:
                tf.extractall(dest, members=[m for m in tf.getmembers() if not (m.name.startswith("/") or ".." in m.name)])
            return "tar"
        except tarfile.TarError: pass
    (dest / "main.tex").write_bytes(raw); return "single"


def harvester_root(dest):
    """The root file by the rule of the batches' harvester (harvest.py, describe): among the .tex files with a
    \\documentclass and a \\begin{document}, the one with the most \\input and \\include, then the largest."""
    roots = []
    for p in sorted(q for q in dest.rglob("*.tex") if q.is_file()):
        b = p.read_bytes()
        if re.search(rb"^[^%\n]*\\documentclass", b, re.M) and re.search(rb"^[^%\n]*\\begin\{document\}", b, re.M):
            score = len(re.findall(rb"\\(input|include)\b", b)) * 10 + len(b) / 1e5 + (5 if p.name.lower() in ("main.tex", "paper.tex", "arxiv.tex") else 0)
            roots.append((score, str(p.relative_to(dest))))
    return max(roots)[1] if roots else ""


def papers():
    out = []
    for corpus in ("corpus-6", "corpus-7"):
        for r in csv.DictReader(open(X / corpus / "manifest.csv")): out.append((corpus, r["id"], r["main_file"]))
    return out


def fetch():
    (V / "raw").mkdir(parents=True, exist_ok=True); (V / "papers").mkdir(exist_ok=True)
    P = papers(); latest = {}
    vf = V / "versions.json"
    if vf.exists(): latest = json.load(open(vf))
    ids = [i for _, i, _ in P if i not in latest]
    for k in range(0, len(ids), 100):
        data, _ = get("http://export.arxiv.org/api/query?max_results=100&id_list=" + ",".join(ids[k:k + 100]))
        for e in ET.fromstring(data).iter("{http://www.w3.org/2005/Atom}entry"):
            m = re.search(r"abs/(.+?)v(\d+)$", e.find("{http://www.w3.org/2005/Atom}id").text.strip())
            if m: latest[m.group(1)] = dict(latest=int(m.group(2)), updated=e.find("{http://www.w3.org/2005/Atom}updated").text, published=e.find("{http://www.w3.org/2005/Atom}published").text)
        json.dump(latest, open(vf, "w"), indent=0)
    multi = [(c, i, m) for c, i, m in P if latest.get(i, {}).get("latest", 1) > 1]
    print(f"{len(P)} papers; version known for {sum(i in latest for _, i, _ in P)}; with more than one version: {len(multi)}; earlier versions to fetch: {sum(latest[i]['latest'] - 1 for _, i, _ in multi)}", flush=True)
    log = open(V / "fetch.log", "a", buffering=1)
    for corpus, aid, main in multi:
        n = latest[aid]["latest"]
        link = V / "papers" / f"{aid}v{n}"
        if not link.exists(): os.symlink(X / corpus / "papers" / aid, link)
        for k in ((1,) if ONLY_FIRST else range(1, n)):
            dest = V / "papers" / f"{aid}v{k}"; raw = V / "raw" / f"{aid}v{k}.bin"
            if dest.exists() or (V / "raw" / f"{aid}v{k}.skip").exists(): continue
            try: data, ctype = get(f"https://arxiv.org/e-print/{aid}v{k}")
            except Exception as e:
                log.write(f"{aid}v{k} failed: {e}\n"); (V / "raw" / f"{aid}v{k}.skip").write_text(str(e)); continue
            raw.write_bytes(data); how = unpack(dest, data, ctype); log.write(f"{aid}v{k} {how} {len(data)} bytes\n")
            if how == "pdf-only": (V / "raw" / f"{aid}v{k}.skip").write_text("pdf-only")
    print("fetch done", flush=True)


def check():
    XTEX = str(Path(sys.argv[2]).resolve()); latest = json.load(open(V / "versions.json")); work = V / "work-check"; res = {}
    for corpus, aid, main in papers():
        n = latest.get(aid, {}).get("latest", 1)
        if n < 2: continue
        for k in range(1, n + 1):
            src = V / "papers" / f"{aid}v{k}"
            if not src.exists(): res[f"{aid}v{k}"] = dict(skipped="no source"); continue
            root_here = main if (src / main).exists() else harvester_root(src)     # the root under another name: the harvester's own rule picks it
            if not root_here: res[f"{aid}v{k}"] = dict(skipped="no root file in this version"); continue
            main_k = root_here; wd = work / f"{aid}v{k}"
            if wd.exists(): shutil.rmtree(wd)
            shutil.copytree(src, wd, symlinks=False); rd = (wd / main_k).parent; root = Path(main_k).name[:-4] + ".xtex"
            subprocess.run([XTEX, "adopt", "--in-place", "--json", Path(main_k).name], cwd=rd, capture_output=True, text=True, timeout=180)
            if not (rd / root).exists(): res[f"{aid}v{k}"] = dict(skipped="no root after conversion"); shutil.rmtree(wd); continue
            p = subprocess.run([XTEX, "check", "--json", root], cwd=rd, capture_output=True, text=True, timeout=180)
            try: d = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
            except Exception: d = None
            if d is None: shutil.rmtree(wd, ignore_errors=True); res[f"{aid}v{k}"] = dict(skipped="the check gave no report"); continue
            errs = sorted({(x["code"], x.get("name") or "") for x in d if x.get("severity") == "error"})
            # the same version with only the names in use annotated (as partial_b67.py): a declaration no annotated reference names goes back to \label
            files = {f: f.read_text(encoding="latin-1") for f in rd.rglob("*.xtex")}
            used = {x.strip() for s in files.values() for m in re.finditer(r"@(?:ref|cref|Cref|autoref|pageref)\(([^()\n]*)\)", s) for x in m.group(1).split(",")}
            for f, s in files.items(): f.write_text(re.sub(r"@id\(([^()\n]*)\)", lambda m: m.group(0) if m.group(1).strip() in used else "\\label{" + m.group(1) + "}", s), encoding="latin-1")
            q = subprocess.run([XTEX, "check", "--json", root], cwd=rd, capture_output=True, text=True, timeout=180)
            try: du = json.loads(q.stdout.strip().splitlines()[-1]).get("diagnostics", [])
            except Exception: du = []
            shutil.rmtree(wd)
            res[f"{aid}v{k}"] = dict(exit=p.returncode, root=main_k, errors=errs, errors_used=sorted({(x["code"], x.get("name") or "") for x in du if x.get("severity") == "error"}))
    shutil.rmtree(work, ignore_errors=True)
    json.dump(res, open(V / "checks.json", "w"), indent=0)
    print(f"{len(res)} versions; checked {sum('errors' in r for r in res.values())}; set apart {sum('skipped' in r for r in res.values())}")


def score():
    """The first version of each paper against the latest: what the authors' revisions brought in and took out."""
    latest = json.load(open(V / "versions.json")); res = json.load(open(V / "checks.json")); n = collections.Counter(); byc = collections.Counter(); rows = []
    judged = {}
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus / "classification"
        verdict = {r["item"]: r["verdict"] for r in csv.DictReader(open(C / "reader-a.csv"))}
        if (C / "settled.csv").exists():
            for r in csv.DictReader(open(C / "settled.csv")): verdict[r["item"]] = r.get("label") or verdict[r["item"]]
        for r in csv.DictReader(open(C / "key.csv")):
            if r.get("severity", "error") == "error": judged[(r["paper"], r["code"], r["name"])] = verdict.get(r["item"])
    for corpus, aid, main in papers():
        N = latest.get(aid, {}).get("latest", 1); n["papers"] += 1
        if N < 2: n["papers with one version"] += 1; continue
        n["papers with more than one version"] += 1
        a, b = res.get(f"{aid}v1", {}), res.get(f"{aid}v{N}", {})
        if "errors" not in a or "errors" not in b:
            n["papers set apart"] += 1; n["  " + (a.get("skipped") or b.get("skipped") or "no result")] += 1; continue
        n["papers compared"] += 1; n["revisions between the first and the latest version"] += N - 1
        first, final = set(map(tuple, a["errors"])), set(map(tuple, b["errors"]))
        intro, gone = final - first, first - final
        for e in sorted(intro): byc[("brought in", e[0])] += 1; rows.append((aid, f"v1->v{N}", "brought in", e[0], e[1], judged.get((aid, e[0], e[1])) or "not judged"))
        for e in sorted(gone): byc[("taken out", e[0])] += 1; rows.append((aid, f"v1->v{N}", "taken out", e[0], e[1], ""))
        n["errors of the first version"] += len(first); n["papers the check refuses in the first version"] += bool(first)
        n["errors of the latest version"] += len(final); n["papers the check refuses in the latest version"] += bool(final)
        n["errors in both"] += len(first & final)
        n["errors the revisions brought in"] += len(intro); n["papers where the revisions brought in an error"] += bool(intro)
        n["errors the revisions took out"] += len(gone); n["papers where the revisions took out an error"] += bool(gone)
        for e in final:
            v = judged.get((aid, e[0], e[1]))
            if v == "defect":
                n["registered defects in the papers compared"] += 1; n["  already in the first version"] += e in first; n["  brought in by a revision"] += e not in first
            elif v: n["registered false positives in the papers compared"] += 1
        fu, lu = set(map(tuple, a.get("errors_used", []))), set(map(tuple, b.get("errors_used", [])))
        n["names in use: errors of the first version"] += len(fu); n["names in use: errors of the latest version"] += len(lu)
        n["names in use: errors the revisions brought in"] += len(lu - fu); n["names in use: errors the revisions took out"] += len(fu - lu)
    for k, v in n.items(): print(f"{k}: {v}")
    for (what, code), v in sorted(byc.items()): print(f"by check, {what} {code}: {v}")
    for r in rows: print("   " + " ".join(r))


if __name__ == "__main__":
    {"fetch": fetch, "check": check, "score": score}[MODE]()
