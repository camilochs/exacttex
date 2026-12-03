"""Partial-erasure probe: erase subsets of the annotations of one document and
ask the compiler whether each result is still accepted.

Usage: partial_erasure.py <xtex binary> <probe dir> <probe file> [--uses-sample N]

The eraser reimplements, for the shapes this probe uses, what the emitter
writes for each construct. Its fidelity is checked first: erasing everything
must give the bytes `xtex build` writes.

For an accepted document it reports, besides acceptance (the conclusion of
the adoption guarantee), two observations of its premises: whether any
advisory names an erased identifier, and whether `xtex inventory` gives a
kept declaration another class. For a rejected document it reports whether
any erasure of declarations raises an error the document did not have.
"""
import itertools
import json
import random
import re
import subprocess
import sys
from pathlib import Path

INLINE = re.compile(r"@(id|ref|cref|Cref|autoref|pageref|cite|citep|citet)\(([^)\n]*)\)")
BLOCK = re.compile(r"\\(figure|table)\(([^)\n]*)\) \{")


def balanced_end(text, open_at):
    depth = 0
    for at in range(open_at, len(text)):
        if text[at] == "{":
            depth += 1
        elif text[at] == "}":
            depth -= 1
            if depth == 0:
                return at
    raise ValueError("unbalanced")


def erase_inline(match):
    word, payload = match.group(1), match.group(2)
    if word == "id":
        return "\\label{" + payload + "}"
    if word in ("cref", "Cref", "cite", "citep", "citet"):
        payload = ",".join(key.strip() for key in payload.split(","))
    return "\\" + word + "{" + payload + "}"


def field(body, name):
    at = re.search(r"\b" + name + r" = ", body)
    if at is None:
        return None
    start = at.end()
    if body[start] == '"':
        return body[start + 1 : body.index('"', start + 1)]
    return body[start + 1 : balanced_end(body, start)]


def erase_block(kind, name, body):
    out = ["\\begin{" + kind + "}\n"]
    src = field(body, "src")
    if kind == "table" or src is not None:
        out.append("  \\centering\n")
    if src is not None:
        out.append("  \\includegraphics{" + src + "}\n")
    caption = field(body, "caption")
    if caption is not None:
        out.append("  \\caption{" + caption + "}\n")
    inner = field(body, "body")
    if inner is not None:
        out.append(inner + "\n")
    out.append("  \\label{" + name + "}\n\\end{" + kind + "}")
    return "".join(out)


def erase(text, inline_chosen, block_chosen):
    """Erase the inline constructs and blocks whose ordinal is chosen."""
    counter = itertools.count()

    def inline(match):
        return erase_inline(match) if next(counter) in inline_chosen else match.group(0)

    text = INLINE.sub(inline, text)
    out, at, ordinal = [], 0, 0
    for match in BLOCK.finditer(text):
        close = balanced_end(text, match.end() - 1)
        out.append(text[at : match.start()])
        if ordinal in block_chosen:
            out.append(erase_block(match.group(1), match.group(2), text[match.end() : close]))
        else:
            out.append(text[match.start() : close + 1])
        at, ordinal = close + 1, ordinal + 1
    out.append(text[at:])
    return "".join(out)


def ask(binary, directory, text):
    """Exit status, every diagnostic as (severity, code, name), and the class
    `xtex inventory` lists for each declared name, for one document."""
    path = directory / "variant.xtex"
    path.write_text(text)
    done = subprocess.run([binary, "check", "--json", "variant.xtex"], cwd=directory, capture_output=True, text=True)
    try:
        found = json.loads(done.stdout)["diagnostics"]
    except (ValueError, KeyError):
        return done.returncode, {("fatal", "-", done.stderr.strip())}, {}
    diagnostics = {(d["severity"], d["code"], d.get("name")) for d in found}
    listed = subprocess.run([binary, "inventory", "--json", "variant.xtex"], cwd=directory, capture_output=True, text=True)
    classes = {entry["name"]: entry["class"] for entry in json.loads(listed.stdout)}
    return done.returncode, diagnostics, classes


def erased_names(inlines, blocks, chosen, chosen_blocks):
    """The identifiers whose declaration the erasure replaced by a label."""
    names = {inlines[i].group(2).strip() for i in chosen if inlines[i].group(1) == "id"}
    return names | {blocks[j].group(2).strip() for j in chosen_blocks}


def main():
    binary, directory, name = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
    text = (directory / name).read_text()
    inlines = list(INLINE.finditer(text))
    blocks = list(BLOCK.finditer(text))
    declarations = [i for i, m in enumerate(inlines) if m.group(1) == "id"]
    uses = [i for i, m in enumerate(inlines) if m.group(1) != "id"]
    print(f"{name}: {len(declarations)} @id, {len(blocks)} blocks, {len(uses)} uses")

    code, diagnostics0, classes0 = ask(binary, directory, text)
    print(f"unerased: exit {code}")
    for severity, kind, what in sorted(diagnostics0, key=str):
        print(f"  {severity}[{kind}] {what}")
    errors0 = {(kind, what) for severity, kind, what in diagnostics0 if severity == "error"}

    def subsets():
        # Every subset of the declarations, with every use kept: a kept use is
        # the only thing a refusal can attach to.
        for mask in range(1 << (len(declarations) + len(blocks))):
            chosen = {declarations[i] for i in range(len(declarations)) if mask >> i & 1}
            chosen_blocks = {j for j in range(len(blocks)) if mask >> (len(declarations) + j) & 1}
            yield chosen, chosen_blocks

    if code != 0:
        # A rejected document: erasing declarations may remove errors, and the
        # question is whether it ever adds one. The build writes nothing for a
        # rejected document, so the eraser's fidelity is checked on the
        # accepted probes, which use the same shapes.
        tried, added = 0, []
        for chosen, chosen_blocks in subsets():
            _, diagnostics, _ = ask(binary, directory, erase(text, chosen, chosen_blocks))
            errors = {(kind, what) for severity, kind, what in diagnostics if severity == "error"}
            tried += 1
            if errors - errors0:
                added.append((sorted(chosen), sorted(chosen_blocks), sorted(errors - errors0)))
        print(f"declaration subsets: {tried} tried, {len(added)} with an error the unerased document lacks")
        for chosen, chosen_blocks, new in added[:6]:
            print("  erased:", [inlines[i].group(0) for i in chosen], "blocks", chosen_blocks, "new:", new)
        return

    # Fidelity of this eraser: everything erased equals what the compiler emits.
    subprocess.run([binary, "build", name], cwd=directory, capture_output=True)
    emitted = (directory / "build" / name.replace(".xtex", ".tex")).read_text()
    everything = erase(text, set(range(len(inlines))), set(range(len(blocks))))
    print("eraser equals the compiler's emission:", everything == emitted)
    if everything != emitted:
        return

    refused, advised, retyped = [], [], []

    def try_one(chosen, chosen_blocks):
        code, diagnostics, classes = ask(binary, directory, erase(text, chosen, chosen_blocks))
        gone = erased_names(inlines, blocks, chosen, chosen_blocks)
        if code != 0:
            refused.append((sorted(chosen), sorted(chosen_blocks), diagnostics))
        # (E1) holds through the label inventory when no advisory names an
        # erased identifier; an advisory would mean it holds through W only.
        if any(severity == "advisory" and what in gone for severity, _, what in diagnostics - diagnostics0):
            advised.append((sorted(chosen), sorted(chosen_blocks)))
        # (E2), declaration clause: each kept declaration keeps its class.
        changed = {
            (kept, before, classes.get(kept))
            for kept, before in classes0.items()
            if kept not in gone and classes.get(kept) != before
        }
        if changed:
            retyped.append(changed)
        return code

    tried = 0
    for chosen, chosen_blocks in subsets():
        try_one(chosen, chosen_blocks)
        tried += 1
    print(f"declaration subsets, all uses kept: {tried} tried, {len(refused)} refused")

    # Random subsets of everything, uses included.
    rng = random.Random(20261202)
    sample = int(sys.argv[sys.argv.index("--uses-sample") + 1]) if "--uses-sample" in sys.argv else 0
    refused_mixed = 0
    for _ in range(sample):
        chosen = {i for i in range(len(inlines)) if rng.random() < 0.5}
        chosen_blocks = {j for j in range(len(blocks)) if rng.random() < 0.5}
        refused_mixed += try_one(chosen, chosen_blocks) != 0
    print(f"random subsets of all annotations: {sample} tried, {refused_mixed} refused")
    print(f"erasures with an advisory on an erased name: {len(advised)}")
    to_unknown = sum(all(after == "unknown-open" for _, _, after in changed) for changed in retyped)
    print(f"erasures in which a kept declaration changed class: {len(retyped)} (all to the unknown type: {to_unknown})")
    for changed in sorted({item for changed in retyped for item in changed}):
        print("  class changed:", changed)

    for chosen, chosen_blocks, diagnostics in refused[:6]:
        print("  erased:", [inlines[i].group(0) for i in chosen], "blocks", chosen_blocks)
        for severity, kind, what in sorted(diagnostics, key=str):
            if severity == "error":
                print(f"     error[{kind}] {what}")


main()
