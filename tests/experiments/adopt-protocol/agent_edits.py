#!/usr/bin/env python3
"""A language model edits published papers through ExactTeX's proposals; LaTeX says what the edits broke.

An additional analysis, not registered (written 2026-12-03, after batches six and seven were read).

Papers: batches six and seven, one converted file and no import, root file between 8 and 45 KB, accepted by the
check after `xtex adopt --in-place` (A1-adopt/out) and built by LaTeX without errors (L1-latex-log/out). A fixed
sample (seed) of N papers. Each paper gets one editing request of the kind a person asks a model for, chosen by
what the paper holds: rename a label, remove a section, merge two sections, or add a sentence that points to the
main table and figure. The model gets the converted root file, the request, and the rules of the proposal
constructs; it returns the whole file with every change written as `@add`, `@del` or `@sub`, and one record per
change for the sidecar. It runs no tool. It returns its changes as anchored edits, which the harness places in the file as
proposals, refusing any whose anchor is not found exactly once, as an editor's bridge refuses them.

Then, per edit:
  pending   `xtex check` on the file with the proposals pending: the errors ExactTeX raises before anyone accepts.
  final     `xtex revise --accept-all`, annotations written back as LaTeX, and `latexmk` on the paper: what LaTeX
            reports in the edited paper (undefined references, labels defined twice, undefined citations) and,
            from its .aux, every entity word before \\ref whose class differs from the counter of the label.
  original  the same four sets on the paper as published (L1-latex-log/out, and the words of the published source).
A defect the edit introduced is in `final` and not in `original`. It is caught when `pending` holds an error on that
name of the matching check (XT1003, XT1001, XT1005, XT1020). `latexmk -Werror` signals it when the published paper's
log has none of the three warnings and the edited paper's log has one; it never signals a wrong word.

Usage: MODEL=<together model id> N=<papers> python3 agent_edits.py <xtex binary> <output name>
Reads TOGETHER_API_KEY from the environment. Writes agent-edits/<output name>/<paper>.json and a summary line each.
"""
import csv, json, os, random, re, shutil, signal, subprocess, sys, time, urllib.request
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve()); NAME = sys.argv[2]
OUT = X / "agent-edits" / NAME; WORK = X / "agent-edits" / f"work-{NAME}"
MODEL = os.environ.get("MODEL", "openai/gpt-oss-120b"); N = int(os.environ.get("N", "20"))
WORDS = {"Figure": "figure", "Figures": "figure", "Fig.": "figure", "Figs.": "figure", "Table": "table", "Tables": "table", "Tab.": "table",
         "Section": "section", "Sections": "section", "Sec.": "section", "Equation": "equation", "Equations": "equation", "Eq.": "equation",
         "Algorithm": "algorithm", "Algorithms": "algorithm", "Alg.": "algorithm", "Appendix": "section", "Appendices": "section"}
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm"}
RX_WORDREF = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w) for w in sorted(WORDS, key=len, reverse=True)) + r")(?: |~+)\\ref\{([^{}]+)\}")
RX_LOG = {"ref": [re.compile(r"eference `([^'\n]+)'[^\n]*undefined")],
          "cite": [re.compile(r"Citation [`']([^'\n]+)'[^\n]*undefined")],
          "dup": [re.compile(r"Label `([^'\n]+)' multiply defined")]}
CODE = {"XT1003": "ref", "XT1001": "dup", "XT1005": "cite", "XT1020": "word"}
ANN = re.compile(r"@(id|ref|cref|Cref|autoref|pageref|cite|citep|citet|textcite|parencite)((?:\[[^\[\]\n]*\])*)\(([^()\n]*)\)")

RULES = """You edit a LaTeX paper written in ExactTeX, an annotated LaTeX. In this file a label is written @id(name)
where LaTeX writes \\label{name}, a reference @ref(name) where LaTeX writes \\ref{name}, and a citation @cite(key)
where LaTeX writes \\cite{key}. You do not rewrite the file. You propose changes, and the editor places each one in the
file as a proposal that the author will accept or reject. Return one JSON array, in a fenced ```json block and nothing
else, whose items are:
  {"kind": "sub", "old": "<text copied exactly from the file>", "new": "<its replacement>", "why": "<reason>"}
  {"kind": "del", "old": "<text copied exactly from the file>", "why": "<reason>"}
  {"kind": "add", "after": "<text copied exactly from the file>", "new": "<text to insert right after it>", "why": "<reason>"}
Each "old" or "after" must occur exactly once in the file; copy enough of it to make it unique. In "new", write labels,
references and citations in the annotated form. Changes must not overlap.
"""


def tex_name(s): return re.sub(r"\s+", " ", re.sub(r"\\[a-zA-Z]+\*?|[{}]", "", s)).strip()


def request(text, rnd):
    """One editing request the paper allows, chosen with the paper's own seed."""
    secs = [(m.group(1), m.group(2)) for m in re.finditer(r"\\section\*?\{([^{}]{3,80})\}(?:@id\(([^()\s]+)\))?", text)]
    refd = lambda x: x and re.search(r"@ref\(" + re.escape(x) + r"\)", text)
    floats = [x for x in re.findall(r"@id\(((?:fig|tab)[^()\s]*)\)", text) if refd(x)]
    kinds = []
    if floats: kinds.append(("rename", f"Rename the label `{(x := rnd.choice(floats))}` to a clearer name, and update every place that refers to it."))
    inner = [(t, i) for t, i in secs[1:-1] if not re.search(r"conclu|introduc|related|acknow|reference", t, re.I)]
    if inner:
        t, i = rnd.choice(inner); kinds.append(("remove", f"Shorten the paper by removing the section titled \"{tex_name(t)}\" entirely; keep the rest of the paper consistent."))
    if len(inner) >= 2:
        k = rnd.randrange(len(inner) - 1); a, b = inner[k][0], inner[k + 1][0]
        kinds.append(("merge", f"Merge the section titled \"{tex_name(a)}\" and the section after it, \"{tex_name(b)}\", into one section titled \"{tex_name(a)}\"."))
    if re.search(r"\\begin\{table", text) and re.search(r"\\begin\{figure", text):
        kinds.append(("pointer", "Add one sentence at the end of the introduction that points the reader to the paper's main table of results and to its most important figure, by reference."))
    return rnd.choice(kinds) if kinds else None


def call_model(prompt):
    body = json.dumps({"model": MODEL, "max_tokens": 32000, "temperature": 0.2,
                       "messages": [{"role": "system", "content": RULES}, {"role": "user", "content": prompt}]}).encode()
    req = urllib.request.Request("https://api.together.xyz/v1/chat/completions", data=body,
                                 headers={"Authorization": f"Bearer {os.environ['TOGETHER_API_KEY']}", "Content-Type": "application/json", "User-Agent": "exacttex-experiment/1.0"})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=600) as r: d = json.load(r)
            return d["choices"][0]["message"]["content"], d.get("usage", {})
        except Exception as e:
            err = str(e); time.sleep(10 * (attempt + 1))
    return None, {"error": err}


def edits_of(answer):
    m = re.search(r"```json\n(.*?)```", answer or "", re.S)
    try: return json.loads(m.group(1) if m else answer)
    except Exception: return None


def place(text, edits):
    """Each edit written into the text as a proposal with its sidecar record; an edit whose anchor is not found
    exactly once, or that overlaps one already placed, is refused, as the editor's bridge refuses it."""
    spans, placed, refused = [], [], []
    for e in edits:
        anchor = e.get("old") if e.get("kind") in ("sub", "del") else e.get("after")
        if not isinstance(anchor, str) or not anchor or text.count(anchor) != 1 or e.get("kind") not in ("sub", "del", "add"): refused.append(e); continue
        s = text.index(anchor); end = s + len(anchor)
        if any(not (end <= a or s >= b) for a, b, _ in spans): refused.append(e); continue
        spans.append((s, end, e))
    out, last, records = [], 0, []
    for i, (s, end, e) in enumerate(sorted(spans, key=lambda x: x[0]), 1):
        cid = f"c{i}"; old = text[s:end]; out.append(text[last:s])
        if e["kind"] == "sub": out.append(f"@sub({cid}) {{{old} -> {e.get('new', '')}}}")
        elif e["kind"] == "del": out.append(f"@del({cid}) {{{old}}}")
        else: out.append(old + f"@add({cid}) {{{e.get('new', '')}}}")
        last = end; placed.append(e)
        why = str(e.get("why", "")).replace("\\", "/").replace('"', "'")[:200]
        records.append(f'[[revision]]\nid = "{cid}"\nkind = "{e["kind"]}"\nauthor = "assistant:{MODEL}"\nat = "2026-12-03T15:00:00Z"\nmessage = "{why}"\n')
    out.append(text[last:])
    return "".join(out), "\n".join(records), placed, refused


def run(args, cwd, timeout=120):
    return subprocess.run([XTEX] + args, cwd=cwd, capture_output=True, text=True, timeout=timeout)


def pending(cwd, root):
    p = run(["check", "--json", root], cwd)
    try: d = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
    except Exception: d = []
    return p.returncode, [(x["code"], x.get("name") or "") for x in d if x.get("severity") == "error"]


def latex(directory, root, shipped_bbl):
    for f in directory.glob(Path(root).stem + ".*"):
        if f.suffix in (".aux", ".log", ".pdf", ".fls", ".fdb_latexmk", ".out", ".toc"): f.unlink()
    p = subprocess.Popen(["latexmk", "-pdf", "-f", "-interaction=nonstopmode"] + (["-bibtex-"] if shipped_bbl else []) + [root], cwd=directory,
                         env=dict(os.environ, max_print_line="10000"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, start_new_session=True)
    try: p.wait(timeout=300)
    except subprocess.TimeoutExpired: os.killpg(p.pid, signal.SIGKILL); p.wait()
    log = directory / (Path(root).stem + ".log"); text = log.read_text(encoding="latin-1") if log.exists() else ""
    aux = {}
    for a in directory.rglob("*.aux"):
        t = a.read_text(encoding="latin-1")
        for m in re.finditer(r"\\newlabel\{([^{}]+)\}\{\{[^{}]*\}\{[^{}]*\}\{[^{}]*\}\{([^{}]*)\}", t):
            if "@" not in m.group(1): aux[m.group(1)] = m.group(2)
    found = {k: {m.group(1) for rx in rxs for m in rx.finditer(text)} for k, rxs in RX_LOG.items()}
    found["ref"] = found["ref"] - set(aux)
    return found, aux, bool(re.search(r"^! ", text, re.M))


def wrong_words(tex, aux):
    out = set()
    for m in RX_WORDREF.finditer(tex):
        anchor = aux.get(m.group(2), "")
        if anchor:
            c = anchor.split(".")[0].rstrip("*"); kind = FAMILY.get(c, c)
            if WORDS[m.group(1)] != kind and kind in ("figure", "table", "section", "equation", "algorithm"): out.add(m.group(2))
    return out


def emit(xtex):
    return ANN.sub(lambda m: ("\\label{" + m.group(3) + "}") if m.group(1) == "id" else ("\\" + m.group(1) + m.group(2) + "{" + m.group(3) + "}"), xtex)


def process(row):
    pid, corpus = row; C = X / corpus; d = json.load(open(C / "A1-adopt" / "out" / f"{pid}.json"))
    main = d["main"]; wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(C / "papers" / pid, wd)
    root_dir = (wd / main).parent; root_tex = Path(main).name; root = root_tex[:-4] + ".xtex"
    run(["adopt", "--in-place", "--json", root_tex], root_dir)
    text = (root_dir / root).read_text(encoding="latin-1")
    rnd = random.Random(f"agent-edits:{pid}"); req = request(text, rnd)
    res = dict(paper=pid, corpus=corpus, model=MODEL)
    if not req: res["skipped"] = "no request fits"; shutil.rmtree(wd); return res
    res["request_kind"], res["request"] = req
    answer, usage = call_model(f"The request: {req[1]}\n\nThe file `{root}`:\n```\n{text}```")
    res["usage"] = usage; edits = edits_of(answer)
    if not isinstance(edits, list) or not edits: res["skipped"] = "the model returned no edits"; res["answer_head"] = (answer or "")[:300]; shutil.rmtree(wd); return res
    edited, records, placed, refused = place(text, [e for e in edits if isinstance(e, dict)])
    res["edits"] = len(edits); res["placed"] = len(placed); res["refused"] = len(refused); res["refused_items"] = refused[:5]
    if not placed: res["skipped"] = "no edit could be placed"; shutil.rmtree(wd); return res
    (root_dir / root).write_text(edited, encoding="latin-1", errors="replace")
    (root_dir / (root[:-5] + ".xtexrev")).write_text(f'version = 1\ndocument = "{root}"\n\n' + records)
    res["proposals"] = len(re.findall(r"@(?:add|del|sub)\(c\d+\)", edited)); res["records"] = len(re.findall(r"\[\[revision\]\]", records))
    res["kinds"] = [e["kind"] for e in placed]
    code, errs = pending(root_dir, root); res["pending_exit"] = code; res["pending_errors"] = errs
    # Rejecting every proposal must give the paper back: the model changed nothing outside its proposals.
    side = root_dir / (root[:-5] + ".xtexrev"); side_text = side.read_text()
    for cid in re.findall(r"@(?:add|del|sub)\((c\d+)\)", edited): run(["revise", root, "--reject", cid], root_dir)
    after_reject = (root_dir / root).read_text(encoding="latin-1"); res["reject_all_restores"] = after_reject == text
    res["edited_file"] = edited; res["sidecar"] = side_text
    if after_reject != text:
        import difflib
        res["reject_diff"] = list(difflib.unified_diff(text.splitlines(), after_reject.splitlines(), lineterm="", n=0))[:40]
    if os.environ.get("KEEP"): (wd / "after-reject.xtex").write_text((root_dir / root).read_text(encoding="latin-1"), encoding="latin-1"); (wd / "orig.xtex").write_text(text, encoding="latin-1"); (wd / "edited.xtex").write_text(edited, encoding="latin-1")
    (root_dir / root).write_text(edited, encoding="latin-1", errors="replace"); side.write_text(side_text)
    acc = run(["revise", root, "--accept-all"], root_dir); res["accept_exit"] = acc.returncode
    final = emit((root_dir / root).read_text(encoding="latin-1"))
    (root_dir / root_tex).write_text(final, encoding="latin-1", errors="replace")
    shipped = any(root_dir.glob("*.bbl")); fnd, aux, tex_err = latex(root_dir, root_tex, shipped)
    fnd["word"] = wrong_words(final, aux); res["final_latex_errors"] = tex_err
    L = json.load(open(C / "L1-latex-log" / "out" / f"{pid}.json"))
    pub = (C / "papers" / pid / main).read_text(encoding="latin-1", errors="replace")
    base = {"ref": set(L["undefined_references"]) - set(L["aux_labels"]), "cite": set(L["undefined_citations"]), "dup": set(L["labels_defined_twice"]),
            "word": wrong_words(pub, {k: v for k, v in L["aux_labels"].items()})}
    introduced = {k: sorted(fnd[k] - base[k]) for k in fnd}; res["introduced"] = introduced
    caught = {k: sorted(x for x in introduced[k] if any(CODE.get(c) == k and n == x for c, n in errs)) for k in introduced}; res["caught"] = caught
    res["werror_baseline_fails"] = bool(base["ref"] or base["cite"] or base["dup"])
    res["werror_signals"] = (not res["werror_baseline_fails"]) and bool(fnd["ref"] or fnd["cite"] or fnd["dup"])
    res["false_alarms"] = sorted({(c, n) for c, n in errs if CODE.get(c) and n not in fnd[CODE[c]]})
    res["other_errors"] = sorted({(c, n) for c, n in errs if c not in CODE})
    if not os.environ.get("KEEP"): shutil.rmtree(wd)
    return res


def main():
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    pool = []
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus
        for p in sorted((C / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(p)); lp = C / "L1-latex-log" / "out" / f"{d['paper']}.json"
            if d.get("check_exit") != 0 or not d.get("main") or not lp.exists() or len(d.get("files") or []) != 1 or (d["files"][0].get("imports") or 0): continue
            L = json.load(open(lp)); size = (C / "papers" / d["paper"] / d["main"]).stat().st_size
            if L["pdf"] and not L["latex_errors"] and 8000 <= size <= 45000: pool.append((d["paper"], corpus))
    rnd = random.Random("agent-edits-sample"); rows = rnd.sample(sorted(pool), min(N, len(pool)))
    print(f"pool {len(pool)} papers; sample {len(rows)}; model {MODEL}", flush=True)
    from concurrent.futures import ThreadPoolExecutor
    todo = [row for row in rows if not (OUT / f"{row[0]}.json").exists()]
    with ThreadPoolExecutor(max_workers=int(os.environ.get("WORKERS", "6"))) as ex:
      for row, res in zip(todo, ex.map(process, todo)):
        out = OUT / f"{row[0]}.json"; out.write_text(json.dumps(res, indent=1, default=list))
        intro = sum(len(v) for v in (res.get("introduced") or {}).values()); cau = sum(len(v) for v in (res.get("caught") or {}).values())
        print(row[0], res.get("skipped") or f"{res['request_kind']}: {res['proposals']} proposals, introduced {intro}, caught {cau}, false alarms {len(res['false_alarms'])}, other errors {len(res['other_errors'])}", flush=True)


if __name__ == "__main__":
    main()
