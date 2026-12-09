#!/usr/bin/env python3
"""Every count the paper prints, recomputed from the result files of tests/experiments.

Usage: python3 numbers.py
Writes, beside this file (or in $NUMBERS_OUT):
  numbers.json   {"keys": {key: {"value", "text", "source"}}, "pending": {key: file it will come from}}
  numbers.tex    one \\expandafter\\def\\csname R@<key>\\endcsname{<text>} per key, for a test build

Reads only: the folder of the experiments (the parent of this one, or $NUMBERS_EXPERIMENTS): result files,
manifests, the papers' sources and the pinned binaries, which README.md says how to put in place; the
files of evidence/; and the history of this repository, for the times of the lottery and of a
registration. Runs no compiler and writes nothing else. The final batch and the confirmation batch are computed by the same functions
as the rounds; a batch whose result files do not exist yet has its keys listed under "pending".

Vocabulary and unit (corpus-final/AMENDMENT-3.md). An error record is one error the compiler reported at
any turn of the ramp: a record of the ramp's loop (diagnostic code, identifier, file, line), or an
error left in the ramp's last check that no record of the loop holds. An identifier, or item, is a
(paper, check, name). The readers label items; a record takes the label of its item. Every run of
every batch is counted with this unit. The four classes of a record:
  defect    both readers answer "defect" (or the item they split on was settled so, see SETTLED)
  ramp      "not a defect", code XT1003, and `@id(name)` is among the annotations the ramp withdrew from
            that twin because the compiler does not read them there (the run's own "leaks" list)
  harness   code XT1009: an import the ramp wrote to a file it did not create
  fp        every other "not a defect": a false positive of the compiler
A record whose item the readers did not label is in none of the four and is counted as "unread".
Labels come from the packet of the batch, then from corpus-final/classification-supplement/ (items of
the rounds that no packet of a round held, labelled by the readers of the final batch), then, for
round 1 alone, from the packet of X7.
"""
import sys
from pathlib import Path
# This file is called numbers.py, which is also the name of a module of the standard library that
# `statistics` imports. Python puts the script's folder ahead of the library, so it is taken out.
sys.path = [p for p in sys.path if p and Path(p).resolve() != Path(__file__).resolve().parent]
import collections, csv, datetime, hashlib, json, math, os, re, statistics, subprocess

HERE = Path(__file__).resolve().parent
X = Path(os.environ.get("NUMBERS_EXPERIMENTS") or HERE.parent).resolve()   # the folder that holds the batches
OUT = Path(os.environ.get("NUMBERS_OUT") or HERE).resolve()                # where numbers.json is written
REPO = HERE.parents[2]                                    # this repository (read only)
EVID = HERE / "evidence"
# What the repository cannot hold has to be in place before anything is counted; README.md says how.
BATCHES = ("corpus-200", "corpus-heldout", "corpus-round3", "corpus-final", "corpus-confirm", "corpus-6", "corpus-7")
_absent = [f"{c}/papers/ (the sources of its papers, from arXiv)" for c in BATCHES if not (X / c / "papers").is_dir()]
if _absent: sys.exit("numbers.py cannot run yet. Not in place under " + str(X) + ":\n  " + "\n  ".join(_absent))
R1, R2, R3, FIN, CONF = X / "corpus-200", X / "corpus-heldout", X / "corpus-round3", X / "corpus-final", X / "corpus-confirm"
FROZEN_OUT = "out-073c910"   # the frozen build e1a71cf: xtex-073c910 has the same bytes (checked below)
FIX_OUT = "out-b9f1d75"      # e1a71cf plus the three corrections made after the final batch; the build of the confirmation batch

CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography",
         "XT1004": "prefix against class", "XT1020": "prose word against class", "XT1009": "imported file not found"}
CODES = ["XT1001", "XT1003", "XT1005", "XT1004", "XT1020", "XT1009"]
CLASSES = ["defect", "ramp", "harness", "fp"]

# Items the two readers split on, settled by reading the source. Each with where the reason is written.
SETTLED = {
    # corpus-200/X3-second-reading/adjudicate.py (items 80 and 129), parsed from that file below
    # corpus-round3/ROUND3-RESULTS.md: line 164 of the source writes "(Fig.~\ref{table:3gauss})" and the label is on a table
    ("corpus-round3", "1910.00707", "prose word against class", "table:3gauss"): "defect",
    # corpus-final/FINAL-RESULTS.md: line 562 of new.tex writes "Table \\ref{fig:CoMem_HumanPancreas}c" and the label is on a figure*
    ("corpus-final", "2501.11760", "prose word against class", "fig:CoMem_HumanPancreas"): "defect",
    # corpus-final/FINAL-RESULTS.md, the supplement: the second \\label of each stands inside \\nop{...}, defined as \\newcommand{\\nop}[1]{}
    ("corpus-round3", "2006.01958", "declared twice", "epsilondelta"): "not a defect",
    ("corpus-round3", "2006.01958", "declared twice", "hardness2"): "not a defect",
}
# A record whose item no pair of readers labelled is counted in no class. It is reported as "unread".
LEFT = "; left in the last check"   # the mark, in the source of a label, of an error no record of the loop holds

K = {}          # key -> dict(value, text, source)
PENDING = {}    # key -> file it will come from


def rel(p):
    """A path as the notes print it, the same wherever the experiments stand: numbers/..., experiments/... or repo/..."""
    if isinstance(p, str) and not os.path.isabs(p): return p   # a note in words, not a path
    q = Path(os.path.abspath(p))   # not resolved: a folder of papers may be a link to where they were fetched
    for base, name in ((HERE, "numbers"), (X, "experiments"), (REPO, "repo")):
        try: return (Path(name) / q.relative_to(base)).as_posix()
        except ValueError: pass
    return str(p)


def fmt(v):
    if isinstance(v, bool): return str(v)
    if isinstance(v, int): return f"{v:,}"
    if isinstance(v, float): return f"{v:.2f}"
    return str(v)


def put(key, value, source, text=None):
    assert key not in K, f"key written twice: {key}"
    K[key] = dict(value=value, text=fmt(value) if text is None else text, source=source if isinstance(source, str) else "; ".join(rel(s) for s in source))


def pct(k, n): return int(round(100.0 * k / n)) if n else 0


def wilson_raw(k, n, z=1.959963984540054):
    """95% Wilson score interval, as two fractions."""
    if not n: return 0.0, 0.0
    p = k / n; d = 1 + z * z / n; c = p + z * z / (2 * n); h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return (c - h) / d, (c + h) / d


def wilson(k, n):
    """95% Wilson score interval, in whole per cent."""
    lo, hi = wilson_raw(k, n); return int(round(100 * lo)), int(round(100 * hi))


def put_share(key, k, n, source):
    """A share of papers with its 95% Wilson interval, in per cent to one decimal: key.pct, key.lo, key.hi."""
    lo, hi = wilson_raw(k, n)
    for suffix, v in (("pct", 100.0 * k / n), ("lo", 100 * lo), ("hi", 100 * hi)): put(f"{key}.{suffix}", round(v, 1), source, text=f"{v:.1f}")


def kappa(pairs):
    n = len(pairs); po = sum(a == b for a, b in pairs) / n
    pa = collections.Counter(a for a, _ in pairs); pb = collections.Counter(b for _, b in pairs)
    pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
    return (po - pe) / (1 - pe) if pe < 1 else 1.0


def sha256(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def day_month(mmdd):
    d = datetime.date(2023, int(mmdd[:2]), int(mmdd[3:]))
    return f"{d.day} {d.strftime('%B')}"


# ------------------------------------------------------------------ readers' labels
def reader_files(folder):
    return [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(folder / f"reader-{n}.csv"))} for n in "ab"]


def labels_of(folder, corpus_name, only_origin=None, settled_items=None):
    """{(paper, check, name): label} from a packet's key.csv and the two readers' files, and the agreement."""
    rd = reader_files(folder); L = {}; pairs = []
    for k in csv.DictReader(open(folder / "key.csv")):
        if only_origin and k.get("origin") != only_origin: continue
        i = int(k["item"]); a, b = rd[0][i], rd[1][i]; pairs.append((a, b))
        v = a if a == b else "split"
        if v == "split":
            v = (settled_items or {}).get(i) or SETTLED.get((corpus_name, k["paper"], k["check"], k["name"]), "split")
        L[(k["paper"], k["check"], k["name"])] = v
    return L, dict(items=len(pairs), agree=sum(a == b for a, b in pairs), kappa=round(kappa(pairs), 2),
                   split=sum(a != b for a, b in pairs), cannot_tell=sum("cannot tell" in (a, b) for a, b in pairs))


SUP = FIN / "classification-supplement"   # records of the rounds, frozen build, that no packet of a round holds


def supplement_labels():
    """{(corpus, paper, code, name): label} of the supplement packet, once both readers' files are there.
    The same two readers, the same brief; an item they split on must be settled in SETTLED, by its check."""
    if not all((SUP / f).exists() for f in ("key.csv", "reader-a.csv", "reader-b.csv")): return {}
    rd = reader_files(SUP); out = {}
    for k in csv.DictReader(open(SUP / "key.csv")):
        i = int(k["item"])
        if i not in rd[0] or i not in rd[1]: continue
        a, b = rd[0][i], rd[1][i]
        out[(k["corpus"], k["paper"], k["code"], k["name"])] = a if a == b else SETTLED.get((k["corpus"], k["paper"], k["check"], k["name"]), "split")
    return out


def e2_papers(corpus, out):
    for p in sorted((corpus / "E2-annotation-cost" / out).glob("*.json")):
        if p.name.endswith(".check.json"): continue
        yield p.name[:-5], json.load(open(p))


def classify(corpus, out, labels, fallback=None):
    """One row per error record of a run of the ramp: (paper, code, name, class, where the label came from).
    The records are those of the ramp's loop and the errors left in its last check that no record of
    the loop holds (corpus-final/AMENDMENT-3.md; the same lists as corpus-final/score.py)."""
    rows = []; sup = supplement_labels()
    for pid, d in e2_papers(corpus, out):
        leaks = " ".join(json.dumps(l) for l in d.get("leaks", []))
        loop = [(r["code"], r["name"], "") for r in d.get("defects", [])]
        left = [(x["code"], x.get("name") or "", LEFT) for x in d.get("diagnostics", [])
                if x.get("severity") == "error" and (x["code"], x.get("name") or "") not in {(c, n) for c, n, _ in loop}]
        for code, name, where in loop + left:
            src = "readers"
            v = labels.get((pid, CHECK.get(code, code), name))
            if v is None and (corpus.name, pid, code, name) in sup:
                v = sup[(corpus.name, pid, code, name)]; src = "readers, supplement"
            if v is None and fallback and (pid, CHECK.get(code, code), name) in fallback:
                v = fallback[(pid, CHECK[code], name)]; src = "readers of X7"
            if v == "defect": cls = "defect"
            elif code == "XT1009": cls = "harness"; src = "by code" if v is None else src
            elif v == "not a defect": cls = "ramp" if (code == "XT1003" and f"@id({name})" in leaks) else "fp"
            else: cls = v or "unread"          # "split", "cannot tell" or unread: reported, never folded into a class
            rows.append((pid, code, name, cls, src + where))
    return rows


def block(prefix, corpus, e1_out, e2_out, rows, source):
    """Keys of one run of one batch: transport, records by class and by check, papers rejected."""
    f = list(csv.DictReader(open(corpus / "E1-specificity" / e1_out / "files.csv")))
    ok = sum(r["check_exit"] == "0" and r["errors"] == "0" and r["advisories"] == "0" and r["identical"] == "True" for r in f)
    s1 = [corpus / "E1-specificity" / e1_out / "files.csv"]
    put(f"{prefix}.transport.files", len(f), s1); put(f"{prefix}.transport.ok", ok, s1)
    put(f"{prefix}.transport.bad", len(f) - ok, s1)
    put(f"{prefix}.transport.bytes", sum(int(r["bytes"]) for r in f), s1)
    put(f"{prefix}.transport.bytes.diff", sum(int(r["bytes_differing"] or 0) for r in f), s1)
    odd = sorted({c for _, _, _, c, _ in rows} - set(CLASSES) - {"unread"})
    assert not odd, f"{prefix}: records the readers split on and nobody settled: {odd} {[r for r in rows if r[3] in odd][:5]}"
    put(f"{prefix}.rec", len(rows), source)
    put(f"{prefix}.rec.left", sum(r[4].endswith(LEFT) for r in rows), source)       # errors left in the last check, in no record of the loop
    put(f"{prefix}.fp.rec.left", sum(r[4].endswith(LEFT) and r[3] == "fp" for r in rows), source)
    put(f"{prefix}.fp.rec.loop", sum(not r[4].endswith(LEFT) and r[3] == "fp" for r in rows), source)
    put(f"{prefix}.unread.rec", sum(r[3] == "unread" for r in rows), source)
    put(f"{prefix}.labelled.rec", sum(r[3] != "unread" for r in rows), source)
    put(f"{prefix}.ids", len({(p, code, n) for p, code, n, _, _ in rows}), source)
    for c in CLASSES:
        sel = [r for r in rows if r[3] == c]
        put(f"{prefix}.{c}.rec", len(sel), source)
        put(f"{prefix}.{c}.ids", len({(p, code, n) for p, code, n, _, _ in sel}), source)
        put(f"{prefix}.{c}.papers", len({r[0] for r in sel}), source)
    put(f"{prefix}.fp.pct", pct(sum(r[3] == "fp" for r in rows), len(rows)), source)
    for code in CODES:
        sel = [r for r in rows if r[1] == code]
        put(f"{prefix}.chk.{code}.rec", len(sel), source)
        for c in CLASSES: put(f"{prefix}.chk.{code}.{c}", sum(r[3] == c for r in sel), source)
        put(f"{prefix}.chk.{code}.other", sum(r[3] in ("ramp", "harness") for r in sel), source)
        put(f"{prefix}.chk.{code}.defect.ids", len({(r[0], r[2]) for r in sel if r[3] == "defect"}), source)
    put(f"{prefix}.papers.with.rec", len({r[0] for r in rows}), source)
    exit1 = sum(d["unrepaired"].get("check_exit") == 1 for _, d in e2_papers(corpus, e2_out))
    put(f"{prefix}.papers.rejected", exit1, [corpus / "E2-annotation-cost" / e2_out])
    fp_papers = {r[0] for r in rows if r[3] == "fp"}
    put(f"{prefix}.papers.fp.alone", len([p for p in fp_papers if all(r[3] == "fp" for r in rows if r[0] == p)]), source)
    put_share(f"{prefix}.fp.papers", len(fp_papers), sum(1 for _ in e2_papers(corpus, e2_out)), source)
    return rows


# ------------------------------------------------------------------ a batch: manifest, files, ramp
RX_IN = re.compile(r"\\(?:input|include|subfile)\s*\{([^{}]+)\}")
strip_comments = lambda s: re.sub(r"(?<!\\)%.*", "", s)


def corpus_keys(prefix, corpus):
    m = list(csv.DictReader(open(corpus / "manifest.csv"))); s = [corpus / "manifest.csv"]
    put(f"{prefix}.papers", len(m), s)
    put(f"{prefix}.files", sum(int(r["tex_files"]) for r in m), s)
    put(f"{prefix}.bytes", sum(int(r["tex_bytes"]) for r in m), s)
    put(f"{prefix}.classes", len({r["documentclass"] for r in m}), s)
    fields = collections.Counter(r["field"] for r in m)
    for f in ("cs", "physics", "math", "bio", "stat", "eess", "econ"): put(f"{prefix}.field.{f}", fields[f], s)
    assert sum(fields.values()) == sum(fields[f] for f in ("cs", "physics", "math", "bio", "stat", "eess", "econ"))
    return m


def funnel(prefix, corpus, e2_out):
    """Where each .tex file stands relative to the ramp (the classes of X0-reconciliation/files.py)."""
    tot = collections.Counter()
    for row in csv.DictReader(open(corpus / "manifest.csv")):
        pid = row["id"]; src = corpus / "papers" / pid
        files = {p.resolve() for p in src.rglob("*.tex") if p.is_file()}
        e2 = json.load(open(corpus / "E2-annotation-cost" / e2_out / f"{pid}.json"))
        conv = {(src / f["file"]).resolve() for f in e2["files"]}
        main = (src / row["main_file"]).resolve(); seen, todo = {main}, [main]
        while todo:
            f = todo.pop()
            try: t = strip_comments(f.read_text(encoding="utf-8", errors="replace"))
            except Exception: continue
            for mm in RX_IN.finditer(t):
                for cand in (mm.group(1).strip(), mm.group(1).strip() + ".tex"):
                    r = (main.parent / cand).resolve()
                    if r in files:
                        if r not in seen: seen.add(r); todo.append(r)
                        break
        for f in files:
            if f in conv: tot["converted"] += 1
            elif f in seen: tot["nested"] += 1
            elif re.search(r"\\documentclass", strip_comments(f.read_text(encoding="utf-8", errors="replace"))): tot["otherroot"] += 1
            else: tot["unreached"] += 1
    s = [corpus / "papers", corpus / "E2-annotation-cost" / e2_out]
    for k in ("converted", "nested", "otherroot", "unreached"): put(f"{prefix}.funnel.{k}", tot[k], s)
    assert sum(tot.values()) == K[f"{prefix}.files"]["value"], (prefix, tot)


def ramp_keys(prefix, corpus, e2_out):
    S = collections.Counter(); cov = []; ident = collections.Counter(); end = collections.Counter(); bib = collections.Counter(); n = 0
    roots = imports = 0
    for pid, d in e2_papers(corpus, e2_out):
        n += 1
        for k, v in d["stats"].items(): S[k] += v
        cov.append(d.get("coverage") or 0.0)
        for f in d["files"]: ident[f["identity"]] += 1
        end["accepted" if d["check_exit"] == 0 else "rejected"] += 1
        bib[(d.get("bibliography") or {}).get("state")] += 1
        roots += 1; imports += d["converted_files"] - 1
    s = [corpus / "E2-annotation-cost" / e2_out]
    kept = S["cite_cmds_annotated"] + S["ids_annotated"] + S["refs_annotated"]
    written = kept + S["leaks_reverted"] + S["defects_reverted"]
    put(f"{prefix}.ann.roots", roots, s); put(f"{prefix}.ann.imports", imports, s)
    put(f"{prefix}.ann.kept", kept, s)
    put(f"{prefix}.ann.kept.ids", S["ids_annotated"], s); put(f"{prefix}.ann.kept.refs", S["refs_annotated"], s)
    put(f"{prefix}.ann.kept.cites", S["cite_cmds_annotated"], s); put(f"{prefix}.ann.kept.keys", S["cite_keys_annotated"], s)
    put(f"{prefix}.ann.unread", S["leaks_reverted"], s)            # written where the compiler reads no annotation, then withdrawn
    put(f"{prefix}.ann.reverted", S["defects_reverted"], s)        # withdrawn because it raised an error
    put(f"{prefix}.ann.written", written, s)
    put(f"{prefix}.ann.unread.pct", round(100.0 * S["leaks_reverted"] / written, 1), s, text=f"{100.0 * S['leaks_reverted'] / written:.1f}")
    put(f"{prefix}.ann.coverage.median", round(100 * statistics.median(cov), 1), s, text=f"{100 * statistics.median(cov):.1f}")
    put(f"{prefix}.ann.coverage.max", round(100 * max(cov), 1), s, text=f"{100 * max(cov):.1f}")
    put(f"{prefix}.bib.readable", bib["complete"], s)
    put(f"{prefix}.end.accepted", end["accepted"], s); put(f"{prefix}.end.rejected", end["rejected"], s)
    put(f"{prefix}.end.files.identical", ident["identical"], s); put(f"{prefix}.end.files.importext", ident["import-ext-only"], s)
    put(f"{prefix}.end.files.notemitted", ident["missing"], s); put(f"{prefix}.end.files.other", ident["other"], s)
    assert sum(ident.values()) == K[f"{prefix}.funnel.converted"]["value"], (prefix, ident)


def advisory_with_ramp(prefix, corpus, e2_out, rows):
    """Of the ramp records, those whose twin carries an advisory naming the unread `@id` of that name."""
    want = collections.defaultdict(list)
    for p, code, name, cls, _ in rows:
        if cls == "ramp": want[p].append(name)
    hit = 0
    for p, names in want.items():
        u = json.load(open(corpus / "E2-annotation-cost" / e2_out / f"{p}.unrepaired.check.json"))
        adv = [x["message"] for x in u["diagnostics"] if x["severity"] != "error" and x["code"] == "XT2002"]
        hit += sum(any(f"`@id({n})`" in m for m in adv) for n in names)
    put(f"{prefix}.ramp.rec.with.advisory", hit, [corpus / "E2-annotation-cost" / e2_out])


# ------------------------------------------------------------------ 0. the frozen binary
bins = R1 / "bin"
assert sha256(bins / "xtex-e1a71cf") == sha256(bins / "xtex-073c910"), "the frozen binary and the measured one differ"
put("wilson.level", 95, "numbers.py: the Wilson score interval is computed with z = 1.96, the two-sided 95% level")
put("frozen.commit", "e1a71cf", [bins / "README.md", FIN / "AMENDMENT-1.md"], text="e1a71cf")
put("frozen.binary.same", True, "sha256 of corpus-200/bin/xtex-e1a71cf and xtex-073c910, computed here", text="identical")

# ------------------------------------------------------------------ 1. design constants, read from the files that fix them
h = (R1 / "harvest.py").read_text(); hs = [R1 / "harvest.py"]
put("design.batch", int(re.search(r'TARGET", "(\d+)"', h).group(1)), hs)
for f in ("cs", "math", "physics", "stat", "bio", "econ"):
    put(f"harvest.quota.{f}", int(re.search(rf'"{f}":\s*\(\[[^\]]*\],\s*(\d+)\)', h).group(1)), hs)
assert K["harvest.quota.stat"]["value"] == K["harvest.quota.bio"]["value"] == K["harvest.quota.econ"]["value"]
put("harvest.quota.eess", int(re.search(r'setdefault\("eess", (\d+)\)', h).group(1)), hs)
years = [int(y) for y in re.search(r'"YEARS", "([\d,]+)"', h).group(1).split(",")]
put("harvest.years.n", len(years), hs); put("harvest.year.min", min(years), hs, text=str(min(years))); put("harvest.year.max", max(years), hs, text=str(max(years)))
win = dict(re.findall(r'"(\w+)": (\d+)', re.search(r"WINDOWS = \{([^}]*)\}", h).group(1)))
put("harvest.window.short", min(int(v) for v in win.values()), hs); put("harvest.window.long", max(int(v) for v in win.values()), hs)
put("harvest.classcap", int(re.search(r'CLASS_CAP", "(\d+)"', h).group(1)), hs)
put("harvest.wanted.max", int(re.search(r"in WANTED_CLASSES and .*? < (\d+)", h).group(1)), hs)
put("harvest.licences.n", len(re.search(r"OK_LICENCES = \(([^)]*)\)", h, re.S).group(1).split(",")), hs)
for name, corpus in (("r2", R2), ("r3", R3), ("final", FIN)):   # the later harvesters differ from round 1's in the constants named in their headers
    a = (R1 / "harvest.py").read_text().split("\n"); b = (corpus / "harvest.py").read_text().split("\n")
    body = lambda t: [l for l in t if re.match(r"^(FIELDS|YEARS|PER_FIELD_YEAR|WANTED_CLASSES|OK_LICENCES|WINDOWS|CLASS_CAP|FIELD_QUOTA|TARGET)\b", l) or l.startswith("    \"")]
    assert body(a) == body(b), f"{name}: strata, licences or caps differ from round 1's harvester"
pre = (FIN / "PREREG.md").read_text(); ps = [FIN / "PREREG.md"]
m = re.search(r"at most (\d+) per\s+(\d+) papers", pre)
put("design.stop.max", int(m.group(1)), ps); put("design.stop.per", int(m.group(2)), ps)
weeks = {"r1": re.search(r'strptime\(f"\{year\}-(\d\d-\d\d)"', h).group(1),
         "r2a": re.search(r"'WINDOW_MMDD', '(\d\d-\d\d)'", (R2 / "harvest.py").read_text()).group(1),
         "r3": re.search(r"'WINDOW_MMDD', '(\d\d-\d\d)'", (R3 / "harvest.py").read_text()).group(1)}
m = re.search(r"harvester is run again\s+on the week of (\d\d-\d\d)", (R2 / "PREREG.md").read_text()); weeks["r2b"] = m.group(1)
put("r1.week", weeks["r1"], hs, text=day_month(weeks["r1"]))
put("r2.week.a", weeks["r2a"], [R2 / "harvest.py"], text=day_month(weeks["r2a"]))
put("r2.week.b", weeks["r2b"], [R2 / "PREREG.md"], text=day_month(weeks["r2b"]))
put("r3.week", weeks["r3"], [R3 / "harvest.py"], text=day_month(weeks["r3"]))
m = re.search(r"yielded (\d+) accepted papers", (R2 / "PREREG.md").read_text())
put("r2.week.a.papers", int(m.group(1)), [R2 / "PREREG.md"])

# the lottery
draw = (FIN / "draw.out").read_text(); ds = [FIN / "draw.out", FIN / "draw.py"]
order = re.search(r"^order (.*)$", draw, re.M).group(1).split()
put("lottery.candidates", int(re.search(r"^candidates (\d+)", draw, re.M).group(1)), ds)
assert len(order) == K["lottery.candidates"]["value"]
put("lottery.week", order[0], ds, text=day_month(order[0]))
put("lottery.week.next", order[1], ds, text=day_month(order[1]))
pulse = re.search(r"^pulse (\S+) index (\d+)", draw, re.M)
put("lottery.pulse.time", pulse.group(1), ds, text=pulse.group(1)[:10] + ", " + pulse.group(1)[11:16] + " UTC")
put("lottery.pulse.index", int(pulse.group(2)), ds, text=pulse.group(2))
dpy = (FIN / "draw.py").read_text()
used = re.search(r"USED = \[([^\]]*)\]", dpy).group(1).count('"') // 2
put("lottery.used.weeks", used, ds); put("lottery.exclusion.days", int(re.search(r">= (\d+) for u in USED", dpy).group(1)), ds)
put("lottery.weeks.year", int(re.search(r"range\((\d+)\)", dpy).group(1)), ds)
pub = REPO / "tests" / "corpus" / "final-batch.md"; pubt = pub.read_text()
assert sha256(FIN / "PREREG.md") in pubt, "the registration's hash is not the one the public rule quotes"
assert sha256(FIN / "AMENDMENT-1.md") in pubt, "the amendment's hash is not the one the public rule quotes"
assert re.search(r"^order (.*)$", draw, re.M).group(1).split()[:11] == re.search(r"The week of the batch is \d\d-\d\d\.\s+```\s+([\d\- \n]+)```", pubt).group(1).split()[:11]
put("lottery.prereg.sha.public", True, [pub, FIN / "PREREG.md", FIN / "AMENDMENT-1.md"], text="quoted")


def commit_time(path, nth):
    """Committer time (UTC) of the nth commit, oldest first, that touched a file of the compiler's repository."""
    out = subprocess.run(["git", "-C", str(REPO), "log", "--reverse", "--abbrev=8", "--format=%ct %h", "--", path], capture_output=True, text=True).stdout.split("\n")
    t, hsh = out[nth].split(); return datetime.datetime.fromtimestamp(int(t), datetime.timezone.utc), hsh


try:
    t_rule, h_rule = commit_time("tests/corpus/final-batch.md", 0)
    t_amend, h_amend = commit_time("tests/corpus/final-batch.md", 1)
    t_froz = datetime.datetime.fromtimestamp(int(subprocess.run(["git", "-C", str(REPO), "log", "-1", "--format=%ct", "e1a71cf"], capture_output=True, text=True).stdout.strip()), datetime.timezone.utc)
    t_pulse = datetime.datetime.strptime(pulse.group(1)[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=datetime.timezone.utc)
    gs = f"git log of {rel(REPO)} (commits {h_rule}, {h_amend}, e1a71cf)"
    put("lottery.rule.time", t_rule.strftime("%H:%M"), gs, text=t_rule.strftime("%H:%M") + " UTC")
    put("lottery.rule.minutes.before.pulse", int((t_pulse - t_rule).total_seconds() // 60), gs)
    put("lottery.amend.minutes.before.pulse", int((t_pulse - t_amend).total_seconds() // 60), gs)
    put("frozen.commit.minutes.after.pulse", int((t_froz - t_pulse).total_seconds() // 60), gs)
    assert t_rule < t_amend < t_pulse < t_froz
except Exception as e:                                           # no git here: the four keys stay pending
    for k in ("lottery.rule.time", "lottery.rule.minutes.before.pulse", "lottery.amend.minutes.before.pulse", "frozen.commit.minutes.after.pulse"):
        PENDING[k] = f"git log of the compiler's repository ({e!r})"
hw = (FIN / "harvest-weeks.log").read_text().split("\n")[0] if (FIN / "harvest-weeks.log").exists() else ""
if hw and "t_froz" in dir():
    t_h = datetime.datetime.strptime(hw.split()[0], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc)
    assert t_h > t_froz, "the harvest of the final batch started before the compiler was frozen"
    put("final.harvest.after.freeze", True, [FIN / "harvest-weeks.log"], text="after")

# predictions registered before each run
t = (R2 / "ROUND2-PREDICTION.md").read_text(); s = [R2 / "ROUND2-PREDICTION.md"]
m = re.search(r"between (\d+) and (\d+) records", t); put("pred.r2.fp.lo", int(m.group(1)), s); put("pred.r2.fp.hi", int(m.group(2)), s)
m = re.search(r"between (\d+) and (\d+) records, in (\d+) to (\d+) papers", t)
for k, g in zip(("rec.lo", "rec.hi", "papers.lo", "papers.hi"), m.groups()): put(f"pred.r2.defect.{k}", int(g), s)
t = (R3 / "PREREG.md").read_text(); s = [R3 / "PREREG.md"]
m = re.search(r"between (\d+) and (\d+) records", t); put("pred.r3.fp.lo", int(m.group(1)), s); put("pred.r3.fp.hi", int(m.group(2)), s)
m = re.search(r"between (\d+) and (\d+) records\. Round 3", pre); put("pred.final.fp.lo", int(m.group(1)), ps); put("pred.final.fp.hi", int(m.group(2)), ps)
m = re.search(r"between (\d+) and (\d+) records, in (\d+) to (\d+) papers", pre)
for k, g in zip(("rec.lo", "rec.hi", "papers.lo", "papers.hi"), m.groups()): put(f"pred.final.defect.{k}", int(g), ps)

# ------------------------------------------------------------------ 2. the three rounds
m1 = corpus_keys("r1", R1); corpus_keys("r2", R2); corpus_keys("r3", R3)
src1 = collections.Counter(r["source"] for r in m1)
put("r1.inherited", src1["corpus-50"], [R1 / "manifest.csv"]); put("r1.new", src1["harvest-200"], [R1 / "manifest.csv"])
rej = list(csv.DictReader(open(R1 / "rejections.csv")))
lic = [r for r in rej if r["reason"] == "license"]
put("r1.rejections.licence", len(lic), [R1 / "rejections.csv"])
put("r1.rejections.licence.fields", len({r["field"] for r in lic}), [R1 / "rejections.csv"])
for name, corpus in (("r2", R2), ("r3", R3)):
    assert not [r for r in csv.DictReader(open(corpus / "rejections.csv")) if r["reason"] == "license"]
ids = [set(r["id"] for r in csv.DictReader(open(c / "manifest.csv"))) for c in (R1, R2, R3)]
assert not (ids[0] & ids[1]) and not (ids[0] & ids[2]) and not (ids[1] & ids[2]), "a paper is in two rounds"
put("rounds.papers", sum(len(i) for i in ids), "the three manifests", )
put("rounds.files", sum(K[f"{r}.files"]["value"] for r in ("r1", "r2", "r3")), "the three manifests")

# labels
x3 = R1 / "X3-second-reading"
settled3 = {int(a): b for a, b in re.findall(r'(\d+): "([a-z ]+)"', re.search(r"SETTLED = \{([^}]*)\}", (x3 / "adjudicate.py").read_text()).group(1))}
L1, A1 = labels_of(x3, "corpus-200", only_origin="exacttex", settled_items=settled3)
x3rd = reader_files(x3); x3key = [k for k in csv.DictReader(open(x3 / "key.csv")) if k["origin"] == "exacttex"]
A1["kappa"] = round(kappa([(x3rd[0][int(k["item"])], x3rd[1][int(k["item"])]) for k in x3key]), 2)
L1x7, A7 = labels_of(R1 / "X7-same-sites", "corpus-200")
L2, A2 = labels_of(R2 / "R2-classification", "corpus-heldout")
L3, A3 = labels_of(R3 / "R3-classification", "corpus-round3")
brief = sha256(R1 / "X7-same-sites" / "READER-BRIEF.md")
for p in (R2 / "R2-classification", R3 / "R3-classification", FIN / "classification"):
    assert sha256(p / "READER-BRIEF.md") == brief, f"the readers' brief in {p} is not the frozen one"
assert brief[:16] in pre.replace("`", ""), "the registration of the final batch names another brief"
put("brief.same", True, "sha256 of the four READER-BRIEF.md files, computed here; corpus-final/PREREG.md", text="identical")
for name, A, folder in (("r1", A1, x3), ("r2", A2, R2 / "R2-classification"), ("r3", A3, R3 / "R3-classification")):
    s = [folder / "key.csv", folder / "reader-a.csv", folder / "reader-b.csv"]
    put(f"{name}.read.items", A["items"], s); put(f"{name}.read.agree", A["agree"], s); put(f"{name}.read.split", A["split"], s)
    put(f"{name}.read.kappa", A["kappa"], s, text=f"{A['kappa']:.2f}")
put("rounds.read.items", A1["items"] + A2["items"] + A3["items"], "the three packets")
put("rounds.read.split", A1["split"] + A2["split"] + A3["split"], "the three packets")
# of the items the readers split on, those settled as a defect (the reasons: adjudicate.py, ROUND3-RESULTS.md)
def settled_as_defect(folder, L, origin=None):
    rd = reader_files(folder)
    return sum(1 for k in csv.DictReader(open(folder / "key.csv")) if (not origin or k.get("origin") == origin)
               and rd[0][int(k["item"])] != rd[1][int(k["item"])] and L[(k["paper"], k["check"], k["name"])] == "defect")
put("rounds.read.split.defect", settled_as_defect(x3, L1, "exacttex") + settled_as_defect(R2 / "R2-classification", L2) + settled_as_defect(R3 / "R3-classification", L3),
    [x3 / "adjudicate.py", R3 / "ROUND3-RESULTS.md"])

RUN = {"r1": (R1, "out", "out-7ed9eb1", "7ed9eb1", L1, L1x7), "r2": (R2, "out", "out", "25a047b", L2, None), "r3": (R3, "out", "out", "7ca9a5e", L3, None)}
rows_run, rows_frz = {}, {}
for name, (corpus, e1, e2, build, L, fb) in RUN.items():
    put(f"{name}.run.build", build, {"r1": [x3 / "RESULTS.md", x3 / "packet.py"], "r2": [R2 / "PREREG.md", R2 / "round2-run.log"], "r3": [R3 / "PREREG.md", R3 / "round3-run.log"]}[name], text=build)
    # as run: the labels of the round's own readers; frozen build: the same labels, and for round 1 also
    # those of the two readers of X7, who labelled two identifiers the round's build had not raised
    rows_run[name] = block(f"{name}.run", corpus, e1, e2, classify(corpus, e2, L), [corpus / "E2-annotation-cost" / e2])
    rows_frz[name] = block(f"{name}.frz", corpus, FROZEN_OUT, FROZEN_OUT, classify(corpus, FROZEN_OUT, L, fb), [corpus / "E2-annotation-cost" / FROZEN_OUT])
    funnel(f"{name}", corpus, FROZEN_OUT); ramp_keys(f"{name}", corpus, FROZEN_OUT)
    advisory_with_ramp(f"{name}.frz", corpus, FROZEN_OUT, rows_frz[name])
    adv = [(pid, x.get("name")) for pid, _ in e2_papers(corpus, FROZEN_OUT)
           for x in json.load(open(corpus / "E2-annotation-cost" / FROZEN_OUT / f"{pid}.unrepaired.check.json"))["diagnostics"] if x["code"] == "XT2004"]
    put(f"{name}.frz.adv.carried", len(adv), [corpus / "E2-annotation-cost" / FROZEN_OUT]); put(f"{name}.frz.adv.carried.papers", len({a for a, _ in adv}), [corpus / "E2-annotation-cost" / FROZEN_OUT])
    for tag, R in (("run", rows_run), ("frz", rows_frz)):
        put(f"{name}.{tag}.labels.supplement.ids", len({(p, c, n) for p, c, n, _, s in R[name] if s.startswith("readers, supplement")}), [SUP])
    put(f"{name}.frz.labels.x7.ids", len({(p, c, n) for p, c, n, _, s in rows_frz[name] if s.startswith("readers of X7")}), [corpus / "E2-annotation-cost" / FROZEN_OUT])
put("r1.transport.build", "9731d47", [R1 / "E1-specificity" / "RESULTS.md"], text="9731d47")   # round 1's transport was measured by the build before its own
# round 1's papers under the earlier build: records the round's build does not raise
prior = {(p, r["code"], r["name"], r["file"], r["line"]) for p, d in e2_papers(R1, "out") for r in d["defects"]}
own = {(p, r["code"], r["name"], r["file"], r["line"]) for p, d in e2_papers(R1, "out-7ed9eb1") for r in d["defects"]}
put("r1.prior.rec", len(prior), [R1 / "E2-annotation-cost" / "out"]); put("r1.prior.rec.gone", len(prior - own), [R1 / "E2-annotation-cost" / "out", R1 / "E2-annotation-cost" / "out-7ed9eb1"])
put("r1.prior.rec.gone.papers", len({x[0] for x in prior - own}), [R1 / "E2-annotation-cost" / "out", R1 / "E2-annotation-cost" / "out-7ed9eb1"])
assert not (own - prior)

# pooled over the three rounds
for tag, R in (("run", rows_run), ("frz", rows_frz)):
    allr = [(n,) + r for n in R for r in R[n]]; s = f"sum of r1.{tag}, r2.{tag}, r3.{tag}"
    put(f"rounds.{tag}.rec", len(allr), s)
    for c in CLASSES:
        sel = [r for r in allr if r[4] == c]
        put(f"rounds.{tag}.{c}.rec", len(sel), s); put(f"rounds.{tag}.{c}.ids", len({r[:4] for r in sel}), s); put(f"rounds.{tag}.{c}.papers", len({r[:2] for r in sel}), s)
    for code in CODES:
        sel = [r for r in allr if r[2] == code]
        put(f"rounds.{tag}.chk.{code}.rec", len(sel), s)
        for c in CLASSES: put(f"rounds.{tag}.chk.{code}.{c}", sum(r[4] == c for r in sel), s)
        put(f"rounds.{tag}.chk.{code}.other", sum(r[4] in ("ramp", "harness") for r in sel), s)
        put(f"rounds.{tag}.chk.{code}.defect.ids", len({(r[0], r[1], r[3]) for r in sel if r[4] == "defect"}), s)
    put(f"rounds.{tag}.papers.rejected", sum(K[f"{n}.{tag}.papers.rejected"]["value"] for n in R), s)
put("rounds.frz.transport.ok", sum(K[f"{n}.frz.transport.ok"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("rounds.frz.transport.files", sum(K[f"{n}.frz.transport.files"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("rounds.frz.transport.bytes", sum(K[f"{n}.frz.transport.bytes"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("rounds.frz.transport.bytes.diff", sum(K[f"{n}.frz.transport.bytes.diff"]["value"] for n in RUN), "sum of the three rounds, frozen build")
for tag in ("run", "frz"):
    put(f"rounds.{tag}.unread.rec", sum(K[f"{n}.{tag}.unread.rec"]["value"] for n in RUN), f"sum of r1.{tag}, r2.{tag}, r3.{tag}")
    put(f"rounds.{tag}.labelled.rec", sum(K[f"{n}.{tag}.labelled.rec"]["value"] for n in RUN), f"sum of r1.{tag}, r2.{tag}, r3.{tag}")
put("rounds.frz.ramp.rec.with.advisory", sum(K[f"{n}.frz.ramp.rec.with.advisory"]["value"] for n in RUN), "sum of the three rounds, frozen build")
for k in ("ann.kept", "ann.written", "ann.unread", "end.accepted", "end.rejected", "end.files.identical", "end.files.importext", "end.files.notemitted", "funnel.converted", "bib.readable"):
    put(f"rounds.{k}", sum(K[f"{n}.{k}"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("rounds.frz.ids", sum(K[f"{n}.frz.ids"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("rounds.frz.defect.papers.pct", pct(K["rounds.frz.defect.papers"]["value"], K["rounds.papers"]["value"]), "rounds.frz.defect.papers / rounds.papers")
put("rounds.end.harness.papers", len({r[0] for n in rows_frz for r in rows_frz[n] if r[3] == "harness"}), "frozen build, records of class harness")
# transport: the slowest check of one unannotated file, frozen build
secs = [float(r["check_secs"]) for c in (R1, R2, R3) for r in csv.DictReader(open(c / "E1-specificity" / FROZEN_OUT / "files.csv"))]
put("rounds.frz.check.secs.max", max(secs), "E1-specificity/out-073c910/files.csv of the three rounds", text=f"{max(secs):.2f}")
# the one file round 2's build did not transport
bad = [r for r in csv.DictReader(open(R2 / "E1-specificity" / "out" / "files.csv")) if r["identical"] != "True"]
assert len(bad) == 1 and bad[0]["file"] == "pgfmoduleoo.code.tex"

# what the frozen build says where each round's build raised a false positive
fate = collections.Counter(); carried_papers = set()
for name, (corpus, e1, e2, build, L, fb) in RUN.items():
    for pid, code, nm, cls, _ in rows_run[name]:
        if cls != "fp": continue
        fz = json.load(open(corpus / "E2-annotation-cost" / FROZEN_OUT / f"{pid}.unrepaired.check.json"))
        fzr = {(c, n) for p_, c, n, _, _ in rows_frz[name] if p_ == pid}
        adv = [x["code"] for x in fz["diagnostics"] if x["severity"] != "error" and x.get("name") == nm]
        fate["error" if (code, nm) in fzr else ("advisory" if adv else "nothing")] += 1
        if adv and name == "r2" and "XT2004" in adv: fate["r2.carried"] += 1; carried_papers.add(pid)
s = "records of class fp of each round's own run, looked up in E2-annotation-cost/out-073c910 of the same round"
put("rounds.run.fp.frz.error", fate["error"], s); put("rounds.run.fp.frz.advisory", fate["advisory"], s); put("rounds.run.fp.frz.nothing", fate["nothing"], s)
put("r2.run.fp.carried", fate["r2.carried"], s); put("r2.run.fp.carried.papers", len(carried_papers), s)
assert fate["error"] + fate["advisory"] + fate["nothing"] == K["rounds.run.fp.rec"]["value"]

# two examples of a word against its object, round 1, frozen build (first two by arXiv identifier)
ex = sorted({(p, n) for p, c, n, cls, _ in rows_frz["r1"] if c == "XT1020" and cls == "defect"})
for i, (p, n) in enumerate(ex[:2], 1):
    msg = [r["message"] for r in json.load(open(R1 / "E2-annotation-cost" / FROZEN_OUT / f"{p}.json"))["defects"] if r["name"] == n and r["code"] == "XT1020"][0]
    mm = re.match(r"prose says `([^`]+)` but `[^`]+` is an? (\w+)", msg)
    s = [R1 / "E2-annotation-cost" / FROZEN_OUT / f"{p}.json"]
    put(f"ex.word.{i}.arxiv", p, s, text=p); put(f"ex.word.{i}.word", mm.group(1), s); put(f"ex.word.{i}.class", mm.group(2), s)

# ------------------------------------------------------------------ 3. planted defects: X6 (frozen build), X8 (latexmk -Werror), X1 (other tools)
PL = [("ref", "A1-broken-ref"), ("cite", "A2-missing-cite"), ("dup", "A3-duplicate-id"), ("prefix", "A4-wrong-class"),
      ("word", "A7-wrong-word"), ("figfile", "A5-missing-figure"), ("unit", "A6-invalid-unit")]
x6f = R1 / "X6-like-for-like" / FROZEN_OUT / "results.csv"; x8f = R1 / "X8-latexmk-werror" / "out" / "rows.jsonl"
x6 = list(csv.DictReader(open(x6f))); x8 = [json.loads(l) for l in open(x8f)]
sub = list(csv.DictReader(open(R1 / "E3-spike-in" / "subsample.csv")))
put("pl.papers", len({r["paper"] for r in x6}), [x6f]); assert {r["paper"] for r in x6} == {r["id"] for r in sub}
put("pl.papers.inherited", sum(r["source"] == "corpus-50" for r in sub), [R1 / "E3-spike-in" / "subsample.csv"])
put("pl.papers.classes", len({r["documentclass"] for r in sub}), [R1 / "E3-spike-in" / "subsample.csv"])
put("pl.classes", len(PL), [x6f])
put("pl.random", len(re.findall(r"random|seed", (R1 / "E3-spike-in" / "run.py").read_text() + (R1 / "X1-prose-word" / "run.py").read_text())), [R1 / "E3-spike-in" / "run.py", R1 / "X1-prose-word" / "run.py"])
clean = {r["paper"]: r for r in x8 if r["cls"] == "clean"}; built = {p for p, r in clean.items() if r["pdf"]}
x8s = [x8f]
put("x8.papers", len(clean), x8s); put("x8.built", len(built), x8s); put("x8.notbuilt", len(clean) - len(built), x8s)
nb = [r for r in clean.values() if not r["pdf"]]
put("x8.notbuilt.missingfile", sum(any("not found" in e for e in r["errors"]) for r in nb), x8s)
put("x8.notbuilt.error", sum(not any("not found" in e for e in r["errors"]) for r in nb), x8s)
b = [clean[p] for p in built]
put("x8.clean.nonzero", sum(r["exit"] != 0 for r in b), x8s)
put("x8.clean.nonzero.warning", sum(r["exit"] != 0 and bool(r["warnings"]) for r in b), x8s)
put("x8.clean.nonzero.error", sum(r["exit"] != 0 and bool(r["errors"]) for r in b), x8s)
put("x8.clean.nonzero.both", sum(r["exit"] != 0 and bool(r["errors"]) and bool(r["warnings"]) for r in b), x8s)
put("x8.clean.nonzero.neither", sum(r["exit"] != 0 and not r["errors"] and not r["warnings"] for r in b), x8s)
mm = re.search(r"latexmk (\d+\.\d+), pdfTeX, TeX Live (\d{4})", (R1 / "X8-latexmk-werror" / "RESULTS.md").read_text())
put("x8.latexmk.version", mm.group(1), [R1 / "X8-latexmk-werror" / "RESULTS.md"], text=mm.group(1)); put("x8.texlive.year", mm.group(2), [R1 / "X8-latexmk-werror" / "RESULTS.md"], text=mm.group(2))
t8 = [r["secs"] for r in x8 if r.get("pdf") and r.get("secs") is not None]
put("x8.secs.median", statistics.median(t8), x8s, text=f"{statistics.median(t8):.1f}")
lm = {(r["paper"], r["cls"]): r for r in x8 if r["cls"] != "clean" and r.get("planted")}
tot = collections.Counter()
for short, cls in PL:
    P = [r for r in x6 if r["cls"] == cls and r["planted"]]; n = len(P); s = [x6f]
    put(f"pl.{short}.n", n, s); put(f"pl.{short}.skipped", sum(1 for r in x6 if r["cls"] == cls and not r["planted"]), s)
    for tool in ("xtex", "naive"):
        if tool == "naive" and short in ("figfile", "unit"): continue
        k = sum(r[tool] == "True" for r in P); lo, hi = wilson(k, n)
        put(f"pl.{short}.{tool}", k, s); put(f"pl.{short}.{tool}.pct", pct(k, n), s); put(f"pl.{short}.{tool}.lo", lo, s); put(f"pl.{short}.{tool}.hi", hi, s)
        if short in ("ref", "cite", "dup", "prefix", "word"): tot[tool] += k
    if short in ("ref", "cite", "dup", "prefix", "word"): tot["n"] += n
    # the plants in the papers latexmk builds: ExactTeX and the checker on the frozen build's plant, latexmk on its own
    Q = [(r, lm[(r["paper"], cls)]) for r in P if (r["paper"], cls) in lm]
    s = [x6f, x8f]
    put(f"pl.{short}.sub.differ", sum(a["planted"] != bb["planted"] for a, bb in Q), s)   # latexmk was run on the plants of an earlier twin
    same = Q; m_ = len(same); put(f"pl.{short}.sub.n", m_, s)
    for tool, f_ in (("latexmk", lambda a, bb: bool(bb["latexmk"])), ("xtex", lambda a, bb: a["xtex"] == "True"), ("naive", lambda a, bb: a["naive"] == "True")):
        if tool == "naive" and short in ("figfile", "unit"): continue
        k = sum(f_(a, bb) for a, bb in same); lo, hi = wilson(k, m_)
        put(f"pl.{short}.sub.{tool}", k, s); put(f"pl.{short}.sub.{tool}.pct", pct(k, m_), s); put(f"pl.{short}.sub.{tool}.lo", lo, s); put(f"pl.{short}.sub.{tool}.hi", hi, s)
    put(f"pl.{short}.sub.latexmk.refused", sum(bool(bb["refused"]) for a, bb in same), s)   # exit status non-zero, whatever the log says
put("pl.shared.n", tot["n"], [x6f]); put("pl.shared.xtex", tot["xtex"], [x6f]); put("pl.shared.naive", tot["naive"], [x6f])
put("pl.sub.differ", sum(K[f"pl.{s_}.sub.differ"]["value"] for s_, _ in PL), [x6f, x8f])
put("pl.name.sub.n", K["pl.prefix.sub.n"]["value"] + K["pl.word.sub.n"]["value"], [x6f, x8f])
put("pl.name.sub.xtex", K["pl.prefix.sub.xtex"]["value"] + K["pl.word.sub.xtex"]["value"], [x6f, x8f])
put("pl.name.sub.latexmk", K["pl.prefix.sub.latexmk"]["value"] + K["pl.word.sub.latexmk"]["value"], [x6f, x8f])
put("pl.name.sub.latexmk.refused", K["pl.prefix.sub.latexmk.refused"]["value"] + K["pl.word.sub.latexmk.refused"]["value"], [x6f, x8f])
figmiss = {r["paper"] for r in x6 if r["cls"] in ("A5-missing-figure", "A6-invalid-unit") and r["planted"] and r["xtex"] != "True"}
put("pl.fig.miss.papers", len(figmiss), [x6f])
refmiss = {r["paper"] for r in x6 if r["cls"] == "A1-broken-ref" and r["planted"] and r["xtex"] != "True"}
put("pl.ref.miss.papers", len(refmiss), [x6f])
put("pl.word.xtex.miss", K["pl.word.n"]["value"] - K["pl.word.xtex"]["value"], [x6f])
put("pl.word.known.n", K["pl.word.xtex"]["value"], [x6f, "the four misses read in the sources"])
# the other tools on the word plants (X1): the same plants as the frozen build's
x1f = R1 / "X1-prose-word" / "out" / "results.csv"
x1 = {r["paper"]: r for r in csv.DictReader(open(x1f)) if r["planted"]}
fw = {r["paper"]: r["planted"] for r in x6 if r["cls"] == "A7-wrong-word" and r["planted"]}
assert {p: r["planted"] for p, r in x1.items()} == fw, "X1's word plants are not the frozen build's"
put("x1.plants", len(x1), [x1f])
put("x1.texlab", sum(r["texlab_any"] == "True" for r in x1.values()), [x1f]); put("x1.chktex", sum(r["chktex_any"] == "True" for r in x1.values()), [x1f])
cr = [r for r in x1.values() if r["chklref_pdf"] == "True"]; put("x1.chklref.n", len(cr), [x1f]); put("x1.chklref", sum(r["chklref_any"] == "True" for r in cr), [x1f])
assert sum(r["chklref_any"] == "True" for r in x1.values()) == 0

# LaTeX's own log on the papers latexmk builds, against the frozen build's records and the readers
KIND = {"XT1003": "undefined reference", "XT1001": "duplicate label", "XT1005": "undefined citation"}
cl1 = {(p, c, n): cls for p, c, n, cls, _ in rows_frz["r1"]}
tl = collections.Counter(); only = collections.Counter(); cit_in_bbl = cit_not = 0; cit_papers = set()
for p in sorted(built):
    latex = {tuple(w.split(": ", 1)) for w in clean[p]["warnings"]}
    recs = {(c, n) for p_, c, n, _, _ in rows_frz["r1"] if p_ == p and c in KIND}
    for code, name in recs:
        cls = cl1[(p, code, name)]; assert cls != "unread"; tl[(cls, "n")] += 1; tl[(cls, "inlog")] += (KIND[code], name) in latex
    bbl = "".join(f.read_text(encoding="utf-8", errors="replace") for f in (R1 / "papers" / p).rglob("*.bbl"))
    for kind, name in latex - {(KIND[c], n) for c, n in recs}:
        if name.startswith("sub@"): only["subcaption"] += 1
        else:
            only[kind] += 1
            if kind == "undefined citation":
                cit_papers.add(p)
                if "{" + name + "}" in bbl: cit_in_bbl += 1
                else: cit_not += 1
s = [x8f, R1 / "E2-annotation-cost" / FROZEN_OUT, "labels of round 1"]
put("x8.log.rec", sum(v for (c, k), v in tl.items() if k == "n"), s)
put("x8.log.defect", tl[("defect", "n")], s); put("x8.log.defect.inlog", tl[("defect", "inlog")], s)
put("x8.log.notdefect", tl[("ramp", "n")] + tl[("fp", "n")], s); put("x8.log.notdefect.inlog", tl[("ramp", "inlog")] + tl[("fp", "inlog")], s)
assert set(c for c, _ in tl) <= {"defect", "ramp", "fp"}
put("x8.only.dup", only["duplicate label"], s); put("x8.only.ref", only["undefined reference"], s); put("x8.unannotated.cites", only["undefined citation"], s)
put("x8.unannotated.cites.in_bbl", cit_in_bbl, s + [R1 / "papers"]); put("x8.unannotated.cites.not_in_bbl", cit_not, s + [R1 / "papers"])
put("x8.unannotated.cites.papers", len(cit_papers), s)

# ------------------------------------------------------------------ 4. the short checker on the same names (X4, X7)
nf = R1 / "X4-naive-baseline" / "naive.py"; t = nf.read_text().split("\n")
a = [i for i, l in enumerate(t) if l.startswith('"""')][0]; b_ = [i for i, l in enumerate(t) if i > a and l.rstrip().endswith('"""')][0]
put("naive.loc", len([l for i, l in enumerate(t) if l.strip() and not l.startswith("#!") and not (a <= i <= b_) and not l.strip().startswith("#")]), [nf])
ne = list(csv.DictReader(open(R1 / "X4-naive-baseline" / "out" / "naive-errors.csv"))); s = [R1 / "X4-naive-baseline" / "out" / "naive-errors.csv"]
put("naive.all", len(ne), s); put("naive.all.papers", len({r["paper"] for r in ne}), s)
x7 = R1 / "X7-same-sites"; s = [x7 / "key.csv", x7 / "reader-a.csv", x7 / "reader-b.csv"]
rd7 = reader_files(x7); key7 = list(csv.DictReader(open(x7 / "key.csv")))
put("x7.same", A7["items"], s); put("x7.agree", A7["agree"], s); put("x7.kappa", A7["kappa"], s, text=f"{A7['kappa']:.2f}")
assert len(list(csv.DictReader(open(x7 / "out" / "same-sites.csv")))) == A7["items"]
v7 = {(k["paper"], k["check"], k["name"]): (rd7[0][int(k["item"])] if rd7[0][int(k["item"])] == rd7[1][int(k["item"])] else "split") for k in key7}
put("x7.false", sum(v == "not a defect" for v in v7.values()), s); put("x7.false.pct", pct(sum(v == "not a defect" for v in v7.values()), len(v7)), s)
put("x7.defect", sum(v == "defect" for v in v7.values()), s); put("x7.split", sum(v == "split" for v in v7.values()), s)
sp = [k for k, v in v7.items() if v == "split"]
put("x7.split.settled.defect", sum(L1.get(k) == "defect" for k in sp), s + [x3 / "adjudicate.py"])
for short, chk in (("ref", "declared nowhere"), ("cite", "key in no bibliography"), ("dup", "declared twice"), ("prefix", "prefix against class"), ("word", "prose word against class")):
    put(f"x7.{short}.n", sum(k[1] == chk for k in v7), s); put(f"x7.{short}.false", sum(k[1] == chk and v == "not a defect" for k, v in v7.items()), s)
    put(f"x7.{short}.defect", sum(k[1] == chk and v == "defect" for k, v in v7.items()), s)
# of the defects the readers found on those names, the ones among the frozen build's records
known = {k for k, v in v7.items() if v == "defect"} | {k for k in sp if L1.get(k) == "defect"} | {k for k, v in L1.items() if v == "defect"}
frz_def = {(p, CHECK[c], n) for p, c, n, cls, _ in rows_frz["r1"] if cls == "defect"}
frz_all = {(p, CHECK[c], n) for p, c, n, cls, _ in rows_frz["r1"]}
put("x7.known.defects", len(known), s + [x3 / "key.csv"]); put("x7.known.defects.xtex", len(known & frz_def), s + [R1 / "E2-annotation-cost" / FROZEN_OUT])
put("x7.known.defects.naive", len(known & set(v7)), s)
assert frz_def <= known

# cleveref in round 1 (X5, recomputed from the sources)
loaded = used_ = autoref = 0; cref_ids = set()
for row in m1:
    tt = "".join(strip_comments(p.read_text(encoding="utf-8", errors="replace")) for p in (R1 / "papers" / row["id"]).rglob("*.tex"))
    Lc = bool(re.search(r"\\usepackage\s*(\[[^\]]*\])?\s*\{[^}]*\bcleveref\b", tt)); U = bool(re.search(r"\\[cC]ref\s*\{", tt))
    loaded += Lc; used_ += U; autoref += bool(re.search(r"\\[aA]utoref\s*\{", tt))
    if Lc: cref_ids.add(row["id"])
s = [R1 / "papers", R1 / "X5-cref-census" / "census.py"]
put("x5.autoref.used", autoref, [R1 / "papers"])
put("x5.cleveref.loaded", loaded, s); put("x5.cleveref.used", used_, s); put("x5.cleveref.pct", pct(loaded, len(m1)), s)
wd = {p for p, c, n, cls, _ in rows_frz["r1"] if c == "XT1020" and cls == "defect"}
put("x5.word.defects.cleveref", len(wd & cref_ids), s)

# ------------------------------------------------------------------ 5. verification against registries (E6, build 9731d47; funnel of X0)
E6 = R1 / "E6-external-verification"; O = E6 / "out"
vr = list(csv.DictReader(open(O / "verify.csv"))); s = [O / "verify.csv", O / "<paper>" / "run1.xtexverified"]
put("e6.papers", len(vr), s); put("e6.build", "9731d47", [R1 / "bin" / "README.md", R1 / "X0-reconciliation" / "RESULTS.md"], text="9731d47")
put("e6.frame.bib", sum(int(r["bib_files"]) > 0 for r in m1), [R1 / "manifest.csv"])
assert all(int(r["bib_files"]) > 0 for r in csv.DictReader(open(E6 / "subsample.csv")))
ver = collections.Counter(); claims = 0; req = collections.Counter()
for r in vr:
    rec = json.loads((O / r["paper"] / "run1.xtexverified").read_text()); claims += len(rec["claims"])
    for c in rec["claims"]:
        if c["kind"] == "bib-entry": ver[c["verdict"]] += 1
    for n in (1, 2):
        ln = [l for l in (O / r["paper"] / f"run{n}.stderr.txt").read_text().splitlines() if l.startswith("network:")]
        mm = re.search(r"network: (\d+) requests .*? (\d+) fetched, (\d+) carried over, (\d+) unanswered", ln[-1])
        req[f"req{n}"] += int(mm.group(1)); req[f"carried{n}"] += int(mm.group(3)); req[f"unanswered{n}"] += int(mm.group(4))
ent = sum(ver.values())
put("e6.entries", ent, s); put("e6.claims", claims, s)
put("e6.agree", ver["verified"], s); put("e6.agree.pct", pct(ver["verified"], ent), s)
put("e6.differ", ver["partial"], s); put("e6.otherwork", ver["mismatch"], s)
put("e6.noanswer", ver["unverified"], s); put("e6.noanswer.pct", pct(ver["unverified"], ent), s)
s2 = [O / "verify.csv", O / "<paper>" / "run{1,2}.stderr.txt"]
put("e6.run1.requests", req["req1"], s2); put("e6.run2.requests", req["req2"], s2); put("e6.run2.carried", req["carried2"], s2)
put("e6.run1.minutes", round(sum(float(r["run1_secs"]) for r in vr) / 60), s2); put("e6.run2.minutes", round(sum(float(r["run2_secs"]) for r in vr) / 60, 1), s2, text=f"{sum(float(r['run2_secs']) for r in vr) / 60:.1f}")
put("e6.run1.median.secs", round(statistics.median(float(r["run1_secs"]) for r in vr)), s2)
diag = collections.Counter(); errs = collections.Counter()
for p in sorted(O.glob("*/check-verified.json")):
    tt = p.read_text().strip().splitlines()
    if not tt: continue
    for d in json.loads(tt[-1])["diagnostics"]:
        diag[(d["code"], d["severity"])] += 1
        if d["code"] == "XT1018" and d["severity"] == "error": errs[(p.parent.name, d["name"])] += 1
A = list(csv.DictReader(open(O / "author-classes.csv"))); REAL = ("missing-author", "different-work", "name-differs")
auth = {(a["paper"], a["key"]): a for a in A}; by_doi = lambda a: a["source"] != "crossref-query"
cand = [a for a in A if a["class"] in REAL and by_doi(a)]; aerr = [k for k in errs if k in auth]
s = [O / "author-classes.csv", O / "<paper>" / "check-verified.json", R1 / "X0-reconciliation" / "replay_funnel.py"]
put("e6.replay.diagnostics", sum(diag.values()), s); put("e6.replay.xt1018", diag[("XT1018", "error")] + diag[("XT1018", "advisory")], s)
put("e6.replay.stops", len(errs), s); put("e6.replay.advisories", diag[("XT1018", "advisory")], s)
assert len(errs) == diag[("XT1018", "error")]
put("e6.replay.stops.papers", len({p for p, _ in errs}), s)
src_of = {(r["paper"], c["target"]): c.get("source") for r in vr for c in json.loads((O / r["paper"] / "run1.xtexverified").read_text())["claims"]}
assert all(src_of[k] == "openalex" for k in errs), "an entry the replay rejects was reached by a text search"
put("e6.replay.stops.author", len(aerr), s); assert all(by_doi(auth[k]) for k in aerr)
put("e6.replay.stops.author.substantive", sum(auth[k]["class"] in REAL for k in aerr), s)
put("e6.replay.stops.author.registry", sum(auth[k]["class"] not in REAL for k in aerr), s)
put("e6.replay.stops.otherwork", len(errs) - len(aerr), s)
put("e6.authors.differ", len(A), s); put("e6.authors.registry", sum(a["class"] not in REAL for a in A), s)
put("e6.authors.doi", sum(map(by_doi, A)), s); put("e6.authors.search", sum(not by_doi(a) for a in A), s)
put("e6.candidates", len(cand), s); put("e6.candidates.papers", len({a["paper"] for a in cand}), s)
put("e6.candidates.stopped", sum((a["paper"], a["key"]) in errs for a in cand), s)
put("e6.candidates.advisory", sum((a["paper"], a["key"]) not in errs for a in cand), s)
assert K["e6.candidates.stopped"]["value"] == K["e6.replay.stops.author.substantive"]["value"]
assert all(a["severity"] == "high" for a in A)


def annotated(pid, key):
    for f in (E6 / "work" / pid).rglob("*.xtex"):
        if "build" in f.parts: continue
        for mm in re.finditer(r"@(?:cite|citep|citet|textcite|parencite)\(([^)\n]*)\)", f.read_text(encoding="utf-8", errors="replace")):
            if key in [k.strip() for k in mm.group(1).split(",")]: return True
    return False


if (E6 / "work").exists():   # the twins the replay read: which entries a citation annotation demands
    s = [E6 / "work", O / "author-classes.csv"]
    put("e6.stops.demanded", sum(annotated(p, k) for p, k in errs), s)
    put("e6.candidates.advisory.demanded", sum(annotated(a["paper"], a["key"]) for a in cand if (a["paper"], a["key"]) not in errs), s)

# ------------------------------------------------------------------ 6. the final batch and the confirmation batch: the same functions
def batch(prefix, corpus, folder_name, e2_out="out"):
    """Every key of a batch read once: manifest, readers, transport, records by class and check, files and annotations.
    Returns the classified rows and the labels, or None when the batch has not been run and read yet."""
    need = [corpus / "E1-specificity" / "out" / "files.csv", corpus / "E2-annotation-cost" / e2_out, corpus / "classification" / "key.csv",
            corpus / "classification" / "reader-a.csv", corpus / "classification" / "reader-b.csv", corpus / "manifest.csv"]
    if not all(q.exists() for q in need) or len(list(csv.DictReader(open(corpus / "manifest.csv")))) < K["design.batch"]["value"]: return None
    L, A = labels_of(corpus / "classification", folder_name)
    if "split" in L.values():      # the readers split on an item and SETTLED has no entry for it: no number of this batch is given
        print(f"{prefix}: {sum(v == 'split' for v in L.values())} items the readers split on are not settled in SETTLED; the batch stays pending")
        return None
    assert sha256(corpus / "classification" / "READER-BRIEF.md") == brief, f"{prefix}: the readers' brief is not the frozen one"
    corpus_keys(prefix, corpus)
    s = [corpus / "classification" / "key.csv", corpus / "classification" / "reader-a.csv", corpus / "classification" / "reader-b.csv"]
    put(f"{prefix}.read.items", A["items"], s); put(f"{prefix}.read.agree", A["agree"], s); put(f"{prefix}.read.split", A["split"], s)
    put(f"{prefix}.read.kappa", A["kappa"], s, text=f"{A['kappa']:.2f}")
    rows = block(prefix, corpus, "out", e2_out, classify(corpus, e2_out, L), [corpus / "E2-annotation-cost" / e2_out])
    funnel(prefix, corpus, e2_out); ramp_keys(prefix, corpus, e2_out); advisory_with_ramp(prefix, corpus, e2_out, rows)
    put(f"{prefix}.weeks.n", len(re.findall(r"week \d\d-\d\d starts", (corpus / "harvest-weeks.log").read_text())), [corpus / "harvest-weeks.log"])
    for new, old in (("files_identical", "transport.ok"), ("fp.records", "fp.rec"), ("defect.records", "defect.rec")): alias(f"{prefix}.{new}", f"{prefix}.{old}")
    put(f"{prefix}.kind.records", K[f"{prefix}.chk.XT1004.defect"]["value"] + K[f"{prefix}.chk.XT1020.defect"]["value"], f"{prefix}.chk.XT1004.defect + {prefix}.chk.XT1020.defect")
    return rows, L


def alias(new, old):
    """One key means one number across the paper: a second name for a quantity already computed."""
    assert new not in K and new not in PENDING, new
    if old in K: K[new] = dict(K[old], source=K[old]["source"] + f" [same quantity as {old}]")
    else: PENDING[new] = PENDING[old]


def pending_batch(prefix, like_keys, like, folder):
    """The keys a batch will have: the names batch() gave to a batch that has been read, each with the file it will come from."""
    for k in like_keys:
        new = prefix + k[len(like):]; part = new.split(".")[1]
        assert new not in K and new not in PENDING, new
        if new in (f"{prefix}.papers", f"{prefix}.files", f"{prefix}.bytes", f"{prefix}.classes") or part == "field": PENDING[new] = f"{folder}/manifest.csv"
        elif part in ("transport", "files_identical"): PENDING[new] = f"{folder}/E1-specificity/out/files.csv"
        elif part == "read": PENDING[new] = f"{folder}/classification/{{key.csv,reader-a.csv,reader-b.csv}}"
        elif part == "funnel": PENDING[new] = f"{folder}/papers and {folder}/E2-annotation-cost/out/<paper>.json"
        elif part == "weeks": PENDING[new] = f"{folder}/harvest-weeks.log"
        elif part in ("ann", "end", "bib"): PENDING[new] = f"{folder}/E2-annotation-cost/out/<paper>.json"
        else: PENDING[new] = f"{folder}/E2-annotation-cost/out/<paper>.json and {folder}/classification/{{key.csv,reader-a.csv,reader-b.csv}}"


before = set(K)
got = batch("final", FIN, "corpus-final")
assert got, "the final batch is not on disk as its results file says"
FINAL_BATCH_KEYS = sorted(set(K) - before)
rows_fin, LF = got
put("final.build", "e1a71cf", [FIN / "AMENDMENT-1.md", FIN / "run-final.log"], text="e1a71cf")
assert sha256(bins / "xtex-e1a71cf") in (FIN / "run-final.log").read_text(), "the run of the final batch used another binary"
put("final.week", order[0], ds, text=day_month(order[0]))
m = re.search(r"between (\d+) and (\d+) records, in (\d+) to (\d+) papers", pre)
put("final.pred.fp.held", K["pred.final.fp.lo"]["value"] <= K["final.fp.rec"]["value"] <= K["pred.final.fp.hi"]["value"], [FIN / "PREREG.md"], text="held" if K["pred.final.fp.lo"]["value"] <= K["final.fp.rec"]["value"] <= K["pred.final.fp.hi"]["value"] else "did not hold")
put("final.pred.defect.held", int(m.group(1)) <= K["final.defect.rec"]["value"] <= int(m.group(2)) and int(m.group(3)) <= K["final.defect.papers"]["value"] <= int(m.group(4)), [FIN / "PREREG.md"],
    text="held" if int(m.group(1)) <= K["final.defect.rec"]["value"] <= int(m.group(2)) and int(m.group(3)) <= K["final.defect.papers"]["value"] <= int(m.group(4)) else "did not hold")

# the supplement: items of the rounds that no packet of a round held, labelled by the readers of the final batch
rdS = reader_files(SUP); keyS = list(csv.DictReader(open(SUP / "key.csv"))); s = [SUP / "key.csv", SUP / "reader-a.csv", SUP / "reader-b.csv"]
assert all(int(k["item"]) in rdS[0] and int(k["item"]) in rdS[1] for k in keyS), "a reader's file of the supplement does not hold every item"
put("sup.items", len(keyS), s); put("sup.agree", sum(rdS[0][int(k["item"])] == rdS[1][int(k["item"])] for k in keyS), s)
put("sup.split", K["sup.items"]["value"] - K["sup.agree"]["value"], s)
assert "split" not in supplement_labels().values(), "an item of the supplement is split and not settled"
# no reader answered "cannot tell" in any packet
for folder in (x3, R2 / "R2-classification", R3 / "R3-classification", FIN / "classification", SUP, R1 / "X7-same-sites"):
    assert all(v in ("defect", "not a defect") for r in reader_files(folder) for v in r.values()), f"{folder}: a label other than the two"
put("readers.all.items", K["rounds.read.items"]["value"] + K["final.read.items"]["value"] + K["sup.items"]["value"], "the packets of the three rounds, of the final batch and the supplement")
put("readers.all.split", K["rounds.read.split"]["value"] + K["final.read.split"]["value"] + K["sup.split"]["value"], "the same packets")

# the frozen build on all the papers it read: the three rounds and the final batch
frz_all_rows = [(n,) + r for n in rows_frz for r in rows_frz[n]] + [("final",) + r for r in rows_fin]
s = "the frozen build on rounds 1 to 3 (out-073c910) and on the final batch (out)"
put("frozen.papers", K["rounds.papers"]["value"] + K["final.papers"]["value"], s)
put("frozen.fp.rec", sum(r[4] == "fp" for r in frz_all_rows), s); put("frozen.fp.papers", len({r[:2] for r in frz_all_rows if r[4] == "fp"}), s)
put("rounds.frz.fp.rec.left", sum(K[f"{n}.frz.fp.rec.left"]["value"] for n in RUN), "sum of the three rounds, frozen build")
put("frozen.transport.files", K["rounds.frz.transport.files"]["value"] + K["final.transport.files"]["value"], s)
put("frozen.transport.ok", K["rounds.frz.transport.ok"]["value"] + K["final.transport.ok"]["value"], s)
assert K["frozen.transport.ok"]["value"] == K["frozen.transport.files"]["value"], "the frozen build does not transport every file it read"

# the causes of the frozen build's false positives, attributed by the build under which each record goes
# (corpus-confirm/FIX261-, FIX262-, FIX263-PREDICTION.md: one correction per cause, each run on all 800 papers)
def recs_of(corpus, out):
    return {(pid, c, n) for pid, c, n, _, _ in classify(corpus, out, {})}
fp_fin = {(p_, c, n) for p_, c, n, cls, _ in rows_fin if cls == "fp"}
gone_url = fp_fin - recs_of(FIN, "out-3d10b83"); gone_xr = (fp_fin - gone_url) - recs_of(FIN, "out-97fe6c7")
assert gone_url | gone_xr == fp_fin and len({p_ for p_, _, _ in gone_url}) == 1 and len({p_ for p_, _, _ in gone_xr}) == 1
# neither cause shows in the rounds: the two corrections change no record of rounds 1 to 3
for corpus in (R1, R2, R3):
    assert recs_of(corpus, FROZEN_OUT) == recs_of(corpus, "out-3d10b83") == recs_of(corpus, "out-97fe6c7"), f"{corpus.name}: a record of the rounds changes under #261 or #262"
put("cause.final.rec.in.rounds", 0, "records of rounds 1 to 3 that differ between out-073c910, out-3d10b83 and out-97fe6c7 (checked equal above)")
for tag, G, out_ in (("url", gone_url, "out-3d10b83"), ("xr", gone_xr, "out-97fe6c7")):
    paper = next(iter(G))[0]; s = [FIN / "E2-annotation-cost" / "out", FIN / "E2-annotation-cost" / out_, FIN / "FINAL-RESULTS.md"]
    put(f"cause.{tag}.arxiv", paper, s, text=paper)
    put(f"cause.{tag}.rec", sum(1 for r in rows_fin if r[3] == "fp" and r[0] == paper), s); put(f"cause.{tag}.ids", len(G), s)
    assert {c for _, c, _ in G} == {{"url": "XT1005", "xr": "XT1003"}[tag]}
bib_frozen = json.load(open(FIN / "E2-annotation-cost" / "out" / f"{K['cause.url.arxiv']['value']}.json"))["bibliography"]
bib_fixed = json.load(open(FIN / "E2-annotation-cost" / "out-3d10b83" / f"{K['cause.url.arxiv']['value']}.json"))["bibliography"]
assert bib_frozen["state"] == bib_fixed["state"] == "complete"
put("cause.url.entries.read", bib_frozen["entries"], [FIN / "E2-annotation-cost" / "out"]); put("cause.url.entries.all", bib_fixed["entries"], [FIN / "E2-annotation-cost" / "out-3d10b83"])
fp_rounds = {(n, p_, c, nm) for n in rows_frz for p_, c, nm, cls, _ in rows_frz[n] if cls == "fp"}
left_fix = {(n, p_, c, nm) for n, corpus in (("r1", R1), ("r2", R2), ("r3", R3)) for p_, c, nm in recs_of(corpus, FIX_OUT)}
assert not (fp_rounds & left_fix) and all(c == "XT1001" for _, _, c, _ in fp_rounds)
s = "records of class fp of the frozen build on rounds 1 to 3, absent under out-b9f1d75; corpus-final/classification-supplement/"
put("cause.discard.rec", len(fp_rounds), s); put("cause.discard.papers", len({(n, p_) for n, p_, _, _ in fp_rounds}), s)
put("cause.n", 3, [CONF / "PREREG.md"])
assert K["cause.url.rec"]["value"] + K["cause.xr.rec"]["value"] == K["final.fp.rec"]["value"] and K["cause.discard.rec"]["value"] == K["rounds.frz.fp.rec"]["value"]

# after the corrections: build b9f1d75 on the 800 papers already read, under the labels the readers gave.
# A measurement on the papers the corrections were written for; it is no result.
fix_rows = []; fix_ok = fix_files = 0
for name, corpus, L, fb in (("r1", R1, L1, L1x7), ("r2", R2, L2, None), ("r3", R3, L3, None), ("final", FIN, LF, None)):
    fix_rows += [(name,) + r for r in classify(corpus, FIX_OUT, L, fb)]
    f = list(csv.DictReader(open(corpus / "E1-specificity" / FIX_OUT / "files.csv"))); fix_files += len(f)
    fix_ok += sum(r["check_exit"] == "0" and r["errors"] == "0" and r["advisories"] == "0" and r["identical"] == "True" for r in f)
s = "E1-specificity/out-b9f1d75 and E2-annotation-cost/out-b9f1d75 of the four batches, with the labels of each"
put("fix.build", "b9f1d75", [CONF / "PREREG.md", CONF / "FIX263-PREDICTION.md"], text="b9f1d75")
put("fix.papers", K["frozen.papers"]["value"], s); put("fix.transport.files", fix_files, s); put("fix.transport.ok", fix_ok, s)
assert fix_ok == fix_files, "the repaired build does not transport every file of the 800 papers"
put("fix.rec", len(fix_rows), s); put("fix.fp.rec", sum(r[4] == "fp" for r in fix_rows), s); put("fix.unread.rec", sum(r[4] == "unread" for r in fix_rows), s)
put("fix.defect.rec", sum(r[4] == "defect" for r in fix_rows), s)
assert not [r for r in fix_rows if r[4] not in CLASSES + ["unread"]]

# the confirmation batch: read once by b9f1d75, from the next week of the same draw
cpre = (CONF / "PREREG.md").read_text(); cs = [CONF / "PREREG.md"]
m = re.search(r"commit `([0-9a-f]{40})`", cpre); put("confirm.build", m.group(1)[:7], cs, text=m.group(1)[:7])
assert K["confirm.build"]["value"] == K["fix.build"]["value"] and sha256(bins / "xtex-b9f1d75") in cpre, "the registration of the confirmation batch names another binary"
assert sha256(CONF / "classification" / "READER-BRIEF.md") == brief and brief in cpre, "the confirmation batch names another brief"
m = re.search(r"This batch takes the next, (\d\d-\d\d)", cpre); assert m.group(1) == order[1]
put("confirm.week", order[1], ds + cs, text=day_month(order[1]))
assert sha256(CONF / "PREREG.md") in pubt, "the public file does not quote this registration of the confirmation batch"
a_ = (R1 / "harvest.py").read_text().split("\n"); b_ = (CONF / "harvest.py").read_text().split("\n")
assert body(a_) == body(b_), "confirm: strata, licences or caps differ from round 1's harvester"
m = re.search(r"between (\d+) and (\d+) papers hold a false positive", cpre); put("pred.confirm.fp.papers.lo", int(m.group(1)), cs); put("pred.confirm.fp.papers.hi", int(m.group(2)), cs)
m = re.search(r"between (\d+) and (\d+) records, in (\d+) to (\d+) papers", cpre)
for k, g in zip(("rec.lo", "rec.hi", "papers.lo", "papers.hi"), m.groups()): put(f"pred.confirm.defect.{k}", int(g), cs)
try:   # the registration was committed to the compiler's repository before the harvest of the batch began
    # every ref and the reflog are searched: the registration was committed on the branch of the repairs, which reached
    # main squashed and was deleted. In a fresh clone its commit is the head of its pull request: fetch those heads
    # first (README.md)
    found = sorted(l.split() for l in subprocess.run(["git", "-C", str(REPO), "log", "--all", "--reflog", "--abbrev=8", "--format=%ct %h", "-S", sha256(CONF / "PREREG.md"), "--", "tests/corpus/final-batch.md"], capture_output=True, text=True).stdout.split("\n") if l)
    t_reg = datetime.datetime.fromtimestamp(int(found[0][0]), datetime.timezone.utc); h_reg = found[0][1]
    t_h = datetime.datetime.strptime((CONF / "harvest-weeks.log").read_text().split()[0], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc)
    assert t_reg < t_h, "the commit of the registration is not among the refs: fetch the heads of the pull requests first (README.md)"
    put("confirm.registered.before.harvest", True, f"git log --all of {rel(REPO)} (commit {h_reg}) and corpus-confirm/harvest-weeks.log", text="before")
    put("confirm.registered.seconds.before.harvest", int((t_h - t_reg).total_seconds()), f"git log --all of {rel(REPO)} (commit {h_reg}) and corpus-confirm/harvest-weeks.log")
except (IndexError, ValueError) as e:
    PENDING["confirm.registered.before.harvest"] = f"git log of the compiler's repository ({e!r})"
got = batch("confirm", CONF, "corpus-confirm")
if got:
    assert sha256(bins / "xtex-b9f1d75") in (CONF / "run-confirm.log").read_text(), "the run of the confirmation batch used another binary"
else:
    pending_batch("confirm", FINAL_BATCH_KEYS, "final", "corpus-confirm")
# a switch for the figure: 1 when the confirmation batch has a point to draw. It is no measurement.
put("fig.confirm.drawn", 1 if got else 0, "numbers.py: whether the keys confirm.* have values", text="1" if got else "0")


# ------------------------------------------------------------------ 7. the keys of the front and back matter
# One key means one number across the paper. Where the front and the back of the paper already name a
# quantity, the evaluation uses that name, and the name is defined here from the key computed above.
for new, old in [("rounds.papers_each", "design.batch"), ("rounds.papers_total", "rounds.papers"), ("rounds.files_identical", "rounds.frz.transport.ok"),
                 ("rounds.fp.r1", "r1.run.fp.rec"), ("rounds.fp.r2", "r2.run.fp.rec"), ("rounds.fp.r3", "r3.run.fp.rec"),
                 ("rounds.stop_threshold", "design.stop.max"), ("rounds.defect.records", "rounds.run.defect.rec"), ("rounds.defect.papers", "rounds.run.defect.papers"),
                 ("rounds.ramp.records", "rounds.run.ramp.rec"), ("rounds.frozen.fp", "rounds.frz.fp.rec"), ("readers.items", "rounds.read.items"),
                 ("naive.code_lines", "naive.loc"), ("x7.naive.raised", "x7.same"), ("x7.naive.false", "x7.false"), ("x8.sample", "x8.papers"),
                 ("x8.kind.plants", "pl.name.sub.n"), ("x8.kind.latexmk", "pl.name.sub.latexmk"), ("x8.kind.xtex", "pl.name.sub.xtex"),
                 ("x8.log.defects", "x8.log.defect"), ("x8.log.defects_in_log", "x8.log.defect.inlog"), ("x8.log.nondefects", "x8.log.notdefect"),
                 ("x8.log.nondefects_in_log", "x8.log.notdefect.inlog"), ("x8.unannotated.duplicates", "x8.only.dup"), ("x8.unannotated.undefined_refs", "x8.only.ref"),
                 ("rounds.frozen.fp.papers", "rounds.frz.fp.papers"), ("rounds.fp.r3.loop", "r3.run.fp.rec.loop")]:
    alias(new, old)
assert K["design.stop.per"]["value"] == K["rounds.papers_each"]["value"]   # the stopping rule counts per batch
assert K["x8.sample"]["value"] == K["pl.papers"]["value"]
put("rounds.count", len(RUN), "the three folders corpus-200, corpus-heldout, corpus-round3")
allm = [r for c in (R1, R2, R3) for r in csv.DictReader(open(c / "manifest.csv"))]
put("rounds.classes", len({r["documentclass"] for r in allm}), "the three manifests")
put("rounds.cs_papers", sum(r["field"] == "cs" for r in allm), "the three manifests")
put("rounds.kind.records", K["rounds.run.chk.XT1004.defect"]["value"] + K["rounds.run.chk.XT1020.defect"]["value"], "rounds.run.chk.XT1004.defect + rounds.run.chk.XT1020.defect")
put("rounds.kind.ids", K["rounds.run.chk.XT1004.defect.ids"]["value"] + K["rounds.run.chk.XT1020.defect.ids"]["value"], "rounds.run.chk.XT1004.defect.ids + rounds.run.chk.XT1020.defect.ids")
put("readers.agree", A1["agree"] + A2["agree"] + A3["agree"], "the three packets")
for name, part in (("plants", "sub.n"), ("latexmk", "sub.latexmk"), ("xtex", "sub.xtex"), ("naive", "sub.naive")):
    put(f"x8.exist.{name}", sum(K[f"pl.{c}.{part}"]["value"] for c in ("ref", "cite", "dup")), [x6f, x8f])

# ------------------------------------------------------------------ 8. reserved sequences in the unannotated files of the rounds
# The byte sequences the language reserves, as evidence/census.py lists them: an entry
# token of an annotation, the opening of a typed block, and `latex {` with no letter, digit or backslash
# before it. Raw bytes are counted wherever they stand, comments and verbatim text included.
RESERVED = [re.compile(rb"@" + k.encode() + rb"\(") for k in ("id", "import", "add", "del", "sub", "note", "ref", "cref", "Cref", "autoref", "pageref",
                                                              "cite", "citep", "citet", "textcite", "parencite")] + \
           [re.compile(rb"\\figure\("), re.compile(rb"\\table\("), re.compile(rb"(?<![A-Za-z0-9\\])latex[ \t\r\n]*\{")]
occ = 0; held = []
for corpus in (R1, R2, R3):
    n_c = 0
    for row in csv.DictReader(open(corpus / "manifest.csv")):
        for f in sorted(q for q in (corpus / "papers" / row["id"]).rglob("*.tex") if q.is_file()):
            hits = sum(len(rx.findall(f.read_bytes())) for rx in RESERVED)
            n_c += hits
            if hits: held.append(rel(f))
    census = (EVID / f"census-{corpus.name}.txt")
    if census.exists():   # the language section's own run of the census agrees
        assert int(re.search(r"all reserved sequences\s+(\d+) /", census.read_text()).group(1)) == n_c, f"{corpus.name}: the census file gives another count"
    occ += n_c
s = [R1 / "papers", R2 / "papers", R3 / "papers", EVID / "census.py"]
put("rounds.reserved.occurrences", occ, s); put("rounds.reserved.files", len(held), s)
assert held == ["experiments/corpus-heldout/papers/1606.05916/pgfmoduleoo.code.tex"] or occ != 1, held

# ------------------------------------------------------------------ 9. the adoption protocol: the five earlier batches under it, batches six and seven, LaTeX's log, planted defects
import importlib.util
_spec = importlib.util.spec_from_file_location("numbers_adopt", HERE / "numbers_adopt.py"); numbers_adopt = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(numbers_adopt)
numbers_adopt.add(put, put_share, PENDING, X)
# The precision if every defect that only the judgement settles were wrong: LaTeX's own confirmations over all errors.
if "arb.b67.err.latex.confirms" in K and "b67.error.all" in K:
    put_share("b67.precision.latexonly", K["arb.b67.err.latex.confirms"]["value"], K["b67.error.all"]["value"], K["arb.b67.err.latex.confirms"]["source"])

# ------------------------------------------------------------------ write
json.dump(dict(keys=K, pending=PENDING), open(OUT / "numbers.json", "w", encoding="utf-8", newline="\n"), indent=1, sort_keys=True, ensure_ascii=False)
esc = lambda s: str(s).replace("\\", r"\textbackslash{}").replace("_", r"\_").replace("%", r"\%").replace("&", r"\&").replace("#", r"\#")
with open(OUT / "numbers.tex", "w", encoding="utf-8", newline="\n") as f:
    f.write("% Written by numbers.py for a test build; \\result{key} prints the text of the key.\n")
    for k in sorted(K): f.write("\\expandafter\\def\\csname R@%s\\endcsname{%s}\n" % (k, esc(K[k]["text"]).replace(",", "{,}") if isinstance(K[k]["value"], int) and not isinstance(K[k]["value"], bool) else esc(K[k]["text"])))
print(f"{len(K)} keys, {len(PENDING)} pending -> numbers.json, numbers.tex")
