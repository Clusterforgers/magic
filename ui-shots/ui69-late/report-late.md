# origin/stage-v230 against HEAD

- A: `origin/stage-v230` (49a2c15e, 2026-12-26)
- B: `HEAD` (a298473c, 2026-12-26)
- 8 flows at 1400x900, 1280x720, 390x844, 1 plays each; **partial run**

**B is better than A.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict |
| --- | --- | --- |
| Clicks * | -4.84 (-8.54 to -1.47) | better |
| Questions one after another * | -2.49 (-5.9 to 0) | unclear |
| Windows opened * | 0 (0 to 0) | no difference |
| Expert time * | -5936.78 (-11139.18 to -1170.87) | better |
| New words to read | -51.59 (-94.76 to -13.71) | better |
| Boxes that moved | -12.37 (-34.37 to +8.79) | unclear |
| Boxes moving by themselves | 0 (0 to 0) | no difference |
| Layout shift | -0.03 (-0.08 to +0.02) | unclear |
| Frames over 50 ms | -2.14 (-4.37 to -0.02) | better |
| Click to first change | +11.57 (+1.32 to +20.6) | unclear |
| Accessibility faults (axe) | -2.35 (-5.78 to 0) | unclear |
| Contrast faults (axe) | +0.04 (0 to +0.13) | no difference |
| Smallest side pressed | +3.18 (-0.96 to +8.11) | unclear |
| Controls under 44 px (touch) | -0.29 (-0.6 to 0) | unclear |

\* main measure

## Flows that got worse (2)

| Flow | Weight | Worse in |
| --- | --- | --- |
| late-equip-token | 2 | Clicks +0.33 at 390x844; Questions one after another +0.33 at 390x844; Expert time +516.67 at 390x844 |
| late-block | 2 | Layout shift +0.11 |

## Worst flows of A

Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.

| Flow | Weight | Presses too many | Questions too many | Windows | Expert time | First click right | Understood | Score |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| late-wipe | 2 | 13 | 14 | 0.33 | 28.42 s | – | – | 58.6 |
| late-yes | 3 | 9 | 4.33 | 0 | 14.37 s | – | – | 39.15 |
| late-attack | 2 | 11 | 0 | 0 | 14.46 s | – | – | 17.6 |
| late-stack | 2 | 3 | 3 | 0.67 | 9.93 s | – | – | 12.9 |
| late-equip-token | 2 | 2 | 2 | 0.67 | 8.46 s | – | – | 8.6 |
| two-studies | 2 | 1 | 1 | 0 | 3.82 s | – | – | 4.3 |
| late-upkeep | 2 | 0.67 | 0 | 0.33 | 3.75 s | – | – | 1.07 |
| late-block | 2 | 0 | 0 | 0 | 7.77 s | – | – | 0 |

## Each flow

### two-studies

You have two Rhystic Studies and Bo casts Craw Wurm without paying for them. Draw both cards. Fewest: 1 presses, 1 questions. Weight 2.

- A: css [data-answer=yes] → css [data-answer=yes]
- B: css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3938 | 2389 | 3915 | 2363 | 3619 | 2069 | -1550.33 (-1552 to -1549) | better |
| New words to read | 38 | 24 | 31 | 21 | 32 | 23 | -11 (-14 to -9) | better |
| Boxes that moved | 16 | 8 | 16 | 8 | 8 | 6 | -6 (-8 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.05 | 0.09 | 0.06 | 0.57 | 0.5 | -0.04 (-0.07 to -0.01) | unclear |
| Frames over 50 ms | 4 | 5 | 7 | 3 | 1 | 2 | -0.67 (-4 to +1) | unclear |
| Click to first change (ms) | 29.95 | 114.3 | 40.6 | 29.5 | 14.65 | 15.4 | +24.67 (-11.1 to +84.35) | unclear |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 2 | -1 (-1 to -1) | better |

### late-equip-token

Put Skullclamp on one of your Goblin tokens that has already attacked (a tapped one). Fewest: 2 presses, 2 questions. Weight 2.

- A: card Skullclamp @0 → css [data-seat-area="0"] button[data-object-id][data-tapped][aria-label^="Goblin,"] → button Confirm* → css [data-slot="primary-action"]
- B: card Skullclamp @0 → css [data-seat-area="0"] button[data-object-id][data-tapped][aria-label^="Goblin,"] → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 5 | +0.33 (0 to +1) | unclear |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 5 | +0.33 (0 to +1) | unclear |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8641 | 8641 | 8649 | 8649 | 8086 | 9636 | +516.67 (0 to +1550) | unclear |
| New words to read | 136 | 136 | 133 | 133 | 134 | 154 | +6.67 (0 to +20) | unclear |
| Boxes that moved | 37 | 37 | 50 | 50 | 57 | 64 | +2.33 (0 to +7) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.13 | 0.13 | 0.31 | 0.31 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 8 | 8 | 6 | 8 | 9 | 9 | +0.67 (0 to +2) | no difference |
| Click to first change (ms) | 55.2 | 50.9 | 60.2 | 45.6 | 46.4 | 43.9 | -7.13 (-14.6 to -2.5) | no difference |
| Accessibility faults (axe) | 52 | 52 | 50 | 50 | 15 | 15 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-upkeep

Eight of your cards trigger at once. Let Phyrexian Arena happen first; the rest may keep their order. Fewest: 2 presses, 1 questions. Weight 2.

- A: css button[data-entry="5"][data-move="up"] → css button[data-entry="5"][data-move="up"] → button Confirm*
- B: css button[data-entry="5"][data-move="up"] → css button[data-entry="5"][data-move="up"] → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4312 | 4312 | 4221 | 4221 | 2728 | 2728 | 0 (0 to 0) | no difference |
| New words to read | 33 | 33 | 33 | 25 | 34 | 39 | -1 (-8 to +5) | unclear |
| Boxes that moved | 27 | 27 | 25 | 26 | 5 | 5 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.21 | 0.21 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 1 | 5 | 8 | +1 (0 to +3) | unclear |
| Click to first change (ms) | 26.8 | 30.2 | 18 | 17.7 | 36.15 | 44.85 | +3.93 (-0.3 to +8.7) | no difference |
| Accessibility faults (axe) | 40 | 40 | 30 | 30 | 22 | 22 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 22 | 22 | 22 | 22 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 10 | 10 | 0 (0 to 0) | no difference |

### late-stack

Six spells wait on the stack. Cy's Swords to Plowshares would exile your Krenko: counter it. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Counterspell → row Swords to Plowshares → button Confirm* → button Resolve → button Resolve
- B: hand Counterspell → row Swords to Plowshares → button Confirm* → button Resolve → button Resolve

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 10213 | 10213 | 10142 | 10142 | 9427 | 9427 | 0 (0 to 0) | no difference |
| New words to read | 201 | 198 | 190 | 188 | 151 | 151 | -1.67 (-3 to 0) | no difference |
| Boxes that moved | 37 | 34 | 57 | 56 | 47 | 47 | -1.33 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.13 | 0.13 | 0.28 | 0.29 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 10 | 6 | 7 | 8 | 6 | 2 | -2.33 (-4 to +1) | unclear |
| Click to first change (ms) | 49.3 | 57.9 | 75.9 | 60.3 | 40.4 | 37.3 | -3.37 (-15.6 to +8.6) | no difference |
| Accessibility faults (axe) | 53 | 53 | 53 | 53 | 16 | 16 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 43 | 44 | +0.33 (0 to +1) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-attack

Attack Bo with six Goblin tokens, Cy with five and Di with the other four. Keep everything else home. Fewest: 7 presses, 1 questions. Weight 2.

- A: css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → player 2 → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → player 3 → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"] → button Confirm attack*
- B: card 15 × Goblin → button Split the 15* → button One Goblin more* → button Confirm attack*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 18 | 4 | 18 | 4 | 18 | 4 | -14 (-14 to -14) | better |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 14736 | 4553 | 15061 | 4629 | 13571 | 4089 | -10032.33 (-10432 to -9482) | better |
| New words to read | 351 | 136 | 367 | 133 | 126 | 65 | -170 (-234 to -61) | better |
| Boxes that moved | 93 | 28 | 114 | 35 | 129 | 25 | -82.67 (-104 to -65) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.06 | 0.16 | 0.05 | 0.11 | 0.04 | -0.06 (-0.11 to +0.01) | unclear |
| Frames over 50 ms | 16 | 6 | 12 | 4 | 5 | 2 | -7 (-10 to -3) | better |
| Click to first change (ms) | 36.15 | 70.55 | 33.25 | 55.7 | 27.3 | 38.65 | +22.73 (+11.35 to +34.4) | no difference |
| Accessibility faults (axe) | 89 | 75 | 79 | 65 | 22 | 22 | -9.33 (-14 to 0) | unclear |
| Contrast faults (axe) | 28 | 29 | 22 | 22 | 6 | 6 | +0.33 (0 to +1) | unclear |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 27 | 44 | +5.67 (0 to +17) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-block

Bo attacks you with fifteen Goblin tokens. Block three of them with your three Centaur Coursers. Fewest: 7 presses, 1 questions. Weight 2.

- A: css [data-seat-area="0"] button[aria-label^="Centaur Courser"][aria-pressed="false"] → card Goblin, @1 #1 → css [data-seat-area="0"] button[aria-label^="Centaur Courser"][aria-pressed="false"] → card Goblin, @1 #2 → css [data-seat-area="0"] button[aria-label^="Centaur Courser"][aria-pressed="false"] → card Goblin, @1 #3 → button Confirm*
- B: css [data-seat-area="0"] button[aria-label*="Centaur Courser"][aria-pressed="false"] → css [data-seat-area="1"] button[data-pile][aria-label*="× Goblin, "] → css [data-seat-area="0"] button[aria-label*="Centaur Courser"][aria-pressed="false"] → css [data-seat-area="1"] button[data-pile][aria-label*="× Goblin, "] → css [data-seat-area="0"] button[aria-label*="Centaur Courser"][aria-pressed="false"] → css [data-seat-area="1"] button[data-pile][aria-label*="× Goblin, "] → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8425 | 8225 | 8164 | 7939 | 6722 | 6595 | -184 (-225 to -127) | unclear |
| New words to read | 266 | 120 | 291 | 75 | 60 | 68 | -118 (-216 to +8) | unclear |
| Boxes that moved | 35 | 108 | 25 | 74 | 71 | 70 | +40.33 (-1 to +73) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.27 | 0.1 | 0.18 | 0.13 | 0.14 | +0.11 (+0.01 to +0.24) | worse |
| Frames over 50 ms | 4 | 9 | 3 | 5 | 5 | 4 | +2 (-1 to +5) | unclear |
| Click to first change (ms) | 33.5 | 65 | 34.5 | 50.4 | 48.9 | 37.1 | +11.87 (-11.8 to +31.5) | no difference |
| Accessibility faults (axe) | 66 | 53 | 58 | 41 | 18 | 16 | -10.67 (-17 to -2) | better |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-wipe

Cast Blasphemous Act. Each creature that dies triggers your Blood Artist: aim every one at Bo. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Blasphemous Act → button Confirm* → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo → button Bo
- B: hand Blasphemous Act → button Confirm* → radio All 15* → button Bo

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 17 | 4 | 17 | 4 | 17 | 4 | -13 (-13 to -13) | better |
| Questions one after another | 17 | 3 | 17 | 3 | 17 | 3 | -14 (-14 to -14) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 28863 | 7837 | 28782 | 7751 | 27610 | 6437 | -21076.67 (-21173 to -21026) | better |
| New words to read | 214 | 250 | 213 | 168 | 181 | 121 | -23 (-60 to +36) | unclear |
| Boxes that moved | 58 | 28 | 39 | 16 | 15 | 12 | -18.67 (-30 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.09 | 0.11 | 0.05 | 0.56 | 0.14 | -0.18 (-0.42 to -0.05) | better |
| Frames over 50 ms | 22 | 6 | 12 | 9 | 10 | 7 | -7.33 (-16 to -3) | better |
| Click to first change (ms) | 47.6 | 42.45 | 40.4 | 39.95 | 37.5 | 38.9 | -1.4 (-5.15 to +1.4) | no difference |
| Accessibility faults (axe) | 32 | 32 | 27 | 27 | 14 | 14 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 32 | -4 (-12 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-yes

Krenko made nine Goblins. Di's Charismatic Conqueror asks for each: tap them all, so that Di gets no Vampire. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Yes* → button Auto-pass this trigger* → button Yes* → button Yes* → button Yes* → button Yes* → button Yes* → button Yes* → button Yes* → button Yes*
- B: button Yes*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 10 | 1 | 10 | 1 | 10 | 1 | -9 (-9 to -9) | better |
| Questions one after another | 3 | 1 | 3 | 1 | 10 | 1 | -4.33 (-9 to -2) | better |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 12692 | 2388 | 13257 | 2373 | 17153 | 2069 | -12090.67 (-15084 to -10304) | better |
| New words to read | 87 | 14 | 87 | 14 | 104 | 9 | -80.33 (-95 to -73) | better |
| Boxes that moved | 27 | 2 | 21 | 2 | 47 | 12 | -26.33 (-35 to -19) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0 | 0.04 | 0 | 0.09 | 0 | -0.05 (-0.09 to -0.03) | better |
| Frames over 50 ms | 4 | 2 | 0 | 2 | 10 | 1 | -3 (-9 to +2) | unclear |
| Click to first change (ms) | 19 | 73.4 | 17.05 | 43.7 | 14.6 | 27.7 | +31.38 (+13.1 to +54.4) | unclear |
| Accessibility faults (axe) | 45 | 45 | 43 | 43 | 17 | 17 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 10 | 44 | 28 | 44 | 44 | 44 | +16.67 (0 to +34) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 2 | 1 | -1 (-1 to -1) | better |
