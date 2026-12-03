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
