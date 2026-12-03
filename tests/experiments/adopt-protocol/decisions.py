#!/usr/bin/env python3
"""Decisions on dependent proposals, on published papers: does any sequence of decisions leave a rejected document?

Usage: decisions.py <corpus folder> <xtex binary> <output name>

An additional analysis, not registered (written 2026-12-03, after batches six and seven were read). It needs a
build in which `xtex revise` checks the state a decision would leave (pull request #302) and `xtex check
--original` exists (pull request #300); it was run with the build of commit 135b00f.

For each paper the check accepts after `xtex adopt --in-place` whose root holds a heading and an annotated
reference in a line without mathematics: two proposals that depend on each other are written into the root, each
with its record in the sidecar.
  c1   a new reference to a new name          @add(c1) { (@ref(new__name))}      after an existing reference
  c2   the declaration of that name           @add(c2) {@id(new__name)}          after a heading
With both pending the check accepts the document (the name is declared once and used). Four sequences of decisions
are then tried, each from a fresh copy:
  accept c1, accept c2      both written; the result is accepted
  accept c2, reject c1      both written; the result is accepted (a declaration nothing refers to)
  reject c2                 must be refused: c1 would be left referring to a name nothing declares
  accept c1, reject c2      the second must be refused, for the same reason
Checked per sequence: every decision that is written leaves a document the check accepts; every decision that is
refused exits non-zero and leaves the source and the sidecar byte for byte as they were; and the two that must be
refused are. The original view (`xtex check --original`) of the pending document must be accepted too, since it is
the paper as converted.

Writes <corpus>/E6-decisions/<output name>/<paper>.json and prints one line per paper.
"""
import json, multiprocessing, os, random, re, shutil, subprocess, sys
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); XTEX = str(Path(sys.argv[2]).resolve()); NAME = sys.argv[3]
OUT = CORPUS / "E6-decisions" / NAME; WORK = CORPUS / "E6-decisions" / f"work-{NAME}"
RX_REF = re.compile(r"@ref\(([^()\s,]+)\)")
RX_HEAD = re.compile(r"\\(?:section|subsection|subsubsection)\*?(?:\[[^\]]*\])?\{[^{}\n]*\}(?:@id\([^()\s]+\))?")
RX_MATH = re.compile(r"\$|\\\[|\\\(|\\begin\{(?:equation|align|gather|multline|eqnarray|math|displaymath|flalign)")
RECORD = '\n[[revision]]\nid = "{id}"\nkind = "add"\nauthor = "agent:proposer"\nat = "2026-12-03T12:00:00Z"\nmessage = "{msg}"\n'
SEQUENCES = {"accept c1, accept c2": [("--accept", "c1", "written"), ("--accept", "c2", "written")],
             "accept c2, reject c1": [("--accept", "c2", "written"), ("--reject", "c1", "written")],
             "reject c2": [("--reject", "c2", "refused")],
             "accept c1, reject c2": [("--accept", "c1", "written"), ("--reject", "c2", "refused")]}


def run(args, cwd):
    return subprocess.run([XTEX] + args, cwd=cwd, capture_output=True, text=True, timeout=120)


def accepted(cwd, root, *flags):
    return run(["check", "--json", *flags, root], cwd).returncode == 0


def process(row):
    pid, main = row["paper"], row["main"]; wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(CORPUS / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name[:-4] + ".xtex"
    run(["adopt", "--in-place", "--json", Path(main).name], root_dir)
    res = dict(paper=pid, main=main, sequences={})
    rp = root_dir / root; side = root_dir / (root[:-5] + ".xtexrev")
    if not rp.exists() or not accepted(root_dir, root): res["skipped"] = "the check refuses the adopted root"; shutil.rmtree(wd); return res
    text = rp.read_bytes().decode("latin-1"); rnd = random.Random(f"decisions:{pid}")
    line = lambda pos: text[text.rfind("\n", 0, pos) + 1: text.find("\n", pos) if text.find("\n", pos) >= 0 else len(text)]
    live = lambda m: not RX_MATH.search(line(m.start())) and not re.search(r"(?<!\\)%", text[text.rfind("\n", 0, m.start()) + 1:m.start()])   # not in mathematics, not in a comment
    refs = [m for m in RX_REF.finditer(text) if live(m)]; heads = [m for m in RX_HEAD.finditer(text) if live(m)]
    if not refs or not heads: res["skipped"] = "no place for the two proposals"; shutil.rmtree(wd); return res
    r = rnd.choice(refs).end(); h = rnd.choice(heads).end(); name = "new__name"
    parts = sorted([(r, "@add(c1) { (@ref(" + name + "))}"), (h, "@add(c2) {@id(" + name + ")}")])
    pending = text[:parts[0][0]] + parts[0][1] + text[parts[0][0]:parts[1][0]] + parts[1][1] + text[parts[1][0]:]
    sidecar = f'version = 1\ndocument = "{root}"\n' + RECORD.format(id="c1", msg="a reference to the new name") + RECORD.format(id="c2", msg="its declaration")
    def reset():
        rp.write_bytes(pending.encode("latin-1")); side.write_text(sidecar)
    reset(); res["pending_accepted"] = accepted(root_dir, root); res["original_view_accepted"] = accepted(root_dir, root, "--original")
    if not res["pending_accepted"]: res["skipped"] = "the pending document is not accepted"; shutil.rmtree(wd); return res
    for label, steps in SEQUENCES.items():
        reset(); ok = True; trace = []
        for flag, cid, expect in steps:
            before = (rp.read_bytes(), side.read_bytes()); p = run(["revise", root, flag, cid], root_dir)
            unchanged = (rp.read_bytes(), side.read_bytes()) == before
            got = "refused" if (p.returncode != 0 and unchanged) else "written" if (p.returncode == 0 and not unchanged) else "other"
            good_state = accepted(root_dir, root)
            trace.append(dict(decision=f"{flag[2:]} {cid}", expected=expect, got=got, accepted_after=good_state))
            ok = ok and got == expect and good_state
        res["sequences"][label] = dict(holds=ok, trace=trace)
    shutil.rmtree(wd)
    return res


def main():
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    rows = [json.load(open(p)) for p in sorted((CORPUS / "A1-adopt" / "out").glob("*.json"))]
    rows = [r for r in rows if r.get("check_exit") == 0 and r.get("main")][:int(os.environ.get("LIMIT", "100000"))]
    with multiprocessing.Pool(8) as pool:
        for res in pool.imap_unordered(process, rows):
            json.dump(res, open(OUT / f"{res['paper']}.json", "w"), indent=1)
            bad = [k for k, v in res["sequences"].items() if not v["holds"]]
            print(res["paper"], res.get("skipped") or ("all hold" if not bad else "FAIL " + "; ".join(bad)), flush=True)
    if WORK.exists(): shutil.rmtree(WORK)


if __name__ == "__main__":
    main()
