# 49a2c15ef against 05f0bb5e7413bf15a8904d9af8d4ade0e890f63b

- A: `49a2c15ef` (49a2c15e, 2026-12-26)
- B: `05f0bb5e7413bf15a8904d9af8d4ade0e890f63b` (05f0bb5e, 2026-12-26)
- 10 flows at 1400x900, 1280x720, 390x844, 1 plays each; **partial run**

**B is mixed against A.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict |
| --- | --- | --- |
| Clicks * | -0.08 (-0.27 to 0) | unclear |
| Questions one after another * | 0 (-0.08 to +0.07) | no difference |
| Windows opened * | +0.05 (-0.06 to +0.2) | unclear |
| Expert time * | -43.62 (-176.29 to +96.43) | unclear |
| New words to read | -8.31 (-15.93 to -2.5) | better |
| Boxes that moved | +0.28 (-0.36 to +0.97) | no difference |
| Boxes moving by themselves | 0 (0 to 0) | no difference |
| Layout shift | +0.01 (0 to +0.01) | no difference |
| Click to first change | -11.7 (-23.03 to +0.35) | unclear |
| Accessibility faults (axe) | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 (0 to 0) | no difference |
| Smallest side pressed | -1.38 (-3.64 to +0.67) | unclear |
| Controls under 44 px (touch) | 0 (0 to 0) | no difference |

\* main measure

## Flows that got worse (4)

| Flow | Weight | Worse in |
| --- | --- | --- |
| divided-by-a-trigger | 1 | Expert time +182.33 at 1400x900, 1280x720 |
| evoke-only | 1 | Expert time +34.67 at 390x844 |
| cycling-only | 1 | Windows opened +0.67 at 1400x900, 1280x720 |
| feedback-send | 1 | Questions one after another +0.33 at 1280x720; Windows opened +0.33 at 1280x720; Expert time +450 at 1280x720 |

## Worst flows of A

Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.

| Flow | Weight | Presses too many | Questions too many | Windows | Expert time | First click right | Understood | Score |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| deck-play | 3 | 1 | 1 | 1 | 4.48 s | – | – | 6.45 |
| kicker-short | 2 | 1 | 1 | 0.33 | 6.52 s | – | – | 4.3 |
| evoke-only | 1 | 1 | 1 | 0.67 | 8.72 s | – | – | 2.15 |
| cycling-only | 1 | 1 | 1 | 0.33 | 4.42 s | – | – | 2.15 |
| replay-play-on | 1 | 1 | 1 | 1 | 4.63 s | – | – | 2.15 |
| feedback-me-too | 1 | 2 | 0.33 | 1.33 | 14.91 s | – | – | 2.05 |
| divided-by-a-trigger | 1 | 2 | 0 | 0.33 | 8.52 s | – | – | 1.6 |
| feedback-send | 1 | 2 | 0 | 1 | 11.43 s | – | – | 1.6 |
| replay-forward | 1 | 0 | 0 | 0 | 2.27 s | – | – | 0 |
| best-moment | 1 | 0 | 0 | 0 | 2.52 s | – | – | 0 |

## Each flow

### divided-by-a-trigger

Cast Fury and have it deal 3 damage to Centaur Courser and 1 damage to Llanowar Elves. Fewest: 5 presses, 3 questions. Weight 1.

- A: hand Fury → button Confirm payment → card Llanowar Elves @1 → card Centaur Courser @1 → card Centaur Courser @1 → card Centaur Courser @1 → button Confirm targets
- B: hand Fury → css [data-slot=option-list] button → card Llanowar Elves @1 → card Centaur Courser @1 → css [data-slot=give-rest] → button Confirm targets

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 6 | 7 | 6 | 7 | 6 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8967 | 9278 | 9005 | 9243 | 7600 | 7598 | +182.33 (-2 to +311) | unclear |
| New words to read | 233 | 217 | 240 | 223 | 124 | 117 | -13.33 (-17 to -7) | better |
| Boxes that moved | 22 | 18 | 14 | 16 | 10 | 18 | +2 (-4 to +8) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.02 | 0.26 | 0.34 | +0.03 (+0 to +0.07) | unclear |
| Click to first change (ms) | 68.9 | 98.6 | 76.8 | 88.8 | 91.1 | 59.05 | +3.22 (-32.05 to +29.7) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 32 | 44 | 32 | 44 | 44 | -8 (-12 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### kicker-short

Kill Bo's Silvercoat Lion with Burst Lightning. You have only two Mountains. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Burst Lightning → card Silvercoat Lion @1 → button Confirm*
- B: hand Burst Lightning → row Without kicker → card Silvercoat Lion @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6828 | 6514 | 6847 | 6527 | 5899 | 5690 | -281 (-320 to -209) | better |
| New words to read | 123 | 113 | 119 | 108 | 66 | 57 | -10 (-11 to -9) | better |
| Boxes that moved | 16 | 14 | 13 | 11 | 4 | 14 | +2 (-2 to +10) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.17 | 0.23 | +0.02 (+0 to +0.06) | unclear |
| Click to first change (ms) | 177.8 | 118 | 91.5 | 140 | 148.8 | 81.1 | -26.33 (-67.7 to +48.5) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 36 | 44 | 36 | 44 | 44 | -5.33 (-8 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### evoke-only

Destroy Bo's Centaur Courser with Shriekmaw. You have only two Swamps. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Shriekmaw → button Confirm* → button Confirm order → card Centaur Courser @1
- B: hand Shriekmaw → css [data-slot=option-list] button → button Confirm order → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9217 | 9119 | 9195 | 9151 | 7741 | 7987 | +34.67 (-98 to +246) | unclear |
| New words to read | 136 | 124 | 142 | 123 | 93 | 74 | -16.67 (-19 to -12) | better |
| Boxes that moved | 17 | 15 | 14 | 12 | 17 | 19 | -0.67 (-2 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.09 | 0.09 | 0.73 | 0.8 | +0.02 (0 to +0.07) | unclear |
| Click to first change (ms) | 122.3 | 73.3 | 144.9 | 114.7 | 96.7 | 90.7 | -28.4 (-49 to -6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 36 | 44 | 36 | 44 | 44 | -5.33 (-8 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cycling-only

Cycle Airship Crash. You have only two Forests. Fewest: 1 presses, 1 questions. Weight 1.

- A: hand Airship Crash → button Confirm*
- B: hand Airship Crash → css [data-slot=ability-chooser] [role=menuitem]:not([aria-disabled=true])

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 1 | 0 | 1 | 1 | 1 | +0.67 (0 to +1) | unclear |
| Expert time (ms) | 4687 | 4401 | 4687 | 4400 | 3898 | 3805 | -222 (-287 to -93) | better |
| New words to read | 67 | 34 | 61 | 32 | 45 | 34 | -24.33 (-33 to -11) | better |
| Boxes that moved | 5 | 2 | 5 | 3 | 2 | 2 | -1.67 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 116.95 | 65.2 | 142.4 | 93.95 | 92.45 | 64.45 | -42.73 (-51.75 to -28) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 50 | 44 | 50 | 44 | 50 | +6 (+6 to +6) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### deck-play

Play a game against bots with your deck Mono-Red Burn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play Mono-Red Burn → button Start game
- B: button Play Mono-Red Burn → button Start game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4762 | 4762 | 4689 | 4689 | 3981 | 3981 | 0 (0 to 0) | no difference |
| New words to read | 20 | 20 | 20 | 20 | 24 | 24 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 99.4 | 100.25 | 136.4 | 104.55 | 77.4 | 73.9 | -11.5 (-31.85 to +0.85) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### feedback-send

Tell the people who make this that you would like a dark playmat. Your own words are enough. Fewest: 3 presses, 2 questions. Weight 1.

- A: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Send
- B: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Send

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 3 | 2 | 2 | +0.33 (0 to +1) | unclear |
| Windows opened | 1 | 1 | 1 | 2 | 1 | 1 | +0.33 (0 to +1) | unclear |
| Expert time (ms) | 11887 | 11887 | 11855 | 13205 | 10537 | 10537 | +450 (0 to +1350) | unclear |
| New words to read | 67 | 67 | 67 | 67 | 67 | 67 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 42.5 | 65.7 | 39.9 | 76.4 | 37.1 | 48.7 | +23.77 (+11.6 to +36.5) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 42 | 42 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### feedback-me-too

Say that you would like to hear a sound when your turn starts. Fewest: 3 presses, 2 questions. Weight 1.

- A: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Me too
- B: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Me too

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 3 | 2 | 2 | 2 | -0.33 (-1 to 0) | unclear |
| Windows opened | 1 | 1 | 2 | 1 | 1 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 14927 | 14927 | 16245 | 14895 | 13571 | 13571 | -450 (-1350 to 0) | unclear |
| New words to read | 85 | 85 | 85 | 85 | 85 | 85 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 53.8 | 43.7 | 42.1 | 53.3 | 42 | 65.6 | +8.23 (-10.1 to +23.6) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 42 | 42 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### replay-forward

You are watching a finished game. Go one step forward. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Step forward
- B: button Step forward

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2410 | 2410 | 2355 | 2355 | 2045 | 2045 | 0 (0 to 0) | no difference |
| New words to read | 2 | 2 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 713.8 | 554.4 | 607.4 | 571.5 | 362.2 | 464.1 | -31.13 (-159.4 to +101.9) | unclear |
| Accessibility faults (axe) | 93 | 93 | 44 | 44 | 25 | 25 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-play-on

You are watching a finished game of yours at a turn you would play another way. Play it from here yourself, against bots. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Play on* → button Play
- B: button Play on* → button Play

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4942 | 4942 | 4865 | 4865 | 4068 | 4068 | 0 (0 to 0) | no difference |
| New words to read | 81 | 81 | 81 | 81 | 77 | 77 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 94.05 | 92.1 | 79.65 | 87.8 | 61.5 | 92.7 | +12.47 (-1.95 to +31.2) | no difference |
| Accessibility faults (axe) | 22 | 22 | 18 | 18 | 17 | 17 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### best-moment

See again how Ada nearly lost at 1 life, in whichever of her games that was. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Ada lives at 1*
- B: link Ada lives at 1*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2637 | 2637 | 2623 | 2623 | 2314 | 2314 | 0 (0 to 0) | no difference |
| New words to read | 94 | 94 | 129 | 0 | 60 | 88 | -33.67 (-129 to +28) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.03 | 0 | 0 | 0 | -0.01 (-0.03 to 0) | no difference |
| Click to first change (ms) | 117.3 | 82.7 | 55.1 | 72.4 | 47.2 | 33.6 | -10.3 (-34.6 to +17.3) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 56 | 56 | 56 | 56 | 56 | 56 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |
