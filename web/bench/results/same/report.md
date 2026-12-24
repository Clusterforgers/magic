# origin/main against origin/main

- A: `origin/main` (e595a150, 2026-12-23)
- B: `origin/main` (e595a150, 2026-12-23)
- 60 flows at 1400x900, 1280x720, 390x844, 1 plays each

**B is no difference.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict       |
| --------------------------------- | ------------------------ | ------------- |
| Clicks *                          | 0 (0 to 0)               | no difference |
| Questions one after another *     | 0 (0 to 0)               | no difference |
| Windows opened *                  | 0 (0 to 0)               | no difference |
| Expert time *                     | -0.71 (-2.25 to +0.02)   | no difference |
| New words to read                 | -0.91 (-3.12 to +0.32)   | unclear       |
| Boxes that moved                  | -0.27 (-0.8 to +0.02)    | no difference |
| Boxes moving by themselves        | 0 (0 to 0)               | no difference |
| Layout shift                      | +0 (-0.01 to +0.01)      | no difference |
| Click to first change             | +0.15 (-3.67 to +4.04)   | no difference |
| Accessibility faults (axe)        | 0 (0 to 0)               | no difference |
| Contrast faults (axe)             | 0 (0 to 0)               | no difference |
| Smallest side pressed             | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch)      | 0 (0 to 0)               | no difference |

\* main measure

## Flows that got worse (0)

None.

## Worst flows of A

Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.

| Flow              | Weight | Presses too many | Questions too many | Windows | Expert time | First click right | Understood | Score |
| ----------------- | ------ | ---------------- | ------------------ | ------- | ----------- | ----------------- | ---------- | ----- |
| cast-keep-island  | 3      | 3                | 2                  | 0.33    | 7.28 s      | –                 | –          | 15.3  |
| two-colors        | 3      | 3                | 2                  | 0.33    | 7.29 s      | –                 | –          | 15.3  |
| may-trigger       | 2      | 3                | 2                  | 0.67    | 9.4 s       | –                 | –          | 10.2  |
| counter-spell     | 2      | 3                | 2                  | 0.67    | 7.13 s      | –                 | –          | 10.2  |
| cast-creature     | 3      | 2                | 1                  | 0.33    | 5.11 s      | –                 | –          | 8.85  |
| removal           | 3      | 2                | 1                  | 0.33    | 7.23 s      | –                 | –          | 8.85  |
| attack-all        | 3      | 2                | 1                  | 0       | 4.98 s      | –                 | –          | 8.85  |
| scry-bottom       | 2      | 3                | 1                  | 0.67    | 8.01 s      | –                 | –          | 7.5   |
| search-land       | 2      | 3                | 1                  | 1.33    | 8.21 s      | –                 | –          | 7.5   |
| attack-one        | 3      | 1                | 1                  | 0       | 4.88 s      | –                 | –          | 6.45  |
| cast-choose-lands | 2      | 2                | 1                  | 0.33    | 9.34 s      | –                 | –          | 5.9   |
| burn-player       | 2      | 2                | 1                  | 0.33    | 7.33 s      | –                 | –          | 5.9   |
| commander-cast    | 2      | 2                | 1                  | 0.33    | 5.15 s      | –                 | –          | 5.9   |
| modal-spell       | 2      | 2                | 1                  | 0.67    | 9.68 s      | –                 | –          | 5.9   |
| flashback         | 1      | 4                | 2                  | 1.67    | 11.85 s     | –                 | –          | 5.9   |
| equip             | 2      | 2                | 1                  | 0.33    | 6.99 s      | –                 | –          | 5.9   |
| combat-trick      | 2      | 2                | 1                  | 0.33    | 7.06 s      | –                 | –          | 5.9   |
| x-spell           | 1      | 5                | 1                  | 0.33    | 10.64 s     | –                 | –          | 5.35  |
| order-top         | 1      | 4                | 1                  | 0.67    | 9.99 s      | –                 | –          | 4.55  |
| attack-split      | 2      | 1                | 1                  | 0       | 7.33 s      | –                 | –          | 4.3   |
| sacrifice-cost    | 1      | 3.33             | 1                  | 0.67    | 7.85 s      | –                 | –          | 4.02  |
| divide-damage     | 1      | 3                | 1                  | 0.67    | 10.02 s     | –                 | –          | 3.75  |
| kicker            | 1      | 3                | 1                  | 0.67    | 10.34 s     | –                 | –          | 3.75  |
| lobby-deck        | 3      | 1                | 0.33               | 0.33    | 3.37 s      | –                 | –          | 3.75  |
| steal             | 1      | 2                | 1                  | 0.33    | 7.24 s      | –                 | –          | 2.95  |
| name-card         | 1      | 2                | 1                  | 0.67    | 7.22 s      | –                 | –          | 2.95  |
| create-game       | 3      | 1                | 0                  | 0       | 3.36 s      | –                 | –          | 2.4   |
| end-turn          | 3      | 0.33             | 0.33               | 0.33    | 2.89 s      | –                 | –          | 2.15  |
| mulligan          | 2      | 1                | 0                  | 0.67    | 7.28 s      | –                 | –          | 1.6   |
| discard-hand-size | 1      | 1.33             | 0.33               | 0.33    | 5.99 s      | –                 | –          | 1.52  |
| sectors           | 1      | 1                | 0                  | 0       | 3 s         | –                 | –          | 0.8   |
| builder-add       | 3      | 0.33             | 0                  | 0       | 5.75 s      | –                 | –          | 0.8   |
| order-triggers    | 1      | 0.33             | 0                  | 0       | 2.45 s      | –                 | –          | 0.27  |
| keep-hand         | 2      | 0                | 0                  | 0       | 2.13 s      | –                 | –          | 0     |
| play-land         | 3      | 0                | 0                  | 0       | 2.12 s      | –                 | –          | 0     |
| replacement       | 1      | 0                | 0                  | 0       | 2.05 s      | –                 | –          | 0     |
| loyalty           | 2      | 0                | 0                  | 1       | 4.08 s      | –                 | –          | 0     |
| to-combat         | 3      | 0                | 0                  | 0       | 2.28 s      | –                 | –          | 0     |
| attack-none       | 3      | 0                | 0                  | 0       | 2.32 s      | –                 | –          | 0     |
| block-one         | 3      | 0                | 0                  | 0       | 2.92 s      | –                 | –          | 0     |
| block-choose      | 3      | 0                | 0                  | 0       | 3.6 s       | –                 | –          | 0     |
| block-double      | 2      | 0                | 0                  | 0       | 3.42 s      | –                 | –          | 0     |
| block-none        | 3      | 0                | 0                  | 0       | 2.29 s      | –                 | –          | 0     |
| trample-damage    | 1      | 0                | 0                  | 0       | 2.31 s      | –                 | –          | 0     |
| let-resolve       | 3      | 0                | 0                  | 0       | 2.28 s      | –                 | –          | 0     |
| loop              | 1      | 0                | 0                  | 0       | 2.25 s      | –                 | –          | 0     |
| reroll-die        | 1      | 0                | 0                  | 0       | 2.31 s      | –                 | –          | 0     |
| block-piles       | 1      | 0                | 0                  | 0       | 3.67 s      | –                 | –          | 0     |
| join-listed       | 3      | 0                | 0                  | 1       | 7.15 s      | –                 | –          | 0     |
| watch-game        | 1      | 0                | 0                  | 0       | 2.76 s      | –                 | –          | 0     |
| first-lesson      | 1      | 0                | 0                  | 0.67    | 2.31 s      | –                 | –          | 0     |
| lobby-ready       | 3      | 0                | 0                  | 0       | 2.22 s      | –                 | –          | 0     |
| lobby-private     | 1      | 0                | 0                  | 0       | 2.19 s      | –                 | –          | 0     |
| precon-play       | 2      | 0                | 0                  | 1       | 7.48 s      | –                 | –          | 0     |
| precon-find       | 1      | 0                | 0                  | 0       | 5.31 s      | –                 | –          | 0     |
| deck-edit         | 2      | 0                | 0                  | 0       | 2.64 s      | –                 | –          | 0     |
| deck-delete       | 1      | 0                | 0                  | 1       | 4.5 s       | –                 | –          | 0     |
| deck-import       | 2      | 0                | 0                  | 1       | 2.28 s      | –                 | –          | 0     |
| builder-stats     | 1      | 0                | 0                  | 0       | 2.1 s       | –                 | –          | 0     |
| replay-forward    | 1      | 0                | 0                  | 0       | 2.29 s      | –                 | –          | 0     |

## Each flow

### keep-hand

This opening hand is good. Keep it. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Keep
- B: button Keep

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)               | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 2202       | 2202       | 2131       | 2131       | 2069      | 2069      | 0 (0 to 0)               | no difference |
| New words to read            | 20         | 20         | 20         | 20         | 17        | 17        | 0 (0 to 0)               | no difference |
| Boxes that moved             | 12         | 12         | 12         | 12         | 2         | 2         | 0 (0 to 0)               | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.02      | 0.02      | 0 (0 to 0)               | no difference |
| Click to first change (ms)   | 125.9      | 101.2      | 187.9      | 86.1       | 43        | 58.7      | -36.93 (-101.8 to +15.7) | unclear       |
| Accessibility faults (axe)   | 3          | 3          | 3          | 3          | 9         | 9         | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)               | no difference |

### mulligan

This opening hand has no land. Take a new hand, keep that one, and give up a Forest for it. Fewest: 3 presses, 3 questions. Weight 2.

- A: button Mulligan → button Keep → hand Forest → button Confirm*
- B: button Mulligan → button Keep → hand Forest → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7672       | 7672       | 7529       | 7529       | 6628      | 6628      | 0 (0 to 0)             | no difference |
| New words to read            | 108        | 108        | 108        | 108        | 69        | 69        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 22         | 22         | 22         | 22         | 6         | 6         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.03       | 0.03       | 0.05       | 0.04       | 0.03      | 0.03      | 0 (-0.01 to 0)         | no difference |
| Click to first change (ms)   | 44.15      | 109.85     | 80.35      | 56.3       | 101.7     | 65.8      | +1.92 (-35.9 to +65.7) | unclear       |
| Accessibility faults (axe)   | 3          | 3          | 3          | 3          | 9         | 9         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)             | no difference |

### play-land

Play the Forest from your hand. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Forest
- B: hand Forest

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2228       | 2228       | 2252       | 2252       | 1889      | 1889      | 0 (0 to 0)           | no difference |
| New words to read            | 19         | 49         | 46         | 16         | 19        | 19        | 0 (-30 to +30)       | unclear       |
| Boxes that moved             | 14         | 14         | 10         | 10         | 1         | 1         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0          | 0.01       | 0          | 0.11      | 0.11      | 0 (-0.01 to 0)       | no difference |
| Click to first change (ms)   | 41.1       | 35.8       | 28.2       | 31.4       | 33        | 24.7      | -3.47 (-8.3 to +3.2) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 10         | 10         | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 91         | 91         | 71         | 71         | 85        | 85        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### cast-creature

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Grizzly Bears → button Pay for me → button Confirm*
- B: hand Grizzly Bears → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 5469       | 5469       | 5458       | 5458       | 4389      | 4389      | 0 (0 to 0)           | no difference |
| New words to read            | 127        | 127        | 125        | 125        | 112       | 112       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 20         | 20         | 16         | 16         | 13        | 13        | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.46       | 0.46       | 0.44       | 0.44       | 0.23      | 0.23      | 0 (-0.01 to +0)      | no difference |
| Click to first change (ms)   | 54.4       | 55.2       | 50.6       | 64.1       | 82.8      | 79.6      | +3.7 (-3.2 to +13.5) | no difference |
| Accessibility faults (axe)   | 9          | 9          | 10         | 10         | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### cast-keep-island

Cast Hill Giant, but keep your Island untapped for later. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Hill Giant → button Pay for me → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → button Pay for me → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7823       | 7823       | 7742       | 7742       | 6275      | 6275      | 0 (0 to 0)             | no difference |
| New words to read            | 179        | 179        | 173        | 173        | 146       | 153       | +2.33 (0 to +7)        | unclear       |
| Boxes that moved             | 39         | 39         | 31         | 31         | 16        | 16        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.52       | 0.47       | 0.45       | 0.49       | 0.26      | 0.26      | +0 (-0.04 to +0.05)    | no difference |
| Click to first change (ms)   | 76.35      | 55.6       | 61.05      | 59.85      | 58.3      | 46.05     | -11.4 (-20.75 to -1.2) | no difference |
| Accessibility faults (axe)   | 12         | 12         | 13         | 13         | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### cast-choose-lands

Cast Hill Giant with your three Islands and one Mountain. Leave the other Mountains untapped. Fewest: 5 presses, 2 questions. Weight 2.

- A: hand Hill Giant → card Island #1 → card Island #2 → card Island #3 → card Mountain #1 → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → card Island #1 → card Island #2 → card Island #3 → card Mountain #1 → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 7          | 7          | 7          | 7          | 7         | 7         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 10196      | 10196      | 10150      | 10150      | 7682      | 7682      | 0 (0 to 0)           | no difference |
| New words to read            | 185        | 185        | 179        | 179        | 131       | 131       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 33         | 33         | 34         | 34         | 13        | 13        | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.47       | 0.5        | 0.45       | 0.46       | 0.23      | 0.23      | +0.01 (0 to +0.02)   | no difference |
| Click to first change (ms)   | 34.9       | 42.2       | 46.6       | 40.3       | 44.3      | 49.1      | +1.93 (-6.3 to +7.3) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 14         | 14         | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 39         | 39         | 33         | 33         | 40        | 40        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### removal

Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands. Fewest: 2 presses, 2 questions. Weight 3.

- A: hand Doom Blade → card Centaur Courser @1 → button Pay for me → button Confirm*
- B: hand Doom Blade → card Centaur Courser @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)               | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 7566       | 7566       | 7605       | 7605       | 6527      | 6527      | 0 (0 to 0)               | no difference |
| New words to read            | 166        | 166        | 166        | 166        | 141       | 141       | 0 (0 to 0)               | no difference |
| Boxes that moved             | 16         | 16         | 16         | 16         | 15        | 15        | 0 (0 to 0)               | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 1.32       | 1.32       | 1.3        | 1.3        | 0.25      | 0.25      | +0 (0 to +0)             | no difference |
| Click to first change (ms)   | 56.75      | 44.9       | 68.8       | 49.4       | 95.6      | 81.4      | -15.15 (-19.4 to -11.85) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 7         | 7         | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)               | no difference |

### burn-player

Deal 3 damage to Bo with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 1 → button Pay for me → button Confirm*
- B: hand Lightning Bolt → player 1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7692       | 7692       | 7645       | 7645       | 6656      | 6656      | 0 (0 to 0)             | no difference |
| New words to read            | 122        | 122        | 121        | 121        | 103       | 103       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 19         | 19         | 15         | 15         | 9         | 9         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.44       | 0.44       | 0.44       | 0.44       | 0.13      | 0.13      | +0 (0 to +0.01)        | no difference |
| Click to first change (ms)   | 59.05      | 51.15      | 57.3       | 44.05      | 73.55     | 45.15     | -16.52 (-28.4 to -7.9) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 9          | 9          | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### steal

Steal Bo's 4/5 with Control Magic and pay for it with your lands. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Control Magic → card Earth Elemental @1 → button Pay for me → button Confirm*
- B: hand Control Magic → card Earth Elemental @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)              | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 7582       | 7582       | 7621       | 7621       | 6527      | 6527      | 0 (0 to 0)              | no difference |
| New words to read            | 188        | 188        | 184        | 184        | 150       | 150       | 0 (0 to 0)              | no difference |
| Boxes that moved             | 20         | 20         | 20         | 20         | 18        | 18        | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 1.28       | 1.28       | 1.21       | 1.21       | 0.18      | 0.17      | 0 (0 to +0)             | no difference |
| Click to first change (ms)   | 86.6       | 115        | 71.05      | 59.7       | 84.9      | 83.85     | +5.33 (-11.35 to +28.4) | no difference |
| Accessibility faults (axe)   | 15         | 15         | 15         | 15         | 9         | 9         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)              | no difference |

### two-colors

Cast Serra Angel. You have plenty of lands. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Serra Angel → button Pay for me → button Confirm* → css [data-slot="primary-action"]
- B: hand Serra Angel → button Pay for me → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)               | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 7818       | 7818       | 7756       | 7756       | 6293      | 6293      | 0 (0 to 0)               | no difference |
| New words to read            | 216        | 216        | 201        | 201        | 173       | 172       | -0.33 (-1 to 0)          | no difference |
| Boxes that moved             | 31         | 31         | 28         | 31         | 18        | 18        | +1 (0 to +3)             | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0.56       | 0.56       | 0.6        | 0.65       | 0.19      | 0.19      | +0.01 (0 to +0.05)       | no difference |
| Click to first change (ms)   | 62.8       | 81.85      | 54.75      | 54.1       | 65.35     | 85.1      | +12.72 (-0.65 to +19.75) | no difference |
| Accessibility faults (axe)   | 19         | 19         | 18         | 18         | 10        | 10        | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 2          | 2          | 1          | 1          | 2         | 2         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)               | no difference |

### commander-cast

Cast your commander, Giada, Font of Hope. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Giada → button Pay for me → button Confirm*
- B: hand Giada → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5523       | 5523       | 5514       | 5514       | 4414      | 4414      | 0 (0 to 0)             | no difference |
| New words to read            | 162        | 162        | 142        | 140        | 149       | 149       | -0.67 (-2 to 0)        | no difference |
| Boxes that moved             | 12         | 12         | 69         | 29         | 14        | 14        | -13.33 (-40 to 0)      | unclear       |
| Boxes moving by themselves   | 0          | 0          | 21         | 21         | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.41       | 0.42       | 4.13       | 3.72       | 0.23      | 0.23      | -0.13 (-0.41 to +0)    | unclear       |
| Click to first change (ms)   | 62         | 78.9       | 53.8       | 59         | 67.7      | 42.1      | -1.17 (-25.6 to +16.9) | no difference |
| Accessibility faults (axe)   | 21         | 21         | 16         | 16         | 11        | 11        | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 3          | 3          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### modal-spell

Use Boros Charm to deal 4 damage to Bo. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Boros Charm → row 4 damage → player 1 → button Pay for me → button Confirm*
- B: hand Boros Charm → row 4 damage → player 1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)             | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 10260      | 10260      | 10207      | 10207      | 8569      | 8569      | 0 (0 to 0)             | no difference |
| New words to read            | 174        | 174        | 173        | 173        | 140       | 140       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 23         | 23         | 16         | 16         | 23        | 23        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.45       | 0.45       | 0.45       | 0.45       | 0.36      | 0.36      | +0 (0 to +0.01)        | no difference |
| Click to first change (ms)   | 45.5       | 70.2       | 71.1       | 61         | 69.6      | 102.1     | +15.7 (-10.1 to +32.5) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 12         | 12         | 8         | 8         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### x-spell

Kill Bo's Centaur Courser with a Blaze for exactly 3. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Blaze → button More → button More → button More → button Choose 3 → card Centaur Courser @1 → button Pay for me → button Confirm*
- B: hand Blaze → button More → button More → button More → button Choose 3 → card Centaur Courser @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 8          | 8          | 8          | 8          | 8         | 8         | 0 (0 to 0)             | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 11216      | 11216      | 11262      | 11262      | 9444      | 9444      | 0 (0 to 0)             | no difference |
| New words to read            | 191        | 191        | 192        | 192        | 148       | 148       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 17         | 18         | 19         | 19         | 14        | 14        | +0.33 (0 to +1)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 1.21       | 1.21       | 1.14       | 1.14       | 0.3       | 0.3       | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 55.65      | 65.65      | 36.15      | 47.15      | 36.4      | 57.55     | +14.05 (+10 to +21.15) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 27        | 27        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### divide-damage

Use Arc Lightning: 2 damage to Bo's Grizzly Bears and 1 to Bo's Llanowar Elves. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → button Confirm* → button Confirm* → button Pay for me → button Confirm*
- B: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → button Confirm* → button Confirm* → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 7          | 7          | 7          | 7          | 7         | 7         | 0 (0 to 0)            | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 10502      | 10502      | 10571      | 10571      | 8973      | 8973      | 0 (0 to 0)            | no difference |
| New words to read            | 241        | 241        | 239        | 239        | 216       | 216       | 0 (0 to 0)            | no difference |
| Boxes that moved             | 24         | 25         | 24         | 24         | 30        | 30        | +0.33 (0 to +1)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.57       | 0.57       | 0.52       | 0.52       | 0.96      | 0.95      | 0 (0 to +0)           | no difference |
| Click to first change (ms)   | 60.4       | 50.2       | 40.5       | 40.8       | 56.8      | 58.5      | -2.73 (-10.2 to +1.7) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 7         | 7         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### kicker

Kill Bo's 4/4 Serra Angel with Burst Lightning. Pay the extra cost (kicker) so that it deals 4. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Burst Lightning → row Kicker → button Confirm* → card Serra Angel @1 → button Pay for me → button Confirm*
- B: hand Burst Lightning → row Kicker → button Confirm* → card Serra Angel @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 6          | 6          | 6          | 6          | 6         | 6         | 0 (0 to 0)             | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 10907      | 10907      | 10955      | 10955      | 9154      | 9154      | 0 (0 to 0)             | no difference |
| New words to read            | 267        | 267        | 260        | 260        | 210       | 210       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 17         | 16         | 18         | 18         | 29        | 27        | -1 (-2 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 1.24       | 1.24       | 1.14       | 1.14       | 0.37      | 0.37      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 44.5       | 61         | 59.95      | 52.6       | 64        | 71.85     | +5.67 (-7.35 to +16.5) | no difference |
| Accessibility faults (axe)   | 14         | 14         | 14         | 14         | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 2          | 2          | 2          | 2          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### sacrifice-cost

Cast Village Rites and sacrifice your Llanowar Elves for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Village Rites → card Llanowar Elves @0 → button Confirm* → button Pay for me → button Confirm*
- B: hand Village Rites → card Llanowar Elves @0 → button Confirm* → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 6         | 6         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 8180       | 8180       | 8181       | 8181       | 7192      | 7192      | 0 (0 to 0)           | no difference |
| New words to read            | 186        | 186        | 181        | 181        | 174       | 174       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 20         | 20         | 19         | 19         | 24        | 24        | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.53       | 0.53       | 0.52       | 0.52       | 0.37      | 0.37      | 0 (0 to +0)          | no difference |
| Click to first change (ms)   | 42.1       | 51.3       | 61.3       | 59.2       | 55.9      | 61.25     | +4.15 (-2.1 to +9.2) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 8         | 8         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### flashback

Cast Faithless Looting from your graveyard and throw away your two Mountains. Fewest: 4 presses, 2 questions. Weight 1.

- A: button Graveyard* @0 → card Faithless Looting → button Close → button Pay for me → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*
- B: button Graveyard* @0 → card Faithless Looting → button Close → button Pay for me → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A         | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------- | ------------- |
| Clicks                       | 8          | 8          | 8          | 8          | 8         | 8         | 0 (0 to 0)        | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)        | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 3         | 3         | 0 (0 to 0)        | no difference |
| Expert time (ms)             | 12727      | 12727      | 12713      | 12713      | 10114     | 10114     | 0 (0 to 0)        | no difference |
| New words to read            | 266        | 266        | 261        | 261        | 249       | 249       | 0 (0 to 0)        | no difference |
| Boxes that moved             | 42         | 42         | 38         | 38         | 30        | 27        | -1 (-3 to 0)      | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)        | no difference |
| Layout shift                 | 0.48       | 0.49       | 0.46       | 0.46       | 0.29      | 0.29      | +0 (+0 to +0)     | no difference |
| Click to first change (ms)   | 35.55      | 35.05      | 43.15      | 47.05      | 46.3      | 39.9      | -1 (-6.4 to +3.9) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 10         | 10         | 6         | 6         | 0 (0 to 0)        | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)        | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 29        | 29        | 0 (0 to 0)        | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)        | no difference |

### scry-bottom

Cast Opt. You have enough lands, so put the Island you look at on the bottom of your library. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Opt → button Pay for me → button Confirm* → button Send Island* → button Confirm*
- B: hand Opt → button Pay for me → button Confirm* → button Send Island* → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 8368       | 8368       | 8417       | 8417       | 7242      | 7242      | 0 (0 to 0)           | no difference |
| New words to read            | 198        | 198        | 190        | 190        | 188       | 188       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 32         | 31         | 34         | 34         | 19        | 19        | -0.33 (-1 to 0)      | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.47       | 0.47       | 0.5        | 0.5        | 0.21      | 0.21      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 45.8       | 52.9       | 48.9       | 43.5       | 69.1      | 70.2      | +0.93 (-5.4 to +7.1) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 7         | 7         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 1          | 1          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 24         | 24         | 24         | 24         | 32        | 32        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### search-land

Cast Rampant Growth and fetch a Swamp. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Rampant Growth → button Pay for me → button Confirm* → pick Swamp → button Confirm*
- B: hand Rampant Growth → button Pay for me → button Confirm* → pick Swamp → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 8596       | 8596       | 8884       | 8884       | 7138      | 7138      | 0 (0 to 0)           | no difference |
| New words to read            | 257        | 257        | 258        | 258        | 227       | 227       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 32         | 32         | 28         | 27         | 17        | 16        | -0.67 (-1 to 0)      | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.62       | 0.62       | 0.63       | 0.62       | 0.21      | 0.21      | 0 (-0.01 to +0)      | no difference |
| Click to first change (ms)   | 54.9       | 57.6       | 60.6       | 52.2       | 57.8      | 62.1      | -0.47 (-8.4 to +4.3) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 11         | 11         | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### order-top

Cast Index and arrange the cards so that you draw Serra Angel next. Fewest: 3 presses, 2 questions. Weight 1.

- A: hand Index → button Pay for me → button Confirm* → button Move Serra Angel up → button Move Serra Angel up → button Move Serra Angel up → button Confirm*
- B: hand Index → button Pay for me → button Confirm* → button Move Serra Angel up → button Move Serra Angel up → button Move Serra Angel up → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 7          | 7          | 7          | 7          | 7         | 7         | 0 (0 to 0)          | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 10491      | 10491      | 11018      | 11018      | 8463      | 8466      | +1 (0 to +3)        | no difference |
| New words to read            | 239        | 236        | 246        | 246        | 256       | 256       | -1 (-3 to 0)        | no difference |
| Boxes that moved             | 36         | 35         | 40         | 39         | 32        | 31        | -1 (-1 to -1)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.47       | 0.47       | 0.48       | 0.47       | 0.26      | 0.25      | 0 (-0.01 to 0)      | no difference |
| Click to first change (ms)   | 34.8       | 41         | 30.2       | 48.2       | 46.2      | 56.2      | +11.4 (+6.2 to +18) | no difference |
| Accessibility faults (axe)   | 12         | 12         | 12         | 12         | 6         | 6         | 0 (0 to 0)          | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Smallest side pressed (px)   | 24         | 24         | 24         | 24         | 30        | 30        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)          | no difference |

### may-trigger

Cast Reclamation Sage and use it to destroy Bo's Bonesplitter. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Reclamation Sage → button Pay for me → button Confirm* → card Bonesplitter @1 → button Yes
- B: hand Reclamation Sage → button Pay for me → button Confirm* → card Bonesplitter @1 → button Yes

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)          | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 9764       | 9764       | 9845       | 9845       | 8604      | 8604      | 0 (0 to 0)          | no difference |
| New words to read            | 204        | 204        | 201        | 201        | 168       | 161       | -2.33 (-7 to 0)     | unclear       |
| Boxes that moved             | 21         | 21         | 22         | 22         | 30        | 30        | 0 (0 to 0)          | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.51       | 0.52       | 0.47       | 0.47       | 0.54      | 0.53      | +0 (0 to +0.02)     | no difference |
| Click to first change (ms)   | 67.1       | 107.1      | 72.2       | 67.4       | 76.1      | 68.7      | +9.27 (-7.4 to +40) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 7         | 7         | 0 (0 to 0)          | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)          | no difference |

### order-triggers

Your two creatures trigger at once. Let Blood Artist happen first, then Zulaport Cutthroat. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Confirm*
- B: button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2409       | 2409       | 2387       | 2387       | 2551      | 2551      | 0 (0 to 0)             | no difference |
| New words to read            | 23         | 23         | 23         | 23         | 34        | 34        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 2          | 2          | 2          | 2          | 11        | 11        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0.13      | 0.13      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 130.6      | 131.5      | 125.2      | 161.4      | 56.45     | 82.75     | +21.13 (+0.9 to +36.2) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 11        | 11        | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 7         | 7         | 0 (0 to 0)             | no difference |

### replacement

Two of your cards want to change how many counters are added. Apply Hardened Scales first. Fewest: 1 presses, 1 questions. Weight 1.

- A: row Hardened Scales
- B: row Hardened Scales

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2167       | 2167       | 2138       | 2138       | 1844      | 1844      | 0 (0 to 0)           | no difference |
| New words to read            | 20         | 20         | 20         | 20         | 15        | 15        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 3          | 3          | 3          | 3          | 8         | 8         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0.13      | 0.13      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 100.2      | 84.2       | 95.6       | 98.3       | 74.6      | 96.4      | +2.83 (-16 to +21.8) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 10        | 10        | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 152        | 152        | 152        | 152        | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)           | no difference |

### name-card

Cast Sorcerous Spyglass, look at Bo's hand and name Garruk Wildspeaker. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Sorcerous Spyglass → button Pay for me → button Confirm* → button Garruk Wildspeaker
- B: hand Sorcerous Spyglass → button Pay for me → button Confirm* → button Garruk Wildspeaker

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)            | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 7599       | 7599       | 7589       | 7589       | 6478      | 6478      | 0 (0 to 0)            | no difference |
| New words to read            | 155        | 155        | 153        | 153        | 126       | 122       | -1.33 (-4 to 0)       | no difference |
| Boxes that moved             | 18         | 18         | 18         | 18         | 20        | 20        | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.45       | 0.45       | 0.45       | 0.45       | 0.42      | 0.43      | +0 (0 to +0.01)       | no difference |
| Click to first change (ms)   | 47.95      | 71.6       | 44         | 62.75      | 58        | 75        | +19.8 (+17 to +23.65) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 8          | 8          | 4         | 4         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### loyalty

Use Garruk to make a 3/3 Beast. Fewest: 2 presses, 2 questions. Weight 2.

- A: card Garruk Wildspeaker @0 → row Beast
- B: card Garruk Wildspeaker @0 → row Beast

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 4220       | 4220       | 4122       | 4122       | 3906      | 3906      | 0 (0 to 0)             | no difference |
| New words to read            | 51         | 51         | 51         | 51         | 51        | 51        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 16         | 16         | 12         | 12         | 1         | 1         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0.04       | 0.02       | 0.06       | 0.03      | 0.03      | +0.03 (0 to +0.04)     | no difference |
| Click to first change (ms)   | 36.4       | 46.2       | 45         | 34.55      | 67.1      | 25.2      | -14.18 (-41.9 to +9.8) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 11         | 11         | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 52         | 52         | 52         | 52         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### equip

Put Bonesplitter on your Centaur Courser. Fewest: 2 presses, 2 questions. Weight 2.

- A: card Bonesplitter @0 → card Centaur Courser @0 → button Pay for me → button Confirm*
- B: card Bonesplitter @0 → card Centaur Courser @0 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 7305       | 7305       | 7284       | 7284       | 6391      | 6391      | 0 (0 to 0)           | no difference |
| New words to read            | 168        | 168        | 163        | 163        | 142       | 142       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 11         | 11         | 11         | 11         | 12        | 12        | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.82       | 0.84       | 0.78       | 0.8        | 0.08      | 0.08      | +0.01 (+0 to +0.02)  | no difference |
| Click to first change (ms)   | 60.25      | 66.45      | 53.65      | 56.95      | 57.9      | 65.6      | +5.73 (+3.3 to +7.7) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 12         | 12         | 8         | 8         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### to-combat

Keep your cards for now. Move on to combat so that you can attack. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 2405       | 2405       | 2358       | 2358       | 2065      | 2065      | 0 (0 to 0)            | no difference |
| New words to read            | 23         | 23         | 23         | 23         | 18        | 18        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 12         | 12         | 6          | 6          | 1         | 1         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.04       | 0.04       | 0.02      | 0.02      | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 63.7       | 38.4       | 41.5       | 24.7       | 43.2      | 57.7      | -9.2 (-25.3 to +14.5) | no difference |
| Accessibility faults (axe)   | 9          | 9          | 10         | 10         | 5         | 5         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### attack-all

Attack Bo with both of your creatures. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]
- B: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5307       | 5307       | 5259       | 5259       | 4373      | 4373      | 0 (0 to 0)             | no difference |
| New words to read            | 54         | 54         | 54         | 54         | 49        | 49        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 10         | 10         | 12         | 12         | 7         | 7         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.09       | 0.09       | 0.13       | 0.09       | 0.08      | 0.08      | -0.01 (-0.03 to +0)    | no difference |
| Click to first change (ms)   | 84.7       | 52.8       | 62.2       | 45.7       | 67.6      | 57.7      | -19.43 (-31.9 to -9.9) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 10         | 10         | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 4          | 4          | 3          | 3          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 38        | 38        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### attack-one

Attack Bo with Centaur Courser only. Keep the others home. Fewest: 2 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5125       | 5125       | 5125       | 5125       | 4399      | 4399      | 0 (0 to 0)             | no difference |
| New words to read            | 74         | 74         | 74         | 74         | 69        | 69        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 8          | 8          | 17         | 17         | 6         | 6         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.02       | 0.02       | 0.05       | 0.05       | 0.06      | 0.06      | 0 (0 to +0)            | no difference |
| Click to first change (ms)   | 44.2       | 68.6       | 39.4       | 65.7       | 44.6      | 87.5      | +31.2 (+24.4 to +42.9) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 8         | 8         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 4          | 4          | 3          | 3          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### attack-split

Attack Bo with Centaur Courser and Di with Grizzly Bears. Fewest: 5 presses, 1 questions. Weight 2.

- A: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 6          | 6          | 6          | 6          | 6         | 6         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7603       | 7603       | 7600       | 7475       | 6801      | 6801      | -41.67 (-125 to 0)     | no difference |
| New words to read            | 143        | 143        | 110        | 115        | 139       | 139       | +1.67 (0 to +5)        | unclear       |
| Boxes that moved             | 19         | 19         | 74         | 73         | 24        | 24        | -0.33 (-1 to 0)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 18         | 18         | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.14       | 0.14       | 9.04       | 9.05       | 0.13      | 0.13      | +0 (0 to +0.01)        | no difference |
| Click to first change (ms)   | 73.4       | 84.8       | 44.8       | 50.95      | 61.2      | 53.95     | +3.43 (-7.25 to +11.4) | no difference |
| Accessibility faults (axe)   | 20         | 20         | 14         | 14         | 9         | 9         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 8          | 8          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)             | no difference |

### attack-none

Don't attack this turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No attack|No attacks|None|Attack with nothing
- B: button No attack|No attacks|None|Attack with nothing

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2473       | 2473       | 2424       | 2424       | 2051      | 2051      | 0 (0 to 0)             | no difference |
| New words to read            | 17         | 13         | 17         | 17         | 15        | 15        | -1.33 (-4 to 0)        | no difference |
| Boxes that moved             | 9          | 9          | 10         | 10         | 1         | 1         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.04       | 0.04       | 0.02      | 0.02      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 49.4       | 37.8       | 36.2       | 64.8       | 55.9      | 58.3      | +6.47 (-11.6 to +28.6) | no difference |
| Accessibility faults (axe)   | 12         | 12         | 12         | 12         | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 6          | 6          | 5          | 5          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### block-one

Block Bo's Hill Giant with your Centaur Courser. Fewest: 2 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → button Confirm*
- B: card Centaur Courser @0 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 3115       | 3115       | 3085       | 3085       | 2573      | 2573      | 0 (0 to 0)             | no difference |
| New words to read            | 96         | 96         | 92         | 92         | 80        | 80        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 6          | 6          | 10         | 10         | 9         | 9         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.05       | 0.05       | 0.09       | 0.1        | 0.17      | 0.17      | +0 (0 to +0.01)        | no difference |
| Click to first change (ms)   | 75.85      | 83.35      | 89.1       | 88.45      | 70.95     | 94.05     | +9.98 (-0.65 to +23.1) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 9          | 9          | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### block-choose

Two creatures attack you. Block Bo's Goblin Piker with your Centaur Courser and let the other through. Fewest: 3 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*
- B: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 3837       | 3837       | 3822       | 3822       | 3154      | 3154      | 0 (0 to 0)            | no difference |
| New words to read            | 106        | 106        | 102        | 102        | 98        | 98        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 11         | 11         | 11         | 11         | 12        | 12        | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.12       | 0.12       | 0.13       | 0.13       | 0.2       | 0.2       | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 76.2       | 69.3       | 66.7       | 47.2       | 67.5      | 75.2      | -6.23 (-19.5 to +7.7) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 9          | 9          | 7         | 7         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### block-double

Block Bo's Craw Wurm with both of your creatures. Fewest: 3 presses, 1 questions. Weight 2.

- A: card Centaur Courser @0 → card Grizzly Bears @0 → button Confirm*
- B: card Centaur Courser @0 → card Grizzly Bears @0 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 3629       | 3629       | 3597       | 3597       | 3022      | 3022      | 0 (0 to 0)            | no difference |
| New words to read            | 80         | 80         | 80         | 80         | 71        | 71        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 6          | 6          | 10         | 10         | 6         | 4         | -0.67 (-2 to 0)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.02       | 0.02       | 0.1        | 0.04       | 0.01      | 0.01      | -0.02 (-0.06 to 0)    | unclear       |
| Click to first change (ms)   | 79.9       | 55.1       | 48         | 51.1       | 50.7      | 53.4      | -6.33 (-24.8 to +3.1) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 8          | 8          | 7         | 7         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### block-none

Don't block. Take the damage. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No blocks|No block
- B: button No blocks|No block

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 2448       | 2448       | 2392       | 2392       | 2044      | 2044      | 0 (0 to 0)              | no difference |
| New words to read            | 41         | 41         | 37         | 37         | 35        | 35        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 3          | 3          | 3          | 3          | 4         | 4         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.05       | 0.05       | 0.05       | 0.05       | 0.04      | 0.04      | 0 (0 to 0)              | no difference |
| Click to first change (ms)   | 68.3       | 49         | 104        | 46.6       | 50        | 71.9      | -18.27 (-57.4 to +21.9) | unclear       |
| Accessibility faults (axe)   | 7          | 7          | 7          | 7          | 6         | 6         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)              | no difference |

### trample-damage

Your 6/6 with trample is blocked by a 3/3 and a 2/2. Kill both and give Bo the rest of the damage. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Confirm*
- B: button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 2410       | 2410       | 2392       | 2392       | 2114      | 2114      | 0 (0 to 0)              | no difference |
| New words to read            | 55         | 55         | 55         | 55         | 30        | 30        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 11         | 11         | 9          | 9          | 6         | 6         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.03       | 0.04       | 0.03       | 0.03       | 0.24      | 0.26      | +0.01 (0 to +0.02)      | no difference |
| Click to first change (ms)   | 107.2      | 105        | 56         | 190.4      | 116.7     | 107.1     | +40.87 (-9.6 to +134.4) | unclear       |
| Accessibility faults (axe)   | 8          | 8          | 8          | 8          | 6         | 6         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 34        | 34        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 10        | 10        | 0 (0 to 0)              | no difference |

### combat-trick

Your Grizzly Bears are blocked by a 3/3. Save them with Giant Growth. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Giant Growth → card Grizzly Bears @0 → button Pay for me → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @0 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7401       | 7401       | 7396       | 7396       | 6394      | 6394      | 0 (0 to 0)             | no difference |
| New words to read            | 154        | 154        | 154        | 154        | 112       | 112       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 18         | 18         | 19         | 19         | 13        | 13        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.96       | 1.35       | 0.93       | 0.93       | 0.3       | 0.27      | +0.12 (-0.03 to +0.39) | unclear       |
| Click to first change (ms)   | 53.3       | 69.7       | 44.15      | 47.35      | 63.8      | 72.4      | +9.4 (+3.2 to +16.4)   | no difference |
| Accessibility faults (axe)   | 10         | 10         | 11         | 11         | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### counter-spell

Bo casts Hill Giant. Stop it with Counterspell. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Counterspell → pick Hill Giant → button Pay for me → button Confirm*
- B: hand Counterspell → pick Hill Giant → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)          | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 7459       | 7459       | 7447       | 7447       | 6479      | 6479      | 0 (0 to 0)          | no difference |
| New words to read            | 141        | 139        | 135        | 137        | 121       | 121       | 0 (-2 to +2)        | no difference |
| Boxes that moved             | 14         | 14         | 14         | 14         | 24        | 24        | 0 (0 to 0)          | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.44       | 0.44       | 0.44       | 0.44       | 0.39      | 0.39      | 0 (0 to 0)          | no difference |
| Click to first change (ms)   | 60.55      | 68.5       | 39.65      | 47.3       | 51.05     | 39.05     | +1.2 (-12 to +7.95) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 10         | 10         | 6         | 6         | 0 (0 to 0)          | no difference |
| Contrast faults (axe)        | 1          | 1          | 0          | 0          | 1         | 1         | 0 (0 to 0)          | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)          | no difference |

### let-resolve

Bo casts Hill Giant. You don't mind. Let it happen. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2410       | 2410       | 2364       | 2364       | 2065      | 2065      | 0 (0 to 0)           | no difference |
| New words to read            | 27         | 27         | 23         | 23         | 28        | 28        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 9          | 9          | 9          | 9          | 5         | 5         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0.01       | 0          | 0.01       | 0.14      | 0.14      | +0.01 (0 to +0.01)   | no difference |
| Click to first change (ms)   | 28.3       | 27.3       | 49.3       | 56.2       | 19.4      | 63.8      | +16.77 (-1 to +44.4) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 10         | 10         | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 1          | 1          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)           | no difference |

### end-turn

Keep your cards. End your turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button End turn*
- B: button End turn*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2366       | 2366       | 2310       | 2310       | 3987      | 3987      | 0 (0 to 0)             | no difference |
| New words to read            | 22         | 22         | 18         | 18         | 28        | 28        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 14         | 14         | 10         | 10         | 2         | 2         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.08       | 0.08       | 0.07       | 0.07       | 0.07      | 0.07      | +0 (0 to +0.01)        | no difference |
| Click to first change (ms)   | 10.8       | 16         | 49.2       | 56.2       | 60.3      | 77.05     | +9.65 (+5.2 to +16.75) | no difference |
| Accessibility faults (axe)   | 9          | 9          | 10         | 10         | 5         | 5         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### discard-hand-size

End your turn. You have one card too many: throw away a Forest. Fewest: 2 presses, 2 questions. Weight 1.

- A: button End turn* → hand Forest → button Confirm*
- B: button End turn* → hand Forest → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5735       | 5735       | 5676       | 5676       | 6555      | 6555      | 0 (0 to 0)             | no difference |
| New words to read            | 71         | 71         | 69         | 69         | 64        | 63        | -0.33 (-1 to 0)        | no difference |
| Boxes that moved             | 29         | 29         | 29         | 29         | 2         | 2         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.03       | 0.02       | 0.04       | 0.03       | 0.04      | 0.04      | -0.01 (-0.01 to 0)     | no difference |
| Click to first change (ms)   | 74.5       | 51.4       | 39.1       | 33.2       | 58        | 48.45     | -12.85 (-23.1 to -5.9) | no difference |
| Accessibility faults (axe)   | 16         | 16         | 12         | 12         | 10        | 10        | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 3          | 3          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### loop

Your cards repeat themselves for as long as you like. Run them 10 times. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Repeat 10 times
- B: button Repeat 10 times

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2448       | 2448       | 2411       | 2411       | 1896      | 1896      | 0 (0 to 0)             | no difference |
| New words to read            | 29         | 29         | 29         | 29         | 11        | 11        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 5          | 5          | 5          | 5          | 6         | 6         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0.1       | 0.11      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 74.1       | 70.8       | 97.6       | 86.8       | 82.6      | 118.7     | +7.33 (-10.8 to +36.1) | no difference |
| Accessibility faults (axe)   | 9          | 9          | 10         | 10         | 5         | 5         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)             | no difference |

### reroll-die

You rolled a die. Keep what you rolled. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Keep the results
- B: button Keep the results

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A          | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------ | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)         | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)         | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Expert time (ms)             | 2436       | 2436       | 2412       | 2412       | 2069      | 2069      | 0 (0 to 0)         | no difference |
| New words to read            | 21         | 21         | 21         | 21         | 17        | 17        | 0 (0 to 0)         | no difference |
| Boxes that moved             | 4          | 4          | 4          | 4          | 0         | 0         | 0 (0 to 0)         | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Layout shift                 | 0.12       | 0.12       | 0.11       | 0.11       | 0.02      | 0.02      | 0 (0 to +0)        | no difference |
| Click to first change (ms)   | 69.6       | 73.1       | 106.8      | 76.8       | 76.9      | 77.3      | -8.7 (-30 to +3.5) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 12         | 12         | 7         | 7         | 0 (0 to 0)         | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)         | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)         | no difference |

### block-piles

Bo hides who attacks. Put Centaur Courser in the first pile and Silvercoat Lion in the second. Fewest: 3 presses, 1 questions. Weight 1.

- A: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*
- B: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 3923       | 3923       | 3850       | 3850       | 3229      | 3229      | 0 (0 to 0)              | no difference |
| New words to read            | 60         | 60         | 56         | 56         | 52        | 52        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 10         | 10         | 13         | 13         | 4         | 4         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.2        | 0.21       | 0.19       | 0.18       | 0.29      | 0.29      | 0 (-0.01 to +0)         | no difference |
| Click to first change (ms)   | 41.6       | 63.3       | 45.4       | 32.9       | 77.6      | 24.7      | -14.57 (-52.9 to +21.7) | unclear       |
| Accessibility faults (axe)   | 10         | 10         | 9          | 9          | 7         | 7         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 40        | 40        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 10        | 10        | 0 (0 to 0)              | no difference |

### sectors

Your planeswalker splits the battlefield. Put Centaur Courser in the beta sector. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Centaur Courser in beta → button Confirm*
- B: button Centaur Courser in beta → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)               | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 3258       | 3258       | 3176       | 3176       | 2576      | 2576      | 0 (0 to 0)               | no difference |
| New words to read            | 15         | 15         | 15         | 15         | 12        | 12        | 0 (0 to 0)               | no difference |
| Boxes that moved             | 6          | 6          | 6          | 6          | 8         | 8         | 0 (0 to 0)               | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0.12       | 0.15       | 0.14       | 0.14       | 0.12      | 0.12      | +0.01 (0 to +0.03)       | no difference |
| Click to first change (ms)   | 60.8       | 47.4       | 72.5       | 57.15      | 43        | 60.15     | -3.87 (-15.35 to +17.15) | no difference |
| Accessibility faults (axe)   | 7          | 7          | 7          | 7          | 6         | 6         | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)               | no difference |

### create-game

Start a new game to play with a friend. Fewest: 1 presses, 1 questions. Weight 3.

- A: link Create game → button Create game
- B: link Create game → button Create game

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 3649       | 3649       | 3609       | 3609       | 2819      | 2819      | 0 (0 to 0)           | no difference |
| New words to read            | 399        | 286        | 340        | 340        | 190       | 190       | -37.67 (-113 to 0)   | unclear       |
| Boxes that moved             | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.01       | 0          | 0.01       | 0.01       | 0.01      | 0.01      | 0 (-0.01 to 0)       | no difference |
| Click to first change (ms)   | 17.25      | 22.55      | 16.85      | 13.05      | 20.15     | 17.3      | -0.45 (-3.8 to +5.3) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)           | no difference |

### join-listed

Join Cy's game. Fewest: 3 presses, 2 questions. Weight 3.

- A: button Join Cy's game* → css [role="dialog"] input → button Join game
- B: button Join Cy's game* → css [role="dialog"] input → button Join game

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7350       | 7350       | 7382       | 7382       | 6719      | 6719      | 0 (0 to 0)             | no difference |
| New words to read            | 33         | 33         | 31         | 31         | 63        | 63        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 5          | 5          | 2          | 2          | 6         | 6         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.04       | 0.04       | 0.07      | 0.07      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 113.7      | 56         | 115.5      | 82.2       | 53.4      | 53.3      | -30.37 (-57.7 to -0.1) | unclear       |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### watch-game

Watch Gus's game without playing. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Watch Gus's game
- B: link Watch Gus's game

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2903       | 2903       | 2864       | 2864       | 2515      | 2515      | 0 (0 to 0)             | no difference |
| New words to read            | 27         | 27         | 64         | 64         | 15        | 15        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 6          | 6          | 3          | 3          | 0         | 0         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 46         | 27.5       | 77.5       | 22.6       | 223.9     | 241.5     | -18.6 (-54.9 to +17.6) | unclear       |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### first-lesson

You are new here. Start the first lesson. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Start
- B: button Start

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2474       | 2474       | 2457       | 2457       | 2013      | 2013      | 0 (0 to 0)           | no difference |
| New words to read            | 108        | 108        | 1          | 1          | 74        | 74        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 1          | 1          | 0         | 0         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.01       | 0.01       | 0          | 0          | 0.03      | 0.03      | +0 (0 to +0)         | no difference |
| Click to first change (ms)   | 21.5       | 14.6       | 19         | 13.8       | 12.7      | 19.2      | -1.87 (-6.9 to +6.5) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)           | no difference |

### lobby-ready

You have your deck. Tell the others you are ready to start. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Ready
- B: button Ready

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2326       | 2326       | 2269       | 2269       | 2059      | 2059      | 0 (0 to 0)             | no difference |
| New words to read            | 30         | 30         | 25         | 25         | 13        | 13        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.01      | 0.01      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 36.5       | 45.6       | 40.9       | 55.7       | 26.4      | 34.7      | +10.73 (+8.3 to +14.8) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### lobby-deck

Play the deck Mono Red Giants in this game. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-deck-option="mono-red"] → button Use this deck
- B: css [data-deck-option="mono-red"] → button Use this deck

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)               | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 2916       | 2916       | 3012       | 3012       | 4173      | 4173      | 0 (0 to 0)               | no difference |
| New words to read            | 10         | 10         | 10         | 10         | 59        | 59        | 0 (0 to 0)               | no difference |
| Boxes that moved             | 1          | 1          | 1          | 1          | 4         | 4         | 0 (0 to 0)               | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Click to first change (ms)   | 28.45      | 46.5       | 25.5       | 35.7       | 87.05     | 72.1      | +4.43 (-14.95 to +18.05) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)               | no difference |

### lobby-private

Make this game invite-only, so strangers cannot find it. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Invite only
- B: button Invite only

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2359       | 2359       | 2326       | 2326       | 1877      | 1877      | 0 (0 to 0)             | no difference |
| New words to read            | 13         | 13         | 14         | 14         | 15        | 15        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 3          | 3          | 2          | 2          | 3         | 2         | -0.33 (-1 to 0)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.03      | 0.03      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 140.2      | 99.6       | 109.3      | 136.5      | 90.5      | 108.5     | +1.53 (-40.6 to +27.2) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### precon-play

Play the ready-made deck Arcane Wizardry. Fewest: 3 presses, 2 questions. Weight 2.

- A: button Play Arcane Wizardry → css [role="dialog"] input → css [role="dialog"] button:text-is("Play")
- B: button Play Arcane Wizardry → css [role="dialog"] input → css [role="dialog"] button:text-is("Play")

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7876       | 7876       | 7852       | 7852       | 6700      | 6700      | 0 (0 to 0)             | no difference |
| New words to read            | 122        | 122        | 126        | 126        | 92        | 111       | +6.33 (0 to +19)       | unclear       |
| Boxes that moved             | 17         | 17         | 6          | 6          | 2         | 0         | -0.67 (-2 to 0)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 92.6       | 73.1       | 71.6       | 112        | 67.2      | 73.8      | +9.17 (-19.5 to +40.4) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)             | no difference |

### precon-find

Find the ready-made deck Entropic Uprising by its name. Fewest: 1 presses, 1 questions. Weight 1.

- A: css main input
- B: css main input

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 5485       | 5485       | 5465       | 5465       | 4965      | 4965      | 0 (0 to 0)           | no difference |
| New words to read            | 10         | 10         | 11         | 11         | 13        | 13        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.17       | 0.17       | 0.18       | 0.18       | 0.51      | 0.51      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 10.2       | 11.9       | 9.6        | 13.8       | 14.7      | 20.9      | +4.03 (+1.7 to +6.2) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)           | no difference |

### deck-edit

Change the cards of your deck Mono-Red Burn. Fewest: 1 presses, 1 questions. Weight 2.

- A: link Edit Mono-Red Burn
- B: link Edit Mono-Red Burn

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 2772       | 2772       | 2731       | 2731       | 2413      | 2413      | 0 (0 to 0)            | no difference |
| New words to read            | 24         | 24         | 24         | 24         | 24        | 24        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 15.5       | 15.1       | 51.4       | 25.3       | 49.8      | 66.1      | -3.4 (-26.1 to +16.3) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 7          | 7          | 32         | 32         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### deck-delete

Get rid of your deck Kitchen Table Elves. Fewest: 2 presses, 2 questions. Weight 1.

- A: button Delete Kitchen Table Elves → button Delete deck
- B: button Delete Kitchen Table Elves → button Delete deck

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 4779       | 4779       | 4782       | 4782       | 3953      | 3953      | 0 (0 to 0)             | no difference |
| New words to read            | 44         | 44         | 41         | 43         | 86        | 80        | -1.33 (-6 to +2)       | unclear       |
| Boxes that moved             | 15         | 15         | 7          | 7          | 18        | 18        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.05       | 0.05       | 0.05       | 0.05       | 0.26      | 0.26      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 42.45      | 63.35      | 51.35      | 47.35      | 76.1      | 65.6      | +2.13 (-10.5 to +20.9) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### deck-import

You have copied a deck list from another site. Open the place where you paste it. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Import deck
- B: button Import deck

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 2460       | 2460       | 2442       | 2442       | 1946      | 1946      | 0 (0 to 0)            | no difference |
| New words to read            | 71         | 71         | 71         | 71         | 71        | 71        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 106.4      | 67.8       | 90.6       | 91.1       | 70.1      | 98        | -3.4 (-38.6 to +27.9) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### builder-add

Add the card Delver of Secrets to this deck. Fewest: 2 presses, 2 questions. Weight 3.

- A: css input[placeholder^="Search by name"] → button Add Delver of Secrets*
- B: css input[placeholder^="Search by name"] → button Add Delver of Secrets*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 3         | 3         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5756       | 5756       | 5725       | 5725       | 5762      | 5762      | 0 (0 to 0)             | no difference |
| New words to read            | 64         | 64         | 57         | 57         | 60        | 60        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 17         | 17         | 1          | 1          | 0         | 0         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.17       | 0.17       | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 74.6       | 71         | 76.35      | 71.5       | 114.3     | 127.4     | +1.55 (-4.85 to +13.1) | no difference |
| Accessibility faults (axe)   | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 2         | 2         | 0 (0 to 0)             | no difference |

### builder-stats

See how the mana costs of this deck are spread. Fewest: 1 presses, 1 questions. Weight 1.

- A: tab Stats*
- B: tab Stats*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 2314       | 2314       | 2198       | 2198       | 1797      | 1797      | 0 (0 to 0)              | no difference |
| New words to read            | 36         | 36         | 33         | 33         | 20        | 20        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.27       | 0.27       | 0.28       | 0.28       | 0.49      | 0.49      | 0 (0 to 0)              | no difference |
| Click to first change (ms)   | 136.9      | 130.3      | 241.7      | 256.5      | 353.1     | 254.7     | -30.07 (-98.4 to +14.8) | unclear       |
| Accessibility faults (axe)   | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 2         | 2         | 0 (0 to 0)              | no difference |

### replay-forward

You are watching a finished game. Go one step forward. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Step forward
- B: button Step forward

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 2439       | 2439       | 2388       | 2388       | 2037      | 2037      | 0 (0 to 0)              | no difference |
| New words to read            | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)              | no difference |
| Boxes that moved             | 0          | 0          | 0          | 1          | 0         | 1         | +0.67 (0 to +1)         | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Click to first change (ms)   | 227        | 192.5      | 170.5      | 253.3      | 94.7      | 162.1     | +38.57 (-34.5 to +82.8) | unclear       |
| Accessibility faults (axe)   | 107        | 107        | 65         | 65         | 25        | 25        | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 13        | 13        | 0 (0 to 0)              | no difference |
