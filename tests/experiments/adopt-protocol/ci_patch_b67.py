#!/usr/bin/env python3
"""The realistic alternative for a proposed change: apply it to a copy of the paper and build the copy.

An additional analysis, not registered (2026-12-03). Batches six and seven, the measured build. No paper is
downloaded.

revisions.py proposes changes of six kinds in the root file of every accepted paper, and compares the check of
the pending proposal with the check of the same change applied by hand. What a team without the language would do
is continuous integration on a patch: apply the change to a scratch copy of the LaTeX source, build it with
`latexmk`, and read the exit status (`-Werror`) and the log. This script runs that pipeline on the same proposals.

  prepare   for each trial of revisions.py, regenerated with the same seed and compared with the stored result:
            the change applied by hand, written back as LaTeX (every annotation lowered to the command it stands
            for), in a mirror of the published paper's folder under ci-patch/<corpus>/papers/<paper>__<n>-<kind>;
            and ci-patch/<corpus>/manifest.csv, in the form latex_log.py reads.
  (then)    `python3 latex_log.py ci-patch/<corpus> out` builds each copy exactly as the clean papers were built.
  score     per trial, against the clean build of the same paper (<corpus>/L1-latex-log/out):
              the gate can act      the clean paper builds without error and without a warning `-Werror` fails on;
              the gate signals      it can act, and the patched copy no longer passes;
              the log reports       the patched log holds a warning the clean log lacks, naming the identifier the
                                    check's error names (an undefined reference, or a label defined twice).
            The kinds ref and move propose nothing wrong; del, rename, dangle and dup propose a defect. Where the check
            raises no error on a proposed defect (the name is written elsewhere in the sources, so it draws an
            advisory), a new warning in the patched log is a defect the check lets pass.

Usage: python3 ci_patch_b67.py <xtex binary> prepare        python3 ci_patch_b67.py <xtex binary> score > ci_patch_b67.out
"""
import collections, csv, importlib.util, json, os, random, re, shutil, statistics, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve()); MODE = sys.argv[2]
CI = X / "adopt-protocol" / "ci-patch"
RX_ANN = re.compile(r"@(id|ref|cref|Cref|autoref|pageref|cite|citep|citet|textcite|parencite)\(([^()\n]*)\)")
RX_IMPORT = re.compile(r'@import\("([^"\n]+)\.xtex"\)')


def to_latex(text):
    """Every annotation written back as the LaTeX command it stands for (as the compiler lowers it)."""
    def one(m):
        if m.group(1) == "id": return "\\label{" + m.group(2) + "}"
        return "\\" + m.group(1) + "{" + ",".join(x.strip() for x in m.group(2).split(",")) + "}"
    return RX_IMPORT.sub(lambda m: "\\input{" + m.group(1) + ".tex}", RX_ANN.sub(one, text))


def revisions_module(corpus):
    """revisions.py of this folder, loaded for its trials() with the corpus it reads from its arguments."""
    sys.argv = ["revisions.py", str(X / corpus), XTEX, "ci-patch"]
    spec = importlib.util.spec_from_file_location("revisions", Path(__file__).with_name("revisions.py"))
    mod = importlib.util.module_from_spec(spec); spec.loader.exec_module(mod)
    return mod


def mirror(src, dst, root_rel, root_text):
    """dst holds a link to every file of src, and the root file as real text."""
    for d, _, files in os.walk(src):
        rel = Path(d).relative_to(src); (dst / rel).mkdir(parents=True, exist_ok=True)
        for f in files:
            if (rel / f) == Path(root_rel): continue
            os.symlink(Path(d) / f, dst / rel / f)
    (dst / root_rel).write_bytes(root_text.encode("latin-1"))


def prepare():
    for corpus in ("corpus-6", "corpus-7"):
        rv = revisions_module(corpus); C = X / corpus; out = CI / corpus
        if out.exists(): shutil.rmtree(out)
        (out / "papers").mkdir(parents=True); work = out / "work-prepare"; rows = []; meta = []; mismatch = 0
        for p in sorted((C / "E5-revisions" / "out").glob("*.json")):
            stored = json.load(open(p)); pid, main = stored["paper"], stored["main"]
            if not stored.get("trials"): continue
            wd = work / pid
            if wd.exists(): shutil.rmtree(wd)
            shutil.copytree(C / "papers" / pid, wd); root_dir = (wd / main).parent; root = Path(main).name[:-4] + ".xtex"
            rv.run(["adopt", "--in-place", "--json", Path(main).name], root_dir)
            text = (root_dir / root).read_bytes().decode("latin-1"); shutil.rmtree(wd)
            made = rv.trials(text, random.Random(f"revisions:{pid}"))
            if [k for k, _, _, _ in made] != [t["kind"] for t in stored["trials"]]: mismatch += 1; continue   # not the proposals of the stored run
            for n, ((kind, _, applied, _), t) in enumerate(zip(made, stored["trials"])):
                tid = f"{pid}__{n}-{kind}"; mirror(C / "papers" / pid, out / "papers" / tid, main, to_latex(applied))
                rows.append(dict(id=tid, main_file=main)); meta.append(dict(id=tid, paper=pid, kind=kind, errors=t["errors"], changes_verdict=t["changes_verdict"]))
        shutil.rmtree(work, ignore_errors=True)
        with open(out / "manifest.csv", "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=["id", "main_file"]); w.writeheader(); w.writerows(rows)
        json.dump(meta, open(out / "trials.json", "w"), indent=0)
        print(f"{corpus}: {len(rows)} trials prepared; papers whose regenerated trials differ from the stored run: {mismatch}")


def state(L):
    """What a gate reads of one build: whether it built without error, and the warnings `-Werror` fails on."""
    built = bool(L["pdf"] and not L["latex_errors"] and L.get("exit") != "timeout")
    refs = set(L["undefined_references"]) - set(L["aux_labels"])
    return built, refs, set(L["undefined_citations"]), set(L["labels_defined_twice"])


# The script after the build of aux_script_b67.py, on one name of a patched copy: an entity word of the check's vocabulary
# right before a \ref to the name, against the counter the copy's .aux records for it.
S_WORDS = {"figure": "figure", "figures": "figure", "fig.": "figure", "figs.": "figure", "table": "table", "tables": "table", "tab.": "table",
           "section": "section", "sections": "section", "sec.": "section", "equation": "equation", "equations": "equation", "eq.": "equation",
           "algorithm": "algorithm", "algorithms": "algorithm", "alg.": "algorithm", "appendix": "section", "appendices": "section"}
S_FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
            "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
            "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm"}
S_RX = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w.capitalize()) for w in sorted(S_WORDS, key=len, reverse=True)) + r")(?: ?|~+)\\ref\{([^{}]+)\}")


def script_finds(copy_root, name, L):
    """True, False, or None where the copy does not build without error or the .aux holds no counter of a known class."""
    if not (L["pdf"] and not L["latex_errors"] and L.get("exit") != "timeout"): return None
    anchor = L["aux_labels"].get(name, ""); fam = S_FAMILY.get(anchor.split(".")[0].rstrip("*")) if anchor else None
    if not fam or not copy_root.exists(): return None
    text = re.sub(r"(?<!\\)%.*", "", copy_root.read_text(encoding="latin-1"))
    return any(S_WORDS[m.group(1).lower()] != fam for m in S_RX.finditer(text) if m.group(2) == name)


def score():
    n = collections.Counter(); by = collections.defaultdict(collections.Counter); secs = []; clean_secs = []; missing = 0; words = collections.defaultdict(collections.Counter)
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus; out = CI / corpus
        mains = {r["id"]: r["main_file"] for r in csv.DictReader(open(out / "manifest.csv"))}
        for t in json.load(open(out / "trials.json")):
            lp = out / "L1-latex-log" / "out" / f"{t['id']}.json"; cp = C / "L1-latex-log" / "out" / f"{t['paper']}.json"
            if not lp.exists() or not cp.exists(): missing += 1; continue
            P = json.load(open(lp)); K = json.load(open(cp)); k = by[t["kind"]]
            for code, name in t["errors"]:
                if code == "XT1020":       # a wrong word the proposal makes: what a build of the copy followed by the script would say
                    f = script_finds(out / "papers" / t["id"] / mains[t["id"]], name, P)
                    w = words[t["kind"]]; w["wrong words the check reports"] += 1
                    w["  the script after a build of the copy finds it"] += f is True
                    w["  the script does not find it"] += f is False
                    w["  the copy does not build without error, or its .aux holds no counter for the name"] += f is None
            cb, cr, cc, cd = state(K); pb, pr, pc, pd = state(P)
            can_act = cb and not (cr or cc or cd)                       # the clean paper passes `latexmk -Werror`
            passes = pb and not (pr or pc or pd)
            new = {("XT1003", x) for x in pr - cr} | {("XT1001", x) for x in pd - cd}
            want = {tuple(e) for e in t["errors"]}                      # the errors the check reports on the pending proposal
            for c in (n, k):
                c["trials"] += 1; c["the gate can act"] += can_act
                if want:
                    c["the check reports an error"] += 1; c["  the gate can act"] += can_act
                    c["  the gate signals"] += can_act and not passes
                    c["  the log reports it"] += bool(want & new)
                    c["  the log reports it, where the gate cannot act"] += bool(want & new) and not can_act
                    c["  neither the gate nor the log"] += not (can_act and not passes) and not (want & new)
                    c["  the patched copy does not build without error"] += not pb
                    if not (want & new):   # why the log does not confirm the check's report
                        words_only = {e[0] for e in want} == {"XT1020"}
                        c["  not in the log: a wrong word alone"] += words_only
                        c["  not in the log: the patched copy does not build without error"] += (not words_only) and not pb
                        c["  not in the log: other"] += (not words_only) and pb
                else:
                    # ref and move propose nothing wrong, so a signal there is a false alarm; del, rename, dangle and dup
                    # propose a defect, so a new warning where the check raises no error is a defect the check lets pass
                    fresh = bool((pr - cr) or (pd - cd) or (pc - cc)); harmless = t["kind"] in ("ref", "move")
                    c["the check reports no error"] += 1
                    c["  a harmless proposal"] += harmless
                    c["  a harmless proposal: the gate signals (a false alarm)"] += harmless and can_act and not passes
                    c["  a harmless proposal: the log holds a new warning (a false alarm)"] += harmless and fresh
                    c["  a proposed defect the check lets pass"] += not harmless
                    c["  a proposed defect the check lets pass: the log reports a new warning"] += (not harmless) and fresh
                    c["  a proposed defect the check lets pass: the gate signals"] += (not harmless) and can_act and not passes
            if isinstance(P.get("secs"), (int, float)) and P["pdf"]: secs.append(P["secs"])
            if isinstance(K.get("secs"), (int, float)) and K["pdf"]: clean_secs.append(K["secs"])
    def show(title, c):
        print(f"== {title}")
        for key in ("trials", "the gate can act", "the check reports an error", "  the gate can act", "  the gate signals", "  the log reports it",
                    "  the log reports it, where the gate cannot act", "  neither the gate nor the log", "  the patched copy does not build without error",
                    "  not in the log: a wrong word alone", "  not in the log: the patched copy does not build without error", "  not in the log: other",
                    "the check reports no error", "  a harmless proposal", "  a harmless proposal: the gate signals (a false alarm)",
                    "  a harmless proposal: the log holds a new warning (a false alarm)", "  a proposed defect the check lets pass",
                    "  a proposed defect the check lets pass: the log reports a new warning", "  a proposed defect the check lets pass: the gate signals"):
            print(f"   {key}: {c[key]}")
    show("all kinds", n)
    for kind in ("del", "rename", "dangle", "dup", "ref", "move"): show(kind, by[kind])
    # A wrong word comes with a proposal that moves a declaration into another kind of object (the word is the only defect, and
    # the log of the copy holds no warning for it) or with one that declares a name twice (the log reports the duplicate).
    for kind in ("move", "dup"):
        print(f"== wrong words, {kind}")
        for key in ("wrong words the check reports", "  the script after a build of the copy finds it", "  the script does not find it",
                    "  the copy does not build without error, or its .aux holds no counter for the name"): print(f"   {key}: {words[kind][key]}")
    print(f"trials with no build result: {missing}")
    print(f"seconds of one patched build (latexmk, copies with a PDF): median {statistics.median(secs):.1f}, mean {statistics.mean(secs):.1f}, n {len(secs)}")


if __name__ == "__main__":
    prepare() if MODE == "prepare" else score()
