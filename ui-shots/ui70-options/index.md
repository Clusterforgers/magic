# ui70-options: before and after

Each pair is `<name>-<size>-before.png` and `-after.png` at 1400x900, 1280x720 and 390x844. `report.md` is the measure of all 170 flows (base `49a2c15ef` against `7d853d0cb`); `report-again.md` repeats ten of them against `05f0bb5e7`, with the flows that could not finish in the first run.

- `kicker-short`: Burst Lightning with two Mountains. Before: the target is asked and the kicker never named. After: "Without kicker" can be pressed, "With kicker {4}{R}" stands greyed with "Needs {3} more".
- `way-short`: Cyclonic Rift with two Islands. Before: the overload is never named. After: it stands greyed beside "Cast for {1}{U}" with "Needs {5} more".
- `cycling-only`: Airship Crash with two Forests. Before: the press on the card starts to cycle it. After: the card's menu shows the cycling, and the cast greyed with what it lacks.
- `cast-creature`: Grizzly Bears with two Forests. Before: the payment is laid out and Confirm pays it. After: the press on the card casts it (the bot across the table passes at once, so the bear is already in play).

## Questions of an announcement

| Question | Before | Now |
|---|---|---|
| Ways to cast (overload, evoke, a cost instead of the mana cost, face down) | those out of reach left out, one left not asked | all shown, those out of reach greyed with the reason |
| Flash for {2} | took the place of the plain cast | plain cast greyed, flash named |
| Extra costs (kicker, buyback, entwine, offspring, gift, bargain, casualty, multikicker) | only those that can be paid | all shown, the rest greyed |
| Splice | only what can be spliced | the rest greyed |
| Sides of a split, adventure, omen or modal two-faced card | only those that can be cast | the rest greyed; the land side is offered |
| Choice of costs of an ability, ways to turn face up | only those that can be paid | the rest greyed |
| Abilities of a permanent, a hand card with a cast and cycling | the one that is left done at once | the menu opens, the rest greyed |
| Modes | right already | unchanged |

Not looked at: assist, sticker kicker, kinds of counters as a cost.

## Presses at 1400x900 (before, now)

| Play | Presses | Expert time |
|---|---|---|
| Plain creature with the lands for it | 2, 1 | 4687 ms, 2228 ms |
| Kicker that cannot be paid | 3, 3 | 6828 ms, 6514 ms |
| Overload that cannot be paid | 3, 3 | |
| Card that can only be cycled | 2, 2 | 4687 ms, 4400 ms |

The two that cannot be paid keep their presses: one answers the new question, one less confirms the payment.

## Readers

Eight fresh readers, 24 readings of six pictures: all named what can be pressed, what cannot, why, and what it would take.
