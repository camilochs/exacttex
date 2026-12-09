"""Keys of the adoption protocol (experiments/adopt-protocol/), added to numbers.py's table by add().

Everything is recomputed here from the runners' raw outputs (A1-adopt/<out>/<paper>.json,
E1-specificity/<out>/files.csv, L1-latex-log/out/<paper>.json, P1-planted/<out>/rows.jsonl and the
readers' files); the scripts registered with the batches print the same figures by their own code, and
a difference between the two is a defect of one of them. The labels of the five earlier batches come
from adopt-protocol/score.py, the one place that reads every packet.

Prefixes: ad.past (the five earlier batches under this protocol, build f34d31d), ad.old (the same with
build b9f1d75), ad.und (the undeclared-name reports the readers labelled), b6, b7, b67 (batches six,
seven and the two pooled), arb.<batch> (LaTeX's log and .aux), pl.<set> (planted defects)."""
import collections, random, contextlib, csv, glob, hashlib, importlib.util, io, json, math, re, sys
from pathlib import Path

BUILD, OLD = "out-f34d31d", "out-b9f1d75"
PAST = ["corpus-200", "corpus-heldout", "corpus-round3", "corpus-final", "corpus-confirm"]
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography", "XT1020": "prose word against class",
         "XT1009": "imported file not found", "XT2004": "declared nowhere", "XT2006": "declared nowhere", "XT2005": "key in no bibliography",
         "XT2007": "prefix against class", "XT1004": "prefix against class"}   # XT1004: the prefix error of builds before f34d31d
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "algocfline": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm",
          "lstlisting": "listing", "lstnumber": "listing", "listing": "listing"}
CLASS = re.compile(r"(?:is an?|target is(?: an?)?) ([a-z]+)")
PLANTS = {"ref": "A1-broken-ref", "cite": "A2-missing-cite", "dup": "A3-duplicate-id", "prefix": "A4-wrong-class", "word": "A7-wrong-word",
          "figure": "A5-missing-figure", "unit": "A6-invalid-unit"}


def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def past_labels(X):
    """{(corpus, paper, code, name): label} of every packet of the five earlier batches."""
    old = sys.argv; sys.argv = ["score.py", "none"]
    try:
        spec = importlib.util.spec_from_file_location("score", X / "adopt-protocol" / "score.py"); m = importlib.util.module_from_spec(spec)
        with contextlib.redirect_stdout(io.StringIO()): spec.loader.exec_module(m)
    finally: sys.argv = old
    return m.L


def runs(X, corpus, out):
    return [json.load(open(p)) for p in sorted(glob.glob(str(X / corpus / "A1-adopt" / out / "*.json")))]


def adoption(put, prefix, papers, source):
    t = collections.Counter()
    for d in papers:
        t["papers"] += 1; t["refused"] += d.get("check_exit") not in (0, None); t["unchecked"] += d.get("check_exit") is None
        for f in d.get("files", []):
            t["files"] += 1; t["converted"] += bool(f.get("converted")); t["ids"] += f["ids"]; t["refs"] += f["refs"]; t["cites"] += f["citations"]; t["imports"] += f["imports"]
        for v in (d.get("identity") or {}).values():
            t["emitted"] += 1; t["emitted.identical"] += v == "identical"; t["emitted.import"] += v.startswith("identical but"); t["emitted.differs"] += v in ("differs", "not emitted")
    for k in ("papers", "refused", "unchecked", "files", "converted", "ids", "refs", "cites", "imports", "emitted", "emitted.identical", "emitted.import", "emitted.differs"):
        put(f"{prefix}.{k}", t[k], source)
    return t


def transport(put, prefix, files_csv):
    rows = [r for f in files_csv for r in csv.DictReader(open(f))]
    put(f"{prefix}.transport.files", len(rows), files_csv); put(f"{prefix}.transport.identical", sum(r["identical"] == "True" for r in rows), files_csv)
    put(f"{prefix}.transport.clean", sum(int(r["errors"] or 0) == 0 and int(r["advisories"] or 0) == 0 for r in rows), files_csv)


def kappa(pairs):
    n = len(pairs)
    if not n: return 1.0
    po = sum(a == b for a, b in pairs) / n; pa = collections.Counter(a for a, _ in pairs); pb = collections.Counter(b for _, b in pairs)
    pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
    return (po - pe) / (1 - pe) if pe < 1 else 1.0


def batch_labels(folder):
    """{(paper, check, name): label} of a batch's own packet, and the readers' agreement."""
    key = {int(r["item"]): r for r in csv.DictReader(open(folder / "key.csv"))}
    rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(folder / f"reader-{n}.csv"))} for n in "ab"]
    settled = {int(r["item"]): r["label"].strip().lower() for r in csv.DictReader(open(folder / "settled.csv"))} if (folder / "settled.csv").exists() else {}
    L = {}; pairs = []
    for i, k in key.items():
        a, b = rd[0][i], rd[1][i]; pairs.append((a, b))
        L[(k["paper"], k["check"], k["name"])] = "cannot tell" if "cannot tell" in (a, b) else a if a == b else settled.get(i, "split")
    return L, dict(items=len(pairs), agree=sum(a == b for a, b in pairs), kappa=round(kappa(pairs), 2), errors=sum(k["severity"] == "error" for k in key.values()),
                   advisories=sum(k["severity"] == "advisory" for k in key.values()))


def classes(papers, label_of):
    """Distinct (paper, code, name) per (severity, label), with the papers and the record counts."""
    names = collections.defaultdict(set); rec = collections.Counter()
    for d in papers:
        for severity, records in (("error", d.get("errors", [])), ("advisory", d.get("advisory_items", []))):
            for r in records:
                name = r.get("name") or ""; label = label_of(d["paper"], r["code"], name) if r["code"] in CHECK else "outside the brief"
                names[(severity, label)].add((d["paper"], r["code"], name)); rec[(severity, label)] += 1
    return names, rec


def put_classes(put, put_share, prefix, names, rec, source):
    for severity in ("error", "advisory"):
        for label, tag in (("defect", "defect"), ("not a defect", "notdefect"), ("split", "split"), ("cannot tell", "canttell"), ("unread", "unread"), ("outside the brief", "outside")):
            s = names.get((severity, label), set())
            put(f"{prefix}.{severity}.{tag}", len(s), source); put(f"{prefix}.{severity}.{tag}.papers", len({p for p, _, _ in s}), source); put(f"{prefix}.{severity}.{tag}.records", rec.get((severity, label), 0), source)
        allof = set().union(*[v for (sv, _), v in names.items() if sv == severity]) if any(sv == severity for sv, _ in names) else set()
        put(f"{prefix}.{severity}.all", len(allof), source); put(f"{prefix}.{severity}.all.papers", len({p for p, _, _ in allof}), source)
        for code in sorted({c for _, c, _ in allof}): put(f"{prefix}.{severity}.{code}", sum(c == code for _, c, _ in allof), source)
        for code in sorted({c for _, c, _ in allof}): put(f"{prefix}.{severity}.{code}.papers", len({p for p, c, _ in allof if c == code}), source)
        for (sv, label), s in names.items():
            if sv != severity or label not in ("defect", "not a defect"): continue
            for code in sorted({c for _, c, _ in allof}): put(f"{prefix}.{severity}.{code}.{'defect' if label == 'defect' else 'notdefect'}", sum(c == code for _, c, _ in s), source)
            if label == "defect":
                for code in sorted({c for _, c, _ in allof}): put(f"{prefix}.{severity}.{code}.defect.papers", len({p for p, c, _ in s if c == code}), source)
    good = len(names.get(("error", "defect"), set())); bad = len(names.get(("error", "not a defect"), set())) + len(names.get(("error", "outside the brief"), set()))
    put(f"{prefix}.error.false", bad, source); put(f"{prefix}.error.false.papers", len({p for k in (("error", "not a defect"), ("error", "outside the brief")) for p, _, _ in names.get(k, set())}), source)
    if good + bad: put_share(f"{prefix}.precision", good, good + bad, source)


BBL_VERSION = "3.3"   # the biblatex of the local TeX Live 2026; AMENDMENT-2-6-7.md
RX_BBL = re.compile(r"biblatex bbl format version ([0-9.]+)")


def stale_biblatex_bbl(paper_dir, main):
    """As adopt-protocol/arbiter.py: a shipped biblatex .bbl of another format version than the installed one."""
    for bbl in (paper_dir / main).parent.glob("*.bbl"):
        m = RX_BBL.search(bbl.read_text(encoding="latin-1", errors="replace")[:400])
        if m and m.group(1) != BBL_VERSION: return True
    return False


def arbiter(put, prefix, papers, log_dir, source, label_of=None):
    n = collections.Counter()
    def versus(paper, code, name, latex):   # LaTeX's verdict on one error beside the readers' label
        if label_of is None or latex is None: return
        defect = label_of(paper, code, name) == "defect"; n["settled.readers.agree"] += defect == latex; n["settled.readers.differ"] += defect != latex
    for d in papers:
        lp = log_dir / f"{d['paper']}.json"
        if not lp.exists(): n["norun"] += 1; continue
        log = json.load(open(lp)); n["papers"] += 1
        if not log["pdf"]: n["nopdf"] += 1; continue
        if log["latex_errors"]: n["witherrors"] += 1; continue
        n["compared"] += 1; aux = log["aux_labels"]; undefined = set(log["undefined_references"]) - set(aux); seen = set(); mine = collections.defaultdict(set)
        stale = stale_biblatex_bbl(log_dir.parent.parent / "papers" / d["paper"], log["main"]); n["stale"] += stale
        for severity, records in (("error", d.get("errors", [])), ("advisory", d.get("advisory_items", []))):
            for r in records:
                code, name = r["code"], r.get("name") or ""
                if (code, name) in seen: continue
                seen.add((code, name))
                if code in ("XT1003", "XT2004", "XT2006"):
                    mine["ref"].add(name); state = "defined" if name in aux else "undefined" if name in undefined else "notset"
                    kind = "err" if severity == "error" else "adv"; n[f"{kind}.name"] += 1; n[f"{kind}.name.{state}"] += 1
                    if severity == "error": versus(d["paper"], code, name, {"undefined": True, "defined": False}.get(state))
                elif code == "XT1001": mine["dup"].add(name); n["err.dup"] += 1; n["err.dup.inlog"] += name in log["labels_defined_twice"]; versus(d["paper"], code, name, True if name in log["labels_defined_twice"] else None)
                elif code == "XT1005" and stale: mine["cite"].add(name); n["err.cite.notjudged"] += 1
                elif code == "XT1005": mine["cite"].add(name); n["err.cite"] += 1; n["err.cite.inlog"] += name in log["undefined_citations"]; versus(d["paper"], code, name, True if name in log["undefined_citations"] else None)
                elif code in ("XT1020", "XT2007"):
                    said = CLASS.search(r.get("message", "")); anchor = aux.get(name, ""); kind = FAMILY.get(anchor.split(".")[0], anchor.split(".")[0]) if anchor else ""
                    if not said or not kind: n["kind.noanchor"] += 1; continue
                    agree = FAMILY.get(said.group(1), said.group(1)) == kind
                    n["kind"] += 1; n["kind.agree"] += agree
                    if severity == "error": n["kind.err"] += 1; n["kind.err.agree"] += agree; versus(d["paper"], code, name, agree)
        for tag, names, reported in (("only.ref", undefined, mine["ref"]), ("only.dup", log["labels_defined_twice"], mine["dup"]), ("only.cite", [] if stale else log["undefined_citations"], mine["cite"])):
            rest = [x for x in set(names) - reported if "@" not in x]; n[tag] += len(rest); n[tag + ".papers"] += bool(rest)
            if log.get("exit") == "timeout": n[tag + ".timeout"] += len(rest)   # a run killed at the time limit: its log is of a first pass
        n["timeout"] += log.get("exit") == "timeout"
    for k in ("papers", "nopdf", "witherrors", "compared", "err.name", "err.name.undefined", "err.name.defined", "err.name.notset", "adv.name", "adv.name.defined", "adv.name.undefined", "adv.name.notset",
              "err.dup", "err.dup.inlog", "err.cite", "err.cite.inlog", "err.cite.notjudged", "stale", "kind", "kind.agree", "kind.err", "kind.err.agree", "kind.noanchor", "only.ref", "only.ref.papers", "only.dup", "only.dup.papers", "only.cite", "only.cite.papers"):
        put(f"{prefix}.{k}", n[k], source)
    put(f"{prefix}.err.judged", n["err.name"] + n["err.dup"] + n["err.cite"], source)
    put(f"{prefix}.err.confirmed", n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"], source)
    # every error LaTeX settles in the check's favour: its log reports the name, or its .aux gives the class the check gave
    put(f"{prefix}.err.latex.confirms", n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"], source)
    put(f"{prefix}.err.latex.contradicts", n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"]), source)
    return n


def planted(put, prefix, rows_file):
    rows = [json.loads(l) for l in open(rows_file)]; clean = [r for r in rows if r["cls"] == "clean"]
    put(f"{prefix}.papers", len({r["paper"] for r in rows}), [rows_file]); put(f"{prefix}.leftout", sum(r["cls"] == "*" for r in rows), [rows_file]); put(f"{prefix}.planted", len(clean), [rows_file])
    put(f"{prefix}.built", sum(bool(r["latexmk_pdf"]) for r in clean), [rows_file]); put(f"{prefix}.built.refused", sum(bool(r["latexmk_pdf"]) and r["latexmk_exit"] != 0 for r in clean), [rows_file]); put(f"{prefix}.built.passing", sum(bool(r["latexmk_pdf"]) and r["latexmk_exit"] == 0 for r in clean), [rows_file])
    for tag, cls in PLANTS.items():
        P = [r for r in rows if r["cls"] == cls and r.get("planted")]; B = [r for r in P if "latexmk" in r]
        for k, v in (("n", len(P)), ("stopped", sum(bool(r.get("xtex_stopped")) for r in P)), ("reported", sum(bool(r.get("xtex_reported")) for r in P)),
                     ("naive", sum(bool(r.get("naive")) for r in P)), ("built", len(B)), ("latexmk", sum(bool(r.get("latexmk")) for r in B))):
            put(f"{prefix}.{tag}.{k}", v, [rows_file])
        for k, num, den in (("stopped", sum(bool(r.get("xtex_stopped")) for r in P), len(P)), ("reported", sum(bool(r.get("xtex_reported")) for r in P), len(P)),
                            ("naive", sum(bool(r.get("naive")) for r in P), len(P)), ("latexmk", sum(bool(r.get("latexmk")) for r in B), len(B))):
            put(f"{prefix}.{tag}.{k}.pct", int(round(100.0 * num / den)) if den else 0, [rows_file])
        # The gate: plants in papers whose clean build passes under -Werror. On a paper whose clean build already
        # fails, -Werror cannot signal a new defect; the check, which reads only the annotated names, still can.
        ok = {r["paper"] for r in clean if r["latexmk_pdf"] and r["latexmk_exit"] == 0}
        G = [r for r in B if r["paper"] in ok]
        for k, num in (("gate.n", len(G)), ("gate.werror", sum(r.get("latexmk_exit") not in (0, None) for r in G)), ("gate.stopped", sum(bool(r.get("xtex_stopped")) for r in G))):
            put(f"{prefix}.{tag}.{k}", num, [rows_file])
            if k != "gate.n": put(f"{prefix}.{tag}.{k}.pct", int(round(100.0 * num / len(G))) if G else 0, [rows_file])


def add(put, put_share, PENDING, X):
    A = X / "adopt-protocol"; bins = X / "corpus-200" / "bin"
    assert sha(bins / "xtex-f34d31d") == sha(bins / "xtex-3f8e61f"), "the transport of the earlier batches was run with another binary"
    put("ad.build.sha256", sha(bins / "xtex-f34d31d"), [bins / "xtex-f34d31d"])
    L = past_labels(X); lab = lambda corpus: (lambda paper, code, name: L.get((corpus, paper, code, name), "unread"))
    # ---- the five earlier batches, in sample
    for prefix, out in (("ad.past", BUILD), ("ad.old", OLD)):
        every = []; names = collections.defaultdict(set); rec = collections.Counter(); src = [X / c / "A1-adopt" / out for c in PAST]
        for corpus in PAST:
            papers = runs(X, corpus, out); assert len(papers) == 200, (corpus, out, len(papers)); every += papers
            n, r = classes(papers, lab(corpus))
            for k, v in n.items(): names[k] |= {(f"{corpus}/{p}", c, x) for p, c, x in v}
            rec.update(r)
        adoption(put, prefix, every, src); put_classes(put, put_share, prefix, names, rec, src + [A / "score.py"])
        stopped = {(c, p, code, x) for (sv, _), v in names.items() if sv == "error" for cp, code, x in v for c, p in [cp.split("/")]}
        found = {k for k, v in L.items() if v == "defect"}
        put(f"{prefix}.defects.found", len(found), [A / "score.py"]); put(f"{prefix}.defects.stopped", len(found & stopped), src)
        put(f"{prefix}.defects.notstopped.prefix", sum(k[2] == "XT1004" for k in found - stopped), src); put(f"{prefix}.defects.notstopped.other", sum(k[2] != "XT1004" for k in found - stopped), src)
    put("ad.past.batches", len(PAST), "the five folders")
    transport(put, "ad.past", [X / c / "E1-specificity" / "out-3f8e61f" / "files.csv" for c in PAST])
    # ---- the undeclared-name reports the readers labelled (the measurement behind the rule)
    und = {k: v for k, v in L.items() if k[2] == "XT1003"}; put("ad.und.items", len(und), [A / "score.py"])
    put("ad.und.defect", sum(v == "defect" for v in und.values()), [A / "score.py"]); put("ad.und.notdefect", sum(v == "not a defect" for v in und.values()), [A / "score.py"])
    we = A / "written_elsewhere.out"
    if we.exists():
        t = we.read_text(); g = lambda label, where: int(re.search(rf"(\d+)\s+{label}\s+{where}", t).group(1)) if re.search(rf"(\d+)\s+{label}\s+{where}", t) else 0
        assert int(re.search(r"labelled undeclared-name reports: (\d+)", t).group(1)) == len(und)
        put("ad.und.notdefect.elsewhere", g("not a defect", "written elsewhere"), [we]); put("ad.und.defect.elsewhere", g("defect", "written elsewhere"), [we])
        put("ad.und.defect.nowhere", g("defect", "written nowhere else"), [we])
    else: PENDING["ad.und.notdefect.elsewhere"] = "adopt-protocol/written_elsewhere.out (python3 written_elsewhere.py > written_elsewhere.out)"
    # ---- LaTeX's log and .aux on the earlier batches that have a run
    for tag, corpus in (("arb.r1", "corpus-200"), ("arb.r2", "corpus-heldout"), ("arb.r3", "corpus-round3"), ("arb.final", "corpus-final"), ("arb.confirm", "corpus-confirm")):
        logs = X / corpus / "L1-latex-log" / "out"
        if len(list(logs.glob("*.json"))) == 200: arbiter(put, tag, runs(X, corpus, BUILD), logs, [logs, X / corpus / "A1-adopt" / BUILD])
        else: PENDING[f"{tag}.compared"] = f"{corpus}/L1-latex-log/out"
    # ---- partial erasure on real papers (adopt-protocol/erasure.py, ERASURE-RESULTS.md)
    er = collections.Counter(); src = []
    for corpus, out in [(c, BUILD) for c in PAST] + [("corpus-6", "out"), ("corpus-7", "out")]:
        folder = X / corpus / "E4-erasure" / out
        if not folder.is_dir(): continue
        src.append(folder); er["batches"] += 1
        for f in folder.glob("*.json"):
            r = json.load(open(f)); er["papers"] += 1
            if r.get("skipped"): er["skipped"] += 1; er["unfaithful"] += r["skipped"] == "eraser not faithful"; continue
            er["tested"] += 1; er["annotations"] += r["annotations"]
            for t in r["trials"]: er["trials"] += 1; er["refused"] += t["exit"] != 0
    for k in ("batches", "papers", "tested", "skipped", "unfaithful", "annotations", "trials", "refused"): put(f"er.{k}", er[k], src or "no erasure run")
    # ---- planted defects
    for tag, corpus, out in (("pl.dev", "corpus-200", BUILD), ("pl.b6", "corpus-6", "out")):
        f = X / corpus / "P1-planted" / out / "rows.jsonl"
        if f.exists() and (f.parent / "results.csv").exists(): planted(put, tag, f)
        else: PENDING[f"{tag}.papers"] = f"{corpus}/P1-planted/{out}/rows.jsonl"
    # ---- additional analyses on batches six and seven, not registered (naive_b67.py, extra_b67.py; 2026-12-03)
    nb = A / "naive_b67.out"
    if nb.exists():
        s = nb.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("naive.b67.compared", g(r"papers compared[^:]*: (\d+)"), [nb]); put("naive.b67.papers", g(r"raises an error: (\d+)"), [nb])
        put("naive.b67.errors", g(r"naive errors: (\d+)"), [nb])
        for k, rx in (("defect", r"\n  defect: (\d+)"), ("notdefect", r"\n  not a defect: (\d+)"), ("notjudged", r"\n  not judged: (\d+)")): put(f"naive.b67.{k}", g(rx), [nb])
        put("naive.b67.judged", g(r"\n  defect: (\d+)") + g(r"\n  not a defect: (\d+)"), [nb])
        put_share("naive.b67.precision", g(r"\n  defect: (\d+)"), g(r"\n  defect: (\d+)") + g(r"\n  not a defect: (\d+)"), [nb])
        for tag, kind in (("dup", "declared twice"), ("ref", "declared nowhere"), ("cite", "key in no bibliography"), ("prefix", "prefix against class"), ("word", "prose word against class")):
            m = re.search(re.escape(kind) + r": defect (\d+), not a defect (\d+), not judged (\d+)", s)
            put(f"naive.b67.{tag}.defect", int(m.group(1)), [nb]); put(f"naive.b67.{tag}.notdefect", int(m.group(2)), [nb])
        # Like for like with the check: the check reports a prefix only as an advisory,
        # so the naive checker's precision is also given without its prefix errors.
        kinds = [re.search(re.escape(k) + r": defect (\d+), not a defect (\d+)", s) for k in ("declared twice", "declared nowhere", "key in no bibliography", "prose word against class")]
        d4 = sum(int(m.group(1)) for m in kinds); n4 = sum(int(m.group(2)) for m in kinds)
        put_share("naive.b67.noprefix.precision", d4, d4 + n4, [nb])
    else: PENDING["naive.b67.errors"] = "adopt-protocol/naive_b67.out"
    # ---- texlab, the language server, on the same 400 papers and the same plants (texlab_b67.py; additional, 2026-12-03)
    tl = A / "texlab_b67.out"; tlp = A / "texlab_b67.planted.json"
    if tl.exists() and tlp.exists():
        s = tl.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("tl.papers", g(r"^papers: (\d+)"), [tl]); put("tl.failed", g(r"failed runs: (\d+)"), [tl]); put("tl.answered", g(r"papers texlab answered for: (\d+)"), [tl])
        put("tl.diag.papers", g(r"papers with a texlab diagnostic: (\d+)"), [tl]); put("tl.diag", g(r"texlab diagnostics: (\d+)"), [tl])
        reg = {c: re.search(c + r": (\d+) of (\d+)", s) for c in ("XT1001", "XT1003", "XT1005")}
        put("tl.reg.reported", sum(int(m.group(1)) for m in reg.values()), [tl]); put("tl.reg.n", sum(int(m.group(2)) for m in reg.values()), [tl])
        put("tl.compared", g(r"on the (\d+) papers LaTeX builds"), [tl])
        J = {}
        for who in ("texlab", "check"):
            for tag, kind in (("dup", "declared twice"), ("ref", "declared nowhere"), ("key", "key in no bibliography"), ("all", "all three kinds")):
                m = re.search(who + ", " + re.escape(kind) + r": defect (\d+), not a defect (\d+), not judged (\d+)", s)
                J[(who, tag)] = tuple(int(x) for x in m.groups())
                for i, k in enumerate(("defect", "not", "nj")): put(f"tl.{who}.{tag}.{k}", J[(who, tag)][i], [tl])
                put(f"tl.{who}.{tag}.judged", J[(who, tag)][0] + J[(who, tag)][1], [tl])
            for tag, label in (("ship", "the named .bib files ship"), ("missing", "a named .bib file does not ship"), ("none", "no .bib file named")):
                m = re.search(who + r", key in no bibliography, " + re.escape(label) + r": defect (\d+), not a defect (\d+), not judged (\d+)", s)
                put(f"tl.{who}.key.{tag}.defect", int(m.group(1)), [tl]); put(f"tl.{who}.key.{tag}.not", int(m.group(2)), [tl]); put(f"tl.{who}.key.{tag}.judged", int(m.group(1)) + int(m.group(2)), [tl])
            d, nd, _ = J[(who, "all")]; put_share(f"tl.{who}.all.precision", d, d + nd, [tl])
        dd = J[("texlab", "dup")]; rr = J[("texlab", "ref")]
        cd_, cr_ = J[("check", "dup")], J[("check", "ref")]
        put("tl.check.nokey.defect", cd_[0] + cr_[0], [tl]); put("tl.check.nokey.judged", cd_[0] + cd_[1] + cr_[0] + cr_[1], [tl])
        put("tl.texlab.nokey.defect", dd[0] + rr[0], [tl]); put("tl.texlab.nokey.judged", dd[0] + dd[1] + rr[0] + rr[1], [tl])
        put_share("tl.texlab.nokey.precision", dd[0] + rr[0], dd[0] + dd[1] + rr[0] + rr[1], [tl])
        put("tl.extra", sum(int(x) for x in re.findall(r"defects texlab reports and the check does not, [^:]+: (\d+)", s)), [tl])
        put("tl.only.check", sum(int(x) for x in re.findall(r"defects the check reports and texlab does not, [^:]+: (\d+)", s)), [tl])
        # the plants: texlab's verdict joined to the stored row of the same plant, on all plants and where the gate can act
        rows_file = X / "corpus-6" / "P1-planted" / "out" / "rows.jsonl"; rows = [json.loads(l) for l in open(rows_file)]
        clean = {r["paper"]: r for r in rows if r["cls"] == "clean"}; ok = {p for p, r in clean.items() if r["latexmk_pdf"] and r["latexmk_exit"] == 0}
        T = {(r["paper"], r["cls"]): r for r in json.load(open(tlp)) if r.get("same_plant")}
        for tag in ("ref", "cite", "dup", "word"):
            cls = PLANTS[tag]; P = [r for r in rows if r["cls"] == cls and r.get("planted") and (r["paper"], cls) in T]
            G = [r for r in P if "latexmk" in r and r["paper"] in ok]
            put(f"tl.pl.{tag}.n", len(P), [tlp]); put(f"tl.pl.{tag}.reported", sum(bool(T[(r["paper"], cls)].get("texlab")) for r in P), [tlp])
            put(f"tl.pl.{tag}.gate.n", len(G), [tlp]); put(f"tl.pl.{tag}.gate.reported", sum(bool(T[(r["paper"], cls)].get("texlab")) for r in G), [tlp])
        # texlab on the patched copies of the proposals, against the same copy without the proposal
        sec = s[s.index("== texlab on the patched copies"):]; gp = lambda label: int(re.search(r"\n\s*" + re.escape(label) + r": (\d+)", sec).group(1))
        put("tl.ci.err", gp("the check reports an error"), [tl]); put("tl.ci.err.texlab", gp("texlab reports it"), [tl]); put("tl.ci.words", gp("of which a wrong word alone"), [tl])
        put("tl.ci.pass.log", gp("the log reports it"), [tl]); put("tl.ci.pass.log.texlab", gp("the log reports it, and texlab too"), [tl])
        put("tl.ci.harmless", gp("a harmless proposal"), [tl]); put("tl.ci.harmless.alarm", gp("texlab: a new diagnostic (a false alarm)"), [tl])
        put("tl.ci.union.texlab", gp("texlab reports it") + gp("the log reports it, and texlab too"), [tl])
    else: PENDING["tl.papers"] = "adopt-protocol/texlab_b67.out"
    # ---- the check's advisories on names and keys, judged as texlab's diagnostics are (advisories_b67.py)
    av = A / "advisories_b67.out"
    if av.exists() and tl.exists():
        s = av.read_text(); m = re.search(r"advisories, declared nowhere: defect (\d+), not a defect (\d+), not judged (\d+)", s)
        put("av.ref.defect", int(m.group(1)), [av]); put("av.ref.not", int(m.group(2)), [av])
        cd_ = int(re.search(r"check, declared twice: defect (\d+)", tl.read_text()).group(1)); cr_ = int(re.search(r"check, declared nowhere: defect (\d+)", tl.read_text()).group(1))
        put("tl.check.withadv.defect", cd_ + cr_ + int(m.group(1)), [av, tl]); put("tl.check.withadv.judged", cd_ + cr_ + int(m.group(1)) + int(m.group(2)), [av, tl])
        put_share("tl.check.withadv.precision", cd_ + cr_ + int(m.group(1)), cd_ + cr_ + int(m.group(1)) + int(m.group(2)), [av, tl])
    else: PENDING["av.ref.defect"] = "adopt-protocol/advisories_b67.out"
    # ---- annotated references an unavailable label inventory leaves unchecked (unchecked_b67.py; additional, 2026-12-03)
    uc = A / "unchecked_b67.out"
    if uc.exists():
        s = uc.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("uc.papers", g(r"papers converted and checked: (\d+)"), [uc]); put("uc.hit", g(r"left unchecked \(XT2009\): (\d+)"), [uc])
        put("uc.refs", g(r"annotated references left unchecked: (\d+)"), [uc])
        put("uc.stop", g(r"cause, in (\d+) papers: recognition stops"), [uc]); put("uc.edge", g(r"cause, in (\d+) papers: a file named by"), [uc])
    else: PENDING["uc.hit"] = "adopt-protocol/unchecked_b67.out"
    ex = A / "extra_b67.out"
    if ex.exists():
        s = ex.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("b67.dup.names", g(r"declared twice \(XT1001 items, both batches\): (\d+)"), [ex]); put("b67.dup.unreferenced", g(r"never referred to outside a \\label: (\d+)"), [ex])
        put("b67.dup.referenced", g(r"declared twice \(XT1001 items, both batches\): (\d+)") - g(r"never referred to outside a \\label: (\d+)"), [ex])
        put("b67.style.cleveref", g(r"load cleveref: (\d+)"), [ex]); put("b67.style.word", g(r"write a word before \\ref: (\d+)"), [ex])
        put("b67.style.cref", g(r"use \\cref or \\Cref: (\d+)"), [ex]); put("b67.bib.unavailable", g(r"bibliography unavailable \(XT2001\): (\d+)"), [ex])
        m = re.search(r"planted run, batch six: (\d+) papers; cs (\d+) \((\d+)%\)", s); put("pl.b6.cs", int(m.group(2)), [ex]); put("pl.b6.cs.pct", int(m.group(3)), [ex])
        m = re.search(r"batch six: (\d+) papers; cs (\d+) \((\d+)%\)", s.split("\n")[-2] if s.endswith("\n") else s.split("\n")[-1]); put("b6.cs.pct", int(m.group(3)), [ex])
    else: PENDING["b67.dup.unreferenced"] = "adopt-protocol/extra_b67.out"
    # ---- proposed changes on published papers (adopt-protocol/revisions.py; additional, not registered)
    rv = collections.Counter(); kinds = collections.Counter(); src = []
    for corpus in ("corpus-6", "corpus-7"):
        folder = X / corpus / "E5-revisions" / "out"
        if not folder.is_dir(): continue
        src.append(folder)
        for f in sorted(folder.glob("*.json")):
            r = json.load(open(f)); rv["papers"] += 1
            if r.get("skipped"): rv["skipped"] += 1; continue
            rv["tested"] += 1; rv["with.trials"] += bool(r["trials"])
            for tr in r["trials"]:
                rv["trials"] += 1; kinds[tr["kind"]] += 1
                rv["hold"] += all(tr[k] for k in ("P1", "P2", "P3", "P4", "P5"))
                for k in ("P1", "P2", "P3", "P4", "P5"): rv[k] += bool(tr[k])
                rv["changes.verdict"] += bool(tr.get("changes_verdict")); rv["refused.by.check"] += not tr.get("accepted_by_check", True)
                rv["accept.rewritten"] += tr.get("accept") == "rewritten"; rv["accept.refused"] += tr.get("accept") == "refused"
    if src:
        for k, v in rv.items(): put(f"rv.{k}", v, src)
        for k, v in kinds.items(): put(f"rv.kind.{k}", v, src)
    else: PENDING["rv.trials"] = "corpus-6|7/E5-revisions/out"
    # ---- the check against LaTeX's own run on every declaration and every problem LaTeX reports (latex_side_b67.py)
    ls_ = A / "latex_side_b67.out"
    if ls_.exists():
        s = ls_.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        for k, rx in (("agree", r"\n   agree: (\d+)"), ("differ", r"\n   differ: (\d+)\n"), ("unknown", r"\n   unknown type: (\d+)"), ("noanchor", r"\n   no anchor in the \.aux: (\d+)")):
            put(f"cls.b67.{k}", g(rx), [ls_])
        diffs = re.findall(r"differ: \('([0-9.]+)'", s); top = collections.Counter(diffs).most_common(1)[0]
        put("cls.b67.differ.top.paper", top[0], [ls_]); put("cls.b67.differ.top.n", top[1], [ls_]); put("cls.b67.differ.papers", len(set(diffs)), [ls_])
        put_share("cls.b67.agree", g(r"\n   agree: (\d+)"), g(r"\n   agree: (\d+)") + g(r"\n   differ: (\d+)\n"), [ls_])
        for m in re.finditer(r"\n   (reference|duplicate|citation)\|(stopped|advisory|silent: [A-Za-z ,]+?): (\d+) in (\d+) papers", s):
            tag = {"stopped": "stopped", "advisory": "advisory", "silent: left as LaTeX by the converter": "left", "silent: bibliography unavailable": "nobib", "silent: annotated, not reported": "annotated"}[m.group(2)]
            put(f"cov.b67.{m.group(1)}.{tag}", int(m.group(3)), [ls_]); put(f"cov.b67.{m.group(1)}.{tag}.papers", int(m.group(4)), [ls_])
        put("cov.b67.compared", g(r"papers compared \(LaTeX builds a PDF without errors, within the time limit\): (\d+)"), [ls_])
        cov = collections.Counter()
        for m in re.finditer(r"\n   (reference|duplicate|citation)\|(stopped|advisory|silent: [A-Za-z ,]+?): (\d+) in (\d+) papers", s):
            cov[{"stopped": "stopped", "advisory": "advisory", "silent: left as LaTeX by the converter": "left", "silent: bibliography unavailable": "nobib", "silent: annotated, not reported": "annotated"}[m.group(2)]] += int(m.group(3))
        put("cov.b67.all", sum(cov.values()), [ls_])
        for tag in ("stopped", "annotated", "left"): put(f"cov.b67.all.{tag}", cov[tag], [ls_])
        put("cls.b67.judged", g(r"\n   agree: (\d+)") + g(r"\n   differ: (\d+)\n"), [ls_])
        put("werror.clean.fail", g(r"\n   papers: (\d+)"), [ls_]); put("werror.clean.fail.none", g(r"none of the three in LaTeX's log: (\d+)"), [ls_])
        put("werror.clean.fail.texerrors", s.count("(LaTeX errors in the log run)"), [ls_])
    else: PENDING["cls.b67.agree"] = "adopt-protocol/latex_side_b67.out"
    # ---- the word check's exposure (word_exposure_b67.py) and consent where latexmk -Werror cannot gate (rows.jsonl)
    we_ = A / "word_exposure_b67.out"
    if we_.exists():
        s = we_.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("wx.b67.uses", g(r"after an entity word: (\d+)"), [we_]); put("wx.b67.known", g(r"one of the six classes: (\d+)"), [we_])
        put("wx.b67.papers", g(r"at least one such use: (\d+)"), [we_])
    else: PENDING["wx.b67.known"] = "adopt-protocol/word_exposure_b67.out"
    rows_ = X / "corpus-6" / "P1-planted" / "out" / "rows.jsonl"
    if rows_.exists():
        R_ = [json.loads(l) for l in open(rows_)]; cl_ = {r["paper"]: r for r in R_ if r.get("cls") == "clean"}
        failing = {p_ for p_, r in cl_.items() if r.get("latexmk_pdf") and r.get("latexmk_exit") != 0}
        P_ = [r for r in R_ if r.get("planted") and r.get("cls") not in ("clean", "*", "A4-wrong-class") and r["paper"] in failing]
        put("gate.fail.papers", len(failing), [rows_]); put("gate.fail.plants", len(P_), [rows_]); put("gate.fail.stopped", sum(bool(r.get("xtex_stopped")) for r in P_), [rows_])
        W_ = [r for r in P_ if r["cls"] == "A7-wrong-word"]; put("gate.fail.word.plants", len(W_), [rows_]); put("gate.fail.word.stopped", sum(bool(r.get("xtex_stopped")) for r in W_), [rows_])
    # ---- time of one check per paper (check_time_b67.out) and the programs that edit papers (agent_edits_run2.out)
    ct_ = A / "check_time_b67.out"
    if ct_.exists():
        s = ct_.read_text(); g = lambda rx: float(re.search(rx, s).group(1))
        put("time.check.papers", int(g(r"papers timed: (\d+)")), [ct_])
        put("time.check.median.ms", round(1000 * g(r"median seconds: ([0-9.]+)")), [ct_]); put("time.check.p95.ms", round(1000 * g(r"p95 seconds: ([0-9.]+)")), [ct_])
    ae_ = A / "agent_edits_run2.out"
    if ae_.exists():
        s = ae_.read_text(); g = lambda k: int(re.search(re.escape(k) + r": (\d+)", s).group(1)) if re.search(re.escape(k) + r": (\d+)", s) else 0
        put("ae.model", re.search(r"model: (\S+)", s).group(1), [ae_])
        for k, rx in (("papers", "papers"), ("edited", "edited"), ("edits", "edits returned"), ("placed", "proposals placed"), ("refused", "edits refused"),
                      ("introduced", "defects introduced"), ("introduced.papers", "papers with a defect introduced"), ("caught", "defects caught while pending"),
                      ("false", "false alarms"), ("restores", "rejecting every proposal restores the paper"), ("werror", "latexmk -Werror signals the edit"),
                      ("noplace", "skipped: no edit could be placed"), ("norequest", "skipped: no request fits")):
            put(f"ae.{k}", g(rx), [ae_])
        put("ae.introduced.ref", g("introduced ref"), [ae_]); put("ae.introduced.dup", g("introduced dup"), [ae_])
    else: PENDING["ae.papers"] = "adopt-protocol/agent_edits_run2.out"
    # the build of pull request #289 (XT1023, XT2008) against the frozen build, on the 1,400 papers of seven batches
    base_ = {"corpus-6": "out", "corpus-7": "out", **{c: "out-f34d31d" for c in PAST}}; n_ = collections.Counter(); src_ = []
    for corpus, b_ in base_.items():
        new_dir = X / corpus / "A1-adopt" / "out-3789f46"
        if not new_dir.is_dir(): continue
        src_.append(new_dir)
        for f in new_dir.glob("*.json"):
            nw = json.load(open(f)); od = json.load(open(X / corpus / "A1-adopt" / b_ / f.name)); n_["papers"] += 1
            n_["exit"] += nw.get("check_exit") != od.get("check_exit"); n_["xt2008"] += "XT2008" in (nw.get("advisories") or {})
            n_["xt1023"] += sum(e.get("code") == "XT1023" for e in nw.get("errors", []))
    if src_:
        for k in ("papers", "exit", "xt2008", "xt1023"): put(f"b289.{k}", n_[k], src_)
    # ---- the declarations whose class differs from LaTeX's counter, one by one (class_diff_b67.out)
    cd_ = A / "class_diff_b67.out"
    if cd_.exists():
        s = cd_.read_text(); g = lambda rx: int(re.search(rx, s).group(1)) if re.search(rx, s) else 0
        put("cd.b67.total", g(r"differs from LaTeX's counter: (\d+)"), [cd_]); put("cd.b67.papers", g(r"differs from LaTeX's counter: \d+, in (\d+) papers"), [cd_])
        put("cd.b67.kind.numbered", g(r"(\d+)  the label sits in a numbered display"), [cd_]); put("cd.b67.kind.unnumbered", g(r"(\d+)  the label sits in an unnumbered display"), [cd_])
        put("cd.b67.kind.float", g(r"(\d+)  the label sits in a float"), [cd_])
        put("cd.b67.kind.other", g(r"differs from LaTeX's counter: (\d+)") - g(r"(\d+)  the label sits in a numbered display") - g(r"(\d+)  the label sits in an unnumbered display") - g(r"(\d+)  the label sits in a float"), [cd_])
        put("cd.b67.noword", g(r"(\d+)  never referred to after an entity word"), [cd_]); put("cd.b67.word.check", g(r"(\d+)  a word names the class the check gave"), [cd_])
        put("cd.b67.word.latex", g(r"(\d+)  a word names the class of LaTeX's counter"), [cd_])
        put("cd.b67.stale", g(r"no anchor to any section or equation: (\d+)"), [cd_]); put("cd.b67.stale.papers", g(r"no anchor to any section or equation: \d+, in (\d+) papers"), [cd_])
        put("cd.b67.word.check.stale", g(r"accepted words on such papers: (\d+)"), [cd_]); put("cd.b67.word.check.real", g(r"accepted words on the other papers: (\d+)"), [cd_])
        put("cd.b67.real", g(r"differs from LaTeX's counter: (\d+)") - g(r"no anchor to any section or equation: (\d+)"), [cd_])
    else: PENDING["cd.b67.total"] = "adopt-protocol/class_diff_b67.out"
    # ---- defects by what the reader sees (visible_b67.out) and the post-build .aux script (aux_script_b67.out)
    vb_ = A / "visible_b67.out"
    if vb_.exists():
        s = vb_.read_text(); g = lambda rx: int(re.search(rx, s).group(1))
        put("vis.b67.page", g(r"on the page: (\d+)"), [vb_]); put("vis.b67.page.papers", g(r"on the page: \d+ in (\d+) papers"), [vb_])
        put("vis.b67.risk", g(r"at risk: (\d+)"), [vb_]); put("vis.b67.risk.papers", g(r"at risk: \d+ in (\d+) papers"), [vb_])
        put("vis.b67.none", g(r"not on the page: (\d+)"), [vb_]); put("vis.b67.none.papers", g(r"not on the page: \d+ in (\d+) papers"), [vb_])
        put("vis.b67.page.or.risk.papers", g(r"on the page or at risk: (\d+)"), [vb_])
        put("vis.b67.only.none.papers", g(r"only defects are duplicates never referred to: (\d+)"), [vb_])
    else: PENDING["vis.b67.page"] = "adopt-protocol/visible_b67.out"
    as_ = A / "aux_script_b67.out"
    if as_.exists():
        s = as_.read_text(); g = lambda rx: int(re.search(rx, s).group(1)) if re.search(rx, s) else 0
        built = g(r"within the time limit: (\d+)"); put("as.b67.built", built, [as_]); put("as.b67.unbuilt", g(r"papers: (\d+);") - built, [as_])
        put("as.b67.build.median.s", float(re.search(r"median seconds of the LaTeX build[^:]*: ([0-9.]+)", s).group(1)), [as_], text=re.search(r"median seconds of the LaTeX build[^:]*: ([0-9.]+)", s).group(1))
        put("as.b67.refs", g(r"\\ref commands (\d+)"), [as_]); put("as.b67.eqref", g(r"\\eqref commands (\d+)"), [as_])
        for w in ("strict", "loose"):
            put(f"as.b67.uses.{w}", g(rf"entity word before \\ref, {w}: (\d+)"), [as_]); put(f"as.b67.uses.{w}.comparable", g(rf"entity word before \\ref, {w}: \d+; comparable with a counter: (\d+)"), [as_])
            m = re.search(rf"wrong words the script reports, {w}: (\d+) names in (\d+) papers\n\s+in papers whose \.aux anchors floats alone \(artefacts of the anchor\): (\d+) in (\d+) papers\n\s+the others: (\d+) in (\d+) papers; ExactTeX stops (\d+)", s)
            for k, v in zip(("wrong", "wrong.papers", "artefact", "artefact.papers", "real", "real.papers", "real.stopped"), m.groups()): put(f"as.b67.{w}.{k}", int(v), [as_])
        put("as.b67.uses.all", g(r"entity word before \\ref, strict: (\d+)") + g(r"entity word before \\ref, loose: (\d+)"), [as_])
        put_share("as.b67.uses.strict.share", g(r"entity word before \\ref, strict: (\d+)"), g(r"entity word before \\ref, strict: (\d+)") + g(r"entity word before \\ref, loose: (\d+)"), [as_])
        put("as.b67.chapter", g(r"'Chapter' before \\ref: (\d+)"), [as_])
        put("as.b67.words.union", g(r"the others: (\d+) in \d+ papers; ExactTeX stops \d+") + g(r"XT1020 defect: (\d+)"), [as_])
        put("as.b67.words.check", g(r"the others: \d+ in \d+ papers; ExactTeX stops (\d+)") + g(r"XT1020 defect: (\d+)"), [as_])
        put("as.b67.unbuilt.defect", g(r"all defect: (\d+)"), [as_]); put("as.b67.unbuilt.notdefect", g(r"all not a defect: (\d+)"), [as_]); put("as.b67.unbuilt.word.defect", g(r"XT1020 defect: (\d+)"), [as_])
    else: PENDING["as.b67.built"] = "adopt-protocol/aux_script_b67.out"
    # ---- decisions on two dependent proposals, with the build of pull request #302 (adopt-protocol/decisions.py)
    dc = collections.Counter(); src = []
    for corpus in ("corpus-6", "corpus-7"):
        folder = X / corpus / "E6-decisions" / "out-a4d3659"
        if not folder.is_dir(): continue
        src.append(folder)
        for f in sorted(folder.glob("*.json")):
            r = json.load(open(f)); dc["papers"] += 1
            if r.get("skipped"): continue
            dc["tested"] += 1; dc["original.accepted"] += bool(r.get("original_view_accepted")); slipped = False
            for v in r["sequences"].values():
                dc["sequences"] += 1
                for tr in v["trace"]:
                    dc["decisions"] += 1; dc[tr["got"]] += 1
                    dc["written.rejected"] += tr["got"] == "written" and not tr["accepted_after"]
                    slipped = slipped or (tr["expected"] == "refused" and tr["got"] != "refused")
            dc["dangling.refused.papers"] += not slipped; dc["dangling.written.papers"] += slipped
    if src:
        for k in ("papers", "tested", "original.accepted", "sequences", "decisions", "written", "refused", "other", "written.rejected", "dangling.refused.papers", "dangling.written.papers"): put(f"dc.{k}", dc[k], src)
        put("dc.build", "a4d3659", src)
    else: PENDING["dc.tested"] = "corpus-6|7/E6-decisions/out-a4d3659"
    # ---- opt-in by name exercised: papers annotated in part under two policies (partial_b67.out)
    pb_ = A / "partial_b67.out"
    if pb_.exists():
        s = pb_.read_text()
        for policy in ("full", "floats", "used"):
            blk = s.split(f"== {policy}\n")[1].split("\n== ")[0]; g = lambda k: int(re.search(r"\n   " + re.escape(k) + r": (\d+)", "\n" + blk).group(1)) if re.search(r"\n   " + re.escape(k) + r": (\d+)", "\n" + blk) else 0
            for key, label in (("declarations", "declarations"), ("refused", "papers refused"), ("errors", "errors"), ("defect", "errors: defect"), ("notdefect", "errors: not a defect"),
                               ("page", "defects: on the page"), ("risk", "defects: a duplicate the paper refers to"), ("none", "defects: a duplicate never referred to"),
                               ("new", "errors the full annotation does not raise"), ("lost", "errors of the full annotation on kept names not raised")):
                put(f"op.b67.{policy}.{key}", g(label), [pb_])
            if policy != "full":   # what the policy leaves out of the full annotation's errors, and the papers it no longer refuses
                for key, label in (("dropped.page", "not raised: on the page"), ("dropped.risk", "not raised: a duplicate the paper refers to"), ("dropped.none", "not raised: a duplicate never referred to"),
                                   ("dropped.notdefect", "not raised: not a defect"), ("accepted", "papers refused in full and accepted here"),
                                   ("accepted.none.alone", "papers refused in full and accepted here: for duplicates never referred to alone")):
                    put(f"op.b67.{policy}.{key}", g(label), [pb_])
                put(f"op.b67.{policy}.accepted.other", g("papers refused in full and accepted here") - g("papers refused in full and accepted here: for duplicates never referred to alone"), [pb_])
    else: PENDING["op.b67.used.errors"] = "adopt-protocol/partial_b67.out"
    # ---- the proposals of revisions.py applied to a copy and built: continuous integration on a patch (adopt-protocol/ci_patch_b67.py)
    ci_ = A / "ci_patch_b67.out"
    if ci_.exists():
        s = ci_.read_text(); HARM = {}
        for blk in s.split("== ")[1:]:
            kind = blk.split("\n", 1)[0].strip(); tag = "all" if kind == "all kinds" else kind
            if kind.startswith("wrong words"): continue          # read below, by kind of proposal
            g = lambda label: int(re.search(r"\n   " + re.escape(label) + r": (\d+)", blk).group(1))
            for key, label in (("trials", "trials"), ("can", "the gate can act"), ("err", "the check reports an error"), ("err.can", "  the gate can act"), ("err.gate", "  the gate signals"),
                               ("err.log", "  the log reports it"), ("err.log.nogate", "  the log reports it, where the gate cannot act"), ("err.neither", "  neither the gate nor the log"),
                               ("err.nobuild", "  the patched copy does not build without error"), ("ok", "the check reports no error"), ("ok.harmless", "  a harmless proposal"),
                               ("ok.harmless.gate", "  a harmless proposal: the gate signals (a false alarm)"), ("ok.harmless.log", "  a harmless proposal: the log holds a new warning (a false alarm)"),
                               ("ok.defect", "  a proposed defect the check lets pass"), ("ok.defect.log", "  a proposed defect the check lets pass: the log reports a new warning"),
                               ("ok.defect.gate", "  a proposed defect the check lets pass: the gate signals"),
                               ("err.nolog.words", "  not in the log: a wrong word alone"), ("err.nolog.nobuild", "  not in the log: the patched copy does not build without error"),
                               ("err.nolog.other", "  not in the log: other")):
                put(f"ci.{tag}.{key}", g(label), [ci_])
            put(f"ci.{tag}.err.cannot", g("the check reports an error") - g("  the gate can act"), [ci_])
            HARM[tag] = (g("trials"), g("the check reports an error"))
            # the defects either side reports: the check's errors, and the proposed defects it lets pass that LaTeX's log reports
            union = g("the check reports an error") + g("  a proposed defect the check lets pass: the log reports a new warning")
            if tag == "all": OUTK = {"union": union, "union.log": g("  the log reports it") + g("  a proposed defect the check lets pass: the log reports a new warning")}
            put(f"ci.{tag}.union", union, [ci_]); put(f"ci.{tag}.union.log", g("  the log reports it") + g("  a proposed defect the check lets pass: the log reports a new warning"), [ci_])
            put(f"ci.{tag}.union.gate", g("  the gate signals") + g("  a proposed defect the check lets pass: the gate signals"), [ci_])
            if union and tag == "all":
                put_share("ci.all.union.check", g("the check reports an error"), union, [ci_]); put_share("ci.all.union.logshare", g("  the log reports it") + g("  a proposed defect the check lets pass: the log reports a new warning"), union, [ci_])
                put_share("ci.all.union.gateshare", g("  the gate signals") + g("  a proposed defect the check lets pass: the gate signals"), union, [ci_])
        # what the patched log misses of the defects either side reports: the wrong words a moved declaration makes, and the rest
        K = {k_: v_ for k_, v_ in OUTK.items()}
        put("ci.all.union.logmiss", K["union"] - K["union.log"], [ci_]); put("ci.all.union.logmiss.other", K["union"] - K["union.log"] - HARM["move"][1], [ci_])
        for kind in ("move", "dup"):
            sec = s[s.index(f"== wrong words, {kind}\n"):]; sec = sec[:sec.find("\n==", 5) if "\n==" in sec[5:] else len(sec)]
            for key, label in (("", "wrong words the check reports"), (".script", "the script after a build of the copy finds it"),
                               (".miss", "the script does not find it"), (".cannot", "the copy does not build without error, or its .aux holds no counter for the name")):
                put(f"ci.words.{kind}{key}", int(re.search(r"^\s*" + re.escape(label) + r": (\d+)", sec, re.M).group(1)), [ci_])
        put("ci.missing", int(re.search(r"trials with no build result: (\d+)", s).group(1)), [ci_])
        m = re.search(r"median ([\d.]+), mean ([\d.]+), n (\d+)", s)
        put("ci.secs.median", float(m.group(1)), [ci_], text=m.group(1)); put("ci.secs.mean", float(m.group(2)), [ci_], text=m.group(2)); put("ci.secs.n", int(m.group(3)), [ci_])
    else: PENDING["ci.all.trials"] = "adopt-protocol/ci_patch_b67.out"
    # ---- real revisions by the papers' own authors: the earlier arXiv versions of batches six and seven (adopt-protocol/versions_b67.py)
    vr_ = A / "versions_b67.out"
    if vr_.exists():
        s = vr_.read_text(); g = lambda label: int(re.search(r"^" + re.escape(label) + r": (\d+)", s, re.M).group(1))
        for key, label in (("papers", "papers"), ("single", "papers with one version"), ("multi", "papers with more than one version"),
                           ("apart", "papers set apart"), ("compared", "papers compared"), ("steps", "revisions between the first and the latest version"),
                           ("first", "errors of the first version"), ("first.papers", "papers the check refuses in the first version"),
                           ("final", "errors of the latest version"), ("final.papers", "papers the check refuses in the latest version"), ("both", "errors in both"),
                           ("intro", "errors the revisions brought in"), ("intro.papers", "papers where the revisions brought in an error"),
                           ("gone", "errors the revisions took out"), ("gone.papers", "papers where the revisions took out an error"),
                           ("defects", "registered defects in the papers compared"), ("defects.first", "  already in the first version"), ("defects.later", "  brought in by a revision"),
                           ("used.first", "names in use: errors of the first version"), ("used.final", "names in use: errors of the latest version"),
                           ("used.intro", "names in use: errors the revisions brought in"), ("used.gone", "names in use: errors the revisions took out")):
            m_ = re.search(r"^" + re.escape(label) + r": (\d+)", s, re.M); put(f"vs.{key}", int(m_.group(1)) if m_ else 0, [vr_])
        for what, code, v in re.findall(r"^by check, (brought in|taken out) (XT\d+): (\d+)", s, re.M): put(f"vs.{'intro' if what == 'brought in' else 'gone'}.{code}", int(v), [vr_])
        # one line of fetch.log per first version fetched (the raw downloads are deleted once the run ends)
        put("vs.fetched", sum(1 for l in (X / "corpus-versions" / "fetch.log").read_text().splitlines() if l.strip()), [X / "corpus-versions" / "fetch.log"])
    else: PENDING["vs.papers"] = "adopt-protocol/versions_b67.out"
    # ---- the build that Section 3.4 describes: main after the two changes to the history of decisions (bin/README.md)
    br_ = X / "corpus-200" / "bin" / "README.md"
    if br_.exists() and "xtex-8e2751b" in br_.read_text(): put("cur.build", "8e2751b", [br_])
    else: PENDING["cur.build"] = "corpus-200/bin/README.md"
    # the build in which a finding of the verification record older than its window is an advisory (issue #329)
    if br_.exists() and "xtex-4ec2dc7" in br_.read_text(): put("oldrec.build", "4ec2dc7", [br_])
    else: PENDING["oldrec.build"] = "corpus-200/bin/README.md"
    # ---- prevalence on all seven batches, by LaTeX's own files (adopt-protocol/prevalence_all.py)
    pv_ = A / "prevalence_all.out"
    if pv_.exists():
        s = pv_.read_text(); g = lambda rx, k=1: re.search(rx, s).group(k)
        num = lambda x: float(x) if "." in x else int(x)
        allrow = re.search(r"^all\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+) \|\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)", s, re.M).groups()
        for key, v in zip(("papers", "built", "uses", "mismatch", "mismatch.papers", "stopped", "artefact", "warn.ref", "warn.cite", "warn.dup", "warn.any"), allrow): put(f"pv.{key}", int(v), [pv_])
        m = re.search(r"papers with at least one wrong word, by LaTeX's counter: \d+ of \d+ \(([\d.]+)%, Wilson ([\d.]+)% to ([\d.]+)%\)", s)
        for key, v in zip(("mismatch.papers.pct", "mismatch.papers.lo", "mismatch.papers.hi"), m.groups()): put(f"pv.{key}", float(v), [pv_], text=v)
        m = re.search(r"papers LaTeX warns about and builds[^:]*: \d+ of \d+ \(([\d.]+)%, Wilson ([\d.]+)% to ([\d.]+)%\)", s)
        for key, v in zip(("warn.any.pct", "warn.any.lo", "warn.any.hi"), m.groups()): put(f"pv.{key}", float(v), [pv_], text=v)
        for kind, tag in (("wrong word", "word"), ("wrong number", "number")):
            m = re.search(kind + r": (\d+) in (\d+) papers \(([\d.]+)% of the built papers, Wilson ([\d.]+)% to ([\d.]+)%\); the measured build stops (\d+)", s)
            put(f"pv.{tag}", int(m.group(1)), [pv_]); put(f"pv.{tag}.papers", int(m.group(2)), [pv_]); put(f"pv.{tag}.stopped", int(m.group(6)), [pv_])
            for key, v in zip(("papers.pct", "papers.lo", "papers.hi"), m.groups()[2:5]): put(f"pv.{tag}.{key}", float(v), [pv_], text=v)
            blk = s[m.end():]; blk = blk[:blk.index("\n   one ") if kind == "wrong number" else blk.index("wrong number:")]
            b6 = re.search(r"in batches six and seven: (\d+), stopped (\d+)", blk); put(f"pv.{tag}.b67", int(b6.group(1)), [pv_]); put(f"pv.{tag}.b67.stopped", int(b6.group(2)), [pv_])
            for why, key in (("the name is left as LaTeX by the converter", "left"), ("accepted by the check", "accepted"), ("the word is that of the object the label stands in", "sameword"), ("the check holds no class for the name", "noclass")):
                w = re.search(r"not stopped, " + re.escape(why) + r": (\d+)", blk); put(f"pv.{tag}.{key}", int(w.group(1)) if w else 0, [pv_])
        put_share("pv.word.recall", int(re.search(r"wrong word: (\d+) in", s).group(1)) and int(re.search(r"wrong word: \d+ in \d+ papers[^;]*; the measured build stops (\d+)", s).group(1)), int(re.search(r"wrong word: (\d+) in", s).group(1)), [pv_])
    else: PENDING["pv.papers"] = "adopt-protocol/prevalence_all.out"
    # the share of errors with an effect on the page or on a reference, in full and with the names in use annotated
    if pb_.exists():
        s = pb_.read_text()
        for policy in ("full", "used", "floats"):
            blk = s.split(f"== {policy}\n")[1].split("\n== ")[0]; g = lambda k: int(re.search(r"\n   " + re.escape(k) + r": (\d+)", "\n" + blk).group(1)) if re.search(r"\n   " + re.escape(k) + r": (\d+)", "\n" + blk) else 0
            eff = g("defects: on the page") + g("defects: a duplicate the paper refers to")
            put(f"op.b67.{policy}.effect", eff, [pb_]); put_share(f"op.b67.{policy}.effect", eff, g("errors"), [pb_])
    # ---- the erasure probes of the adoption property, rerun with a later build (evidence/run-a4d3659.log)
    pl_ = Path(__file__).resolve().parent / "evidence" / "run-a4d3659.log"
    if pl_.exists():
        s = pl_.read_text(); acc = re.findall(r"(?:declaration subsets, all uses kept|random subsets of all annotations): (\d+) tried, (\d+) refused", s)
        rej = re.findall(r"declaration subsets: (\d+) tried, (\d+) with an error the unerased document lacks", s)
        put("pr.erasures", sum(int(a_) for a_, _ in acc), [pl_]); put("pr.refused", sum(int(b_) for _, b_ in acc), [pl_])
        put("pr.probes", len(re.findall(r"declaration subsets, all uses kept", s)), [pl_])
        put("pr.rejected.probes", len(rej), [pl_]); put("pr.rejected.erasures", sum(int(a_) for a_, _ in rej), [pl_]); put("pr.rejected.added", sum(int(b_) for _, b_ in rej), [pl_])
        put("pr.class.changes", sum(int(x) for x in re.findall(r"erasures in which a kept declaration changed class: (\d+)", s)), [pl_])
        put("pr.build", "a4d3659", [pl_])
    else: PENDING["pr.erasures"] = "numbers/evidence/run-a4d3659.log"
    # ---- settings read from the files that fixed them (registration, harvester, eraser)
    reg = (A / "PREREG-6-7.md").read_text()
    put("b67.build", re.search(r"commit `([0-9a-f]{7})[0-9a-f]*`, main after pull request", reg).group(1), [A / "PREREG-6-7.md"])
    m = re.search(r"False positives of the compiler: (\d+) to (\d+) papers per batch", reg); put("pred.b67.fp.papers.hi", int(m.group(2)), [A / "PREREG-6-7.md"])
    m = re.search(r"stopped: (\d+) to (\d+) distinct errors per batch", reg); put("pred.b67.defect.lo", int(m.group(1)), [A / "PREREG-6-7.md"]); put("pred.b67.defect.hi", int(m.group(2)), [A / "PREREG-6-7.md"])
    m = re.search(r"Defects among the advisories: (\d+) to (\d+) per batch", reg); put("pred.b67.advisory.defect.hi", int(m.group(2)), [A / "PREREG-6-7.md"])
    hv = (X / "corpus-6" / "harvest.py").read_text()
    years = [int(y) for y in re.search(r'"YEARS", "([0-9,]+)"', hv).group(1).split(",")]
    runs_ = []                       # 2014, 2016 and 2018 to 2026
    for y in years:
        if runs_ and y == runs_[-1][1] + 1: runs_[-1][1] = y
        else: runs_.append([y, y])
    parts = [f"{a}" if a == b else f"{a} to {b}" for a, b in runs_]
    put("harvest.years.list", ", ".join(parts[:-1]) + " and " + parts[-1], [X / "corpus-6" / "harvest.py"])
    pfy = int(re.search(r'"PER_FIELD_YEAR", "(\d+)"', hv).group(1)); target = int(re.search(r'"TARGET", "(\d+)"', hv).group(1))
    assert "PER_FIELD_YEAR * 3" in hv and "PER_FIELD_YEAR * 4" in hv and "TARGET * 0.9" in hv
    put("harvest.cap.field.year", pfy * 3, [X / "corpus-6" / "harvest.py"]); put("harvest.cap.set.year", pfy * 4, [X / "corpus-6" / "harvest.py"])
    put("harvest.quota.relax.after", int(target * 0.9), [X / "corpus-6" / "harvest.py"])
    er_src = (A / "erasure.py").read_text()
    put("er.random.per.paper", int(re.search(r'"SUBSETS", "(\d+)"', er_src).group(1)), [A / "erasure.py"])
    lo, hi = re.search(r"rng\.uniform\(([0-9.]+), ([0-9.]+)\)", er_src).groups(); put("er.rate.min", lo, [A / "erasure.py"]); put("er.rate.max", hi, [A / "erasure.py"])
    m = re.search(r"is refused in (\d+) of (\d+) trials on (\w+) papers", (A / "ERASURE-RESULTS.md").read_text())
    words = {"two": 2, "three": 3, "one": 1}
    put("er.broken.refused", int(m.group(1)), [A / "ERASURE-RESULTS.md"]); put("er.broken.trials", int(m.group(2)), [A / "ERASURE-RESULTS.md"]); put("er.broken.papers", words.get(m.group(3), m.group(3)), [A / "ERASURE-RESULTS.md"])
    # ---- batches six and seven
    pooled = []; pn = collections.defaultdict(set); pr = collections.Counter(); psrc = []; ready = 0; agree = collections.Counter(); fp_alone = 0; latex_verdict = collections.Counter(); latex_src = []
    for tag, corpus in (("b6", "corpus-6"), ("b7", "corpus-7")):
        C = X / corpus; K = C / "classification"
        if not all((K / f).exists() for f in ("key.csv", "reader-a.csv", "reader-b.csv")) or not (C / "A1-adopt" / "out").exists():
            PENDING[f"{tag}.papers"] = f"{corpus}: the run and the two readers' files"; continue
        papers = runs(X, corpus, "out"); assert len(papers) == 200; src = [C / "A1-adopt" / "out", K / "key.csv", K / "reader-a.csv", K / "reader-b.csv"]
        BL, ag = batch_labels(K); label_of = lambda paper, code, name, BL=BL: BL.get((paper, CHECK[code], name), "unread")
        adoption(put, tag, papers, src); transport(put, tag, [C / "E1-specificity" / "out" / "files.csv"])
        names, rec = classes(papers, label_of); put_classes(put, put_share, tag, names, rec, src)
        for k, v in ag.items(): put(f"{tag}.read.{k}", v, src[1:], text=f"{v:.2f}" if k == "kappa" else None)
        weeks = re.findall(r"week (\d\d-\d\d) starts", (C / "harvest-weeks.log").read_text()); put(f"{tag}.weeks", len(weeks), [C / "harvest-weeks.log"]); put(f"{tag}.week.first", weeks[0], [C / "harvest-weeks.log"])
        man = list(csv.DictReader(open(C / "manifest.csv"))); put(f"{tag}.classes", len({r["documentclass"] for r in man}), [C / "manifest.csv"])
        for field in ("cs", "physics", "math", "bio", "stat", "eess", "econ"): put(f"{tag}.field.{field}", sum(r["field"] == field for r in man), [C / "manifest.csv"])
        alone = [d["paper"] for d in papers if d.get("check_exit") not in (0, None) and d.get("errors")
                 and all(label_of(d["paper"], e["code"], e.get("name") or "") == "not a defect" for e in d["errors"])]
        put(f"{tag}.papers.fp.alone", len(alone), src); fp_alone += len(alone)
        logs = C / "L1-latex-log" / "out"
        if len(list(logs.glob("*.json"))) == 200: latex_verdict.update(arbiter(put, f"arb.{tag}", papers, logs, [logs, C / "A1-adopt" / "out"], label_of)); latex_src.append(logs)
        else: PENDING[f"arb.{tag}.compared"] = f"{corpus}/L1-latex-log/out"
        ready += 1; pooled += papers; psrc += src; rec_ = rec; pr.update(rec_); agree.update({k: v for k, v in ag.items() if k != "kappa"})
        for k, v in names.items(): pn[k] |= {(f"{corpus}/{p}", c, x) for p, c, x in v}
    if ready == 2:
        put("b67.papers.fp.alone", fp_alone, psrc)
        # LaTeX's own verdict on the errors of both batches: its log reports the name, or its .aux gives the class the check gave
        n = latex_verdict
        put("arb.b67.err.latex.confirms", n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"], latex_src)
        put("arb.b67.err.latex.contradicts", n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"]), latex_src)
        put("arb.b67.compared", n["compared"], latex_src)
        for k in ("adv.name", "adv.name.defined", "adv.name.undefined", "adv.name.notset"): put(f"arb.b67.{k}", n[k], latex_src)
        put("arb.b67.settled.readers.agree", n["settled.readers.agree"], latex_src + psrc); put("arb.b67.settled.readers.differ", n["settled.readers.differ"], latex_src + psrc)
        defects_all = len(pn.get(("error", "defect"), set())); errors_all = len(set().union(*[v for (sv, _), v in pn.items() if sv == "error"]))
        confirms = n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"]; contradicts = n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"])
        put("arb.b67.err.unsettled.defect", defects_all - confirms, latex_src + psrc); put("arb.b67.err.unsettled.notdefect", (errors_all - defects_all) - contradicts, latex_src + psrc)
        # the check's precision judged as the naive checker's is: by LaTeX's files alone, on the errors they settle
        put("arb.b67.err.latex.precision.pct", round(100 * (n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"]) / max(1, n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"] + n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"])), 1), latex_src,
            text=f'{100 * (n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"]) / max(1, n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"] + n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"])):.1f}')
        put("arb.b67.timeout.papers", n["timeout"], latex_src)
        for k in ("only.ref", "only.dup", "only.cite"):
            put(f"arb.b67.{k}", n[k], latex_src); put(f"arb.b67.{k}.timeout", n[k + ".timeout"], latex_src); put(f"arb.b67.{k}.within", n[k] - n[k + ".timeout"], latex_src)
        settled = n["err.name.undefined"] + n["err.dup.inlog"] + n["err.cite.inlog"] + n["kind.err.agree"] + n["err.name.defined"] + (n["kind.err"] - n["kind.err.agree"])
        put("arb.b67.err.settled", settled, latex_src)
        allerr = len(set().union(*[v for (sv, _), v in pn.items() if sv == "error"])) if pn else 0
        put("arb.b67.err.unsettled", allerr - settled, latex_src + psrc)
        adoption(put, "b67", pooled, psrc); transport(put, "b67", [X / c / "E1-specificity" / "out" / "files.csv" for c in ("corpus-6", "corpus-7")])
        put_classes(put, put_share, "b67", pn, pr, psrc)
        for k, v in agree.items(): put(f"b67.read.{k}", v, psrc)
        # precision by check, and the overall share with a paper-level bootstrap (errors in one paper are not independent)
        good = pn.get(("error", "defect"), set()); bad = pn.get(("error", "not a defect"), set()) | pn.get(("error", "outside the brief"), set())
        for code in sorted({c for _, c, _ in good | bad}):
            g_, b_ = sum(c == code for _, c, _ in good), sum(c == code for _, c, _ in bad)
            put_share(f"b67.error.{code}.precision", g_, g_ + b_, psrc)
        by_paper = collections.defaultdict(lambda: [0, 0])
        for p_, _, _ in good: by_paper[p_][0] += 1
        for p_, _, _ in bad: by_paper[p_][1] += 1
        papers_ = sorted(by_paper); rnd = random.Random("b67-cluster-bootstrap"); shares = []
        for _ in range(10000):
            s_ = [by_paper[rnd.choice(papers_)] for _ in papers_]; n_ = sum(x[0] + x[1] for x in s_)
            shares.append(100.0 * sum(x[0] for x in s_) / n_)
        shares.sort(); lo_, hi_ = round(shares[249], 1), round(shares[9749], 1)
        put("b67.precision.boot.lo", lo_, psrc, text=f"{lo_:.1f}"); put("b67.precision.boot.hi", hi_, psrc, text=f"{hi_:.1f}")
        put("b67.error.papers.with", len(papers_), psrc)
    else: PENDING["b67.papers"] = "both batches read"
