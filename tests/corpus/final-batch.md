# The final batch: how its week is drawn

Between issues #213 and #250 I changed the compiler in response to three batches of two hundred arXiv
papers: the set it had been developed on since September, and then two batches it had never read. Each
batch showed false refusals, each was fixed, and the next batch was new.
A count taken on those three batches is a count on papers the compiler was fitted to, so it is not the
one I report. The one I report comes from a fourth batch, read once by a compiler that no longer changes.

This file fixes, before that batch exists, the two things I could otherwise choose to my advantage.

## The compiler

Commit `428f48268e539d48c2950bbf38dc7193fb110d85`, main after pull request #252. Nothing merged after it
enters the reported figures. What the batch shows wrong in the compiler is reported as found, and fixed
afterwards.

**Amended before the pulse existed.** After this file was merged, a comparison with `latexmk -Werror`
showed that the checker judges no citation in a bundle that ships its `.bbl` without the `.bib`
(issue #255). I fix that before the batch, so the commit above is replaced: the compiler of the final
batch is main as it stands when the pull request that closes issue #255 is merged, and its hash is
written here before any paper of the batch is downloaded. The week is decided as stated below, by the
same pulse. No paper of the batch exists on my disk when this amendment is merged.

**The compiler of the final batch** is commit `e1a71cfdc9a5643c6acb2d70832ca03bbb9ff996`, main after pull request #257, which
closes issue #255. It was merged at 2026-12-02T16:16:29Z. No paper of the batch had been downloaded.
The amendment to the registration that records it has SHA-256
`0f8164f350803effeea9c131e8a4598ae5ee66aaa9d8e119a649e46402ab9d2d`.

## The week

The harvester asks arXiv for the records dated in one week of each of eleven years between 2014 and
2026, in six fields (four weeks for the three smallest fields). The date is the one arXiv's record
carries, which a later revision of a paper moves. The earlier batches used the weeks starting 03-04,
06-15, 09-10 and 11-05.

The candidates are the 52 weeks that start on 1 January plus a multiple of seven days, minus every week
whose start lies within 28 days of a week already used. 28 days is the harvester's widest window, so
no window of the final batch overlaps one already read. That leaves 22:

```
01-01 01-08 01-15 01-22 01-29 04-02 04-09 04-16 04-23 04-30 05-07
05-14 07-16 07-23 07-30 08-06 08-13 10-08 12-03 12-10 12-17 12-24
```

The week is decided by the pulse of the [NIST Randomness Beacon](https://beacon.nist.gov/home) whose
timestamp is **2026-12-02T16:10:00Z**. That pulse does not exist when this file is merged. The
candidates are ordered by the SHA-256 of `<outputValue>:<MM-DD>`, smallest first. The first is the week
of the batch. The next ones are used, in that order, only if the weeks before them do not yield two
hundred papers. A paper any earlier batch accepted or refused is refused.

## The draw

The pulse of 2026-12-02T16:10:00.000Z has index 2046536 and this output value:

```
B685ACCB6C6BA636F2D867105FA77717C6DDB34F9F771BB228C149986D0D08F1752946C9260A2CB699458335AE058DE76BADAEF8194E948795B647251514F5CE
```

The script below orders the candidates as follows. The week of the batch is 12-24.

```
12-24 04-30 07-23 04-02 08-06 01-22 08-13 07-30 07-16 04-16 05-14
12-10 10-08 05-07 01-15 04-23 12-03 01-29 01-01 12-17 01-08 04-09
```

## The result

The frozen compiler read the batch once on 2026-12-02. Two readers, working apart, labelled each of
the 149 distinct errors it raised and agreed on 148.

| | |
|---|---|
| Files renamed and not annotated: no diagnostic, emitted byte for byte | 850 of 850 |
| Error records after the mechanical annotation | 208, in 33 of 200 papers |
| A defect of the published paper | 49 records in 17 papers |
| An annotation the conversion wrote where none is read | 96 records in 14 papers |
| A fault of the harness | 1 record |
| A false positive of the compiler | 62 records in 2 papers |

I had predicted between 0 and 4 false positives, and that did not hold. The 62 have two causes, one
per paper. In arXiv 2412.18030 a URL holds `%20`; the scanner read the `%` as a comment and stopped,
and the 45 bibliography entries after it were reported missing, 49 times (#261). arXiv 2305.00349
takes nine labels from its web appendix with the `xr` package, which the check did not read (#262).

The same two readers also labelled 15 errors of the earlier batches that no reader had seen, because
they arise after the conversion's last turn. Three of them are false, in two papers: a `\label`
inside the argument of a macro the paper defines to discard it (#263). I had counted the earlier
batches as clean under the frozen compiler; they were not.

## A confirmation batch

The final batch is the result, and it stays as it is. The three causes are fixed in commit
`b9f1d75063e91f9d4666b1ba589d3bc343691387`, on the branch that closes #261, #262 and #263. One more batch of two hundred papers, from
the next week of the draw above, 04-30 (then 07-23, 04-02 and so on if it is short), is read once by
that commit and reported beside the final batch, whatever it shows. No batch follows it.

Its registration is fixed before any of its papers is downloaded; its SHA-256 is
`705894a094aeca70c852749969134d95e0261f9b50efa4dc7b899ede592a6340`. This section is pushed before the
download starts.

### Its result

The batch was read once on 2026-12-02, from the week 04-30. Two readers labelled each of the 92
distinct errors and agreed on all of them.

| | |
|---|---|
| Files renamed and not annotated: no diagnostic, emitted byte for byte | 619 of 619 |
| Error records after the mechanical annotation | 146, in 38 of 200 papers |
| A defect of the published paper | 48 records in 18 papers |
| An annotation the conversion wrote where none is read | 76 records in 15 papers |
| A fault of the harness | 4 records in 1 paper |
| A false positive of the compiler | 18 records in 6 papers |

I had predicted that between 0 and 3 papers would hold a false positive. Six do, each for a construct
none of the 800 earlier papers had: the JMLR class's `\floatconts`, a `label=` option on
`\lstinputlisting`, `legend to name=` of pgfplots, a table set inside a figure by `floatrow`, an
`algorithm2e` inside a figure, and a citation in an environment that `\excludeversion` switches off.

## Two batches after a change of rules

I wrote above that no batch would follow the confirmation batch. I withdraw that sentence, and this is
why. Three never-read batches in a row showed new causes of false refusals after I had fixed the causes
of the batch before. Fixing six more would have been the same move a fourth time. I changed three rules
of the check (#265, #267, #268; `docs/decisions/0022`) and I now annotate a paper with the compiler's own
`xtex adopt`, with no script of mine in between. A check with different rules has no measurement on
papers it was not written against, and the batches above cannot give it one.

So two more batches of two hundred papers are read, once each, by commit
`f34d31db1c4af94b0c380aafd4c1aea7f9f02622`, main after pull request #272. They come from the same draw:
the sixth batch takes the week 07-23 and the ones after it if it is short, and the seventh starts at the
week after the last one the sixth opened. Nothing changes in the compiler between the two.

Each paper is converted with `xtex adopt --in-place` and checked once. The two readers label every
error, and every advisory that names an identifier or a key, without being told which is which: an
error on a correct document is a false refusal, and a defect among the advisories is one the build was
not stopped for. Both are reported, per batch and together.

On the 1,000 papers of the five earlier batches this commit raises 137 distinct errors; the readers of
those batches had called 136 of them defects and had not seen the other one. That figure is on papers
the rules were written after, and it is not the one I report.

The final batch and the confirmation batch stay as registered and are reported as they are.

The registration of the two batches is fixed before any of their papers is downloaded; its SHA-256 is
`62e2d3efc5c7a0a614d9760d509f4cbc7a1ccbaf212d1ae4402fd56f25e65748`. This section is pushed before the
download starts.

## The registration

What is run, with which files, what is reported and what I predict are written in a file kept with the
experiment, fixed before the draw. Its SHA-256 is
`7c32ccd9a65ab85bd6155f096440270fa441e1b1c2693f2f92054b196d3dee7b`. The file is published with the results.

## Corrections

2026-12-02, issue #259. This file first said that the compiler had never read any of the three batches.
The first is the set it was developed on. It also said the harvester takes papers "submitted in one week
of each year"; the harvester reads the date of arXiv's record, in eleven of those years. The rule, the
candidates, the commit and the draw are as they were.

## The script

```python
#!/usr/bin/env python3
"""The lottery of the final batch: which week of the year the papers come from.

Usage: draw.py <pulse time, UTC, e.g. 2026-12-02T17:00:00Z>

The candidates are the 52 weeks that start on 1 January plus a multiple of seven days (of a year that
is not a leap year), written MM-DD, minus every week whose start lies within 28 days of a week an
improvement round used (03-04, 06-15, 09-10, 11-05): 28 days is the harvester's widest window, so no
window of the final batch overlaps a window already read.

The randomness is the outputValue of the NIST Randomness Beacon pulse (version 2.0) whose timeStamp is
the time given. The candidates are ordered by SHA-256("<outputValue>:<MM-DD>"), smallest first. The
first is the week of the final batch; the next ones are used, in that order, only if the weeks before
them do not yield two hundred papers. Anyone can run this file again and get the same order.
"""
import datetime, hashlib, json, sys, urllib.request

USED = ["03-04", "06-15", "09-10", "11-05"]


def day(mmdd):
    return datetime.date(2023, int(mmdd[:2]), int(mmdd[3:])).timetuple().tm_yday


def candidates():
    weeks = [(datetime.date(2023, 1, 1) + datetime.timedelta(days=7 * k)).strftime("%m-%d") for k in range(52)]
    return [w for w in weeks if all(abs(day(w) - day(u)) >= 28 for u in USED)]


def pulse(when):
    ms = int(datetime.datetime.strptime(when, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc).timestamp() * 1000)
    request = urllib.request.Request(f"https://beacon.nist.gov/beacon/2.0/pulse/time/{ms}", headers={"User-Agent": "research-client"})
    p = json.load(urllib.request.urlopen(request, timeout=30))["pulse"]
    if p["timeStamp"][:19] + "Z" != when:
        raise SystemExit(f"the beacon answered with the pulse of {p['timeStamp']}, not {when}")
    return p


if __name__ == "__main__":
    p = pulse(sys.argv[1])
    order = sorted(candidates(), key=lambda w: hashlib.sha256(f"{p['outputValue']}:{w}".encode()).hexdigest())
    print("pulse", p["timeStamp"], "index", p["pulseIndex"])
    print("outputValue", p["outputValue"])
    print("candidates", len(order))
    print("order", " ".join(order))
```
