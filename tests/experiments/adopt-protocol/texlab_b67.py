#!/usr/bin/env python3
"""texlab, the language server for LaTeX, on the papers of batches six and seven. Additional, not registered (2026-12-03).

texlab reads the source of a project, without a build, and publishes diagnostics to an editor. Three of them concern
the names the check reads: "Undefined reference" on a \\ref to a label declared nowhere (its code 10), "Undefined
reference" on a cited key in no bibliography it read (code 11), and "Duplicate label" (code 14). It has no diagnostic
for the word before a reference. This script asks it for its diagnostics the way an editor does (the Language Server
Protocol on standard input and output: initialize, open the root file, collect what it publishes until it has been
quiet for QUIET seconds) and counts a distinct (kind, name) per paper, the unit of the check's errors.

  published   the published sources of the 400 papers, each in a fresh copy. Counted: the diagnostics in the files
              ExactTeX converted (A1-adopt/out/<paper>.json, "files": the root and what it includes). Judged by
              LaTeX's own log and auxiliary file with the rule of naive_b67.py, on the papers LaTeX builds to a PDF
              without errors: the same judge, on the same papers, as for the check and for the naive checker there.
  planted     the planted defects of batch six (P1-planted/<name>/rows.jsonl), planted again by the same functions
              into a fresh copy of the LaTeX source. "reports": a diagnostic that names the planted identifier,
              absent from texlab's diagnostics on the clean paper.

Usage: python3 texlab_b67.py published > texlab_b67.out
       python3 texlab_b67.py planted <xtex binary> <name of the planted run> >> texlab_b67.out
       python3 texlab_b67.py probe <folder> <root file>
"""
import collections, csv, importlib.util, json, multiprocessing, os, re, select, shutil, subprocess, sys, time
from pathlib import Path

X = Path(__file__).resolve().parents[1]; WORK = X / "adopt-protocol" / "work-texlab"
QUIET = 3.0; LIMIT = 60.0
KIND = {10: "declared nowhere", 11: "key in no bibliography", 14: "declared twice"}


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m


def send(p, msg):
    b = json.dumps(msg).encode(); p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); p.stdin.flush()


class Reader:
    """Messages of the server, framed by Content-Length. Bytes read past a message stay in the buffer for the next one."""
    def __init__(self, p): self.fd = p.stdout.fileno(); self.buf = b""; self.eof = False

    def take(self):
        i = self.buf.find(b"\r\n\r\n")
        if i < 0: return None
        n = None
        for line in self.buf[:i].decode("ascii", "replace").split("\r\n"):
            k, _, v = line.partition(":")
            if k.strip().lower() == "content-length": n = int(v.strip())
        if n is None: raise ValueError("a header without Content-Length: %r" % self.buf[:i])
        if len(self.buf) < i + 4 + n: return None
        body = self.buf[i + 4:i + 4 + n]; self.buf = self.buf[i + 4 + n:]
        return json.loads(body)

    def read(self, timeout):
        """One message, or None when none is complete after `timeout` seconds."""
        end = time.time() + timeout
        while True:
            m = self.take()
            if m is not None or self.eof: return m
            left = end - time.time()
            if left <= 0 or not select.select([self.fd], [], [], left)[0]: return None
            chunk = os.read(self.fd, 1 << 16)
            if not chunk: self.eof = True
            self.buf += chunk


def texlab(folder, root):
    """({(kind, name, file)}, seconds, published for the root) for the project whose root file is `root` in `folder`."""
    folder = Path(folder).resolve(); t0 = time.time()
    p = subprocess.Popen(["texlab"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=folder)
    uri = (folder / root).as_uri(); got = {}; last = None; opened = False; r = Reader(p)
    try:
        send(p, dict(jsonrpc="2.0", id=1, method="initialize", params=dict(processId=os.getpid(), rootUri=folder.as_uri(),
             capabilities=dict(textDocument=dict(publishDiagnostics={})), workspaceFolders=[dict(uri=folder.as_uri(), name="paper")])))
        while time.time() - t0 < LIMIT:
            m = r.read(0.5)
            if m is None:
                if r.eof or p.poll() is not None: break
                if opened and last and time.time() - last > QUIET and uri in got: break
                continue
            if m.get("id") == 1 and "result" in m and not opened:
                send(p, dict(jsonrpc="2.0", method="initialized", params={}))
                send(p, dict(jsonrpc="2.0", method="textDocument/didOpen", params=dict(textDocument=dict(uri=uri, languageId="latex", version=1,
                     text=(folder / root).read_text(encoding="utf-8", errors="replace")))))
                opened = True; last = time.time()
            elif "id" in m and "method" in m:            # a request of the server: nothing is configured, so texlab keeps its defaults
                send(p, dict(jsonrpc="2.0", id=m["id"], result=[None] * len(m.get("params", {}).get("items", [])) if m["method"] == "workspace/configuration" else None))
            elif m.get("method") == "textDocument/publishDiagnostics":
                got[m["params"]["uri"]] = m["params"]["diagnostics"]; last = time.time()
    finally:
        p.kill(); p.wait()
    found = set(); lines = {}
    for u, ds in got.items():
        if not u.startswith(folder.as_uri()): continue
        rel = os.path.relpath(u[len("file://"):].replace("%20", " "), folder)
        for x in ds:
            kind = KIND.get(x.get("code"))
            if not kind or x.get("source") != "texlab": continue
            if rel not in lines:
                f = folder / rel; lines[rel] = f.read_text(encoding="utf-8", errors="replace").split("\n") if f.exists() else []
            a, b = x["range"]["start"], x["range"]["end"]
            name = lines[rel][a["line"]][a["character"]:b["character"]].strip() if a["line"] == b["line"] and a["line"] < len(lines[rel]) else ""
            found.add((kind, name, rel))
    return found, round(time.time() - t0, 1), uri in got


def one_published(job):
    corpus, pid, main, files = job; wd = WORK / f"{corpus}-{pid}"
    try:
        if wd.exists(): shutil.rmtree(wd)
        shutil.copytree(X / corpus / "papers" / pid, wd)
        found, secs, answered = texlab(wd, main)
    except Exception as e:
        return dict(corpus=corpus, paper=pid, failed=repr(e)[:300])
    finally:
        shutil.rmtree(wd, ignore_errors=True)
    keep = set(files)
    return dict(corpus=corpus, paper=pid, secs=secs, answered=answered, found=sorted({(k, n) for k, n, f in found if f in keep and n}),
                elsewhere=sorted({(k, n) for k, n, f in found if f not in keep and n}), unnamed=sum(1 for k, n, f in found if not n))


RX_BIB = re.compile(r"\\(?:bibliography|addbibresource)\s*(?:\[[^\]]*\])?\s*\{([^{}]*)\}")


def bib_state(src, main, files):
    """Whether the .bib files the paper names ship with its sources: texlab reads keys from them alone."""
    named = []
    for f in files:
        q = src / f
        if q.exists():
            text = re.sub(r"(?<!\\)%.*", "", q.read_text(encoding="utf-8", errors="replace"))
            named += [x.strip() for m in RX_BIB.finditer(text) for x in m.group(1).split(",") if x.strip()]
    if not named: return "no .bib file named"
    base = (src / main).parent
    ok = all((base / (x if x.endswith(".bib") else x + ".bib")).exists() or (src / (x if x.endswith(".bib") else x + ".bib")).exists() for x in named)
    return "the named .bib files ship" if ok else "a named .bib file does not ship"


def published():
    """texlab and the check on the same papers, judged by the same rule (naive_b67.judge: LaTeX's own log and .aux)."""
    nb = load("naive_b67", X / "adopt-protocol" / "naive_b67.py")
    CODE = {"declared twice": "XT1001", "declared nowhere": "XT1003", "key in no bibliography": "XT1005"}; KINDS = list(CODE)
    jobs = []; meta = {}
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus
        verdict = {r["item"]: r["verdict"] for r in csv.DictReader(open(C / "classification" / "reader-a.csv"))}
        if (C / "classification" / "settled.csv").exists():
            for r in csv.DictReader(open(C / "classification" / "settled.csv")): verdict[r["item"]] = r.get("label") or verdict[r["item"]]
        errs = collections.defaultdict(dict)
        for r in csv.DictReader(open(C / "classification" / "key.csv")):
            if r.get("severity", "error") == "error": errs[r["paper"]][(r["code"], r["name"])] = verdict.get(r["item"])
        for run in sorted((C / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(run))
            if not d.get("main") or not d.get("files"): continue
            pid = d["paper"]; files = [f["file"] for f in d["files"]]
            jobs.append((corpus, pid, d["main"], files)); meta[(corpus, pid)] = dict(errors=errs.get(pid, {}), main=d["main"], files=files)
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool: rs = pool.map(one_published, jobs, chunksize=1)
    shutil.rmtree(WORK, ignore_errors=True)
    json.dump(rs, open(X / "adopt-protocol" / "texlab_b67.published.json", "w"))
    n = collections.Counter(); J = collections.Counter(); secs = []; failed = [r for r in rs if r.get("failed")]
    for r in rs:
        if r.get("failed"): continue
        corpus, pid = r["corpus"], r["paper"]; C = X / corpus; M = meta[(corpus, pid)]; src = C / "papers" / pid
        n["papers"] += 1; n["papers texlab answered for"] += r["answered"]; secs.append(r["secs"])
        tex = {(k, x) for k, x in map(tuple, r["found"])}; chk = {(k, x) for k in KINDS for (c, x) in M["errors"] if c == CODE[k]}
        n["texlab diagnostics"] += len(tex); n["papers with a texlab diagnostic"] += bool(tex)
        n["texlab diagnostics in files the root does not include (not counted)"] += len(r["elsewhere"])
        bib = bib_state(src, M["main"], M["files"])
        # the registered defects of the check (all 400 papers): which of them texlab also reports
        for (c, x), v in M["errors"].items():
            if v == "defect" and c in CODE.values():
                J[("registered defect", c)] += 1; J[("registered defect texlab reports", c)] += any(CODE[k] == c and y == x for k, y in tex)
        lp = C / "L1-latex-log" / "out" / f"{pid}.json"
        if not lp.exists(): continue
        log = json.load(open(lp))
        if not log["pdf"] or log["latex_errors"]: continue
        n["papers compared"] += 1
        aux = log["aux_labels"]; undefined = set(log["undefined_references"]) - set(aux); stale = nb.stale_biblatex_bbl(src, log["main"])
        for who, items in (("texlab", tex), ("check", chk)):
            for k, x in items:
                v = nb.judge(k, x, log, aux, undefined, stale, [])
                J[(who, k, v)] += 1
                if k == "key in no bibliography": J[(who, k, bib, v)] += 1
                if v == "defect" and who == "texlab" and (k, x) not in chk: J[("defect texlab reports and the check does not", k)] += 1
                if v == "defect" and who == "check" and (k, x) not in tex: J[("defect the check reports and texlab does not", k)] += 1
    print(f"papers: {n['papers']}; failed runs: {len(failed)}" + (f" ({', '.join(r['paper'] for r in failed[:5])})" if failed else ""))
    print(f"papers texlab answered for: {n['papers texlab answered for']}; papers with a texlab diagnostic: {n['papers with a texlab diagnostic']}; texlab diagnostics: {n['texlab diagnostics']}")
    print(f"texlab diagnostics in files the root does not include (not counted): {n['texlab diagnostics in files the root does not include (not counted)']}")
    s = sorted(secs); print(f"seconds per paper, median: {s[len(s) // 2]} (includes {QUIET} s of waiting for texlab to fall quiet; not a measure of its speed)")
    print("== registered defects of the check (400 papers) that texlab also reports")
    for c in CODE.values(): print(f"   {c}: {J[('registered defect texlab reports', c)]} of {J[('registered defect', c)]}")
    print(f"== judged by LaTeX's log and .aux, on the {n['papers compared']} papers LaTeX builds to a PDF without errors")
    for who in ("texlab", "check"):
        tot = collections.Counter()
        for k in KINDS:
            row = {v: J[(who, k, v)] for v in ("defect", "not a defect", "not judged")}; tot.update(row)
            print(f"   {who}, {k}: defect {row['defect']}, not a defect {row['not a defect']}, not judged {row['not judged']}")
        print(f"   {who}, all three kinds: defect {tot['defect']}, not a defect {tot['not a defect']}, not judged {tot['not judged']}")
        for bib in ("the named .bib files ship", "a named .bib file does not ship", "no .bib file named"):
            print(f"   {who}, key in no bibliography, {bib}: " + ", ".join(f"{v} {J[(who, 'key in no bibliography', bib, v)]}" for v in ("defect", "not a defect", "not judged")))
    for k in KINDS:
        print(f"   defects texlab reports and the check does not, {k}: {J[('defect texlab reports and the check does not', k)]}")
        print(f"   defects the check reports and texlab does not, {k}: {J[('defect the check reports and texlab does not', k)]}")


def one_planted(job):
    try: return plant_one(job)
    except Exception as e: return [dict(paper=job[1]["id"], cls="*", failed=repr(e)[:300])]
    finally: shutil.rmtree(WORK / f"plant-{job[1]['id']}", ignore_errors=True)


def plant_one(job):
    corpus, row, stored, xtex = job; C = X / corpus; pid, main = row["id"], row["main_file"]; pw = WORK / f"plant-{pid}"
    if pw.exists(): shutil.rmtree(pw)
    R1 = X / "corpus-200"; os.environ["XTEX"] = xtex
    x1 = load("x1", R1 / "X1-prose-word" / "run.py"); e3 = x1.e3
    src = C / "papers" / pid; sub = Path(main).parent; root = Path(main).name
    xb = pw / "base-xtex"; shutil.copytree(src, xb); tb = pw / "base-tex"; shutil.copytree(src, tb)
    code, out, _ = e3.sh([xtex, "adopt", "--in-place", "--json", root], xb / sub, 120)
    try: report = json.loads(out)
    except Exception: report = {}
    converted = [f["file"][:-4] + ".xtex" for f in report.get("files", []) if f.get("converted")]
    xroot = root[:-4] + ".xtex"
    base, _, answered = texlab(tb / sub, root); base = {(k, n) for k, n, f in base}
    rows = []
    for cls, want in stored.items():
        xd = pw / cls / "xtex"; td = pw / cls / "tex"; shutil.copytree(xb, xd); shutil.copytree(tb, td)
        name, sites, note = e3.plant(cls, xd / sub, xroot, td / sub, root, converted)
        r = dict(paper=pid, cls=cls, planted=name or "", same_plant=(name or "") == want["planted"], answered=answered)
        if name and r["same_plant"]:
            found, _, ok = texlab(td / sub, root); new = {(k, n) for k, n, f in found} - base
            r.update(texlab=any(n == name for k, n in new), kinds=";".join(sorted(k for k, n in new if n == name)), answered=answered and ok,
                     xtex_stopped=bool(want.get("xtex_stopped")), latexmk=want.get("latexmk"))
        rows.append(r); shutil.rmtree(pw / cls, ignore_errors=True)
    shutil.rmtree(pw, ignore_errors=True)
    return rows


def planted(xtex, name):
    corpus = "corpus-6"; C = X / corpus; stored = collections.defaultdict(dict)
    for line in open(C / "P1-planted" / name / "rows.jsonl"):
        r = json.loads(line)
        if r["cls"] not in ("*", "clean") and r.get("planted") and r["cls"] not in ("A5-missing-figure", "A6-invalid-unit"): stored[r["paper"]][r["cls"]] = r
    manifest = {r["id"]: r for r in csv.DictReader(open(C / "manifest.csv"))}
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool:
        parts = pool.map(one_planted, [(corpus, manifest[p], s, str(Path(xtex).resolve())) for p, s in sorted(stored.items())], chunksize=1)
    shutil.rmtree(WORK, ignore_errors=True)
    rows = [r for part in parts for r in part if not r.get("failed")]; failed = [r["paper"] for part in parts for r in part if r.get("failed")]
    print(f"papers whose planting run failed: {len(failed)} {failed[:5]}")
    json.dump(rows, open(X / "adopt-protocol" / "texlab_b67.planted.json", "w"))
    print(f"== planted defects of batch six ({name}): papers {len(parts)}, plants {len(rows)}, planted again as stored {sum(r['same_plant'] for r in rows)}")
    for cls in sorted({r["cls"] for r in rows}):
        P = [r for r in rows if r["cls"] == cls and r["same_plant"]]; G = [r for r in P if r.get("latexmk") is not None]
        print(f"{cls}: plants {len(P)}; texlab reports {sum(bool(r.get('texlab')) for r in P)}; the check stops {sum(bool(r.get('xtex_stopped')) for r in P)}"
              f" | where the clean source builds to a PDF: plants {len(G)}; texlab reports {sum(bool(r.get('texlab')) for r in G)}; latexmk -Werror signals {sum(bool(r.get('latexmk')) for r in G)}")


RX_ANN = re.compile(r"@(id|ref|cref|Cref|autoref|pageref|cite|citep|citet|textcite|parencite)\(([^()\n]*)\)")
RX_IMPORT = re.compile(r'@import\("([^"\n]+)\.xtex"\)')


def to_latex(text):
    """The annotations written back as LaTeX, exactly as ci_patch_b67.py lowers the root of each patched copy."""
    def one(m):
        if m.group(1) == "id": return "\\label{" + m.group(2) + "}"
        return "\\" + m.group(1) + "{" + ",".join(x.strip() for x in m.group(2).split(",")) + "}"
    return RX_IMPORT.sub(lambda m: "\\input{" + m.group(1) + ".tex}", RX_ANN.sub(one, text))


def one_base(job):
    """texlab on the copy every proposal of a paper starts from: the published files, with the root converted and
    lowered back as ci_patch_b67.py writes it, and no proposal applied."""
    corpus, pid, main, xtex = job; wa = WORK / f"base-a-{pid}"; wb = WORK / f"base-b-{pid}"
    try:
        for w in (wa, wb):
            if w.exists(): shutil.rmtree(w)
        shutil.copytree(X / corpus / "papers" / pid, wa); shutil.copytree(X / corpus / "papers" / pid, wb)
        rd = (wa / main).parent; subprocess.run([xtex, "adopt", "--in-place", "--json", Path(main).name], cwd=rd, capture_output=True, timeout=120)
        text = (rd / (Path(main).name[:-4] + ".xtex")).read_bytes().decode("latin-1")
        (wb / main).write_bytes(to_latex(text).encode("latin-1"))
        found, _, answered = texlab(wb, main)
        return dict(corpus=corpus, paper=pid, answered=answered, found=sorted({(k, n) for k, n, f in found if n}))
    except Exception as e:
        return dict(corpus=corpus, paper=pid, failed=repr(e)[:300])
    finally:
        for w in (wa, wb): shutil.rmtree(w, ignore_errors=True)


def one_proposal(job):
    """texlab on one patched copy (ci-patch/<corpus>/papers/<trial>), read in place: it writes nothing there."""
    corpus, tid, main, files = job
    try:
        found, secs, answered = texlab(X / "adopt-protocol" / "ci-patch" / corpus / "papers" / tid, main)
    except Exception as e:
        return dict(corpus=corpus, trial=tid, failed=repr(e)[:300])
    return dict(corpus=corpus, trial=tid, answered=answered, found=sorted({(k, n) for k, n, f in found if n}))


def proposals(xtex):
    """The proposals of ci_patch_b67.py: what texlab on the patched copy adds to texlab on the published paper.

    A proposal's defect is one the check reports on it (its errors) or one it lets pass that the patched log reports
    (a new undefined reference, citation or duplicate), as in ci_patch_b67.py. texlab reports it when a diagnostic
    naming it is new against texlab on the published sources. A wrong word is outside what texlab checks."""
    CODE = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography"}
    files = {}
    for corpus in ("corpus-6", "corpus-7"):
        for run in (X / corpus / "A1-adopt" / "out").glob("*.json"):
            d = json.load(open(run)); files[(corpus, d["paper"])] = [f["file"] for f in d.get("files") or []]
    jobs = []; trials = {}
    for corpus in ("corpus-6", "corpus-7"):
        out = X / "adopt-protocol" / "ci-patch" / corpus
        mains = {r["id"]: r["main_file"] for r in csv.DictReader(open(out / "manifest.csv"))}
        for tr in json.load(open(out / "trials.json")):
            trials[(corpus, tr["id"])] = tr; jobs.append((corpus, tr["id"], mains[tr["id"]], files.get((corpus, tr["paper"]), [])))
    papers = sorted({(c, trials[(c, tid)]["paper"], m) for c, tid, m, _ in jobs})
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool:
        bs = pool.map(one_base, [(c, p, m, str(Path(xtex).resolve())) for c, p, m in papers], chunksize=1)
        rs = pool.map(one_proposal, jobs, chunksize=1)
    shutil.rmtree(WORK, ignore_errors=True)
    json.dump(dict(base=bs, trials=rs), open(X / "adopt-protocol" / "texlab_b67.proposals.json", "w"))
    base = {(b["corpus"], b["paper"]): {tuple(x) for x in b["found"]} for b in bs if not b.get("failed")}
    print(f"papers whose unpatched copy texlab could not read: {sum(1 for b in bs if b.get('failed'))}")
    n = collections.Counter(); failed = [r["trial"] for r in rs if r.get("failed")]
    for r in rs:
        if r.get("failed"): continue
        corpus = r["corpus"]; tr = trials[(corpus, r["trial"])]; out = X / "adopt-protocol" / "ci-patch" / corpus
        if (corpus, tr["paper"]) not in base: n["trials without a base"] += 1; continue
        new = {tuple(x) for x in r["found"]} - base[(corpus, tr["paper"])]
        P = json.load(open(out / "L1-latex-log" / "out" / f"{r['trial']}.json")); K = json.load(open(X / corpus / "L1-latex-log" / "out" / f"{tr['paper']}.json"))
        logged = ({("declared nowhere", x) for x in set(P["undefined_references"]) - set(K["undefined_references"])}
                  | {("key in no bibliography", x) for x in set(P["undefined_citations"]) - set(K["undefined_citations"])}
                  | {("declared twice", x) for x in set(P["labels_defined_twice"]) - set(K["labels_defined_twice"])})
        n["trials"] += 1
        if tr["errors"]:
            n["the check reports an error"] += 1
            words = [x for c, x in tr["errors"] if c == "XT1020"]; exist = [(CODE[c], x) for c, x in tr["errors"] if c in CODE]
            n["  texlab reports it"] += any(e in new for e in exist)
            n["  of which a wrong word alone"] += bool(words) and not exist
        else:
            harmless = tr["kind"] in ("ref", "move")
            if harmless:
                n["a harmless proposal"] += 1; n["  texlab: a new diagnostic (a false alarm)"] += bool(new)
            else:
                n["a proposed defect the check lets pass"] += 1
                if logged:
                    n["  the log reports it"] += 1; n["  the log reports it, and texlab too"] += bool(logged & new)
    print(f"== texlab on the patched copies of the proposals: trials {n['trials']}, failed runs {len(failed)}, trials without a base {n['trials without a base']}")
    for key in ("the check reports an error", "  texlab reports it", "  of which a wrong word alone", "a proposed defect the check lets pass", "  the log reports it",
                "  the log reports it, and texlab too", "a harmless proposal", "  texlab: a new diagnostic (a false alarm)"):
        print(f"   {key}: {n[key]}")


if __name__ == "__main__":
    if sys.argv[1] == "published": published()
    elif sys.argv[1] == "planted": planted(sys.argv[2], sys.argv[3])
    elif sys.argv[1] == "proposals": proposals(sys.argv[2])
    else:
        found, secs, answered = texlab(sys.argv[2], sys.argv[3])
        for x in sorted(found): print(*x)
        print(f"{len(found)} diagnostics in {secs} s; answered for the root: {answered}")
