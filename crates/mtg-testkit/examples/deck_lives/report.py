"""Reads what `deck_lives` wrote: how each precon fares, and what of its first turns goes with winning.

python3 report.py <out.jsonl>... prints a line per precon, the five that win least beside the five that win most, and how
much of the spread between the decks each measure goes with.
"""

import json
import math
import sys
from collections import defaultdict

ROUNDS = range(1, 13)


def mean(values):
    values = [value for value in values if value is not None]
    return sum(values) / len(values) if values else float("nan")


def correlation(xs, ys):
    mx, my = mean(xs), mean(ys)
    over = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    under = math.sqrt(sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys))
    return over / under if under else 0.0


def at(row, turn, key):
    """What the seat had at the end of its turn `turn`; what it had last when it was dead by then."""
    rows = row["rows"]
    return rows[min(turn, len(rows)) - 1][key] if rows else None


def through(row, turn, key):
    return sum(one[key] for one in row["rows"][:turn]) if len(row["rows"]) >= turn else None


def measures(row):
    kept = row["hands"][-1]
    guard = row["guarded"]
    dead = row["lost"] is not None
    last = row["last"] or {}
    held = (last.get("hand") or {}).get("values", [])
    table = last.get("table") or {}
    sources = table.get("sources", 0)
    return {
        "new hands": len(row["hands"]) - 1,
        "lands kept": kept["lands"],
        "spells to 2 kept": sum(1 for value in kept["values"] if value <= 2),
        "spells to 3 kept": sum(1 for value in kept["values"] if value <= 3),
        "creatures to 3 kept": sum(1 for value in kept["creatures"] if value <= 3),
        "lands, turn 3": at(row, 3, "lands"),
        "lands, turn 5": at(row, 5, "lands"),
        "lands, turn 8": at(row, 8, "lands"),
        "sources, turn 4": at(row, 4, "sources"),
        "sources, turn 6": at(row, 6, "sources"),
        "mana spent to 4": through(row, 4, "spent"),
        "mana spent to 7": through(row, 7, "spent"),
        "mana spent 8 to 10": (through(row, 10, "spent") - through(row, 7, "spent")) if len(row["rows"]) >= 10 else None,
        "spells to 5": through(row, 5, "spells"),
        "hand, turn 5": at(row, 5, "hand"),
        "first creature, round": guard[0] if guard else None,
        "life lost before it": 40 - guard[1] if guard else None,
        "life, turn 4": at(row, 4, "life"),
        "life, turn 6": at(row, 6, "life"),
        "life, turn 8": at(row, 8, "life"),
        "creatures, turn 4": at(row, 4, "creatures"),
        "creatures, turn 6": at(row, 6, "creatures"),
        "power, turn 6": at(row, 6, "power"),
        "power, turn 8": at(row, 8, "power"),
        "power, turn 10": at(row, 10, "power"),
        "permanents, turn 8": at(row, 8, "permanents"),
        "round of death": math.ceil(row["lost"] / 4) if dead else None,
        "dead by round 8": float(dead and row["lost"] <= 32),
        "cards held dying": len(held) + (last.get("hand") or {}).get("lands", 0) if dead else None,
        "of them too dear": sum(1 for value in held if value > sources) if dead else None,
        "sources dying": sources if dead else None,
    }


def main():
    rows = [json.loads(line) for path in sys.argv[1:] for line in open(path)]
    rows = [row for row in rows if row["over"]]
    decks = defaultdict(list)
    for row in rows:
        row["measures"] = measures(row)
        decks[row["deck"]].append(row)
    share = {deck: mean([float(row["won"]) for row in of]) for deck, of in decks.items()}
    order = sorted(decks, key=share.get)
    print(f"{len(rows) // 4} games, {len(decks)} decks")
    for deck in order:
        of = decks[deck]
        error = 196 * math.sqrt(share[deck] * (1 - share[deck]) / len(of))
        outlived = mean([row["lost"] and row["lost"] / 4 for row in of])
        print(f"{100 * share[deck]:5.1f} ± {error:4.1f}%  {len(of):4} games  dies in round {outlived:4.1f}  {deck}")
    low, high = order[:5], order[-5:]
    names = list(rows[0]["measures"])
    by = {deck: {name: mean([row["measures"][name] for row in of]) for name in names} for deck, of in decks.items()}
    wins = [share[deck] for deck in order]
    print(f"\n{'':26}{'least':>8}{'most':>8}{'all':>8}{'r, decks':>10}{'r, games':>10}")
    for name in names:
        across = correlation([by[deck][name] for deck in order], wins)
        # Within a deck: what goes with its own better games, whatever its strength.
        xs, ys = [], []
        for deck, of in decks.items():
            for row in of:
                value = row["measures"][name]
                if value is not None:
                    xs.append(value - by[deck][name])
                    ys.append(float(row["won"]) - share[deck])
        least, most = (mean([by[deck][name] for deck in some]) for some in (low, high))
        print(f"{name:26}{least:8.2f}{most:8.2f}{mean([by[d][name] for d in order]):8.2f}{across:10.2f}{correlation(xs, ys):10.2f}")
    watched = [deck for deck in order if deck in ("Built From Scratch", "Counter Intelligence")]
    for deck in watched + low + high:
        print(f"\n{deck}: {100 * share[deck]:.0f}%")
        print("  " + ", ".join(f"{name} {by[deck][name]:.1f}" for name in names))


main()
