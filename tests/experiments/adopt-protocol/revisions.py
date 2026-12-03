#!/usr/bin/env python3
"""Proposed changes on published papers: the revision constructs tested outside hand-made examples.

Usage: revisions.py <corpus folder> <xtex binary> <output name>

An additional analysis, not registered (written 2026-12-03, after batches six and seven were read).

For each paper the check accepts after `xtex adopt --in-place` (A1-adopt/out/<paper>.json, check_exit 0): a
fresh copy, `xtex adopt --in-place` again, and, in the root file, one proposed change of each of six kinds,
each in its own trial. They are the edits a program would propose to a document it does not own:

  del     a declaration that is referred to is proposed for deletion      @del(c) {@id(x)}
  rename  that declaration is proposed under another name                 @sub(c) {@id(x) -> @id(x__renamed)}
  ref     a reference to a declared name is proposed                      @add(c) { (@ref(y))}
  dangle  a reference to a name nothing declares is proposed              @add(c) { (@ref(nowhere__planted))}
  dup     a second declaration of a declared name is proposed             @add(c) {@id(x)}
  move    a declaration is proposed for removal at one place and           @del(c1) {@id(x)} ... @add(c2) {@id(x)}
          addition at another

Each proposal is recorded in a sidecar (<root>.xtexrev) with an author, a time and a message, as a program
proposing it would record it. Five properties are checked per trial against the same change applied by
hand to the text (`applied`), never against the compiler's own rewrite:

  P1  the check of the document with the pending proposal reports the errors of `applied`  (code and name)
  P2  `xtex build --original` emits the root file the paper emits without the proposal     (byte for byte)
  P3  `xtex build --final` emits the root file `applied` emits                              (byte for byte)
  P4  `xtex revise --accept-all` leaves the root file equal to `applied` (byte for byte), or refuses with a
      non-zero status and leaves it as it was; P2 and P3 expect no output when the check refuses the final view
  P5  `xtex revise --reject` of each proposal leaves the root file equal to the paper,
      and the sidecar's history holds one rejected entry per proposal, with who and when

Writes <corpus>/E5-revisions/<output name>/<paper>.json and prints one line per paper.
"""
import json, multiprocessing, os, random, re, shutil, subprocess, sys, tomllib
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); XTEX = str(Path(sys.argv[2]).resolve()); NAME = sys.argv[3]
OUT = CORPUS / "E5-revisions" / NAME; WORK = CORPUS / "E5-revisions" / f"work-{NAME}"
RX_ID = re.compile(r"@id\(([^()\s]+)\)"); RX_REF = re.compile(r"@ref\(([^()\s,]+)\)")
RX_HOST = re.compile(r"\\(?:chapter|section|subsection|subsubsection|paragraph|caption)\*?(?:\[[^\]]*\])?\{")
RX_MATH = re.compile(r"\$|\\\[|\\\(|\\begin\{(?:equation|align|gather|multline|eqnarray|math|displaymath|flalign)")
SIDECAR = """version = 1
document = "{doc}"
{records}"""
RECORD = """
[[revision]]
id = "{id}"
kind = "{kind}"
author = "agent:proposer"
at = "2026-12-03T12:00:00Z"
message = "{kind} proposed in trial {trial}"
"""


def run(args, cwd):
    return subprocess.run([XTEX] + args, cwd=cwd, capture_output=True, text=True, timeout=120)


def errors(cwd, root):
    p = run(["check", "--json", root], cwd)
    try: diags = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
    except Exception: diags = []
    return p.returncode, sorted({(d["code"], d.get("name") or "") for d in diags if d.get("severity") == "error"})


def emitted(cwd, root, view):
    for d in (cwd / "build",):
        if d.exists(): shutil.rmtree(d)
    run(["build", root] + ([view] if view else []), cwd)
    f = cwd / "build" / (root[:-5] + ".tex")
    return f.read_bytes() if f.exists() else None


def trials(text, rnd):
    """(kind, proposal text, applied text, [(id, kind)]) for each of the six kinds this root allows."""
    def line(pos): return text[text.rfind("\n", 0, pos) + 1: text.find("\n", pos) if text.find("\n", pos) >= 0 else len(text)]
    # Proposals go where a program editing prose would put them: a declaration after a heading or a caption, a
    # reference in a line with no mathematics. A revision construct is not read inside mathematics.
    ids = [(m.group(1), m.start(), m.end()) for m in RX_ID.finditer(text) if RX_HOST.search(text[text.rfind("\n", 0, m.start()) + 1: m.start()])]
    refs = [(m.group(1), m.start(), m.end()) for m in RX_REF.finditer(text) if not RX_MATH.search(line(m.start()))]
    declared = {m.group(1) for m in RX_ID.finditer(text)}
    referred = [d for d in ids if any(r[0] == d[0] for r in refs)]
    out = []
    if referred:
        x, s, e = rnd.choice(referred)
        out.append(("del", text[:s] + "@del(c1) {" + text[s:e] + "}" + text[e:], text[:s] + text[e:], [("c1", "del")]))
        out.append(("rename", text[:s] + "@sub(c1) {" + text[s:e] + " -> @id(" + x + "__renamed)}" + text[e:],
                    text[:s] + "@id(" + x + "__renamed)" + text[e:], [("c1", "sub")]))
    if refs and declared:
        y = rnd.choice(sorted(declared)); _, _, e = rnd.choice(refs); add = " (@ref(" + y + "))"
        out.append(("ref", text[:e] + "@add(c1) {" + add + "}" + text[e:], text[:e] + add + text[e:], [("c1", "add")]))
        add = " (@ref(nowhere__planted))"
        out.append(("dangle", text[:e] + "@add(c1) {" + add + "}" + text[e:], text[:e] + add + text[e:], [("c1", "add")]))
    if len(ids) >= 2:
        (x, s, e), (w, s2, e2) = rnd.sample(ids, 2)
        if x != w:
            out.append(("dup", text[:e2] + "@add(c1) {@id(" + x + ")}" + text[e2:], text[:e2] + "@id(" + x + ")" + text[e2:], [("c1", "add")]))
            a, b = sorted([(s, e, "del"), (e2, e2, "add")])
            def place(t, wrap):
                pieces, last = [], 0
                for pos, end, kind in (a, b):
                    pieces.append(t[last:pos])
                    if kind == "del": pieces.append(("@del(c1) {" + t[pos:end] + "}") if wrap else ""); last = end
                    else: pieces.append(("@add(c2) {@id(" + x + ")}") if wrap else ("@id(" + x + ")")); last = end
                pieces.append(t[last:]); return "".join(pieces)
            out.append(("move", place(text, True), place(text, False), [("c1", "del"), ("c2", "add")]))
    return out


def process(row):
    pid, main = row["paper"], row["main"]; wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(CORPUS / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name[:-4] + ".xtex"
    run(["adopt", "--in-place", "--json", Path(main).name], root_dir)
    res = dict(paper=pid, main=main, trials=[])
    rp = root_dir / root
    if not rp.exists(): res["skipped"] = "no root after adoption"; shutil.rmtree(wd); return res
    base = rp.read_bytes(); text = base.decode("latin-1")
    base_check = errors(root_dir, root)
    if base_check[0] != 0: res["skipped"] = "the check refuses the adopted root"; shutil.rmtree(wd); return res
    base_emit = emitted(root_dir, root, None)
    rnd = random.Random(f"revisions:{pid}")
    for trial, (kind, proposal, applied, cs) in enumerate(trials(text, rnd)):
        side = root_dir / (root[:-5] + ".xtexrev")
        def put(t, with_sidecar):
            rp.write_bytes(t.encode("latin-1"))
            if with_sidecar: side.write_text(SIDECAR.format(doc=root, records="".join(RECORD.format(id=i, kind=k, trial=trial) for i, k in cs)))
            elif side.exists(): side.unlink()
        r = dict(kind=kind)
        put(applied, False); want = errors(root_dir, root); want_emit = emitted(root_dir, root, None)
        put(proposal, True); got = errors(root_dir, root)
        r["P1"] = got[1] == want[1]; r["errors"] = got[1]; r["errors_applied"] = want[1]
        # P1 can fail: where the proposal changes the verdict, a check that read the original view would disagree
        r["changes_verdict"] = got[1] != base_check[1]
        # A document whose final view the check refuses is built in no view, and its proposals are not accepted:
        # the commands that write run the check first (pull request #248).
        ok = got[0] == 0; r["accepted_by_check"] = ok
        r["P2"] = emitted(root_dir, root, "--original") == (base_emit if ok else None)
        r["P3"] = emitted(root_dir, root, "--final") == (want_emit if ok else None)
        acc = run(["revise", root, "--accept-all"], root_dir)
        # Accepting rewrites the source to the change applied by hand, or refuses and leaves the file as it was;
        # never a third file. (In a trial run, revise refused one proposal placed inside mathematics, which this
        # run no longer makes; on the published papers every accepted proposal was rewritten, a dangling reference
        # included, which the check of the pending proposal had already reported.)
        now = rp.read_bytes(); r["accept"] = "rewritten" if now == applied.encode("latin-1") else "refused" if now == proposal.encode("latin-1") else "other"
        r["P4"] = (r["accept"] == "rewritten" and acc.returncode == 0) or (r["accept"] == "refused" and acc.returncode != 0)
        put(proposal, True)
        for i, _ in cs: run(["revise", root, "--reject", i], root_dir)
        hist = tomllib.loads(side.read_text()).get("history", []) if side.exists() else []
        r["P5"] = rp.read_bytes() == base and sorted(h.get("id") for h in hist if h.get("resolution") == "rejected" and h.get("by") and h.get("at")) == sorted(i for i, _ in cs)
        res["trials"].append(r)
        put(text, False)
    shutil.rmtree(wd)
    return res


def main():
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    rows = [json.load(open(p)) for p in sorted((CORPUS / "A1-adopt" / "out").glob("*.json"))]
    rows = [r for r in rows if r.get("check_exit") == 0 and r.get("main")]
    rows = rows[:int(os.environ.get("LIMIT", len(rows)))]   # LIMIT=n: a smoke run on the first n papers
    with multiprocessing.Pool(8) as pool:
        for res in pool.imap_unordered(process, rows):
            json.dump(res, open(OUT / f"{res['paper']}.json", "w"), indent=1)
            t = res["trials"]; bad = [x["kind"] for x in t if not all(x[p] for p in ("P1", "P2", "P3", "P4", "P5"))]
            print(res["paper"], res.get("skipped", ""), len(t), "trials", "all hold" if not bad else "FAIL " + ",".join(bad), flush=True)
    if WORK.exists(): shutil.rmtree(WORK)


if __name__ == "__main__":
    main()
