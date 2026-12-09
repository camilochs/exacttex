# External verification

What the compiler can and cannot know about the world outside the document, and how the two are kept
apart.

A document makes claims the compiler cannot decide by reading the document: that a bibliography entry
names a real publication with those authors and that year, that a URL answers, that a DOI resolves, that
a repository exists. Deciding them takes the network, and the network breaks the two promises the rest of
this compiler is built on — determinism (the same input giving the same answer) and speed (a check that
never waits on anything). So verification lives **behind its own door**: a separate step, a separate
binary, and a dated record as the only thing that crosses back.

The design in one line: **the compiler lists the claims and replays the verdicts; only `xtex-verify`
touches the network, and never during a compile.**

---

## 1 · The claims inventory

```sh
xtex claims paper.xtex
```

Deterministic and offline. The compiler walks the project and lists every external claim with the exact
span it was written at:

| Kind | What counts |
|---|---|
| `bib-entry` | every declared bibliography entry, with its fields (title, author, year, doi…) |
| `url` | every readable `url`/`href` value in typed blocks |
| `doi` | a `doi.org` address, classified by what it claims rather than where it appears |
| `repository` | an address on a software forge (GitHub, GitLab, …) |

The output is JSON: `{"claims":[{"kind":…,"target":…,"file":…,"offset":…,"length":…,"fields":{…}}]}`.
This is the whole interface between the compiler and any verifier — the terminal one in this repository,
the browser one in an editor, or one that does not exist yet.

## 2 · The verifier

```sh
xtex-verify paper.xtex [--max-age=30d] [--mailto=you@example.org]
```

`xtex-verify` is a separate crate, deliberately **excluded from the workspace**, so the compiler's
zero-dependency invariant stays byte-true — its lock file never learns that an HTTP client exists. It
asks the open sources about each claim and writes the record beside the root document:

- **Bibliographic entries with a DOI** go to OpenAlex, batched up to fifty DOIs per request.
- **Entries without a DOI** go to Crossref's bibliographic search, matched by normalized title. A title
  match is not a work match: for a book, Crossref may answer with a review of it. A verdict reached this way is the verifier's guess about
  which work the entry means, so the check never turns it into a hard error — only a record reached
  through an identifier the entry declares can stop a build (`docs/checking.md`, `XT1018`).
- **URLs, DOIs and repositories** are probed directly; a redirect is an answer, not an error.
- A **fixed token bucket per host** keeps every request inside the sources' polite-pool limits, and a
  **retry budget** (three attempts per request, globally at most one retry per ten requests) means a dead
  network costs bounded time instead of a storm.
- The run is **incremental**: an entry that is unchanged, answered and inside the freshness window is
  carried over from the previous record with zero network. Edit one entry among two hundred and the next
  run pays one request.
- Every run **measures itself** — requests per source, retries, bytes, fetched / carried over /
  unanswered — because a measurement that cannot say what it did is a measurement nobody can compare.
- The record is **persisted after every claim settles**, so an interrupted run keeps everything it
  obtained and the next run completes the holes.

A timeout is never conflated with nonexistence, and nonexistence is never conflated with a timeout. A
claim the network failed to answer — a timeout, a refusal, a malformed reply — is recorded as unanswered
**with the failure note** and is retried on the next run, always. A registry that answered "nothing
matched", or a server that answered 404, has answered: that negative is recorded with its note and carried
over like any verdict while the entry is unchanged and inside the freshness window, and re-asked only
after it. On the 3,843 entries of 40 bibliographies, the registries leave 28% unsettled. A second run right
after the first made 15 requests where the first made 3,163, since a recorded answer is reused.

Author lists are compared by family name after folding what formatting varies and truth does not: TeX
accent macros and diacritics (`Gr\'{e}goire`, `Grégoire`), `Family, Given` against `Given Family`,
particles (`van de Wetering`), suffixes, hyphens and typographic apostrophes, and a list cut with `and
others` or `et al.`, which must be contained in the other. Initials against full given names never
differ, because given names are not compared. A diff that survives that folding is a diff in a family
name or in the count, and it stays high severity — the fabricated author list behind a valid DOI is the
failure verification exists to catch. On the 40 bibliographies, the verifier recorded 144 author-list
differences, and a rule over the two lists attributes 59 of them to the registry: a list it cut short, a
corporate author it does not keep, a spelling one or two letters apart, a difference of format, the same
names in another order.

## 3 · The record

The verifier's output is `.xtexverified`, a JSON file beside the root document. Every verdict in it
carries three things that make it evidence rather than opinion:

- **A date** (`fetched_at`). "The repository existed" is not a fact; "the repository answered on
  2026-09-01" is. Verdicts expire: past the freshness window (default 30 days) they retire to advisories.
- **A fingerprint of the document's own fields** at the time of the check. Edit the entry and its verdict
  retires automatically — it was evidence about a text that no longer exists.
- **A source and a response fingerprint** — which source answered and a hash of what it said, so a later
  run can ask "did the answer change" without trusting anyone's memory, including its own.

Verdicts come in two vocabularies, never mixed:

| Claim | Verdicts |
|---|---|
| `bib-entry` | `verified` · `partial` (fields differ, title holds) · `mismatch` (title differs) · `unverified` (no source answered) |
| `url` / `doi` / `repository` | `reachable` · `redirected` · `unreachable` |

A `partial` or `mismatch` carries per-field diffs with both sides quoted. **Author diffs are always high
severity**: the classic fabricated reference has a correct title and a working DOI with an invented
author list, and the working DOI masks the error.

Parsing is whole-or-nothing: a record with an unknown verdict, a missing date, or a failure without its
note is refused entirely rather than half-read. A refused record never breaks a build — the check reports
it could not read the record and carries on.

## 4 · Replaying the record

```sh
xtex check --verified paper.xtex          # reads .xtexverified beside the root
xtex check --verified=path/to/record …    # or a named record
```

Offline, deterministic, and exactly as fast as a plain check. The compiler reads the record and restates
its findings as ordinary diagnostics at the claim's own span — a mismatch on the entry's line, a dead URL
on the URL's line, each wording dated. Without `--verified`, the check is byte-for-byte what it always
was.

The replay reads the document, the record and the date, and asks nothing else. The date is the system
clock's day in UTC, or the one `--now=2026-09-01` gives; a `--now` that is no date is refused with exit
status 2. The freshness window is 30 days, or the length `--verify-max-age=90d` gives. With the same
document, record, date and window the diagnostics are the same on any machine, so passing `--now` makes
a replay repeatable on another day.

Severity follows the checking policy of the rest of the language, with the codes named so a reader can find
them: `XT1018` for a verdict about the entry itself, `XT1019` for one about reaching an address, `XT1017`
for a verdict older than the window, `XT1016` for a claim edited since it was verified. Of those only
`XT1018` can reach the exit code, and only when the author opted in twice — the record passed with
`--verified`, and the entry demanded by an explicit `@cite(k)` — and the verdict is `mismatch` or a
`partial` whose difference is high severity, which today means the author list, and the verdict is
inside the freshness window. A verdict older than the window is still reported, as an advisory after the
`XT1017` that gives its age: what a source said then does not stop the check now. Everything else —
reachability, expiry, drift, a medium difference in year or pages, a mismatch on an entry no `@cite`
demands — is advisory, and no advisory changes the exit code. `xtex build` never reads the record:
the failure, when there is one, belongs to `xtex check --verified`. [`checking.md`](checking.md) §3 carries the rows. The WebAssembly surface exposes the same two calls
(`xtex_claims`, `xtex_check_with_record`), so an editor in a browser replays the same record with the
same answers; the parity suite holds it to that.

## 5 · The provider: offering instead of checking

```sh
xtex-verify materialize 10.1000/xyz [--key=name]
```

The constructive half. Instead of checking an entry someone typed, the provider **transcribes** the
entry from the DOI's live record and prints it, dated:

```bibtex
% transcribed from crossref on 2026-09-01 — doi:10.1000/xyz
@article{lovelace2021,
  title = {A Very Exact Result},
  author = {Ada Lovelace and Alan Turing},
  ...
```

An entry nobody typed cannot carry an invented field — the classic fabricated reference is composed
from memory, and this path has no memory to compose from. A DOI the source does not know is a refusal,
never a guess; a record without a title is refused, never completed. Editors expose the same operation
(in Vitela: *Add entry from DOI* in the submission report), and once the entry is in the project the
deterministic check owns it like any other.

## 6 · What this refuses to be

- **Not a compile-time network.** `--verify-external` inside the pipeline was considered and rejected:
  hundreds of citations would make compilation minutes long, and a timeout would turn weather into build
  breakage.
- **Not part of the PDF.** The record is a project sidecar; nothing about verification is written into
  emitted LaTeX.
- **Not a truth oracle.** A verdict is what a named source said on a dated day, fingerprinted. The record
  never claims more, and the expiry makes sure it stops claiming it on time.
