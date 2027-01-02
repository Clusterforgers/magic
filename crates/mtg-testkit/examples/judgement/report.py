"""Reads what `judgement` wrote: how well the evaluation told who would win and who would fall, and what it missed.

python3 report.py [--feared] <out.jsonl>... prints, over all files together, how often the winner stood best by round, how many seats
called in danger and called safe fell before their next turn, and the causes of the falls nobody saw coming. `--feared` takes what rule 158 (`Breach`) calls deadly instead.
"""

import json
import sys
from collections import Counter, defaultdict

# The chance that a rival's combo is done next turn from which it counts as a deadly turn.
NEAR = 0.25


def games(paths):
    """Every game as its head and its notes."""
    for path in paths:
        with open(path, encoding="utf-8") as lines:
            notes = []
            head = None
            for line in lines:
                note = json.loads(line)
                if note["note"] == "g":
                    if head:
                        yield head, notes
                    head, notes = note, []
                else:
                    notes.append(note)
            if head:
                yield head, notes


def share(part, whole):
    return f"{part}/{whole} ({100 * part / whole:.0f}%)" if whole else "0/0"


def cause(fall, last):
    """Why a seat called safe fell: the first that holds."""
    if fall["reason"] not in ("ZeroLife",):
        return fall["reason"]
    near = {foe[0]: foe[7] for foe in last["foes"]}
    if near.get(fall["by"], 0) >= NEAR:
        return "a combo that was near"
    there, grown, other, new = (sum(blow[at] for blow in fall["dealt"]) for at in (2, 3, 4, 5))
    lost = sum(n for _, n in fall["lost"])
    strikers = {blow[1] for blow in fall["dealt"] if blow[2] + blow[3] + blow[5]}
    fight = there + grown + new
    if other + lost > fight:
        return "damage and loss outside combat"
    if fall["combats"] > 1:
        return "more than one combat"
    if there >= last["life"]:
        return "creatures there, several rivals" if len(strikers) > 1 else "creatures there, one rival"
    if grown >= new and grown >= other + lost:
        return "creatures that grew, several rivals" if len(strikers) > 1 else "creatures that grew, one rival"
    if new >= other + lost:
        return "creatures that came since, several rivals" if len(strikers) > 1 else "creatures that came since, one rival"
    return "a bit of everything"


def main():
    # Where a note says of each opponent whether its next attack is called deadly.
    feared = "--feared" in sys.argv
    flag = 11 if feared else 3
    paths = [path for path in sys.argv[1:] if path != "--feared"]
    best = defaultdict(lambda: [0, 0])
    flagged, safe = [0, 0], [0, 0]
    bands = defaultdict(lambda: [0, 0])
    causes, kinds = Counter(), defaultdict(Counter)
    summed = [0, 0]
    combo = Counter()
    count = falls_seen = falls_all = 0
    for head, notes in games(paths):
        count += 1
        mains = defaultdict(list)
        ends = {}
        fell = {note["seat"]: note["turn"] for note in notes if note["note"] == "f"}
        ended = defaultdict(list)
        for note in notes:
            if note["note"] == "m":
                mains[note["turn"]].append(note)
            elif note["note"] == "e":
                ends[note["seat"]] = note
                ended[note["seat"]].append(note)
            elif note["note"] == "f" and note["seat"] in ends:
                last = ends[note["seat"]]
                if last["turn"] == note["turn"] or last["turn"] != note["since"]:
                    continue
                falls_all += 1
                if any(foe[flag] for foe in last["foes"]):
                    falls_seen += 1
                else:
                    why = cause(note, last)
                    causes[why] += 1
                    kinds[head["kind"]][why] += 1
        for turn, seats in mains.items():
            if len(seats) < 2:
                continue
            at = best[(len(seats), min((turn - 1) // 4 + 1, 12))]
            at[1] += 1
            at[0] += max(seats, key=lambda note: note["eval"])["seat"] == head["winner"]
        for seat, own in ended.items():
            turns = [note["turn"] for note in own]
            for at, note in enumerate(own):
                # The turn before which the seat's next one comes.
                until = turns[at + 1] if at + 1 < len(own) else head["turns"] + 1
                gone = seat in fell and note["turn"] < fell[seat] < until
                lethal = any(foe[flag] for foe in note["foes"])
                tally = flagged if lethal else safe
                tally[1] += 1
                tally[0] += gone
                ratio = max((foe[2] for foe in note["foes"]), default=0) / max(note["life"], 1)
                band = bands[min(int(ratio * 4), 8)]
                band[1] += 1
                band[0] += gone
                if not lethal and sum(foe[2] for foe in note["foes"]) >= note["life"]:
                    summed[1] += 1
                    summed[0] += gone
                near = max((foe[7] for foe in note["foes"]), default=0)
                if near >= NEAR:
                    combo["near"] += 1
                    combo["near, fell"] += gone
    print(f"{count} games")
    print("the winner stood best at a first main phase, by seats alive and round:")
    for seats in (4, 3, 2):
        row = [f"{r}:{100 * a / b:.0f}%/{b}" for (s, r), (a, b) in sorted(best.items()) if s == seats]
        print(f"  {seats}: " + " ".join(row))
        whole = [sum(x) for x in zip(*(v for (s, _), v in best.items() if s == seats))]
        print(f"     all rounds {share(*whole)}")
    print(f"falls after an own turn: {falls_all}, called deadly before {share(falls_seen, falls_all)}")
    print(f"called deadly, fell before the next turn: {share(*flagged)}")
    print(f"called safe, fell before the next turn: {share(*safe)}")
    print(f"safe from each rival but not from all together, fell: {share(*summed)}")
    print("the heaviest attack as a share of life, and how many fell:")
    for band, tally in sorted(bands.items()):
        print(f"  {band / 4:.2f}+: {share(*tally)}")
    print(f"a rival's combo at {NEAR}+ at the end of a turn: {combo['near']}, fell {combo['near, fell']}")
    print("falls of seats called safe, by cause:")
    for why, n in causes.most_common():
        by = ", ".join(f"{kind} {kinds[kind][why]}" for kind in sorted(kinds))
        print(f"  {n:4} {why} ({by})")


if __name__ == "__main__":
    main()
