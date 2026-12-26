# ui70-options: before and after

Each pair is `<name>-<size>-before.png` and `-after.png` at 1400x900, 1280x720 and 390x844. `report.md` is the measure of all 170 flows (base `49a2c15ef` against `7d853d0cb`); `report-again.md` repeats ten of them against `05f0bb5e7`, with the flows that could not finish in the first run.

- `kicker-short`: Burst Lightning with two Mountains. Before: the target is asked and the kicker never named. After: "Without kicker" can be pressed, "With kicker {4}{R}" stands greyed with "Needs {3} more".
- `way-short`: Cyclonic Rift with two Islands. Before: the overload is never named. After: it stands greyed beside "Cast for {1}{U}" with "Needs {5} more".
- `cycling-only`: Airship Crash with two Forests. Before: the press on the card starts to cycle it. After: the card's menu shows the cycling, and the cast greyed with what it lacks.
- `cast-creature`: Grizzly Bears with two Forests. Before: the payment is laid out and Confirm pays it. After: the press on the card casts it (the bot across the table passes at once, so the bear is already in play).
