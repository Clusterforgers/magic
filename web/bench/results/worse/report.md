# origin/main against origin/main + worse.patch

- A: `origin/main` (e595a150, 2026-12-23)
- B: `origin/main + worse.patch` (e595a150, 2026-12-23)
- 60 flows at 1400x900, 1280x720, 390x844, 1 plays each

**B is worse than A.**

| Measure (weighted over all flows) | B minus A, 95 % interval   | Verdict       |
| --------------------------------- | -------------------------- | ------------- |
| Clicks *                          | +0.19 (+0.08 to +0.31)     | worse         |
| Questions one after another *     | 0 (0 to 0)                 | no difference |
| Windows opened *                  | 0 (0 to 0)                 | no difference |
| Expert time *                     | +135.08 (+56.73 to +219.3) | worse         |
| New words to read                 | -0.8 (-1.96 to +0.26)      | no difference |
| Boxes that moved                  | +0.2 (-0.21 to +0.74)      | no difference |
| Boxes moving by themselves        | 0 (0 to 0)                 | no difference |
| Layout shift                      | +0.02 (0 to +0.05)         | unclear       |
| Click to first change             | -1.87 (-6.08 to +2.21)     | no difference |
| Accessibility faults (axe)        | +0.45 (+0.31 to +0.6)      | worse         |
| Contrast faults (axe)             | +0.45 (+0.31 to +0.6)      | worse         |
| Smallest side pressed             | -1.38 (-2.4 to -0.46)      | unclear       |
| Controls under 44 px (touch)      | -0.03 (-0.08 to 0)         | no difference |

\* main measure

## Flows that got worse (30)

| Flow              | Weight | Worse in                                                                                                                                                                 |
| ----------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| play-land         | 3      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| cast-creature     | 3      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| cast-keep-island  | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +606.67 at 1400x900, 1280x720; Accessibility faults (axe) +1; Contrast faults (axe) +1                             |
| cast-choose-lands | 2      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +722 at 1400x900, 1280x720, 390x844; New words to read +6; Accessibility faults (axe) +1; Contrast faults (axe) +1 |
| removal           | 3      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| burn-player       | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| steal             | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| two-colors        | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +719.33 at 1400x900, 1280x720, 390x844; Accessibility faults (axe) +1; Contrast faults (axe) +1                    |
| commander-cast    | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| modal-spell       | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| x-spell           | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| divide-damage     | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| kicker            | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| sacrifice-cost    | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| flashback         | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| scry-bottom       | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| search-land       | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| order-top         | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| may-trigger       | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| name-card         | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| loyalty           | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| equip             | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| to-combat         | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +736 at 1400x900, 1280x720, 390x844; Accessibility faults (axe) +1; Contrast faults (axe) +1                       |
| attack-all        | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +739.33 at 1400x900, 1280x720, 390x844                                                                             |
| attack-one        | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +740 at 1400x900, 1280x720, 390x844                                                                                |
| attack-split      | 2      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +654 at 1400x900, 1280x720, 390x844                                                                                |
| counter-spell     | 2      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| let-resolve       | 3      | Clicks +1 at 1400x900, 1280x720, 390x844; Expert time +767.67 at 1400x900, 1280x720, 390x844; Accessibility faults (axe) +1; Contrast faults (axe) +1                    |
| end-turn          | 3      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |
| discard-hand-size | 1      | Accessibility faults (axe) +1; Contrast faults (axe) +1                                                                                                                  |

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
| attack-split      | 2      | 1                | 1                  | 0       | 7.38 s      | –                 | –          | 4.3   |
| kicker            | 1      | 3                | 1.33               | 0.67    | 10.79 s     | –                 | –          | 4.2   |
| sacrifice-cost    | 1      | 3.33             | 1                  | 0.67    | 7.85 s      | –                 | –          | 4.02  |
| divide-damage     | 1      | 3                | 1                  | 0.67    | 10.02 s     | –                 | –          | 3.75  |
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

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2202       | 2202       | 2131       | 2131       | 2069      | 2069      | 0 (0 to 0)             | no difference |
| New words to read            | 20         | 20         | 20         | 20         | 17        | 17        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 12         | 12         | 12         | 12         | 2         | 2         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.02      | 0.02      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 103.6      | 95.2       | 88.1       | 92.3       | 33        | 69.2      | +10.67 (-8.4 to +36.2) | no difference |
| Accessibility faults (axe)   | 3          | 3          | 3          | 3          | 9         | 9         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)             | no difference |

### mulligan

This opening hand has no land. Take a new hand, keep that one, and give up a Forest for it. Fewest: 3 presses, 3 questions. Weight 2.

- A: button Mulligan → button Keep → hand Forest → button Confirm*
- B: button Mulligan → button Keep → hand Forest → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)               | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)               | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 7672       | 7672       | 7529       | 7529       | 6628      | 6628      | 0 (0 to 0)               | no difference |
| New words to read            | 108        | 108        | 108        | 108        | 69        | 69        | 0 (0 to 0)               | no difference |
| Boxes that moved             | 22         | 22         | 22         | 22         | 6         | 6         | 0 (0 to 0)               | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0.03       | 0.03       | 0.05       | 0.04       | 0.03      | 0.03      | 0 (-0.01 to 0)           | no difference |
| Click to first change (ms)   | 56.8       | 47.15      | 36.05      | 60.2       | 70.8      | 54.25     | -0.68 (-16.55 to +24.15) | no difference |
| Accessibility faults (axe)   | 3          | 3          | 3          | 3          | 9         | 9         | 0 (0 to 0)               | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)               | no difference |

### play-land

Play the Forest from your hand. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Forest
- B: hand Forest

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 2228       | 2228       | 2252       | 2252       | 1889      | 1889      | 0 (0 to 0)            | no difference |
| New words to read            | 49         | 49         | 46         | 46         | 19        | 19        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 14         | 14         | 10         | 10         | 1         | 2         | +0.33 (0 to +1)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0          | 0.01       | 0          | 0          | 0.11      | 0.11      | +0 (0 to +0.01)       | no difference |
| Click to first change (ms)   | 32.6       | 28.1       | 32.9       | 33.1       | 18        | 48.9      | +8.87 (-4.5 to +30.9) | no difference |
| Accessibility faults (axe)   | 10         | 11         | 10         | 11         | 6         | 7         | +1 (+1 to +1)         | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)         | worse         |
| Smallest side pressed (px)   | 91         | 91         | 71         | 71         | 85        | 85        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### cast-creature

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Grizzly Bears → button Pay for me → button Confirm*
- B: hand Grizzly Bears → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)              | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 5469       | 5469       | 5458       | 5458       | 4389      | 4389      | 0 (0 to 0)              | no difference |
| New words to read            | 127        | 127        | 125        | 125        | 111       | 112       | +0.33 (0 to +1)         | no difference |
| Boxes that moved             | 20         | 20         | 16         | 16         | 13        | 13        | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.46       | 0.46       | 0.44       | 0.44       | 0.23      | 0.23      | +0 (0 to +0.01)         | no difference |
| Click to first change (ms)   | 46.9       | 62.5       | 55.2       | 77         | 46.5      | 81.9      | +24.27 (+15.6 to +35.4) | no difference |
| Accessibility faults (axe)   | 9          | 10         | 10         | 11         | 6         | 7         | +1 (+1 to +1)           | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)           | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)              | no difference |

### cast-keep-island

Cast Hill Giant, but keep your Island untapped for later. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Hill Giant → button Pay for me → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → button Pay for me → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 5          | 4          | 5          | 4         | 5         | +1 (+1 to +1)          | worse         |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7823       | 8657       | 7742       | 8569       | 6275      | 6434      | +606.67 (+159 to +834) | worse         |
| New words to read            | 179        | 163        | 173        | 180        | 150       | 157       | -0.67 (-16 to +7)      | unclear       |
| Boxes that moved             | 39         | 27         | 31         | 42         | 16        | 18        | +0.33 (-12 to +11)     | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.47       | 0.47       | 0.49       | 0.59       | 0.26      | 0.27      | +0.03 (-0.01 to +0.09) | unclear       |
| Click to first change (ms)   | 56.8       | 97.4       | 52.2       | 51         | 53.2      | 39.8      | +8.67 (-13.4 to +40.6) | no difference |
| Accessibility faults (axe)   | 12         | 13         | 13         | 14         | 6         | 7         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 28         | 44         | 28         | 44        | 44        | -10.67 (-16 to 0)      | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### cast-choose-lands

Cast Hill Giant with your three Islands and one Mountain. Leave the other Mountains untapped. Fewest: 5 presses, 2 questions. Weight 2.

- A: hand Hill Giant → card Island #1 → card Island #2 → card Island #3 → card Mountain #1 → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → card Island #1 → card Island #2 → card Island #3 → card Mountain #1 → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 7          | 8          | 7          | 8          | 7         | 8         | +1 (+1 to +1)        | worse         |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 10196      | 11073      | 10150      | 11022      | 7682      | 8099      | +722 (+417 to +877)  | worse         |
| New words to read            | 185        | 190        | 179        | 184        | 131       | 139       | +6 (+5 to +8)        | worse         |
| Boxes that moved             | 34         | 28         | 34         | 34         | 13        | 16        | -1 (-6 to +3)        | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.48       | 0.5        | 0.48       | 0.45       | 0.23      | 0.24      | 0 (-0.03 to +0.02)   | no difference |
| Click to first change (ms)   | 28.3       | 25.5       | 38.7       | 43.3       | 41.5      | 38.1      | -0.53 (-3.4 to +4.6) | no difference |
| Accessibility faults (axe)   | 13         | 14         | 14         | 15         | 6         | 7         | +1 (+1 to +1)        | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)        | worse         |
| Smallest side pressed (px)   | 39         | 28         | 33         | 28         | 40        | 40        | -5.33 (-11 to 0)     | unclear       |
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
| New words to read            | 166        | 166        | 166        | 162        | 141       | 142       | -1 (-4 to +1)            | no difference |
| Boxes that moved             | 16         | 16         | 16         | 15         | 15        | 15        | -0.33 (-1 to 0)          | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 1.32       | 1.32       | 1.24       | 1.28       | 0.25      | 0.25      | +0.01 (0 to +0.03)       | no difference |
| Click to first change (ms)   | 39.95      | 96.35      | 54.3       | 59.25      | 74.25     | 61.6      | +16.23 (-12.65 to +56.4) | unclear       |
| Accessibility faults (axe)   | 11         | 12         | 11         | 12         | 7         | 8         | +1 (+1 to +1)            | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)            | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)               | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)               | no difference |

### burn-player

Deal 3 damage to Bo with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 1 → button Pay for me → button Confirm*
- B: hand Lightning Bolt → player 1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 7692       | 7692       | 7645       | 7645       | 6656      | 6656      | 0 (0 to 0)           | no difference |
| New words to read            | 122        | 122        | 121        | 121        | 103       | 103       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 19         | 19         | 15         | 15         | 9         | 9         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.44       | 0.44       | 0.44       | 0.44       | 0.13      | 0.13      | +0 (0 to +0.01)      | no difference |
| Click to first change (ms)   | 75.25      | 63.65      | 52.9       | 54.6       | 64.8      | 64.5      | -3.4 (-11.6 to +1.7) | no difference |
| Accessibility faults (axe)   | 8          | 9          | 9          | 10         | 6         | 7         | +1 (+1 to +1)        | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)        | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### steal

Steal Bo's 4/5 with Control Magic and pay for it with your lands. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Control Magic → card Earth Elemental @1 → button Pay for me → button Confirm*
- B: hand Control Magic → card Earth Elemental @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7582       | 7582       | 7621       | 7621       | 6527      | 6527      | 0 (0 to 0)             | no difference |
| New words to read            | 188        | 188        | 184        | 184        | 150       | 150       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 20         | 20         | 20         | 20         | 18        | 18        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 1.29       | 1.28       | 1.22       | 1.22       | 0.17      | 0.17      | 0 (-0.01 to +0)        | no difference |
| Click to first change (ms)   | 83.25      | 60.85      | 73.45      | 89.05      | 88.15     | 77.8      | -5.72 (-22.4 to +15.6) | no difference |
| Accessibility faults (axe)   | 15         | 16         | 15         | 16         | 9         | 10        | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 1          | 2          | 1          | 2          | 1         | 2         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### two-colors

Cast Serra Angel. You have plenty of lands. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Serra Angel → button Pay for me → button Confirm* → css [data-slot="primary-action"]
- B: hand Serra Angel → button Pay for me → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 5          | 4          | 5          | 4         | 5         | +1 (+1 to +1)          | worse         |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7818       | 8691       | 7756       | 8624       | 6293      | 6710      | +719.33 (+417 to +873) | worse         |
| New words to read            | 216        | 218        | 201        | 203        | 173       | 182       | +4.33 (+2 to +9)       | unclear       |
| Boxes that moved             | 31         | 31         | 31         | 29         | 18        | 20        | 0 (-2 to +2)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.56       | 0.54       | 0.6        | 0.57       | 0.19      | 0.21      | -0.01 (-0.03 to +0.01) | no difference |
| Click to first change (ms)   | 49.75      | 56.6       | 63.3       | 73.9       | 74.2      | 64.9      | +2.72 (-9.3 to +10.6)  | no difference |
| Accessibility faults (axe)   | 19         | 20         | 18         | 19         | 10        | 11        | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 2          | 3          | 1          | 2          | 2         | 3         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 28         | 44         | 28         | 44        | 44        | -10.67 (-16 to 0)      | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### commander-cast

Cast your commander, Giada, Font of Hope. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Giada → button Pay for me → button Confirm*
- B: hand Giada → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 5523       | 5523       | 5514       | 5514       | 4414      | 4414      | 0 (0 to 0)            | no difference |
| New words to read            | 162        | 161        | 132        | 133        | 150       | 149       | -0.33 (-1 to +1)      | no difference |
| Boxes that moved             | 12         | 12         | 29         | 52         | 14        | 14        | +7.67 (0 to +23)      | unclear       |
| Boxes moving by themselves   | 0          | 0          | 21         | 21         | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.41       | 0.42       | 3.62       | 4.48       | 0.23      | 0.23      | +0.29 (0 to +0.86)    | unclear       |
| Click to first change (ms)   | 67.8       | 97.4       | 47.4       | 64.9       | 93.2      | 89.6      | +14.5 (-3.6 to +29.6) | no difference |
| Accessibility faults (axe)   | 21         | 22         | 16         | 17         | 11        | 12        | +1 (+1 to +1)         | worse         |
| Contrast faults (axe)        | 3          | 4          | 0          | 1          | 2         | 3         | +1 (+1 to +1)         | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)            | no difference |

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
| New words to read            | 174        | 174        | 173        | 173        | 140       | 137       | -1 (-3 to 0)           | no difference |
| Boxes that moved             | 23         | 23         | 16         | 16         | 23        | 23        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.46       | 0.46       | 0.45       | 0.45       | 0.36      | 0.36      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 72.1       | 85.6       | 81.8       | 50         | 81.3      | 107.2     | +2.53 (-31.8 to +25.9) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 12         | 13         | 8         | 9         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 1          | 2          | 1          | 2          | 1         | 2         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### x-spell

Kill Bo's Centaur Courser with a Blaze for exactly 3. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Blaze → button More → button More → button More → button Choose 3 → card Centaur Courser @1 → button Pay for me → button Confirm*
- B: hand Blaze → button More → button More → button More → button Choose 3 → card Centaur Courser @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 8          | 8          | 8          | 8          | 8         | 8         | 0 (0 to 0)            | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 11216      | 11216      | 11262      | 11262      | 9444      | 9444      | 0 (0 to 0)            | no difference |
| New words to read            | 191        | 191        | 192        | 192        | 142       | 148       | +2 (0 to +6)          | unclear       |
| Boxes that moved             | 17         | 18         | 19         | 19         | 14        | 14        | +0.33 (0 to +1)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 1.21       | 1.21       | 1.14       | 1.14       | 0.37      | 0.3       | -0.02 (-0.07 to +0)   | unclear       |
| Click to first change (ms)   | 54.7       | 48.65      | 45.65      | 42.45      | 51.5      | 38.1      | -7.55 (-13.4 to -3.2) | no difference |
| Accessibility faults (axe)   | 13         | 14         | 13         | 14         | 6         | 7         | +1 (+1 to +1)         | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)         | worse         |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 27        | 27        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### divide-damage

Use Arc Lightning: 2 damage to Bo's Grizzly Bears and 1 to Bo's Llanowar Elves. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → button Confirm* → button Confirm* → button Pay for me → button Confirm*
- B: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → button Confirm* → button Confirm* → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 7          | 7          | 7          | 7          | 7         | 7         | 0 (0 to 0)             | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 10502      | 10502      | 10571      | 10571      | 8973      | 8973      | 0 (0 to 0)             | no difference |
| New words to read            | 241        | 241        | 239        | 239        | 216       | 216       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 25         | 24         | 24         | 24         | 30        | 30        | -0.33 (-1 to 0)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.57       | 0.57       | 0.52       | 0.52       | 0.98      | 0.95      | -0.01 (-0.02 to +0)    | no difference |
| Click to first change (ms)   | 62.9       | 43.6       | 46.3       | 30.9       | 56.4      | 48.1      | -14.33 (-19.3 to -8.3) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 11         | 12         | 7         | 8         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### kicker

Kill Bo's 4/4 Serra Angel with Burst Lightning. Pay the extra cost (kicker) so that it deals 4. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Burst Lightning → row Kicker → button Confirm* → card Serra Angel @1 → button Pay for me → button Confirm*
- B: hand Burst Lightning → row Kicker → button Confirm* → card Serra Angel @1 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 6          | 6          | 6          | 6          | 6         | 6         | 0 (0 to 0)           | no difference |
| Questions one after another  | 5          | 5          | 4          | 4          | 4         | 4         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 12257      | 12257      | 10955      | 10955      | 9154      | 9154      | 0 (0 to 0)           | no difference |
| New words to read            | 269        | 269        | 260        | 260        | 210       | 210       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 9          | 8          | 18         | 18         | 27        | 27        | -0.33 (-1 to 0)      | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.88       | 0.88       | 1.14       | 1.14       | 0.37      | 0.37      | 0 (0 to +0)          | no difference |
| Click to first change (ms)   | 52.5       | 54.65      | 50.05      | 53.35      | 62.35     | 60.55     | +1.22 (-1.8 to +3.3) | no difference |
| Accessibility faults (axe)   | 14         | 15         | 14         | 15         | 6         | 7         | +1 (+1 to +1)        | worse         |
| Contrast faults (axe)        | 2          | 3          | 2          | 3          | 0         | 1         | +1 (+1 to +1)        | worse         |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### sacrifice-cost

Cast Village Rites and sacrifice your Llanowar Elves for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Village Rites → card Llanowar Elves @0 → button Confirm* → button Pay for me → button Confirm*
- B: hand Village Rites → card Llanowar Elves @0 → button Confirm* → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 6         | 6         | 0 (0 to 0)          | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 8180       | 8180       | 8181       | 8181       | 7192      | 7192      | 0 (0 to 0)          | no difference |
| New words to read            | 186        | 186        | 181        | 181        | 174       | 174       | 0 (0 to 0)          | no difference |
| Boxes that moved             | 19         | 20         | 19         | 19         | 24        | 24        | +0.33 (0 to +1)     | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.53       | 0.53       | 0.52       | 0.52       | 0.37      | 0.37      | 0 (0 to +0)         | no difference |
| Click to first change (ms)   | 42.2       | 64.3       | 62.5       | 55.2       | 48.2      | 71.2      | +12.6 (-7.3 to +23) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 11         | 12         | 8         | 9         | +1 (+1 to +1)       | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)       | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)          | no difference |

### flashback

Cast Faithless Looting from your graveyard and throw away your two Mountains. Fewest: 4 presses, 2 questions. Weight 1.

- A: button Graveyard* @0 → card Faithless Looting → button Close → button Pay for me → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*
- B: button Graveyard* @0 → card Faithless Looting → button Close → button Pay for me → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 8          | 8          | 8          | 8          | 8         | 8         | 0 (0 to 0)             | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 3         | 3         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 12727      | 12727      | 12713      | 12713      | 10114     | 10114     | 0 (0 to 0)             | no difference |
| New words to read            | 265        | 266        | 269        | 261        | 249       | 248       | -2.67 (-8 to +1)       | unclear       |
| Boxes that moved             | 42         | 42         | 34         | 38         | 27        | 27        | +1.33 (0 to +4)        | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.49       | 0.49       | 0.46       | 0.46       | 0.29      | 0.32      | +0.01 (0 to +0.03)     | no difference |
| Click to first change (ms)   | 44.85      | 32.3       | 54.6       | 46.3       | 49.25     | 55.7      | -4.8 (-12.55 to +6.45) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 10         | 11         | 6         | 7         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 29        | 29        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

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
| New words to read            | 197        | 198        | 190        | 190        | 189       | 188       | 0 (-1 to +1)         | no difference |
| Boxes that moved             | 31         | 31         | 34         | 34         | 19        | 19        | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.47       | 0.47       | 0.5        | 0.5        | 0.21      | 0.21      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 53         | 37.8       | 53.3       | 52.6       | 52.3      | 57.7      | -3.5 (-15.2 to +5.4) | no difference |
| Accessibility faults (axe)   | 13         | 14         | 13         | 14         | 7         | 8         | +1 (+1 to +1)        | worse         |
| Contrast faults (axe)        | 1          | 2          | 0          | 1          | 1         | 2         | +1 (+1 to +1)        | worse         |
| Smallest side pressed (px)   | 24         | 24         | 24         | 24         | 32        | 32        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### search-land

Cast Rampant Growth and fetch a Swamp. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Rampant Growth → button Pay for me → button Confirm* → pick Swamp → button Confirm*
- B: hand Rampant Growth → button Pay for me → button Confirm* → pick Swamp → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A          | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------ | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)         | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)         | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)         | no difference |
| Expert time (ms)             | 8596       | 8596       | 8884       | 8884       | 7138      | 7138      | 0 (0 to 0)         | no difference |
| New words to read            | 257        | 257        | 255        | 255        | 230       | 230       | 0 (0 to 0)         | no difference |
| Boxes that moved             | 32         | 31         | 27         | 27         | 17        | 16        | -0.67 (-1 to 0)    | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Layout shift                 | 0.62       | 0.62       | 0.62       | 0.62       | 0.21      | 0.21      | 0 (0 to +0)        | no difference |
| Click to first change (ms)   | 47.3       | 46.7       | 61.8       | 56.9       | 76        | 60.5      | -7 (-15.5 to -0.6) | no difference |
| Accessibility faults (axe)   | 10         | 11         | 11         | 12         | 6         | 7         | +1 (+1 to +1)      | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)      | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)         | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)         | no difference |

### order-top

Cast Index and arrange the cards so that you draw Serra Angel next. Fewest: 3 presses, 2 questions. Weight 1.

- A: hand Index → button Pay for me → button Confirm* → button Move Serra Angel up → button Move Serra Angel up → button Move Serra Angel up → button Confirm*
- B: hand Index → button Pay for me → button Confirm* → button Move Serra Angel up → button Move Serra Angel up → button Move Serra Angel up → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 7          | 7          | 7          | 7          | 7         | 7         | 0 (0 to 0)           | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 10491      | 10491      | 11018      | 11018      | 8466      | 8463      | -1 (-3 to 0)         | no difference |
| New words to read            | 239        | 238        | 246        | 246        | 256       | 256       | -0.33 (-1 to 0)      | no difference |
| Boxes that moved             | 35         | 35         | 39         | 39         | 31        | 32        | +0.33 (0 to +1)      | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.47       | 0.47       | 0.48       | 0.47       | 0.25      | 0.25      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 36.1       | 41.3       | 31.9       | 33         | 48.4      | 47        | +1.63 (-1.4 to +5.2) | no difference |
| Accessibility faults (axe)   | 12         | 13         | 12         | 13         | 6         | 7         | +1 (+1 to +1)        | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)        | worse         |
| Smallest side pressed (px)   | 24         | 24         | 24         | 24         | 30        | 30        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### may-trigger

Cast Reclamation Sage and use it to destroy Bo's Bonesplitter. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Reclamation Sage → button Pay for me → button Confirm* → card Bonesplitter @1 → button Yes
- B: hand Reclamation Sage → button Pay for me → button Confirm* → card Bonesplitter @1 → button Yes

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 5          | 5          | 5          | 5          | 5         | 5         | 0 (0 to 0)            | no difference |
| Questions one after another  | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 9764       | 9764       | 9845       | 9845       | 8604      | 8604      | 0 (0 to 0)            | no difference |
| New words to read            | 204        | 204        | 201        | 201        | 161       | 161       | 0 (0 to 0)            | no difference |
| Boxes that moved             | 22         | 21         | 22         | 22         | 30        | 30        | -0.33 (-1 to 0)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.51       | 0.52       | 0.47       | 0.48       | 0.54      | 0.54      | +0 (0 to +0.01)       | no difference |
| Click to first change (ms)   | 70         | 70.4       | 74.4       | 63.5       | 74.8      | 88.9      | +1.2 (-10.9 to +14.1) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 11         | 12         | 7         | 8         | +1 (+1 to +1)         | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)         | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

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
| Layout shift                 | 0          | 0          | 0.05       | 0          | 0.12      | 0.12      | -0.01 (-0.04 to +0)    | no difference |
| Click to first change (ms)   | 106.8      | 100.1      | 126.8      | 164.4      | 67.8      | 78.55     | +13.88 (-6.7 to +37.6) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 11        | 11        | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 7         | 7         | 0 (0 to 0)             | no difference |

### replacement

Two of your cards want to change how many counters are added. Apply Hardened Scales first. Fewest: 1 presses, 1 questions. Weight 1.

- A: row Hardened Scales
- B: row Hardened Scales

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2167       | 2167       | 2138       | 2138       | 1844      | 1844      | 0 (0 to 0)             | no difference |
| New words to read            | 20         | 20         | 20         | 20         | 15        | 15        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 3          | 3          | 3          | 3          | 8         | 8         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0.13      | 0.13      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 53.1       | 76.5       | 87.4       | 72.2       | 98.7      | 58.4      | -10.7 (-40.3 to +23.4) | no difference |
| Accessibility faults (axe)   | 13         | 13         | 13         | 13         | 10        | 10        | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 152        | 152        | 152        | 152        | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### name-card

Cast Sorcerous Spyglass, look at Bo's hand and name Garruk Wildspeaker. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Sorcerous Spyglass → button Pay for me → button Confirm* → button Garruk Wildspeaker
- B: hand Sorcerous Spyglass → button Pay for me → button Confirm* → button Garruk Wildspeaker

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7599       | 7599       | 7589       | 7589       | 6478      | 6478      | 0 (0 to 0)             | no difference |
| New words to read            | 155        | 155        | 153        | 153        | 126       | 126       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 18         | 18         | 18         | 18         | 20        | 20        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.45       | 0.45       | 0.45       | 0.45       | 0.43      | 0.42      | 0 (-0.01 to 0)         | no difference |
| Click to first change (ms)   | 45.75      | 50.95      | 42.5       | 63.9       | 63.6      | 74.7      | +12.57 (+5.2 to +21.4) | no difference |
| Accessibility faults (axe)   | 8          | 9          | 8          | 9          | 4         | 5         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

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
| Boxes that moved             | 16         | 16         | 12         | 12         | 1         | 2         | +0.33 (0 to +1)        | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0.02       | 0.06       | 0.03      | 0.03      | +0.01 (0 to +0.04)     | no difference |
| Click to first change (ms)   | 38.85      | 28.55      | 59.55      | 38.95      | 44.05     | 36.15     | -12.93 (-20.6 to -7.9) | no difference |
| Accessibility faults (axe)   | 10         | 11         | 11         | 12         | 6         | 7         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 52         | 52         | 52         | 52         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### equip

Put Bonesplitter on your Centaur Courser. Fewest: 2 presses, 2 questions. Weight 2.

- A: card Bonesplitter @0 → card Centaur Courser @0 → button Pay for me → button Confirm*
- B: card Bonesplitter @0 → card Centaur Courser @0 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)             | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 7305       | 7305       | 7284       | 7284       | 6391      | 6391      | 0 (0 to 0)             | no difference |
| New words to read            | 168        | 168        | 163        | 163        | 142       | 142       | 0 (0 to 0)             | no difference |
| Boxes that moved             | 11         | 11         | 11         | 11         | 12        | 12        | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.84       | 0.84       | 0.8        | 0.78       | 0.08      | 0.08      | -0.01 (-0.02 to 0)     | no difference |
| Click to first change (ms)   | 54.95      | 50.3       | 42.5       | 47.65      | 41.75     | 57.35     | +5.37 (-4.65 to +15.6) | no difference |
| Accessibility faults (axe)   | 11         | 12         | 12         | 13         | 8         | 9         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### to-combat

Keep your cards for now. Move on to combat so that you can attack. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 2          | 1          | 2          | 1         | 2         | +1 (+1 to +1)          | worse         |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2405       | 3252       | 2358       | 3204       | 2065      | 2580      | +736 (+515 to +847)    | worse         |
| New words to read            | 23         | 9          | 23         | 9          | 18        | 27        | -6.33 (-14 to +9)      | unclear       |
| Boxes that moved             | 12         | 3          | 6          | 7          | 1         | 2         | -2.33 (-9 to +1)       | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.04       | 0          | 0.04       | 0.01       | 0.02      | 0.02      | -0.02 (-0.04 to +0)    | no difference |
| Click to first change (ms)   | 106.1      | 10.7       | 48.9       | 11.4       | 66.2      | 53.9      | -48.4 (-95.4 to -12.3) | unclear       |
| Accessibility faults (axe)   | 9          | 10         | 10         | 11         | 5         | 6         | +1 (+1 to +1)          | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)          | worse         |
| Smallest side pressed (px)   | 44         | 28         | 44         | 28         | 44        | 44        | -10.67 (-16 to 0)      | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### attack-all

Attack Bo with both of your creatures. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]
- B: button Attack with all|All → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 4          | 3          | 4          | 3         | 4         | +1 (+1 to +1)          | worse         |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5307       | 6135       | 5259       | 6087       | 4373      | 4935      | +739.33 (+562 to +828) | worse         |
| New words to read            | 54         | 39         | 54         | 39         | 49        | 37        | -14 (-15 to -12)       | better        |
| Boxes that moved             | 10         | 6          | 12         | 12         | 7         | 11        | 0 (-4 to +4)           | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.1        | 0.04       | 0.1        | 0.06       | 0.08      | 0.08      | -0.03 (-0.06 to +0.01) | unclear       |
| Click to first change (ms)   | 70         | 43.7       | 87.7       | 29.75      | 49.8      | 40.8      | -31.08 (-57.95 to -9)  | unclear       |
| Accessibility faults (axe)   | 10         | 10         | 10         | 10         | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 4          | 4          | 3          | 3          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 28         | 32         | 28         | 38        | 38        | -2.67 (-4 to 0)        | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### attack-one

Attack Bo with Centaur Courser only. Keep the others home. Fewest: 2 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 3          | 4          | 3          | 4          | 3         | 4         | +1 (+1 to +1)          | worse         |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 5125       | 5954       | 5125       | 5954       | 4399      | 4961      | +740 (+562 to +829)    | worse         |
| New words to read            | 74         | 64         | 74         | 64         | 69        | 79        | -3.33 (-10 to +10)     | unclear       |
| Boxes that moved             | 8          | 4          | 17         | 21         | 5         | 7         | +0.67 (-4 to +4)       | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.02       | 0.02       | 0.04       | 0.05       | 0.06      | 0.06      | +0.01 (+0 to +0.01)    | no difference |
| Click to first change (ms)   | 47.4       | 65.15      | 59.4       | 56.9       | 42        | 56.7      | +9.98 (-2.5 to +17.75) | no difference |
| Accessibility faults (axe)   | 11         | 11         | 11         | 11         | 8         | 8         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 4          | 4          | 3          | 3          | 2         | 2         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 28         | 32         | 28         | 44        | 44        | -2.67 (-4 to 0)        | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)             | no difference |

### attack-split

Attack Bo with Centaur Courser and Di with Grizzly Bears. Fewest: 5 presses, 1 questions. Weight 2.

- A: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 6          | 7          | 6          | 7          | 6         | 7         | +1 (+1 to +1)           | worse         |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 7603       | 8364       | 7729       | 8350       | 6801      | 7381      | +654 (+580 to +761)     | worse         |
| New words to read            | 143        | 126        | 123        | 137        | 139       | 149       | +2.33 (-17 to +14)      | unclear       |
| Boxes that moved             | 19         | 17         | 55         | 84         | 22        | 28        | +11 (-2 to +29)         | unclear       |
| Boxes moving by themselves   | 0          | 0          | 18         | 18         | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.14       | 0.08       | 8.18       | 10.62      | 0.12      | 0.14      | +0.8 (-0.07 to +2.44)   | unclear       |
| Click to first change (ms)   | 78.15      | 92.5       | 58.3       | 39.2       | 74.1      | 70.7      | -2.72 (-19.1 to +14.35) | no difference |
| Accessibility faults (axe)   | 20         | 20         | 18         | 16         | 9         | 9         | -0.67 (-2 to 0)         | unclear       |
| Contrast faults (axe)        | 8          | 8          | 5          | 4          | 2         | 2         | -0.33 (-1 to 0)         | unclear       |
| Smallest side pressed (px)   | 32         | 28         | 32         | 28         | 44        | 44        | -2.67 (-4 to 0)         | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)              | no difference |

### attack-none

Don't attack this turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No attack|No attacks|None|Attack with nothing
- B: button No attack|No attacks|None|Attack with nothing

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 2473       | 2473       | 2424       | 2424       | 2051      | 2051      | 0 (0 to 0)              | no difference |
| New words to read            | 17         | 17         | 17         | 17         | 15        | 15        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 9          | 9          | 10         | 10         | 1         | 1         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.04       | 0.04       | 0.02      | 0.02      | +0 (0 to +0)            | no difference |
| Click to first change (ms)   | 68         | 68.6       | 60.5       | 43.8       | 31.5      | 91.2      | +14.53 (-16.7 to +59.7) | unclear       |
| Accessibility faults (axe)   | 12         | 12         | 12         | 12         | 7         | 7         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 6          | 6          | 5          | 5          | 2         | 2         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)              | no difference |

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
| Layout shift                 | 0.05       | 0.05       | 0.1        | 0.1        | 0.17      | 0.17      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 118        | 99.3       | 79.95      | 133.15     | 94.15     | 65.85     | +2.07 (-28.3 to +53.2) | unclear       |
| Accessibility faults (axe)   | 8          | 8          | 9          | 9          | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)             | no difference |

### block-choose

Two creatures attack you. Block Bo's Goblin Piker with your Centaur Courser and let the other through. Fewest: 3 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*
- B: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A          | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------ | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)         | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)         | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Expert time (ms)             | 3837       | 3837       | 3822       | 3822       | 3154      | 3154      | 0 (0 to 0)         | no difference |
| New words to read            | 106        | 106        | 102        | 102        | 98        | 98        | 0 (0 to 0)         | no difference |
| Boxes that moved             | 11         | 11         | 11         | 11         | 12        | 12        | 0 (0 to 0)         | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Layout shift                 | 0.13       | 0.13       | 0.13       | 0.13       | 0.2       | 0.2       | +0 (0 to +0)       | no difference |
| Click to first change (ms)   | 63.1       | 58.1       | 52         | 66.3       | 54.6      | 64.8      | +6.5 (-5 to +14.3) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 9          | 9          | 7         | 7         | 0 (0 to 0)         | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)         | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)         | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)         | no difference |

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
| Boxes that moved             | 6          | 6          | 10         | 10         | 4         | 6         | +0.67 (0 to +2)       | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.02       | 0.01       | 0.1        | 0.1        | 0.01      | 0.01      | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 81.3       | 82.4       | 65.3       | 52         | 70.2      | 61.2      | -7.07 (-13.3 to +1.1) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 8          | 8          | 7         | 7         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### block-none

Don't block. Take the damage. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No blocks|No block
- B: button No blocks|No block

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2448       | 2448       | 2392       | 2392       | 2044      | 2044      | 0 (0 to 0)           | no difference |
| New words to read            | 41         | 41         | 37         | 37         | 35        | 35        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 3          | 3          | 3          | 3          | 4         | 4         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.05       | 0.05       | 0.05       | 0.05       | 0.04      | 0.04      | 0 (0 to +0)          | no difference |
| Click to first change (ms)   | 76.1       | 129.7      | 60.5       | 83.3       | 117.1     | 65.1      | +8.13 (-52 to +53.6) | unclear       |
| Accessibility faults (axe)   | 7          | 7          | 7          | 7          | 6         | 6         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### trample-damage

Your 6/6 with trample is blocked by a 3/3 and a 2/2. Kill both and give Bo the rest of the damage. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Confirm*
- B: button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2410       | 2410       | 2392       | 2392       | 2114      | 2114      | 0 (0 to 0)             | no difference |
| New words to read            | 55         | 55         | 55         | 55         | 30        | 30        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 11         | 11         | 9          | 9          | 6         | 6         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.03       | 0.03       | 0.24      | 0.26      | +0.01 (0 to +0.02)     | no difference |
| Click to first change (ms)   | 55.4       | 68.6       | 70.6       | 78.9       | 83.9      | 107.2     | +14.93 (+8.3 to +23.3) | no difference |
| Accessibility faults (axe)   | 8          | 8          | 8          | 8          | 6         | 6         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 34        | 34        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 10        | 10        | 0 (0 to 0)             | no difference |

### combat-trick

Your Grizzly Bears are blocked by a 3/3. Save them with Giant Growth. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Giant Growth → card Grizzly Bears @0 → button Pay for me → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @0 → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)            | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 7401       | 7401       | 7396       | 7396       | 6394      | 6394      | 0 (0 to 0)            | no difference |
| New words to read            | 154        | 154        | 154        | 154        | 112       | 109       | -1 (-3 to 0)          | no difference |
| Boxes that moved             | 18         | 18         | 19         | 19         | 13        | 13        | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.96       | 0.97       | 0.93       | 1.32       | 0.3       | 0.3       | +0.13 (0 to +0.39)    | unclear       |
| Click to first change (ms)   | 66.85      | 61.45      | 46.3       | 45.95      | 57.05     | 51.35     | -3.82 (-5.7 to -0.35) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 11         | 11         | 6         | 6         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

### counter-spell

Bo casts Hill Giant. Stop it with Counterspell. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Counterspell → pick Hill Giant → button Pay for me → button Confirm*
- B: hand Counterspell → pick Hill Giant → button Pay for me → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 4          | 4          | 4          | 4          | 4         | 4         | 0 (0 to 0)              | no difference |
| Questions one after another  | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 7459       | 7459       | 7447       | 7447       | 6479      | 6479      | 0 (0 to 0)              | no difference |
| New words to read            | 141        | 141        | 135        | 137        | 121       | 120       | +0.33 (-1 to +2)        | no difference |
| Boxes that moved             | 14         | 14         | 14         | 14         | 24        | 24        | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.45       | 0.45       | 0.45       | 0.44       | 0.39      | 0.39      | 0 (-0.01 to +0.01)      | no difference |
| Click to first change (ms)   | 52.45      | 59.25      | 55.15      | 41.85      | 40.5      | 59.75     | +4.25 (-13.3 to +19.25) | no difference |
| Accessibility faults (axe)   | 10         | 11         | 10         | 11         | 6         | 7         | +1 (+1 to +1)           | worse         |
| Contrast faults (axe)        | 1          | 2          | 0          | 1          | 1         | 2         | +1 (+1 to +1)           | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 5         | 5         | 0 (0 to 0)              | no difference |

### let-resolve

Bo casts Hill Giant. You don't mind. Let it happen. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"] → css [data-slot="primary-action"]

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A                | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------------ | ------------- |
| Clicks                       | 1          | 2          | 1          | 2          | 1         | 2         | +1 (+1 to +1)            | worse         |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)               | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Expert time (ms)             | 2410       | 3293       | 2364       | 3246       | 2065      | 2603      | +767.67 (+538 to +883)   | worse         |
| New words to read            | 27         | 9          | 23         | 9          | 28        | 22        | -12.67 (-18 to -6)       | better        |
| Boxes that moved             | 9          | 3          | 9          | 6          | 5         | 7         | -2.33 (-6 to +2)         | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0.01       | 0          | 0          | 0          | 0.14      | 0.14      | 0 (-0.01 to +0)          | no difference |
| Click to first change (ms)   | 37.8       | 3.4        | 41.1       | 6.7        | 25.4      | 12.25     | -27.32 (-34.4 to -13.15) | no difference |
| Accessibility faults (axe)   | 10         | 11         | 10         | 11         | 6         | 7         | +1 (+1 to +1)            | worse         |
| Contrast faults (axe)        | 1          | 2          | 0          | 1          | 1         | 2         | +1 (+1 to +1)            | worse         |
| Smallest side pressed (px)   | 44         | 28         | 44         | 28         | 44        | 44        | -10.67 (-16 to 0)        | unclear       |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 5         | -1 (-1 to -1)            | better        |

### end-turn

Keep your cards. End your turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button End turn*
- B: button End turn*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)          | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 2         | 2         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 2366       | 2370       | 2310       | 2314       | 3987      | 3976      | -1 (-11 to +4)      | no difference |
| New words to read            | 22         | 22         | 18         | 18         | 28        | 28        | 0 (0 to 0)          | no difference |
| Boxes that moved             | 14         | 14         | 10         | 10         | 2         | 3         | +0.33 (0 to +1)     | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.08       | 0.08       | 0.07       | 0.07       | 0.07      | 0.07      | +0 (+0 to +0)       | no difference |
| Click to first change (ms)   | 15         | 23.8       | 28.1       | 24.9       | 75.55     | 51.55     | -6.13 (-24 to +8.8) | no difference |
| Accessibility faults (axe)   | 9          | 10         | 10         | 11         | 5         | 6         | +1 (+1 to +1)       | worse         |
| Contrast faults (axe)        | 0          | 1          | 0          | 1          | 0         | 1         | +1 (+1 to +1)       | worse         |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)          | no difference |

### discard-hand-size

End your turn. You have one card too many: throw away a Forest. Fewest: 2 presses, 2 questions. Weight 1.

- A: button End turn* → hand Forest → button Confirm*
- B: button End turn* → hand Forest → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 4         | 4         | 0 (0 to 0)            | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 3         | 3         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 5735       | 5744       | 5676       | 5687       | 6555      | 6518      | -5.67 (-37 to +11)    | no difference |
| New words to read            | 71         | 71         | 69         | 68         | 64        | 64        | -0.33 (-1 to 0)       | no difference |
| Boxes that moved             | 29         | 29         | 29         | 29         | 2         | 2         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.03       | 0.03       | 0.04       | 0.02       | 0.04      | 0.03      | -0.01 (-0.02 to 0)    | no difference |
| Click to first change (ms)   | 37.1       | 49.4       | 60.3       | 24.6       | 41.65     | 44.65     | -6.8 (-35.7 to +12.3) | no difference |
| Accessibility faults (axe)   | 16         | 17         | 12         | 13         | 10        | 11        | +1 (+1 to +1)         | worse         |
| Contrast faults (axe)        | 3          | 4          | 0          | 1          | 0         | 1         | +1 (+1 to +1)         | worse         |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)            | no difference |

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
| Layout shift                 | 0          | 0          | 0          | 0          | 0.11      | 0.11      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 104.7      | 175.1      | 83.5       | 79.7       | 149.6     | 76        | -2.33 (-73.6 to +70.4) | unclear       |
| Accessibility faults (axe)   | 9          | 9          | 10         | 10         | 5         | 5         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 40         | 40         | 40         | 40         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)             | no difference |

### reroll-die

You rolled a die. Keep what you rolled. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Keep the results
- B: button Keep the results

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A              | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ---------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)             | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Expert time (ms)             | 2436       | 2436       | 2412       | 2412       | 2069      | 2069      | 0 (0 to 0)             | no difference |
| New words to read            | 21         | 21         | 21         | 21         | 17        | 17        | 0 (0 to 0)             | no difference |
| Boxes that moved             | 4          | 4          | 4          | 4          | 0         | 0         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.12       | 0.12       | 0.11       | 0.11       | 0.02      | 0.02      | +0 (0 to +0)           | no difference |
| Click to first change (ms)   | 177.3      | 120.1      | 89.4       | 133.9      | 51.5      | 88.7      | +8.17 (-57.2 to +44.5) | unclear       |
| Accessibility faults (axe)   | 11         | 11         | 12         | 12         | 7         | 7         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 6         | 6         | 0 (0 to 0)             | no difference |

### block-piles

Bo hides who attacks. Put Centaur Courser in the first pile and Silvercoat Lion in the second. Fewest: 3 presses, 1 questions. Weight 1.

- A: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*
- B: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 3923       | 3923       | 3850       | 3850       | 3229      | 3229      | 0 (0 to 0)            | no difference |
| New words to read            | 60         | 60         | 56         | 56         | 55        | 55        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 10         | 10         | 13         | 13         | 4         | 4         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.2        | 0.2        | 0.23       | 0.19       | 0.27      | 0.29      | 0 (-0.03 to +0.03)    | no difference |
| Click to first change (ms)   | 66.7       | 33.8       | 42.1       | 33.1       | 25.2      | 41.3      | -8.6 (-32.9 to +16.1) | no difference |
| Accessibility faults (axe)   | 10         | 10         | 9          | 9          | 7         | 7         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 40        | 40        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 10        | 10        | 0 (0 to 0)            | no difference |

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
| Layout shift                 | 0.16       | 0.16       | 0.14       | 0.14       | 0.12      | 0.12      | +0 (0 to +0)             | no difference |
| Click to first change (ms)   | 73.65      | 41.15      | 49         | 43.05      | 73.6      | 30.25     | -27.27 (-43.35 to -5.95) | no difference |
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
| New words to read            | 399        | 399        | 340        | 340        | 190       | 190       | 0 (0 to 0)           | no difference |
| Boxes that moved             | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.01       | 0.01       | 0          | 0.01       | 0.01      | 0.01      | +0 (0 to +0.01)      | no difference |
| Click to first change (ms)   | 33.5       | 16.55      | 22.85      | 19.85      | 22        | 13.05     | -9.63 (-16.95 to -3) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)           | no difference |

### join-listed

Join Cy's game. Fewest: 3 presses, 2 questions. Weight 3.

- A: button Join Cy's game* → css [role="dialog"] input → button Join game
- B: button Join Cy's game* → css [role="dialog"] input → button Join game

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A             | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | --------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)            | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)            | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)            | no difference |
| Expert time (ms)             | 7350       | 7350       | 7382       | 7382       | 6719      | 6719      | 0 (0 to 0)            | no difference |
| New words to read            | 33         | 33         | 31         | 31         | 63        | 63        | 0 (0 to 0)            | no difference |
| Boxes that moved             | 5          | 5          | 2          | 2          | 6         | 6         | 0 (0 to 0)            | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Layout shift                 | 0.04       | 0.04       | 0.04       | 0.04       | 0.07      | 0.07      | 0 (0 to 0)            | no difference |
| Click to first change (ms)   | 90.7       | 65.6       | 48.5       | 52.6       | 54.8      | 62.7      | -4.37 (-25.1 to +7.9) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)            | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)            | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)            | no difference |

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
| New words to read            | 27         | 27         | 64         | 15         | 28        | 28        | -16.33 (-49 to 0)      | unclear       |
| Boxes that moved             | 6          | 6          | 3          | 0          | 0         | 0         | -1 (-3 to 0)           | unclear       |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 34.5       | 30.7       | 60.1       | 28.2       | –         | –         | -17.85 (-31.9 to -3.8) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### first-lesson

You are new here. Start the first lesson. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Start
- B: button Start

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)          | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)          | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 2474       | 2474       | 2457       | 2457       | 2013      | 2013      | 0 (0 to 0)          | no difference |
| New words to read            | 108        | 2          | 1          | 1          | 1         | 74        | -11 (-106 to +73)   | unclear       |
| Boxes that moved             | 0          | 0          | 1          | 1          | 1         | 0         | -0.33 (-1 to 0)     | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.01       | 0          | 0          | 0          | 0.01      | 0.03      | +0 (-0.01 to +0.02) | no difference |
| Click to first change (ms)   | 13.6       | 17.7       | 15.2       | 18.5       | 21.9      | 14.2      | -0.1 (-7.7 to +4.1) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)          | no difference |

### lobby-ready

You have your deck. Tell the others you are ready to start. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Ready
- B: button Ready

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2326       | 2326       | 2269       | 2269       | 2059      | 2059      | 0 (0 to 0)           | no difference |
| New words to read            | 30         | 30         | 25         | 25         | 13        | 13        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 2         | 2         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.01      | 0.01      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 48.4       | 90.5       | 41.9       | 32.2       | 40.7      | 31.4      | +7.7 (-9.7 to +42.1) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 44         | 44         | 44         | 44         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)           | no difference |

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
| Boxes that moved             | 1          | 1          | 1          | 1          | 5         | 4         | -0.33 (-1 to 0)          | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)               | no difference |
| Click to first change (ms)   | 37.4       | 29.3       | 43         | 35.25      | 93.3      | 61.35     | -15.93 (-31.95 to -7.75) | no difference |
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
| Boxes that moved             | 3          | 3          | 2          | 2          | 2         | 2         | 0 (0 to 0)             | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Layout shift                 | 0.01       | 0.01       | 0.01       | 0.01       | 0.03      | 0.03      | 0 (0 to 0)             | no difference |
| Click to first change (ms)   | 85.1       | 98.7       | 105.4      | 99.8       | 90.8      | 116.5     | +11.23 (-5.6 to +25.7) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)             | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)             | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 0         | 0         | 0 (0 to 0)             | no difference |

### precon-play

Play the ready-made deck Arcane Wizardry. Fewest: 3 presses, 2 questions. Weight 2.

- A: button Play Arcane Wizardry → css [role="dialog"] input → css [role="dialog"] button:text-is("Play")
- B: button Play Arcane Wizardry → css [role="dialog"] input → css [role="dialog"] button:text-is("Play")

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 3          | 3          | 3          | 3          | 3         | 3         | 0 (0 to 0)           | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)           | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 7876       | 7876       | 7852       | 7852       | 6700      | 6700      | 0 (0 to 0)           | no difference |
| New words to read            | 104        | 122        | 128        | 128        | 94        | 111       | +11.67 (0 to +18)    | unclear       |
| Boxes that moved             | 19         | 17         | 4          | 4          | 0         | 0         | -0.67 (-2 to 0)      | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 63.4       | 67         | 67.4       | 91.4       | 103.6     | 53.3      | -7.57 (-50.3 to +24) | unclear       |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)           | no difference |

### precon-find

Find the ready-made deck Entropic Uprising by its name. Fewest: 1 presses, 1 questions. Weight 1.

- A: css main input
- B: css main input

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A           | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)          | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)          | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Expert time (ms)             | 5485       | 5485       | 5465       | 5465       | 4965      | 4965      | 0 (0 to 0)          | no difference |
| New words to read            | 10         | 10         | 11         | 11         | 13        | 13        | 0 (0 to 0)          | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Layout shift                 | 0.17       | 0.17       | 0.18       | 0.18       | 0.51      | 0.51      | 0 (0 to 0)          | no difference |
| Click to first change (ms)   | 11.5       | 9.9        | 14.3       | 12.5       | 11.3      | 11.4      | -1.1 (-1.8 to +0.1) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)          | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)          | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 3         | 3         | 0 (0 to 0)          | no difference |

### deck-edit

Change the cards of your deck Mono-Red Burn. Fewest: 1 presses, 1 questions. Weight 2.

- A: link Edit Mono-Red Burn
- B: link Edit Mono-Red Burn

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2772       | 2772       | 2731       | 2731       | 2413      | 2413      | 0 (0 to 0)           | no difference |
| New words to read            | 24         | 24         | 24         | 24         | 24        | 24        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 22.3       | 13.4       | 35.8       | 10.8       | 78.1      | 61.1      | -16.97 (-25 to -8.9) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 7          | 7          | 32         | 32         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### deck-delete

Get rid of your deck Kitchen Table Elves. Fewest: 2 presses, 2 questions. Weight 1.

- A: button Delete Kitchen Table Elves → button Delete deck
- B: button Delete Kitchen Table Elves → button Delete deck

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)              | no difference |
| Questions one after another  | 2          | 2          | 2          | 2          | 2         | 2         | 0 (0 to 0)              | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 4779       | 4779       | 4782       | 4782       | 3953      | 3953      | 0 (0 to 0)              | no difference |
| New words to read            | 44         | 44         | 43         | 43         | 80        | 80        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 15         | 15         | 7          | 7          | 18        | 18        | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.05       | 0.05       | 0.05       | 0.05       | 0.26      | 0.26      | +0 (0 to +0)            | no difference |
| Click to first change (ms)   | 51.6       | 56.25      | 43.65      | 43.45      | 76.55     | 41.5      | -10.2 (-35.05 to +4.65) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)              | no difference |

### deck-import

You have copied a deck list from another site. Open the place where you paste it. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Import deck
- B: button Import deck

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2460       | 2460       | 2442       | 2442       | 1946      | 1946      | 0 (0 to 0)           | no difference |
| New words to read            | 71         | 71         | 71         | 71         | 71        | 71        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 59.1       | 56.3       | 54.8       | 73.6       | 76.6      | 69        | +2.8 (-7.6 to +18.8) | no difference |
| Accessibility faults (axe)   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 4         | 4         | 0 (0 to 0)           | no difference |

### builder-add

Add the card Delver of Secrets to this deck. Fewest: 2 presses, 2 questions. Weight 3.

- A: css input[placeholder^="Search by name"] → button Add Delver of Secrets*
- B: css input[placeholder^="Search by name"] → button Add Delver of Secrets*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A               | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | ----------------------- | ------------- |
| Clicks                       | 2          | 2          | 2          | 2          | 3         | 3         | 0 (0 to 0)              | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)              | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Expert time (ms)             | 5756       | 5756       | 5725       | 5725       | 5762      | 5762      | 0 (0 to 0)              | no difference |
| New words to read            | 64         | 64         | 57         | 57         | 60        | 60        | 0 (0 to 0)              | no difference |
| Boxes that moved             | 17         | 17         | 1          | 1          | 0         | 0         | 0 (0 to 0)              | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0.17       | 0.17       | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Click to first change (ms)   | 79.15      | 74.1       | 127        | 72.05      | 122       | 133.7     | -16.1 (-54.95 to +11.7) | unclear       |
| Accessibility faults (axe)   | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 36         | 36         | 36         | 36         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 2         | 2         | 0 (0 to 0)              | no difference |

### builder-stats

See how the mana costs of this deck are spread. Fewest: 1 presses, 1 questions. Weight 1.

- A: tab Stats*
- B: tab Stats*

| Measure                      | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A            | Verdict       |
| ---------------------------- | ---------- | ---------- | ---------- | ---------- | --------- | --------- | -------------------- | ------------- |
| Clicks                       | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Questions one after another  | 1          | 1          | 1          | 1          | 1         | 1         | 0 (0 to 0)           | no difference |
| Windows opened               | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Expert time (ms)             | 2314       | 2314       | 2198       | 2198       | 1797      | 1797      | 0 (0 to 0)           | no difference |
| New words to read            | 36         | 36         | 33         | 33         | 20        | 20        | 0 (0 to 0)           | no difference |
| Boxes that moved             | 0          | 0          | 0          | 0          | 1         | 1         | 0 (0 to 0)           | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Layout shift                 | 0.27       | 0.27       | 0.28       | 0.28       | 0.49      | 0.49      | 0 (0 to 0)           | no difference |
| Click to first change (ms)   | 137        | 132.9      | 301.3      | 212.3      | 178.7     | 264.8     | -2.33 (-89 to +86.1) | unclear       |
| Accessibility faults (axe)   | 1          | 1          | 1          | 1          | 0         | 0         | 0 (0 to 0)           | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)           | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)           | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 2         | 2         | 0 (0 to 0)           | no difference |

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
| Boxes that moved             | 0          | 0          | 0          | 0          | 0         | 1         | +0.33 (0 to +1)         | no difference |
| Boxes moving by themselves   | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Layout shift                 | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Click to first change (ms)   | 211.2      | 175        | 163.9      | 214.4      | 104       | 162.2     | +24.17 (-36.2 to +58.2) | unclear       |
| Accessibility faults (axe)   | 107        | 107        | 65         | 65         | 25        | 25        | 0 (0 to 0)              | no difference |
| Contrast faults (axe)        | 0          | 0          | 0          | 0          | 0         | 0         | 0 (0 to 0)              | no difference |
| Smallest side pressed (px)   | 32         | 32         | 32         | 32         | 44        | 44        | 0 (0 to 0)              | no difference |
| Controls under 44 px (touch) | –          | –          | –          | –          | 13        | 13        | 0 (0 to 0)              | no difference |
