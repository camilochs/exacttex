# The counts

`numbers.py` computes every count the paper prints, from the result files in the folders beside this
one, and writes `numbers.json`: one entry per count, with its value, the text that is printed and the
files it was computed from. It writes the same counts as LaTeX definitions in `numbers.tex`. The
`numbers.json` in this folder is the file the paper was built from.

## Running it

From the root of the repository:

```sh
git fetch origin '+refs/pull/*/head:refs/remotes/pull/*'
python3 tests/experiments/numbers/numbers.py                  # ends with: 3033 keys, 0 pending
git status --short tests/experiments/numbers/numbers.json     # prints nothing: the file is unchanged
```

Python 3.9 or later and no package. It runs no compiler and no LaTeX: it reads what the runs of each
batch wrote, and [`../BATCHES.md`](../BATCHES.md) says which script wrote what.

## What has to be in place first

**The sources of the papers.** The repository does not redistribute them. The `manifest.csv` of each
batch names its papers by arXiv identifier, and the unpacked source of each goes in
`<batch>/papers/<id>/`, as `harvest.py` left it. arXiv serves the latest version of a paper, so a paper
revised after the harvest may not be the one that was read; the manifest gives the size in bytes of
the source that was. Without the sources the script stops and names the folders it misses.

**The heads of the pull requests**, which the first command above fetches. One registration was
committed on a branch that reached `main` squashed, after the download it governs had begun. Its own
commit is the head of its pull request, and the script reads the time from there.

## What is here

| File | What it is |
|---|---|
| `numbers.py`, `numbers_adopt.py` | the script, in two files; the second holds the counts of the adoption protocol |
| `numbers.json` | the counts the paper was built from |
| `evidence/` | three censuses of the reserved sequences in the papers of batches one to three, the script that wrote them, and the log of the erasure probes |

`corpus-200/bin/` holds the five binaries whose hashes the script reads, each built from the commit
its name carries; [`../corpus-200/bin/README.md`](../corpus-200/bin/README.md) says how.

## Checked

On 2026-12-09, in a fresh clone of this repository with the sources of the papers in place, the script
wrote this `numbers.json` byte for byte.
