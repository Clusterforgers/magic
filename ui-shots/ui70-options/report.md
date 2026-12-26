# 49a2c15ef against 7d853d0cb

- A: `49a2c15ef` (49a2c15e, 2026-12-26)
- B: `7d853d0cb` (7d853d0c, 2026-12-26)
- 170 flows at 1400x900, 1280x720, 390x844, 1 plays each

**B is worse than A.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict |
| --- | --- | --- |
| Clicks * | -0.29 (-0.37 to -0.22) | better |
| Questions one after another * | -0.3 (-0.37 to -0.23) | better |
| Windows opened * | -0.1 (-0.12 to -0.07) | unclear |
| Expert time * | -662.51 (-840.66 to -504.38) | better |
| New words to read | -9.37 (-12.48 to -6.5) | better |
| Boxes that moved | -0.93 (-1.23 to -0.66) | unclear |
| Boxes moving by themselves | 0 (0 to 0) | no difference |
| Layout shift | 0 (-0.01 to 0) | no difference |
| Click to first change | -1.71 (-7.81 to +4.75) | no difference |
| Accessibility faults (axe) | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 (0 to 0) | no difference |
| Smallest side pressed | +4.03 (+2.29 to +6.01) | better |
| Controls under 44 px (touch) | 0 (0 to 0) | no difference |

\* main measure

## Flows that got worse (7)

| Flow | Weight | Worse in |
| --- | --- | --- |
| divided-by-a-trigger | 1 | Not finished  at 1400x900, 1280x720, 390x844 |
| evoke-only | 1 | Not finished  at 1280x720; Expert time +74 at 390x844 |
| cycling-only | 1 | Windows opened +0.67 at 1400x900, 1280x720 |
| deck-play | 3 | Windows opened 0 at 1400x900 |
| feedback-send | 1 | Questions one after another 0 at 1280x720; Windows opened 0 at 1280x720; Expert time 0 at 1280x720 |
| feedback-me-too | 1 | Questions one after another +0.33 at 1280x720; Windows opened +0.33 at 1280x720; Expert time +450 at 1280x720 |
| best-moment | 1 | Not finished  at 1400x900 |

## Worst flows of A

Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.

| Flow | Weight | Presses too many | Questions too many | Windows | Expert time | First click right | Understood | Score |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cast-keep-island | 3 | 2 | 2 | 0.33 | 6.09 s | – | – | 12.9 |
| two-colors | 3 | 2 | 2 | 0.33 | 6.11 s | – | – | 12.9 |
| replay-play-on | 1 | 1 | 1 | 1 | 4.47 s | – | – | 12.15 |
| replay-forward | 1 | 0 | 0 | 0 | 2.23 s | – | – | 10 |
| attack-all | 3 | 2 | 1 | 0 | 4.56 s | – | – | 8.85 |
| spare-creature-land | 2 | 2 | 2 | 0.33 | 6.09 s | – | – | 8.6 |
| may-trigger | 2 | 2 | 2 | 0.33 | 8.77 s | – | – | 8.6 |
| counter-spell | 2 | 2 | 2 | 0.67 | 6.67 s | – | – | 8.6 |
| sacrifice-and-return | 2 | 2 | 2 | 0.67 | 10.9 s | – | – | 8.6 |
| cast-creature | 3 | 1 | 1 | 0.33 | 4.42 s | – | – | 6.45 |
| removal | 3 | 1 | 1 | 0.33 | 6.59 s | – | – | 6.45 |
| attack-one | 3 | 1 | 1 | 0 | 4.79 s | – | – | 6.45 |
| pay-for-a-study | 3 | 1 | 1 | 0.67 | 8.88 s | – | – | 6.45 |
| deck-play | 3 | 1 | 1 | 1.33 | 4.48 s | – | – | 6.45 |
| scry-bottom | 2 | 2 | 1 | 0.67 | 7.3 s | – | – | 5.9 |
| search-land | 2 | 2 | 1 | 0.67 | 7.34 s | – | – | 5.9 |
| burn-player | 2 | 1 | 1 | 0.33 | 6.68 s | – | – | 4.3 |
| two-targets | 2 | 1 | 1 | 0.33 | 7.16 s | – | – | 4.3 |
| burn-one-of-three | 2 | 1 | 1 | 0.33 | 6.61 s | – | – | 4.3 |
| commander-cast | 2 | 1 | 1 | 0.33 | 4.46 s | – | – | 4.3 |
| modal-spell | 2 | 1 | 1 | 0.67 | 8.76 s | – | – | 4.3 |
| equip | 2 | 1 | 1 | 0.33 | 6.31 s | – | – | 4.3 |
| attack-split | 2 | 1 | 1 | 0 | 7.05 s | – | – | 4.3 |
| combat-trick | 2 | 1 | 1 | 0.33 | 6.39 s | – | – | 4.3 |
| enter-as-a-copy | 2 | 1 | 1 | 0.33 | 6.56 s | – | – | 4.3 |
| copy-new-target | 2 | 1 | 1 | 0.67 | 8.85 s | – | – | 4.3 |
| creature-type | 2 | 1 | 1 | 0.67 | 6.74 s | – | – | 4.3 |
| exile-cast | 2 | 1 | 1 | 1 | 13.2 s | – | – | 4.3 |
| equal-triggers | 2 | 1 | 1 | 0.67 | 10.59 s | – | – | 4.3 |
| kicker-short | 2 | 1 | 1 | 0.33 | 6.52 s | – | – | 4.3 |
| way-short | 2 | 1 | 1 | 0.33 | 6.52 s | – | – | 4.3 |
| scry-two | 2 | 1 | 1 | 0.67 | 7.37 s | – | – | 4.3 |
| surveil-one | 2 | 1 | 1 | 0.67 | 7.33 s | – | – | 4.3 |
| read-target | 2 | 0.67 | 1 | 0.33 | 7.68 s | – | – | 3.77 |
| removal-keys | 1 | 3 | 1 | 0.33 | 5.45 s | – | – | 3.75 |
| attack-all-keys | 1 | 3 | 1 | 0 | 3.82 s | – | – | 3.75 |
| attack-one-keys | 1 | 3 | 1 | 0 | 4.1 s | – | – | 3.75 |
| read-in-search | 2 | 2 | 0 | 0.67 | 8.62 s | – | – | 3.2 |
| team-attack | 1 | 2 | 1 | 0 | 4.07 s | – | – | 2.95 |
| feedback-table | 1 | 2 | 1 | 2 | 14.43 s | – | – | 2.95 |
| cast-creature-keys | 1 | 2 | 1 | 0.33 | 3.54 s | – | – | 2.95 |
| burn-player-keys | 1 | 2 | 1 | 0.33 | 5.17 s | – | – | 2.95 |
| modal-spell-keys | 1 | 2 | 1 | 0.67 | 6.8 s | – | – | 2.95 |
| pay-any-amount | 1 | 2 | 1 | 1 | 10.56 s | – | – | 2.95 |
| one-from-each-graveyard | 1 | 2 | 1 | 0.67 | 10.65 s | – | – | 2.95 |
| cast-choose-lands | 2 | 0 | 1 | 0.33 | 7.35 s | – | – | 2.7 |
| feedback-me-too | 1 | 2 | 0.67 | 1.67 | 15.36 s | – | – | 2.5 |
| station | 1 | 1.33 | 1 | 1 | 6.07 s | – | – | 2.42 |
| search-two-places | 3 | 1 | 0 | 0.67 | 7.96 s | – | – | 2.4 |
| friends-game | 3 | 1 | 0 | 0.33 | 4.79 s | – | – | 2.4 |
| create-game | 3 | 1 | 0 | 0 | 3.3 s | – | – | 2.4 |
| chat-say | 1 | 2.33 | 0.33 | 0.33 | 8.08 s | – | – | 2.32 |
| removal-crowded | 1 | 1 | 1 | 0.67 | 6.63 s | – | – | 2.15 |
| steal | 1 | 1 | 1 | 0.33 | 6.59 s | – | – | 2.15 |
| x-spell | 1 | 1 | 1 | 0.67 | 8.58 s | – | – | 2.15 |
| kicker | 1 | 1 | 1 | 0.67 | 8.59 s | – | – | 2.15 |
| enters-color | 1 | 1 | 1 | 0.67 | 6.71 s | – | – | 2.15 |
| sacrifice-cost | 1 | 1 | 1 | 0.33 | 6.39 s | – | – | 2.15 |
| flashback | 1 | 1 | 1 | 0.67 | 8.32 s | – | – | 2.15 |
| order-top | 1 | 1 | 1 | 0.67 | 7.36 s | – | – | 2.15 |
| name-card | 1 | 1 | 1 | 0.67 | 6.69 s | – | – | 2.15 |
| team-burn | 1 | 1 | 1 | 0.67 | 6.76 s | – | – | 2.15 |
| team-help | 1 | 1 | 1 | 0.67 | 6.54 s | – | – | 2.15 |
| chat-react | 1 | 1 | 1 | 1 | 4.4 s | – | – | 2.15 |
| vote-permanent | 1 | 1 | 1 | 0.67 | 6.7 s | – | – | 2.15 |
| gift | 1 | 1 | 1 | 0.67 | 6.65 s | – | – | 2.15 |
| up-to-one-mode | 1 | 1 | 1 | 1 | 8.68 s | – | – | 2.15 |
| foretell | 1 | 1 | 1 | 1.33 | 6.43 s | – | – | 2.15 |
| suspend | 1 | 1 | 1 | 1.33 | 6.43 s | – | – | 2.15 |
| mutate | 1 | 1 | 1 | 0.67 | 12.72 s | – | – | 2.15 |
| evoke-only | 1 | 1 | 1 | 0.67 | 8.72 s | – | – | 2.15 |
| cycling-only | 1 | 1 | 1 | 0.33 | 4.42 s | – | – | 2.15 |
| end-turn | 3 | 0.33 | 0.33 | 0.33 | 2.89 s | – | – | 2.15 |
| feedback-send | 1 | 2 | 0.33 | 1.33 | 11.88 s | – | – | 2.05 |
| card-commands | 1 | 0.33 | 1 | 1 | 4.36 s | – | – | 1.62 |
| mulligan | 2 | 1 | 0 | 0.67 | 7.15 s | – | – | 1.6 |
| x-of-targets | 2 | 1 | 0 | 0.33 | 7.78 s | – | – | 1.6 |
| divided-by-a-trigger | 1 | 2 | 0 | 0.33 | 8.52 s | – | – | 1.6 |
| import-play | 2 | 1 | 0 | 1.67 | 7.46 s | – | – | 1.6 |
| discard-hand-size | 1 | 1.33 | 0.33 | 0.33 | 5.98 s | – | – | 1.52 |
| take-a-pile | 1 | 0 | 1 | 1 | 8.63 s | – | – | 1.35 |
| sounds-off | 1 | 0 | 1 | 1 | 4.42 s | – | – | 1.35 |
| divide-damage | 1 | 1 | 0 | 0.33 | 7.65 s | – | – | 0.8 |
| sectors | 1 | 1 | 0 | 0 | 3 s | – | – | 0.8 |
| play-land-keys | 1 | 1 | 0 | 0 | 1.91 s | – | – | 0.8 |
| block-one-keys | 1 | 1 | 0 | 0 | 2.19 s | – | – | 0.8 |
| discard-hand-size-keys | 1 | 1 | 0 | 0 | 3.54 s | – | – | 0.8 |
| spree | 1 | 1 | 0 | 0.67 | 12.11 s | – | – | 0.8 |
| escalate | 1 | 1 | 0 | 0.67 | 12.11 s | – | – | 0.8 |
| spree-copy | 1 | 1 | 0 | 1 | 11.68 s | – | – | 0.8 |
| swap-card | 3 | 0.33 | 0 | 0 | 9.93 s | – | – | 0.8 |
| builder-add | 3 | 0.33 | 0 | 0 | 5.67 s | – | – | 0.8 |
| watch-log | 1 | 0.33 | 0.33 | 0.33 | 3.02 s | – | – | 0.72 |
| cards-missing | 1 | 0.33 | 0.33 | 0.33 | 2.85 s | – | – | 0.72 |
| builder-swap | 2 | 0.33 | 0 | 0 | 7.32 s | – | – | 0.53 |
| stats-nemesis | 2 | 0.33 | 0 | 0.33 | 4.18 s | – | – | 0.53 |
| stats-style | 2 | 0.33 | 0 | 0.33 | 4.07 s | – | – | 0.53 |
| keep-hand | 2 | 0 | 0 | 0 | 2.12 s | – | – | 0 |
| play-land | 3 | 0 | 0 | 0 | 2.12 s | – | – | 0 |
| why-no-life | 1 | 0 | 0 | 1 | 2.37 s | – | – | 0 |
| commander-damage | 1 | 0 | 0 | 1 | 2.36 s | – | – | 0 |
| graveyard-watch | 2 | 0 | 0 | 1 | 2.39 s | – | – | 0 |
| order-triggers | 1 | 0 | 0 | 0 | 2.29 s | – | – | 0 |
| replacement | 1 | 0 | 0 | 0 | 2.02 s | – | – | 0 |
| loyalty | 2 | 0 | 0 | 1 | 4.12 s | – | – | 0 |
| to-combat | 3 | 0 | 0 | 0 | 2.28 s | – | – | 0 |
| attack-none | 3 | 0 | 0 | 0 | 2.32 s | – | – | 0 |
| block-one | 3 | 0 | 0 | 0 | 2.92 s | – | – | 0 |
| block-choose | 3 | 0 | 0 | 0 | 3.61 s | – | – | 0 |
| block-double | 2 | 0 | 0 | 0 | 3.42 s | – | – | 0 |
| block-none | 3 | 0 | 0 | 0 | 2.3 s | – | – | 0 |
| trample-damage | 1 | 0 | 0 | 0 | 2.29 s | – | – | 0 |
| let-resolve | 3 | 0 | 0 | 0 | 2.28 s | – | – | 0 |
| loop | 1 | 0 | 0 | 0 | 2.27 s | – | – | 0 |
| reroll-die | 1 | 0 | 0 | 0 | 2.31 s | – | – | 0 |
| block-piles | 1 | 0 | 0 | 0 | 3.67 s | – | – | 0 |
| watch-graveyard | 1 | 0 | 0 | 1 | 2.39 s | – | – | 0 |
| watch-side | 2 | 0 | 0 | 0 | 2.44 s | – | – | 0 |
| keep-hand-keys | 1 | 0 | 0 | 0 | 1.63 s | – | – | 0 |
| to-combat-keys | 1 | 0 | 0 | 0 | 1.63 s | – | – | 0 |
| end-turn-keys | 1 | 0 | 0 | 0 | 1.63 s | – | – | 0 |
| piles | 2 | 0 | 0 | 0.33 | 6.45 s | – | – | 0 |
| mana-of-many-colors | 3 | 0 | 0 | 0.33 | 7.23 s | – | – | 0 |
| graveyard-ability | 2 | 0 | 0 | 0.33 | 4.56 s | – | – | 0 |
| graveyard-full-hand | 1 | 0 | 0 | 0.33 | 4.67 s | – | – | 0 |
| graveyard-goals | 1 | 0 | 0 | 1 | 2.35 s | – | – | 0 |
| quick-targets | 1 | 0 | 0 | 0.33 | 7.34 s | – | – | 0 |
| graveyard-cast | 2 | 0 | 0 | 0.33 | 4.56 s | – | – | 0 |
| divided-by-a-spell | 2 | 0 | 0 | 0.67 | 9.41 s | – | – | 0 |
| ninjutsu-early | 1 | 0 | 0 | 0 | 2.12 s | – | – | 0 |
| read-hand-card | 3 | 0 | 0 | 0 | 2.59 s | – | – | 0 |
| two-studies | 2 | 0 | 0 | 0 | 3.82 s | – | – | 0 |
| may-of-an-ability | 2 | 0 | 0 | 0.33 | 6.56 s | – | – | 0 |
| play-last | 3 | 0 | 0 | 0.67 | 2.24 s | – | – | 0 |
| continue-game | 3 | 0 | 0 | 0 | 2.25 s | – | – | 0 |
| last-night | 2 | 0 | 0 | 0 | 3.27 s | – | – | 0 |
| join-link | 3 | 0 | 0 | 1 | 4.34 s | – | – | 0 |
| late-watch | 2 | 0 | 0 | 0 | 5.02 s | – | – | 0 |
| out-watch | 2 | 0 | 0 | 0 | 2.33 s | – | – | 0 |
| sign-in | 2 | 0 | 0 | 0 | 12.9 s | – | – | 0 |
| lobby-deck-ready | 3 | 0 | 0 | 0 | 2.8 s | – | – | 0 |
| watched-hide | 2 | 0 | 0 | 0 | 2.32 s | – | – | 0 |
| join-listed | 3 | 0 | 0 | 1 | 7.12 s | – | – | 0 |
| watch-game | 1 | 0 | 0 | 0 | 2.75 s | – | – | 0 |
| first-lesson | 1 | 0 | 0 | 0.67 | 2.31 s | – | – | 0 |
| lobby-ready | 3 | 0 | 0 | 0 | 2.22 s | – | – | 0 |
| lobby-deck | 3 | 0 | 0 | 0 | 1.98 s | – | – | 0 |
| lobby-private | 1 | 0 | 0 | 0 | 2.22 s | – | – | 0 |
| precon-play | 2 | 0 | 0 | 1 | 7.51 s | – | – | 0 |
| precon-find | 1 | 0 | 0 | 0 | 5.33 s | – | – | 0 |
| deck-edit | 2 | 0 | 0 | 0 | 2.52 s | – | – | 0 |
| deck-delete | 1 | 0 | 0 | 1 | 4.52 s | – | – | 0 |
| deck-import | 2 | 0 | 0 | 1 | 2.3 s | – | – | 0 |
| deck-play-again | 3 | 0 | 0 | 0.67 | 2.21 s | – | – | 0 |
| deck-opponents | 1 | 0 | 0 | 1.67 | 5.13 s | – | – | 0 |
| import-typo | 2 | 0 | 0 | 1 | 7.17 s | – | – | 0 |
| old-game | 2 | 0 | 0 | 0 | 2.45 s | – | – | 0 |
| invite-copy | 3 | 0 | 0 | 0 | 2.26 s | – | – | 0 |
| invite-again | 2 | 0 | 0 | 0 | 2.26 s | – | – | 0 |
| rematch | 3 | 0 | 0 | 0.67 | 2.14 s | – | – | 0 |
| again-friends | 3 | 0 | 0 | 0 | 2.14 s | – | – | 0 |
| builder-stats | 1 | 0 | 0 | 0 | 2.15 s | – | – | 0 |
| replay-turn | 1 | 0 | 0 | 0 | 2.28 s | – | – | 0 |
| replay-moment | 1 | 0 | 0 | 0 | 2.45 s | – | – | 0 |
| replay-highlights | 1 | 0 | 0 | 0 | 2.38 s | – | – | 0 |
| replay-link | 1 | 0 | 0 | 0 | 2.47 s | – | – | 0 |
| best-moment | 1 | 0 | 0 | 0 | 2.52 s | – | – | 0 |
| end-moment | 1 | 0 | 0 | 0 | 2.16 s | – | – | 0 |
| boss-attack | 1 | 0 | 0 | 0 | 4.09 s | – | – | 0 |
| boss-ability | 1 | 0 | 0 | 0 | 2.42 s | – | – | 0 |

## Each flow

### keep-hand

This opening hand is good. Keep it. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Keep
- B: button Keep

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2183 | 2183 | 2105 | 2105 | 2072 | 2072 | 0 (0 to 0) | no difference |
| New words to read | 18 | 18 | 17 | 17 | 15 | 15 | 0 (0 to 0) | no difference |
| Boxes that moved | 12 | 12 | 12 | 12 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.01 | 0.01 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 204 | 198.3 | 287.1 | 88.3 | 57.7 | 105.1 | -52.37 (-198.8 to +47.4) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### mulligan

This opening hand has no land. Take a new hand, keep that one, and give up a Forest for it. Fewest: 3 presses, 3 questions. Weight 2.

- A: button Mulligan → button Keep → hand Forest → button Confirm*
- B: button Mulligan → button Keep → hand Forest → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7620 | 7620 | 7155 | 7155 | 6661 | 6661 | 0 (0 to 0) | no difference |
| New words to read | 110 | 110 | 109 | 109 | 53 | 53 | 0 (0 to 0) | no difference |
| Boxes that moved | 22 | 22 | 22 | 22 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.06 | 0.06 | 0.02 | 0.02 | 0 (-0.01 to +0) | no difference |
| Click to first change (ms) | 121.65 | 138.5 | 110.95 | 86.15 | 50.7 | 72.3 | +4.55 (-24.8 to +21.6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### play-land

Play the Forest from your hand. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Forest
- B: hand Forest

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2228 | 2228 | 2252 | 2252 | 1889 | 1889 | 0 (0 to 0) | no difference |
| New words to read | 23 | 23 | 20 | 20 | 17 | 17 | 0 (0 to 0) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.04 | 0.04 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 86.7 | 36.4 | 88.6 | 178.5 | 63.3 | 72.9 | +16.4 (-50.3 to +89.9) | unclear |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 91 | 91 | 71 | 71 | 85 | 85 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-creature

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Grizzly Bears → button Confirm*
- B: hand Grizzly Bears

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 4687 | 2228 | 4687 | 2252 | 3898 | 1889 | -2301 (-2459 to -2009) | better |
| New words to read | 80 | 29 | 76 | 32 | 48 | 12 | -43.67 (-51 to -36) | better |
| Boxes that moved | 15 | 15 | 12 | 11 | 5 | 5 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.13 | 0.13 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 162.05 | 109 | 74.6 | 49.2 | 119.8 | 57.3 | -46.98 (-62.5 to -25.4) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 85 | +38.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-keep-island

Cast Hill Giant, but keep your Island untapped for later. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Hill Giant → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6237 | 6237 | 6237 | 6237 | 5784 | 5784 | 0 (0 to 0) | no difference |
| New words to read | 108 | 114 | 111 | 110 | 84 | 87 | +2.67 (-1 to +6) | unclear |
| Boxes that moved | 34 | 34 | 26 | 23 | 7 | 6 | -1.33 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.06 | 0.06 | 0.17 | 0.16 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 144.6 | 115.4 | 72.3 | 105.2 | 75.9 | 44.6 | -9.2 (-31.3 to +32.9) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-choose-lands

Cast Hill Giant with your three Islands and one Mountain. Leave the other Mountains untapped. Fewest: 5 presses, 2 questions. Weight 2.

- A: hand Hill Giant → card Mountain #1 → card Island #3 → button Confirm* → css [data-slot="primary-action"]
- B: hand Hill Giant → card Mountain #1 → card Island #3 → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7864 | 7864 | 7847 | 7847 | 6327 | 6327 | 0 (0 to 0) | no difference |
| New words to read | 156 | 139 | 143 | 153 | 85 | 89 | -1 (-17 to +10) | unclear |
| Boxes that moved | 36 | 36 | 44 | 42 | 7 | 7 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.06 | 0.06 | 0.16 | 0.16 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 53.5 | 123.7 | 81.9 | 102.5 | 77.15 | 104 | +39.22 (+20.6 to +70.2) | unclear |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 38 | 38 | 32 | 32 | 40 | 40 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### removal

Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands. Fewest: 2 presses, 2 questions. Weight 3.

- A: hand Doom Blade → card Centaur Courser @1 → button Confirm*
- B: hand Doom Blade → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6855 | 4342 | 6869 | 4388 | 6032 | 3889 | -2379 (-2513 to -2143) | better |
| New words to read | 104 | 80 | 95 | 66 | 61 | 40 | -24.67 (-29 to -21) | better |
| Boxes that moved | 11 | 4 | 7 | 5 | 7 | 6 | -3.33 (-7 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.23 | 0.16 | 0.18 | 0.12 | 0.18 | 0.16 | -0.05 (-0.07 to -0.03) | better |
| Click to first change (ms) | 101.5 | 71 | 78.6 | 118.25 | 111.9 | 88.05 | -4.9 (-30.5 to +39.65) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 76 | +35.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### removal-crowded

Destroy Bo's Serra Angel with Doom Blade. Pay with your lands. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Doom Blade → card Serra Angel @1 → button Confirm*
- B: hand Doom Blade → card Serra Angel @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6989 | 6989 | 6998 | 6998 | 5914 | 5914 | 0 (0 to 0) | no difference |
| New words to read | 152 | 115 | 114 | 114 | 108 | 108 | -12.33 (-37 to 0) | unclear |
| Boxes that moved | 11 | 9 | 9 | 9 | 38 | 36 | -1.33 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.12 | 0.08 | 0.08 | 0.34 | 0.35 | +0.02 (0 to +0.04) | no difference |
| Click to first change (ms) | 154.9 | 200.4 | 87.9 | 166.6 | 136.3 | 189.6 | +59.17 (+45.5 to +78.7) | worse |
| Accessibility faults (axe) | 22 | 22 | 21 | 21 | 12 | 12 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-player

Deal 3 damage to Bo with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 1 → button Confirm*
- B: hand Lightning Bolt → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6969 | 4392 | 6919 | 4378 | 6143 | 3985 | -2425.33 (-2577 to -2158) | better |
| New words to read | 95 | 74 | 101 | 70 | 60 | 43 | -23 (-31 to -17) | better |
| Boxes that moved | 16 | 11 | 12 | 8 | 2 | 1 | -3.33 (-5 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.05 | 0.05 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 141 | 187.6 | 90.1 | 113.1 | 93.7 | 84.9 | +20.27 (-8.8 to +46.6) | no difference |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 48 | +26 (+4 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### two-targets

Tap Bo's Hill Giant and Centaur Courser with A Good Day to Pie. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand A Good Day to Pie → card Hill Giant @1 → card Centaur Courser @1 → button Confirm*
- B: hand A Good Day to Pie → card Hill Giant @1 → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7504 | 4983 | 7484 | 5004 | 6495 | 4351 | -2381.67 (-2521 to -2144) | better |
| New words to read | 155 | 136 | 152 | 134 | 92 | 70 | -19.67 (-22 to -18) | better |
| Boxes that moved | 11 | 8 | 11 | 8 | 4 | 2 | -2.67 (-3 to -2) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.13 | 0.06 | 0.12 | 0.06 | 0.1 | 0.07 | -0.05 (-0.07 to -0.03) | better |
| Click to first change (ms) | 84 | 82 | 136.15 | 79.2 | 105.5 | 49.6 | -38.28 (-56.95 to -2) | unclear |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 76 | +35.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-one-of-three

Deal 3 damage to Di with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 3 → button Confirm*
- B: hand Lightning Bolt → player 3

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7021 | 4542 | 7082 | 4654 | 5728 | 3877 | -2252.67 (-2479 to -1851) | better |
| New words to read | 101 | 80 | 101 | 76 | 62 | 41 | -22.33 (-25 to -21) | better |
| Boxes that moved | 14 | 12 | 8 | 8 | 2 | 1 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.06 | 0.06 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 142.1 | 117.95 | 222.1 | 159.25 | 136.9 | 143.6 | -26.77 (-62.85 to +6.7) | unclear |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 62 | 44 | 44 | +21.67 (0 to +47) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### steal

Steal Bo's 4/5 with Control Magic and pay for it with your lands. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Control Magic → card Earth Elemental @1 → button Confirm*
- B: hand Control Magic → card Earth Elemental @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6855 | 4342 | 6869 | 4388 | 6032 | 3889 | -2379 (-2513 to -2143) | better |
| New words to read | 115 | 64 | 96 | 58 | 57 | 39 | -35.67 (-51 to -18) | better |
| Boxes that moved | 12 | 9 | 12 | 9 | 8 | 7 | -2.33 (-3 to -1) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.13 | 0.06 | 0.13 | 0.06 | 0.1 | 0.07 | -0.05 (-0.07 to -0.03) | better |
| Click to first change (ms) | 109.7 | 123.95 | 136.9 | 116.55 | 163.5 | 99.7 | -23.3 (-63.8 to +14.25) | unclear |
| Accessibility faults (axe) | 13 | 13 | 12 | 12 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 76 | +35.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### two-colors

Cast Serra Angel. You have plenty of lands. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Serra Angel → button Confirm* → css [data-slot="primary-action"]
- B: hand Serra Angel → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6259 | 6259 | 6259 | 6259 | 5805 | 5805 | 0 (0 to 0) | no difference |
| New words to read | 113 | 112 | 108 | 110 | 90 | 90 | +0.33 (-1 to +2) | no difference |
| Boxes that moved | 27 | 24 | 18 | 19 | 7 | 7 | -0.67 (-3 to +1) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.16 | 0.21 | 0.1 | 0.1 | +0.01 (0 to +0.04) | no difference |
| Click to first change (ms) | 97 | 116.9 | 115.9 | 127.8 | 68.4 | 102.9 | +22.1 (+11.9 to +34.5) | no difference |
| Accessibility faults (axe) | 16 | 16 | 15 | 15 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### commander-cast

Cast your commander, Giada, Font of Hope. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Giada → button Confirm*
- B: hand Giada

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 4720 | 2245 | 4719 | 2270 | 3926 | 1900 | -2316.67 (-2475 to -2026) | better |
| New words to read | 87 | 40 | 76 | 28 | 58 | 24 | -43 (-48 to -34) | better |
| Boxes that moved | 7 | 6 | 8 | 5 | 7 | 6 | -1.67 (-3 to -1) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.15 | 0.15 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 221.6 | 96.6 | 174.7 | 105.7 | 100.65 | 44.4 | -83.42 (-125 to -56.25) | better |
| Accessibility faults (axe) | 14 | 14 | 13 | 13 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 90 | 44 | 70 | 44 | 84 | +37.33 (+26 to +46) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### modal-spell

Use Boros Charm to deal 4 damage to Bo. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Boros Charm → row 4 damage → player 1 → button Confirm*
- B: hand Boros Charm → row 4 damage → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9156 | 6578 | 9080 | 6538 | 8053 | 5895 | -2426 (-2578 to -2158) | better |
| New words to read | 164 | 133 | 164 | 127 | 109 | 77 | -33.33 (-37 to -31) | better |
| Boxes that moved | 21 | 15 | 10 | 8 | 19 | 15 | -4 (-6 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.02 | 0.02 | 0.31 | 0.28 | -0.01 (-0.03 to 0) | no difference |
| Click to first change (ms) | 137.25 | 99.5 | 125.4 | 104.7 | 122.35 | 100.4 | -26.8 (-37.75 to -20.7) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 45 | 44 | 45 | 44 | 45 | +1 (+1 to +1) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### x-spell

Kill Bo's Centaur Courser with a Blaze for exactly 3. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Blaze → button 3, total cost* → card Centaur Courser @1 → button Confirm*
- B: hand Blaze → button 3, total cost* → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8974 | 6468 | 8958 | 6483 | 7804 | 5679 | -2368.67 (-2506 to -2125) | better |
| New words to read | 124 | 80 | 119 | 80 | 78 | 49 | -37.33 (-44 to -29) | better |
| Boxes that moved | 11 | 5 | 12 | 6 | 16 | 15 | -4.33 (-6 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.08 | 0.08 | 0.35 | 0.35 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 98.1 | 70.4 | 107.35 | 110.3 | 91.35 | 91.3 | -8.27 (-27.7 to +2.95) | no difference |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### divide-damage

Use Arc Lightning: 2 damage to Bo's Grizzly Bears and 1 to Bo's Llanowar Elves. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → card Grizzly Bears @1 → button Confirm*
- B: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → card Grizzly Bears @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8027 | 5521 | 8048 | 5572 | 6867 | 4740 | -2369.67 (-2506 to -2127) | better |
| New words to read | 198 | 146 | 195 | 146 | 87 | 65 | -41 (-52 to -22) | better |
| Boxes that moved | 13 | 10 | 13 | 10 | 13 | 10 | -3 (-3 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.25 | 0.25 | 0.16 | 0.16 | 0.48 | 0.39 | -0.03 (-0.09 to 0) | unclear |
| Click to first change (ms) | 68.2 | 94.65 | 60.1 | 99.6 | 61.8 | 48.35 | +17.5 (-13.45 to +39.5) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 85 | +38.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### kicker

Kill Bo's 4/4 Serra Angel with Burst Lightning. Pay the extra cost (kicker) so that it deals 4. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Burst Lightning → row With kicker → card Serra Angel @1 → button Confirm*
- B: hand Burst Lightning → row With kicker → card Serra Angel @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8994 | 6488 | 8978 | 6503 | 7805 | 5680 | -2368.67 (-2506 to -2125) | better |
| New words to read | 195 | 107 | 146 | 107 | 83 | 56 | -51.33 (-88 to -27) | better |
| Boxes that moved | 9 | 5 | 9 | 7 | 18 | 15 | -3 (-4 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.08 | 0.04 | 0.35 | 0.35 | -0.01 (-0.04 to 0) | no difference |
| Click to first change (ms) | 137.5 | 82.2 | 157.65 | 79.2 | 119.75 | 85.7 | -55.93 (-78.45 to -34.05) | better |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### spare-creature-land

Cast Grizzly Bears. Keep Mutavault untapped: it can become a creature and block. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Grizzly Bears → button Confirm* → css [data-slot="primary-action"]
- B: hand Grizzly Bears → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6237 | 6237 | 6237 | 6237 | 5784 | 5784 | 0 (0 to 0) | no difference |
| New words to read | 107 | 95 | 99 | 85 | 79 | 78 | -9 (-14 to -1) | better |
| Boxes that moved | 19 | 19 | 19 | 19 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.16 | 0.16 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 110.9 | 71.4 | 70.4 | 59.6 | 67.2 | 93.9 | -7.87 (-39.5 to +26.7) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### enters-color

Cast Painter's Servant and choose blue for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Painter's Servant → button Confirm* → button Blue*
- B: hand Painter's Servant → button Blue*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7108 | 4781 | 7025 | 4770 | 5987 | 3885 | -2228 (-2327 to -2102) | better |
| New words to read | 124 | 95 | 127 | 98 | 62 | 38 | -27.33 (-29 to -24) | better |
| Boxes that moved | 23 | 20 | 20 | 17 | 14 | 14 | -2 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.01 | 0.02 | 0.02 | 0.22 | 0.22 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 136.8 | 84.9 | 107.6 | 105.15 | 113.3 | 69.1 | -32.85 (-51.9 to -2.45) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### sacrifice-cost

Cast Village Rites and sacrifice your Llanowar Elves for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Village Rites → card Llanowar Elves @0 → button Confirm*
- B: hand Village Rites → card Llanowar Elves @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6646 | 4203 | 6633 | 4226 | 5883 | 3782 | -2317 (-2443 to -2101) | better |
| New words to read | 95 | 74 | 93 | 58 | 64 | 28 | -30.67 (-36 to -21) | better |
| Boxes that moved | 11 | 4 | 9 | 5 | 7 | 3 | -5 (-7 to -4) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.05 | 0.09 | 0.04 | 0.07 | 0.05 | -0.04 (-0.05 to -0.02) | no difference |
| Click to first change (ms) | 119.8 | 102.8 | 103 | 145.15 | 125.2 | 127.15 | +9.03 (-17 to +42.15) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 85 | +38.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### flashback

Cast Faithless Looting from your graveyard and throw away your two Mountains. Fewest: 4 presses, 2 questions. Weight 1.

- A: hand Faithless Looting → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*
- B: hand Faithless Looting → hand Mountain → hand Mountain #2 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8971 | 6181 | 8976 | 6212 | 7008 | 4581 | -2660.33 (-2790 to -2427) | better |
| New words to read | 159 | 141 | 150 | 131 | 95 | 69 | -21 (-26 to -18) | better |
| Boxes that moved | 35 | 28 | 31 | 26 | 15 | 15 | -4 (-7 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.03 | 0.03 | 0.16 | 0.16 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 130.3 | 161.95 | 116.8 | 115 | 79.5 | 52.4 | +0.92 (-27.1 to +31.65) | no difference |
| Accessibility faults (axe) | 10 | 10 | 8 | 8 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### why-no-life

You cannot gain life. Find out which card does that. Fewest: 1 presses, 1 questions. Weight 1.

- A: css [data-seat="0"] [data-effect="CantGainLife"]
- B: css [data-seat="0"] [data-effect="CantGainLife"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2595 | 2595 | 2567 | 2567 | 1952 | 1952 | 0 (0 to 0) | no difference |
| New words to read | 10 | 10 | 10 | 10 | 10 | 10 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 143.8 | 140.3 | 152.8 | 133.2 | 149 | 93.2 | -26.3 (-55.8 to -3.5) | unclear |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 24 | 24 | 24 | 24 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### commander-damage

Find out how much damage Cy's commander has dealt to you. Fewest: 1 presses, 1 questions. Weight 1.

- A: css [data-seat="0"] [data-slot="commander-damage"][aria-label*="Mirri"]
- B: css [data-seat="0"] [data-slot="commander-damage"][aria-label*="Mirri"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2593 | 2593 | 2562 | 2562 | 1924 | 1924 | 0 (0 to 0) | no difference |
| New words to read | 11 | 11 | 11 | 11 | 11 | 11 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 147.5 | 143.2 | 92.3 | 132.5 | 336.4 | 193.7 | -35.6 (-142.7 to +40.2) | unclear |
| Accessibility faults (axe) | 13 | 13 | 11 | 11 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 24 | 24 | 24 | 24 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-watch

Find the card in Bo's graveyard that Bo can still cast from there. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Graveyard* @1
- B: button Graveyard* @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2556 | 2556 | 2529 | 2529 | 2071 | 2071 | 0 (0 to 0) | no difference |
| New words to read | 23 | 23 | 23 | 23 | 23 | 23 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 120.4 | 188.4 | 232.6 | 115.9 | 236.2 | 55.1 | -76.6 (-181.1 to +68) | unclear |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### scry-bottom

Cast Opt. You have enough lands, so put the Island you look at on the bottom of your library. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Opt → button Confirm* → button Send Island* → button Confirm*
- B: hand Opt → button Send Island* → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7650 | 5342 | 7597 | 5371 | 6661 | 4562 | -2211 (-2308 to -2099) | better |
| New words to read | 150 | 117 | 138 | 111 | 111 | 74 | -32.33 (-37 to -27) | better |
| Boxes that moved | 23 | 22 | 25 | 23 | 10 | 10 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.06 | 0.04 | 0.12 | 0.12 | -0.01 (-0.03 to +0) | no difference |
| Click to first change (ms) | 83.4 | 31.6 | 78.1 | 66.1 | 48.35 | 63.5 | -16.22 (-51.8 to +15.15) | unclear |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### search-land

Cast Rampant Growth and fetch a Swamp. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Rampant Growth → button Confirm* → pick Swamp → button Confirm*
- B: hand Rampant Growth → pick Swamp → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7712 | 5398 | 7633 | 5391 | 6687 | 4610 | -2211 (-2314 to -2077) | better |
| New words to read | 167 | 142 | 167 | 142 | 88 | 66 | -24 (-25 to -22) | better |
| Boxes that moved | 23 | 20 | 19 | 15 | 9 | 9 | -2.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.01 | 0.02 | 0.02 | 0.14 | 0.14 | 0 (-0.01 to +0) | no difference |
| Click to first change (ms) | 100.05 | 175.2 | 114.65 | 74.7 | 98.4 | 65.1 | +0.63 (-39.95 to +75.15) | unclear |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### order-top

Cast Index and arrange the cards so that you draw Serra Angel next. Fewest: 3 presses, 2 questions. Weight 1.

- A: hand Index → button Confirm* → button Put Serra Angel first → button Confirm*
- B: hand Index → button Put Serra Angel first → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7734 | 5481 | 7570 | 5437 | 6771 | 4714 | -2147.67 (-2253 to -2057) | better |
| New words to read | 151 | 120 | 150 | 107 | 110 | 71 | -37.67 (-43 to -31) | better |
| Boxes that moved | 23 | 22 | 30 | 28 | 23 | 23 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.04 | 0.05 | 0.15 | 0.16 | +0 (0 to +0.01) | no difference |
| Click to first change (ms) | 106.3 | 86.7 | 72.6 | 76.8 | 67.1 | 87.1 | +1.53 (-19.6 to +20) | no difference |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### may-trigger

Cast Reclamation Sage and use it to destroy Bo's Bonesplitter. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Reclamation Sage → button Confirm* → card Bonesplitter @1 → button Destroy
- B: hand Reclamation Sage → card Bonesplitter @1 → button Destroy

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9067 | 6666 | 9109 | 6750 | 8126 | 6076 | -2270 (-2401 to -2050) | better |
| New words to read | 149 | 115 | 135 | 102 | 75 | 46 | -32 (-34 to -29) | better |
| Boxes that moved | 17 | 14 | 17 | 12 | 11 | 11 | -2.67 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.06 | 0.1 | 0.29 | 0.29 | +0.01 (0 to +0.04) | no difference |
| Click to first change (ms) | 131.25 | 105.3 | 150.6 | 108.8 | 90.8 | 97.1 | -20.48 (-41.8 to +6.3) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### order-triggers

Your two creatures trigger at once. Let Blood Artist happen first, then Zulaport Cutthroat. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Confirm*
- B: button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2410 | 2410 | 2385 | 2385 | 2069 | 2069 | 0 (0 to 0) | no difference |
| New words to read | 27 | 27 | 27 | 27 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes that moved | 2 | 2 | 2 | 2 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.05 | 0.05 | 0.15 | 0.15 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 172.8 | 115.9 | 168 | 152.2 | 159.2 | 114.7 | -39.07 (-56.9 to -15.8) | unclear |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 7 | 7 | 0 (0 to 0) | no difference |

### replacement

Two of your cards want to change how many counters are added. Apply Hardened Scales first. Fewest: 1 presses, 1 questions. Weight 1.

- A: row Hardened Scales
- B: row Hardened Scales

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2129 | 2129 | 2102 | 2102 | 1834 | 1834 | 0 (0 to 0) | no difference |
| New words to read | 19 | 19 | 19 | 19 | 15 | 15 | 0 (0 to 0) | no difference |
| Boxes that moved | 3 | 3 | 3 | 3 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.14 | 0.14 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 103.1 | 102.5 | 120.5 | 83.6 | 96.8 | 85.7 | -16.2 (-36.9 to -0.6) | no difference |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 10 | 10 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 184 | 184 | 184 | 184 | 100 | 100 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 5 | 5 | 0 (0 to 0) | no difference |

### name-card

Cast Sorcerous Spyglass, look at Bo's hand and name Garruk Wildspeaker. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Sorcerous Spyglass → button Confirm* → button Garruk Wildspeaker
- B: hand Sorcerous Spyglass → button Garruk Wildspeaker

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7082 | 4777 | 6990 | 4768 | 5987 | 3889 | -2208.33 (-2305 to -2098) | better |
| New words to read | 108 | 78 | 109 | 78 | 59 | 33 | -29 (-31 to -26) | better |
| Boxes that moved | 14 | 10 | 14 | 10 | 13 | 12 | -3 (-4 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.32 | 0.32 | 0 (0 to +0) | no difference |
| Click to first change (ms) | 75.6 | 86.5 | 102.9 | 96.2 | 105.9 | 76.55 | -8.38 (-29.35 to +10.9) | no difference |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 4 | 4 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### loyalty

Use Garruk to make a 3/3 Beast. Fewest: 2 presses, 2 questions. Weight 2.

- A: card Garruk Wildspeaker @0 → row Beast
- B: card Garruk Wildspeaker @0 → row Beast

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4240 | 4240 | 4196 | 4196 | 3918 | 3918 | 0 (0 to 0) | no difference |
| New words to read | 57 | 57 | 57 | 57 | 51 | 51 | 0 (0 to 0) | no difference |
| Boxes that moved | 16 | 16 | 12 | 12 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.06 | 0.06 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 58.25 | 138.1 | 74.2 | 138.3 | 79.1 | 106.05 | +56.97 (+26.95 to +79.85) | worse |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 54 | 54 | 54 | 54 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### equip

Put Bonesplitter on your Centaur Courser. Fewest: 2 presses, 2 questions. Weight 2.

- A: card Bonesplitter @0 → card Centaur Courser @0 → button Confirm*
- B: card Bonesplitter @0 → card Centaur Courser @0 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6551 | 6551 | 6515 | 6515 | 5866 | 5866 | 0 (0 to 0) | no difference |
| New words to read | 107 | 93 | 93 | 88 | 45 | 45 | -6.33 (-14 to 0) | unclear |
| Boxes that moved | 7 | 7 | 6 | 7 | 7 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.03 | 0.03 | 0.09 | 0.09 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 180 | 120.9 | 106.3 | 217.2 | 78.7 | 114.4 | +29.17 (-59.1 to +110.9) | unclear |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### to-combat

Keep your cards for now. Move on to combat so that you can attack. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2405 | 2405 | 2358 | 2358 | 2065 | 2065 | 0 (0 to 0) | no difference |
| New words to read | 25 | 25 | 23 | 23 | 19 | 19 | 0 (0 to 0) | no difference |
| Boxes that moved | 12 | 12 | 5 | 5 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 36.5 | 82.2 | 55.3 | 37 | 71.1 | 53.8 | +3.37 (-18.3 to +45.7) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-all

Attack Bo with both of your creatures. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]
- B: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4964 | 4964 | 4908 | 4908 | 3816 | 3816 | 0 (0 to 0) | no difference |
| New words to read | 57 | 57 | 57 | 57 | 46 | 47 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 13 | 13 | 18 | 18 | 1 | 3 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.12 | 0.12 | 0.06 | 0.06 | 0 (0 to +0) | no difference |
| Click to first change (ms) | 141.9 | 147.8 | 132.4 | 111.9 | 107.7 | 89.8 | -10.83 (-20.5 to +5.9) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 4 | 4 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-one

Attack Bo with Centaur Courser only. Keep the others home. Fewest: 2 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5125 | 5125 | 5125 | 5125 | 4124 | 4124 | 0 (0 to 0) | no difference |
| New words to read | 78 | 79 | 79 | 79 | 39 | 39 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 9 | 9 | 18 | 18 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.04 | 0.04 | 0.05 | 0.05 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 220.9 | 196.7 | 111.8 | 91.9 | 158.5 | 178.9 | -7.9 (-24.2 to +20.4) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 4 | 4 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-split

Attack Bo with Centaur Courser and Di with Grizzly Bears. Fewest: 5 presses, 1 questions. Weight 2.

- A: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → player 1 → card Grizzly Bears @0 → player 3 → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7261 | 7261 | 7373 | 7373 | 6510 | 6510 | 0 (0 to 0) | no difference |
| New words to read | 147 | 147 | 135 | 129 | 71 | 71 | -2 (-6 to 0) | unclear |
| Boxes that moved | 18 | 18 | 21 | 21 | 17 | 17 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.14 | 0.13 | 0.14 | 0.07 | 0.07 | +0 (+0 to +0) | no difference |
| Click to first change (ms) | 107 | 178.6 | 157.4 | 149.7 | 155.3 | 117.65 | +8.75 (-37.65 to +71.6) | unclear |
| Accessibility faults (axe) | 16 | 16 | 15 | 15 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 8 | 8 | 7 | 7 | 2 | 2 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-none

Don't attack this turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No attack|No attacks|None|Attack with nothing
- B: button No attack|No attacks|None|Attack with nothing

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2473 | 2473 | 2424 | 2424 | 2074 | 2074 | 0 (0 to 0) | no difference |
| New words to read | 20 | 20 | 20 | 20 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes that moved | 9 | 9 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.04 | 0.04 | 0.01 | 0.01 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 83.7 | 192.5 | 116.5 | 86.2 | 35 | 112.1 | +51.87 (-30.3 to +108.8) | unclear |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 6 | 6 | 5 | 5 | 2 | 2 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### block-one

Block Bo's Hill Giant with your Centaur Courser. Fewest: 2 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → button Confirm*
- B: card Centaur Courser @0 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3115 | 3115 | 3081 | 3081 | 2573 | 2573 | 0 (0 to 0) | no difference |
| New words to read | 95 | 95 | 92 | 78 | 58 | 55 | -5.67 (-14 to 0) | unclear |
| Boxes that moved | 6 | 6 | 10 | 11 | 7 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.09 | 0.1 | 0.14 | 0.13 | 0 (-0.01 to +0.01) | no difference |
| Click to first change (ms) | 233.3 | 282.35 | 231.9 | 169.25 | 262.05 | 177.75 | -32.63 (-84.3 to +49.05) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### block-choose

Two creatures attack you. Block Bo's Goblin Piker with your Centaur Courser and let the other through. Fewest: 3 presses, 1 questions. Weight 3.

- A: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*
- B: card Centaur Courser @0 → card Goblin Piker @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3837 | 3837 | 3820 | 3820 | 3164 | 3164 | 0 (0 to 0) | no difference |
| New words to read | 106 | 106 | 102 | 102 | 31 | 52 | +7 (0 to +21) | unclear |
| Boxes that moved | 9 | 9 | 9 | 9 | 8 | 6 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.11 | 0.11 | 0.1 | 0.1 | 0.17 | 0.16 | 0 (-0.01 to 0) | no difference |
| Click to first change (ms) | 117.9 | 125.5 | 141.3 | 124.7 | 161.6 | 137.1 | -11.17 (-24.5 to +7.6) | no difference |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### block-double

Block Bo's Craw Wurm with both of your creatures. Fewest: 3 presses, 1 questions. Weight 2.

- A: card Centaur Courser @0 → card Grizzly Bears @0 → button Confirm*
- B: card Centaur Courser @0 → card Grizzly Bears @0 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3629 | 3629 | 3592 | 3592 | 3029 | 3029 | 0 (0 to 0) | no difference |
| New words to read | 73 | 73 | 78 | 78 | 23 | 23 | 0 (0 to 0) | no difference |
| Boxes that moved | 4 | 4 | 10 | 10 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.05 | 0.05 | 0.01 | 0.01 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 153.9 | 169.4 | 148.2 | 141.4 | 116.1 | 116.6 | +3.07 (-6.8 to +15.5) | no difference |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### block-none

Don't block. Take the damage. Fewest: 1 presses, 1 questions. Weight 3.

- A: button No blocks|No block
- B: button No blocks|No block

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2448 | 2448 | 2392 | 2392 | 2074 | 2074 | 0 (0 to 0) | no difference |
| New words to read | 34 | 34 | 34 | 34 | 22 | 22 | 0 (0 to 0) | no difference |
| Boxes that moved | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.04 | 0.04 | 0.03 | 0.03 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 126.1 | 114.5 | 89.1 | 128.6 | 137.3 | 91.1 | -6.1 (-46.2 to +39.5) | no difference |
| Accessibility faults (axe) | 6 | 6 | 5 | 5 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### trample-damage

Your 6/6 with trample is blocked by a 3/3 and a 2/2. Kill both and give Bo the rest of the damage. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Confirm*
- B: button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2410 | 2410 | 2392 | 2392 | 2072 | 2072 | 0 (0 to 0) | no difference |
| New words to read | 54 | 55 | 54 | 54 | 31 | 31 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 11 | 11 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.04 | 0.03 | 0.24 | 0.24 | 0 (-0.01 to +0) | no difference |
| Click to first change (ms) | 199 | 88.4 | 99.5 | 140.5 | 98.5 | 183.9 | +5.27 (-110.6 to +85.4) | unclear |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 5 | 5 | 0 (0 to 0) | no difference |

### combat-trick

Your Grizzly Bears are blocked by a 3/3. Save them with Giant Growth. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Giant Growth → card Grizzly Bears @0 → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6646 | 4203 | 6633 | 4226 | 5883 | 3782 | -2317 (-2443 to -2101) | better |
| New words to read | 118 | 101 | 118 | 103 | 73 | 55 | -16.67 (-18 to -15) | better |
| Boxes that moved | 16 | 13 | 16 | 11 | 6 | 3 | -3.67 (-5 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.09 | 0.14 | 0.09 | 0.19 | 0.16 | -0.04 (-0.05 to -0.03) | no difference |
| Click to first change (ms) | 205.4 | 164.9 | 90.5 | 179.6 | 147.8 | 54.6 | -14.87 (-93.2 to +89.1) | unclear |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 85 | +38.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### counter-spell

Bo casts Hill Giant. Stop it with Counterspell. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Counterspell → pick Hill Giant → button Confirm*
- B: hand Counterspell → pick Hill Giant

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7066 | 4661 | 6971 | 4649 | 5972 | 3850 | -2283 (-2405 to -2122) | better |
| New words to read | 100 | 72 | 86 | 68 | 81 | 46 | -27 (-35 to -18) | better |
| Boxes that moved | 10 | 4 | 10 | 5 | 18 | 11 | -6 (-7 to -5) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.29 | 0.29 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 139.6 | 117.15 | 117 | 146.15 | 74.4 | 56.65 | -3.68 (-22.45 to +29.15) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 67 | 44 | 67 | 44 | 80 | +27.33 (+23 to +36) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### let-resolve

Bo casts Hill Giant. You don't mind. Let it happen. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2410 | 2410 | 2364 | 2364 | 2065 | 2065 | 0 (0 to 0) | no difference |
| New words to read | 20 | 20 | 18 | 18 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes that moved | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.13 | 0.13 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 46.1 | 119.6 | 40.5 | 99.9 | 63.6 | 42 | +37.1 (-21.6 to +73.5) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### end-turn

Keep your cards. End your turn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button End turn*
- B: button End turn*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2366 | 2366 | 2310 | 2310 | 3987 | 3987 | 0 (0 to 0) | no difference |
| New words to read | 17 | 20 | 17 | 17 | 23 | 23 | +1 (0 to +3) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.08 | 0.08 | 0.06 | 0.05 | 0 (-0.01 to 0) | no difference |
| Click to first change (ms) | 19.3 | 63.7 | 26.1 | 29.3 | 217.3 | 301.85 | +44.05 (+3.2 to +84.55) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### discard-hand-size

End your turn. You have one card too many: throw away a Forest. Fewest: 2 presses, 2 questions. Weight 1.

- A: button End turn* → hand Forest → button Confirm*
- B: button End turn* → hand Forest → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5735 | 5735 | 5676 | 5676 | 6542 | 6542 | 0 (0 to 0) | no difference |
| New words to read | 71 | 71 | 69 | 70 | 42 | 42 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 29 | 29 | 27 | 27 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.04 | 0.04 | 0.06 | 0.06 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 73.9 | 45.1 | 37.1 | 37.9 | 116 | 90.45 | -17.85 (-28.8 to +0.8) | no difference |
| Accessibility faults (axe) | 12 | 12 | 10 | 10 | 10 | 10 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### loop

Your cards repeat themselves for as long as you like. Run them 10 times. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Repeat 10 times
- B: button Repeat 10 times

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2458 | 2458 | 2423 | 2423 | 1920 | 1920 | 0 (0 to 0) | no difference |
| New words to read | 52 | 52 | 52 | 52 | 15 | 15 | 0 (0 to 0) | no difference |
| Boxes that moved | 5 | 5 | 5 | 5 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.13 | 0.13 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 160.8 | 99.5 | 172.5 | 140.1 | 87.6 | 92.8 | -29.5 (-61.3 to +5.2) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 6 | 6 | 0 (0 to 0) | no difference |

### reroll-die

You rolled a die. Keep what you rolled. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Keep the results
- B: button Keep the results

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2436 | 2436 | 2412 | 2412 | 2069 | 2069 | 0 (0 to 0) | no difference |
| New words to read | 25 | 24 | 25 | 24 | 20 | 20 | -0.67 (-1 to 0) | no difference |
| Boxes that moved | 4 | 4 | 4 | 4 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 132 | 95 | 102.4 | 92 | 62.7 | 161.2 | +17.03 (-37 to +98.5) | unclear |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 2 | 2 | 0 (0 to 0) | no difference |

### block-piles

Bo hides who attacks. Put Centaur Courser in the first pile and Silvercoat Lion in the second. Fewest: 3 presses, 1 questions. Weight 1.

- A: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*
- B: button Centaur Courser in pile 1 → button Silvercoat Lion in pile 2 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3953 | 3953 | 3882 | 3882 | 3161 | 3161 | 0 (0 to 0) | no difference |
| New words to read | 50 | 53 | 49 | 50 | 36 | 36 | +1.33 (0 to +3) | no difference |
| Boxes that moved | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.19 | 0.19 | 0.17 | 0.17 | 0.3 | 0.3 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 45.7 | 37.7 | 86.9 | 64.8 | 50.9 | 49.4 | -10.53 (-22.1 to -1.5) | no difference |
| Accessibility faults (axe) | 8 | 8 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 40 | 40 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 6 | 6 | 0 (0 to 0) | no difference |

### sectors

Your planeswalker splits the battlefield. Put Centaur Courser in the beta sector. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Centaur Courser in beta → button Confirm*
- B: button Centaur Courser in beta → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3258 | 3258 | 3176 | 3176 | 2576 | 2576 | 0 (0 to 0) | no difference |
| New words to read | 15 | 15 | 15 | 15 | 14 | 14 | 0 (0 to 0) | no difference |
| Boxes that moved | 6 | 6 | 6 | 6 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.16 | 0.16 | 0.14 | 0.14 | 0.13 | 0.13 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 46.4 | 79.75 | 96.15 | 58.1 | 57 | 28.35 | -11.12 (-38.05 to +33.35) | no difference |
| Accessibility faults (axe) | 6 | 6 | 5 | 5 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 4 | 4 | 0 (0 to 0) | no difference |

### team-attack

Attack the other team with both of your creatures. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]
- B: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4219 | 4219 | 4168 | 4168 | 3816 | 3816 | 0 (0 to 0) | no difference |
| New words to read | 56 | 56 | 57 | 56 | 44 | 42 | -1 (-2 to 0) | no difference |
| Boxes that moved | 13 | 13 | 17 | 17 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.16 | 0.16 | 0.12 | 0.15 | 0.07 | 0.07 | +0.01 (0 to +0.04) | no difference |
| Click to first change (ms) | 120.8 | 143.6 | 134.5 | 169.9 | 168.9 | 229.8 | +39.7 (+22.8 to +60.9) | unclear |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 6 | 6 | 6 | 6 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### team-burn

Deal 3 damage to the other team with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Lightning Bolt → player 1 → button Confirm*
- B: hand Lightning Bolt → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7072 | 4498 | 7133 | 4597 | 6089 | 3956 | -2414.33 (-2574 to -2133) | better |
| New words to read | 97 | 72 | 90 | 68 | 82 | 60 | -23 (-25 to -22) | better |
| Boxes that moved | 16 | 12 | 10 | 8 | 12 | 9 | -3 (-4 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.4 | 0.4 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 165.7 | 135.1 | 125.4 | 201.7 | 142 | 131.2 | +11.63 (-30.6 to +76.3) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 62 | 44 | 44 | +21.67 (0 to +47) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### team-help

Make your teammate Cy's Grizzly Bears bigger with Giant Growth. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Giant Growth → card Grizzly Bears @2 → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @2

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6825 | 4360 | 6844 | 4408 | 5955 | 3840 | -2338.67 (-2465 to -2115) | better |
| New words to read | 114 | 93 | 89 | 93 | 64 | 45 | -12 (-21 to +4) | unclear |
| Boxes that moved | 16 | 11 | 8 | 7 | 12 | 9 | -3 (-5 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.05 | 0.01 | 0.05 | 0.41 | 0.41 | +0.03 (0 to +0.04) | no difference |
| Click to first change (ms) | 146.5 | 144.55 | 166 | 108.25 | 99.8 | 183.9 | +8.13 (-57.75 to +84.1) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 80 | +36.67 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### chat-say

Tell the table: good game. Fewest: 1 presses, 1 questions. Weight 1.

- A: tab Chat → field Message to the table → button Send
- B: tab Chat → field Message to the table → button Send

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7881 | 7881 | 7811 | 7811 | 8547 | 8547 | 0 (0 to 0) | no difference |
| New words to read | 1 | 1 | 1 | 1 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 32.4 | 34.7 | 23.2 | 20.3 | 62.65 | 47.85 | -5.13 (-14.8 to +2.3) | no difference |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### chat-react

Show the table that you are amazed. Fewest: 1 presses, 1 questions. Weight 1.

- A: button React → button Wow
- B: button React → button Wow

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4671 | 4671 | 4621 | 4621 | 3922 | 3922 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 125.45 | 107.65 | 121.55 | 101.3 | 136.6 | 121.6 | -17.68 (-20.25 to -15) | no difference |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### feedback-table

You looked for a button that takes a tapped land back and found none. Tell the people who make this, in a few words. Fewest: 3 presses, 2 questions. Weight 1.

- A: button Table menu → button Feedback → button Hard to use → field What did you want to do? → button Send
- B: button Table menu → button Feedback → button Hard to use → field What did you want to do? → button Send

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 2 | -0.33 (-1 to 0) | unclear |
| Windows opened | 2 | 2 | 2 | 2 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 14952 | 14952 | 14907 | 14907 | 13422 | 12072 | -450 (-1350 to 0) | unclear |
| New words to read | 126 | 119 | 119 | 119 | 126 | 119 | -4.67 (-7 to 0) | unclear |
| Boxes that moved | 1 | 15 | 15 | 15 | 1 | 15 | +9.33 (0 to +14) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 49 | 48.7 | 36.5 | 42.1 | 39.1 | 87.8 | +18 (-0.3 to +48.7) | no difference |
| Accessibility faults (axe) | 5 | 5 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### watch-graveyard

You are watching. Look through the cards in Bo's graveyard. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Graveyard* @1
- B: button Graveyard* @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2556 | 2556 | 2529 | 2529 | 2071 | 2071 | 0 (0 to 0) | no difference |
| New words to read | 13 | 13 | 13 | 13 | 13 | 13 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 67.9 | 69.3 | 95.3 | 170.2 | 79.7 | 84.5 | +27.03 (+1.4 to +74.9) | unclear |
| Accessibility faults (axe) | 7 | 7 | 4 | 4 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### watch-side

You are watching. Look at the cards in Bo's hand. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Watch from Bo's side
- B: button Watch from Bo's side

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2619 | 2619 | 2589 | 2589 | 2109 | 2109 | 0 (0 to 0) | no difference |
| New words to read | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes that moved | 11 | 11 | 11 | 11 | 9 | 9 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 203.9 | 308.5 | 196 | 204 | 201.1 | 54.3 | -11.4 (-146.8 to +104.6) | unclear |
| Accessibility faults (axe) | 7 | 7 | 4 | 4 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 24 | 24 | 24 | 24 | 24 | 24 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### watch-log

You are watching. Open the log to read what happened so far. Fewest: 1 presses, 1 questions. Weight 1.

- A: tab Log
- B: tab Log

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2529 | 2529 | 2493 | 2493 | 4023 | 4023 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 768.3 | – | 386.5 | – | 122.9 | 153.4 | +30.5 (+30.5 to +30.5) | no difference |
| Accessibility faults (axe) | 7 | 7 | 4 | 4 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### keep-hand-keys

This opening hand is good. Keep it. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: key k
- B: key k

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 1630 | 1630 | 1630 | 1630 | 1630 | 1630 | 0 (0 to 0) | no difference |
| New words to read | 18 | 18 | 17 | 17 | 15 | 15 | 0 (0 to 0) | no difference |
| Boxes that moved | 12 | 12 | 12 | 12 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.01 | 0.01 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 74.7 | 92.3 | 104.2 | 104.4 | 59.4 | 71.2 | +9.87 (+0.2 to +17.6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### play-land-keys

Play the Forest from your hand. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: hand Forest
- B: hand Forest

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 1910 | 1910 | 1910 | 1910 | 1910 | 1910 | 0 (0 to 0) | no difference |
| New words to read | 16 | 23 | 20 | 20 | 17 | 17 | +2.33 (0 to +7) | unclear |
| Boxes that moved | 14 | 14 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.01 | 0.01 | 0.04 | 0.04 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 85.1 | 97.2 | 88 | 55.5 | 60.3 | 72.1 | -2.87 (-32.5 to +12.1) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-creature-keys

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: hand Grizzly Bears → key Enter
- B: hand Grizzly Bears

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 3540 | 1910 | 3540 | 1910 | 3540 | 1910 | -1630 (-1630 to -1630) | better |
| New words to read | 75 | 37 | 76 | 32 | 48 | 31 | -33 (-44 to -17) | better |
| Boxes that moved | 16 | 15 | 12 | 11 | 5 | 5 | -0.67 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.13 | 0.13 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 46.3 | 108.9 | 73.55 | 82.8 | 131.3 | 107.2 | +15.92 (-24.1 to +62.6) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### removal-keys

Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands. Use only the keyboard. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Doom Blade → card Centaur Courser @1 → key Enter
- B: hand Doom Blade → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 5450 | 3820 | 5450 | 3820 | 5450 | 3820 | -1630 (-1630 to -1630) | better |
| New words to read | 109 | 78 | 111 | 77 | 61 | 40 | -28.67 (-34 to -21) | better |
| Boxes that moved | 11 | 3 | 8 | 4 | 7 | 6 | -4.33 (-8 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.23 | 0.16 | 0.18 | 0.12 | 0.18 | 0.16 | -0.05 (-0.07 to -0.03) | better |
| Click to first change (ms) | 97.8 | 88.7 | 125.6 | 82.95 | 140.7 | 135.7 | -18.92 (-42.65 to -5) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-player-keys

Deal 3 damage to Bo with Lightning Bolt. Use only the keyboard. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Lightning Bolt → key 1 → key Enter
- B: hand Lightning Bolt → key 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 5170 | 3540 | 5170 | 3540 | 5170 | 3540 | -1630 (-1630 to -1630) | better |
| New words to read | 95 | 70 | 97 | 72 | 60 | 43 | -22.33 (-25 to -17) | better |
| Boxes that moved | 16 | 12 | 12 | 7 | 2 | 1 | -3.33 (-5 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.05 | 0.05 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 60.8 | 60.55 | 46 | 160.2 | 90.9 | 52.85 | +25.3 (-38.05 to +114.2) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### modal-spell-keys

Use Boros Charm to deal 4 damage to Bo. Use only the keyboard. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Boros Charm → key 1 → key 1 → key Enter
- B: hand Boros Charm → key 1 → key 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6800 | 5170 | 6800 | 5170 | 6800 | 5170 | -1630 (-1630 to -1630) | better |
| New words to read | 167 | 134 | 164 | 127 | 109 | 82 | -32.33 (-37 to -27) | better |
| Boxes that moved | 19 | 13 | 12 | 6 | 19 | 15 | -5.33 (-6 to -4) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.02 | 0.02 | 0.02 | 0.3 | 0.28 | -0.01 (-0.03 to +0.01) | no difference |
| Click to first change (ms) | 44.05 | 75.7 | 59.15 | 59.6 | 82.35 | 74 | +7.92 (-8.35 to +31.65) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### to-combat-keys

Keep your cards for now. Move on to combat so that you can attack. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: css [data-slot="primary-action"]
- B: css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 1630 | 1630 | 1630 | 1630 | 1630 | 1630 | 0 (0 to 0) | no difference |
| New words to read | 25 | 25 | 23 | 23 | 19 | 19 | 0 (0 to 0) | no difference |
| Boxes that moved | 12 | 12 | 5 | 5 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.02 | 0.01 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 132.8 | 20 | 64.4 | 51.3 | 47.3 | 37.3 | -45.3 (-112.8 to -10) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-all-keys

Attack Bo with both of your creatures. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]
- B: button Attack with all|All → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3820 | 3820 | 3820 | 3820 | 3820 | 3820 | 0 (0 to 0) | no difference |
| New words to read | 57 | 57 | 57 | 57 | 47 | 47 | 0 (0 to 0) | no difference |
| Boxes that moved | 13 | 13 | 18 | 18 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.12 | 0.13 | 0.06 | 0.06 | +0 (0 to +0.01) | no difference |
| Click to first change (ms) | 130.3 | 156.9 | 114.1 | 88.2 | 85.6 | 131.6 | +15.57 (-25.9 to +46) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 4 | 4 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### attack-one-keys

Attack Bo with Centaur Courser only. Keep the others home. Use only the keyboard. Fewest: 2 presses, 1 questions. Weight 1.

- A: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]
- B: card Centaur Courser @0 → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4100 | 4100 | 4100 | 4100 | 4100 | 4100 | 0 (0 to 0) | no difference |
| New words to read | 78 | 78 | 78 | 78 | 72 | 71 | -0.33 (-1 to 0) | no difference |
| Boxes that moved | 9 | 9 | 18 | 18 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.04 | 0.04 | 0.05 | 0.05 | 0 (0 to +0) | no difference |
| Click to first change (ms) | 82.4 | 127.1 | 80.8 | 145.1 | 136.5 | 106.6 | +26.37 (-29.9 to +64.3) | unclear |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 4 | 4 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### block-one-keys

Block Bo's Hill Giant with your Centaur Courser. Use only the keyboard. Fewest: 2 presses, 1 questions. Weight 1.

- A: card Centaur Courser @0 → key Space
- B: card Centaur Courser @0 → key Space

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2190 | 2190 | 2190 | 2190 | 2190 | 2190 | 0 (0 to 0) | no difference |
| New words to read | 93 | 90 | 90 | 90 | 73 | 73 | -1 (-3 to 0) | no difference |
| Boxes that moved | 6 | 6 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.09 | 0.09 | 0.13 | 0.13 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 191.45 | 145.35 | 122.4 | 197.35 | 161.15 | 131.45 | -0.28 (-46.1 to +74.95) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### end-turn-keys

Keep your cards. End your turn. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: key Enter
- B: key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 1630 | 1630 | 1630 | 1630 | 1630 | 1630 | 0 (0 to 0) | no difference |
| New words to read | 17 | 20 | 17 | 17 | 20 | 17 | 0 (-3 to +3) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.08 | 0.08 | 0.05 | 0.06 | +0 (+0 to +0.01) | no difference |
| Click to first change (ms) | 41.8 | 20.2 | 62.9 | 53.7 | 8.1 | 18.2 | -6.9 (-21.6 to +10.1) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### discard-hand-size-keys

End your turn. You have one card too many: throw away a Forest. Use only the keyboard. Fewest: 2 presses, 2 questions. Weight 1.

- A: key Enter → key 4 → key Enter
- B: key Enter → key 4 → key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3540 | 3540 | 3540 | 3540 | 3540 | 3540 | 0 (0 to 0) | no difference |
| New words to read | 71 | 71 | 71 | 71 | 38 | 38 | 0 (0 to 0) | no difference |
| Boxes that moved | 28 | 28 | 26 | 26 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.04 | 0.04 | 0.06 | 0.05 | 0 (-0.01 to +0) | no difference |
| Click to first change (ms) | 206.6 | 97.1 | 106.1 | 95.3 | 27.9 | 30.3 | -39.3 (-109.5 to +2.4) | unclear |
| Accessibility faults (axe) | 12 | 12 | 10 | 10 | 10 | 10 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### vote-permanent

Cast Council's Judgment and vote for Centaur Courser. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Council's Judgment → button Confirm payment → card Centaur Courser @1
- B: hand Council's Judgment → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7028 | 4456 | 7118 | 4545 | 5943 | 3888 | -2400 (-2573 to -2055) | better |
| New words to read | 145 | 122 | 141 | 111 | 132 | 113 | -24 (-30 to -19) | better |
| Boxes that moved | 26 | 20 | 18 | 17 | 15 | 15 | -2.33 (-6 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.19 | 0.19 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 217.9 | 136.55 | 182.7 | 177.35 | 207.8 | 145.2 | -49.77 (-81.35 to -5.35) | unclear |
| Accessibility faults (axe) | 20 | 20 | 14 | 14 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 90 | 44 | 64 | 44 | 76 | +32.67 (+20 to +46) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### sacrifice-and-return

Return Serra Angel and Craw Wurm from your graveyard with Victimize. Sacrifice Grizzly Bears for it. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Victimize → pick Serra Angel → pick Craw Wurm → button Confirm payment → button Resolve* → card Grizzly Bears @0
- B: hand Victimize → pick Serra Angel → pick Craw Wurm → button Resolve* → card Grizzly Bears @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 5 | 6 | 5 | 6 | 5 | -1 (-1 to -1) | better |
| Questions one after another | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 11258 | 9708 | 11178 | 9628 | 10271 | 8385 | -1662 (-1886 to -1550) | better |
| New words to read | 296 | 255 | 276 | 243 | 158 | 129 | -34.33 (-41 to -29) | better |
| Boxes that moved | 33 | 29 | 29 | 24 | 16 | 13 | -4 (-5 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.04 | 0.1 | 0.06 | 0.36 | 0.32 | -0.04 (-0.05 to -0.04) | no difference |
| Click to first change (ms) | 129.8 | 88 | 94.15 | 135.3 | 97.05 | 52.7 | -15 (-44.35 to +41.15) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### enter-as-a-copy

Cast Phyrexian Metamorph and have it enter as a copy of Bo's Centaur Courser. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Phyrexian Metamorph → button Confirm payment → card Centaur Courser @1
- B: hand Phyrexian Metamorph → button Confirm payment → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6863 | 6863 | 6883 | 6883 | 5946 | 5946 | 0 (0 to 0) | no difference |
| New words to read | 170 | 165 | 144 | 167 | 92 | 88 | +4.67 (-5 to +23) | unclear |
| Boxes that moved | 26 | 26 | 16 | 21 | 5 | 5 | +1.67 (0 to +5) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.06 | 0.06 | 0.05 | 0.05 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 121.3 | 165.6 | 150.4 | 110.7 | 133.4 | 64.6 | -21.4 (-68.8 to +44.3) | unclear |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### search-two-places

Cast Cultivate: find a Forest and an Island, put the Forest onto the battlefield and the Island into your hand. Fewest: 4 presses, 3 questions. Weight 3.

- A: hand Cultivate → button Confirm payment → pick Forest → pick Island → button Confirm*
- B: hand Cultivate → pick Forest → pick Island → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8440 | 6195 | 8318 | 6191 | 7122 | 5049 | -2148.33 (-2245 to -2073) | better |
| New words to read | 192 | 165 | 188 | 157 | 121 | 84 | -31.67 (-37 to -27) | better |
| Boxes that moved | 18 | 13 | 24 | 13 | 9 | 7 | -6 (-11 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.1 | 0.12 | +0.01 (0 to +0.01) | no difference |
| Click to first change (ms) | 90.6 | 98.65 | 89.3 | 53.25 | 92.3 | 61.65 | -19.55 (-36.05 to +8.05) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### copy-new-target

Bo casts Lightning Bolt at your Serra Angel. Copy it with Narset's Reversal and aim the copy at Bo. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Narset's Reversal → css [data-candidate] → button Confirm payment → player 1
- B: hand Narset's Reversal → css [data-candidate] → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9287 | 6916 | 9143 | 6886 | 8117 | 5829 | -2305.33 (-2371 to -2257) | better |
| New words to read | 164 | 120 | 163 | 121 | 96 | 73 | -36.33 (-44 to -23) | better |
| Boxes that moved | 15 | 9 | 15 | 8 | 22 | 16 | -6.33 (-7 to -6) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.1 | 0.08 | 0.12 | 0.09 | 0.36 | 0.33 | -0.03 (-0.03 to -0.03) | no difference |
| Click to first change (ms) | 148.9 | 179.6 | 160 | 177.2 | 136.2 | 120.1 | +10.6 (-16.1 to +30.7) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 67 | 44 | 67 | 44 | 48 | +16.67 (+4 to +23) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### gift

Cast Dawn's Truce and promise Bo a card as the gift. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Dawn's Truce → button Gift a card to Bo* → button Confirm payment
- B: hand Dawn's Truce → button Gift a card to Bo*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6985 | 4518 | 6966 | 4522 | 6007 | 3907 | -2337 (-2467 to -2100) | better |
| New words to read | 142 | 105 | 138 | 105 | 89 | 61 | -32.67 (-37 to -28) | better |
| Boxes that moved | 21 | 20 | 20 | 20 | 16 | 13 | -1.33 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.03 | 0.05 | 0.03 | 0.36 | 0.33 | -0.02 (-0.03 to -0.02) | no difference |
| Click to first change (ms) | 121.6 | 82.55 | 82.8 | 82.05 | 91.8 | 48.45 | -27.72 (-43.35 to -0.75) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### up-to-one-mode

Cast Opt. Use Hullbreaker Horror to return Bo's Centaur Courser to their hand. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Opt → button Confirm payment → button Return target nonland* → card Centaur Courser @1
- B: hand Opt → button Return target nonland* → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 2 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9101 | 6840 | 9054 | 6880 | 7891 | 5790 | -2178.67 (-2261 to -2101) | better |
| New words to read | 201 | 173 | 202 | 172 | 118 | 95 | -27 (-30 to -23) | better |
| Boxes that moved | 9 | 6 | 7 | 6 | 22 | 21 | -1.67 (-3 to -1) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.06 | 0.13 | 0.06 | 0.41 | 0.39 | -0.05 (-0.06 to -0.03) | better |
| Click to first change (ms) | 121.2 | 101.9 | 121.55 | 73.3 | 91.9 | 55.7 | -34.58 (-48.25 to -19.3) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 64 | 44 | 64 | 44 | 45 | +13.67 (+1 to +20) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### foretell

Exile Delayed Blast Fireball from your hand for {2}, so that you can cast it for less on a later turn. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Delayed Blast Fireball → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment
- B: hand Delayed Blast Fireball → css [data-slot=ability-chooser] [role=menuitem] >> nth=1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 1 | 1 | 1 | 1 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6789 | 4336 | 6758 | 4329 | 5750 | 3836 | -2265.33 (-2453 to -1914) | better |
| New words to read | 94 | 48 | 90 | 46 | 66 | 39 | -39 (-46 to -27) | better |
| Boxes that moved | 17 | 15 | 13 | 11 | 0 | 0 | -1.33 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 67.9 | 75.05 | 45.5 | 71.4 | 100.9 | 59.5 | -2.78 (-41.4 to +25.9) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 50 | 44 | 50 | 44 | 50 | +6 (+6 to +6) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### suspend

Suspend Search for Tomorrow for one green mana. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Search for Tomorrow → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment
- B: hand Search for Tomorrow → css [data-slot=ability-chooser] [role=menuitem] >> nth=1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 1 | 1 | 1 | 1 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6789 | 4336 | 6758 | 4329 | 5750 | 3836 | -2265.33 (-2453 to -1914) | better |
| New words to read | 92 | 47 | 82 | 47 | 65 | 39 | -35.33 (-45 to -26) | better |
| Boxes that moved | 14 | 13 | 10 | 9 | 0 | 0 | -0.67 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 69.5 | 93.1 | 93.9 | 101.85 | 76.9 | 47.15 | +0.6 (-29.75 to +23.6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 50 | 44 | 50 | 44 | 50 | +6 (+6 to +6) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### station

Put charge counters on Adagia, Windswept Bastion by tapping Centaur Courser. Fewest: 2 presses, 2 questions. Weight 1.

- A: card Adagia → css [data-slot=ability-chooser] [role=menuitem] >> nth=0 → card Centaur Courser @0
- B: card Adagia → css [data-slot=ability-chooser] [role=menuitem] >> nth=0 → card Centaur Courser @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6087 | 6087 | 5616 | 5616 | 6494 | 6494 | 0 (0 to 0) | no difference |
| New words to read | 102 | 102 | 77 | 80 | 51 | 51 | +1 (0 to +3) | no difference |
| Boxes that moved | 2 | 2 | 5 | 6 | 6 | 6 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.04 | 0.04 | 0.03 | 0.03 | 0 (0 to +0) | no difference |
| Click to first change (ms) | 137.8 | 102 | 80.5 | 87.3 | 89.2 | 97.9 | -6.77 (-35.8 to +8.7) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 66 | 66 | 66 | 66 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### mutate

Mutate Gemrazer onto your Centaur Courser, put it on top, and destroy Bo's Sol Ring. Fewest: 5 presses, 5 questions. Weight 1.

- A: hand Gemrazer → button Mutate* → card Centaur Courser @0 → button Confirm payment → css [data-answer=yes] → card Sol Ring @1
- B: hand Gemrazer → button Mutate* → card Centaur Courser @0 → css [data-answer=yes] → card Sol Ring @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 5 | 6 | 5 | 6 | 5 | -1 (-1 to -1) | better |
| Questions one after another | 6 | 5 | 6 | 5 | 6 | 5 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 13204 | 10825 | 13144 | 10851 | 11824 | 9836 | -2220 (-2379 to -1988) | better |
| New words to read | 209 | 163 | 192 | 149 | 115 | 95 | -36.33 (-46 to -20) | better |
| Boxes that moved | 35 | 27 | 29 | 24 | 28 | 25 | -5.33 (-8 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.17 | 0.15 | 0.21 | 0.15 | 0.38 | 0.34 | -0.04 (-0.06 to -0.02) | unclear |
| Click to first change (ms) | 81.9 | 95.7 | 99.55 | 89.5 | 81.1 | 59.7 | -5.88 (-21.4 to +13.8) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### spree

Cast Requisition Raid and destroy both Bo's Sol Ring and Smothering Tithe. Fewest: 6 presses, 5 questions. Weight 1.

- A: hand Requisition Raid → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment
- B: hand Requisition Raid → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 6 | 7 | 6 | 7 | 6 | -1 (-1 to -1) | better |
| Questions one after another | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 12590 | 10129 | 12571 | 10159 | 11166 | 9033 | -2335.33 (-2461 to -2133) | better |
| New words to read | 196 | 158 | 161 | 160 | 108 | 86 | -20.33 (-38 to -1) | better |
| Boxes that moved | 24 | 18 | 17 | 11 | 23 | 20 | -5 (-6 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.05 | 0.09 | 0.06 | 0.34 | 0.31 | -0.03 (-0.03 to -0.03) | no difference |
| Click to first change (ms) | 117.3 | 81.45 | 85.4 | 51.25 | 49 | 100.35 | -6.22 (-35.85 to +51.35) | unclear |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### creature-type

Cast Roaming Throne and choose the creature type Elf for it. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Roaming Throne → button Confirm payment → button Elf
- B: hand Roaming Throne → button Confirm payment → button Elf

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7122 | 7122 | 7051 | 7051 | 6047 | 6047 | 0 (0 to 0) | no difference |
| New words to read | 141 | 140 | 134 | 133 | 102 | 102 | -0.67 (-1 to 0) | no difference |
| Boxes that moved | 15 | 15 | 16 | 11 | 15 | 15 | -1.67 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.06 | 0.06 | 0.32 | 0.32 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 87.6 | 135.8 | 92.1 | 105.6 | 106.3 | 120.9 | +25.43 (+13.5 to +48.2) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### piles

Cast Fact or Fiction. Bo splits the cards: take the pile with Serra Angel and Lightning Bolt. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Fact or Fiction → button Confirm payment → css [data-answer=yes]
- B: hand Fact or Fiction → css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6740 | 4507 | 6677 | 4510 | 5921 | 3828 | -2164.33 (-2233 to -2093) | better |
| New words to read | 117 | 77 | 124 | 58 | 99 | 99 | -35.33 (-66 to 0) | unclear |
| Boxes that moved | 17 | 11 | 13 | 7 | 5 | 10 | -2.33 (-6 to +5) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.07 | 0.11 | +0.01 (0 to +0.04) | no difference |
| Click to first change (ms) | 70.6 | 79.4 | 112.3 | 57.05 | 72.9 | 61.8 | -19.18 (-55.25 to +8.8) | unclear |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 90 | 44 | 70 | 44 | 61 | +29.67 (+17 to +46) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### mana-of-many-colors

Tap Birds of Paradise for red mana, then cast Hill Giant with it. Fewest: 4 presses, 3 questions. Weight 3.

- A: card Birds of Paradise → button Add red mana → hand Hill Giant → button Confirm payment
- B: card Birds of Paradise → button Add red mana → hand Hill Giant → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7624 | 7624 | 7571 | 7571 | 6485 | 6485 | 0 (0 to 0) | no difference |
| New words to read | 111 | 108 | 107 | 104 | 83 | 82 | -2.33 (-3 to -1) | no difference |
| Boxes that moved | 28 | 29 | 24 | 25 | 5 | 5 | +0.67 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.2 | 0.2 | 0.2 | 0.2 | 0.09 | 0.09 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 65.3 | 63.55 | 85 | 84.25 | 62.05 | 66 | +0.48 (-1.75 to +3.95) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### pay-any-amount

Cast Minds Aglow and pay 3 mana for it as it resolves, so that each player draws three cards. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Minds Aglow → button Confirm payment → field How much mana do you pay? → css [data-slot=number-confirm] → button Confirm payment
- B: hand Minds Aglow → field How much mana do you pay? → css [data-slot=number-confirm] → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 2 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 11248 | 8940 | 11089 | 8856 | 9341 | 7250 | -2210.67 (-2308 to -2091) | better |
| New words to read | 154 | 140 | 160 | 140 | 110 | 98 | -15.33 (-20 to -12) | better |
| Boxes that moved | 12 | 8 | 11 | 9 | 11 | 11 | -2 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.11 | 0.11 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 88.6 | 82.8 | 52.6 | 74.15 | 71.6 | 58.3 | +0.82 (-13.3 to +21.55) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### one-from-each-graveyard

Cast Sepulchral Primordial and put Serra Angel, Craw Wurm and Hill Giant from the other graveyards onto the battlefield under your control. Fewest: 5 presses, 3 questions. Weight 1.

- A: hand Sepulchral Primordial → button Confirm payment → pick Serra Angel → pick Craw Wurm → pick Hill Giant → button Confirm targets → css [data-answer=yes]
- B: hand Sepulchral Primordial → pick Serra Angel → pick Craw Wurm → pick Hill Giant → button Confirm targets → css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 6 | 7 | 6 | 7 | 6 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 11353 | 9103 | 10973 | 8840 | 9614 | 7555 | -2147.33 (-2250 to -2059) | better |
| New words to read | 381 | 328 | 354 | 281 | 175 | 139 | -54 (-73 to -36) | better |
| Boxes that moved | 49 | 42 | 25 | 24 | 16 | 15 | -3 (-7 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.15 | 0.14 | 0.03 | 0.03 | 0.41 | 0.4 | 0 (-0.01 to 0) | no difference |
| Click to first change (ms) | 57.2 | 95.15 | 74.1 | 78.15 | 64 | 71.65 | +16.55 (+4.05 to +37.95) | no difference |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### escalate

Cast Collective Resistance and destroy both Bo's Sol Ring and Smothering Tithe. Fewest: 6 presses, 5 questions. Weight 1.

- A: hand Collective Resistance → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment
- B: hand Collective Resistance → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 6 | 7 | 6 | 7 | 6 | -1 (-1 to -1) | better |
| Questions one after another | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 12590 | 10129 | 12571 | 10159 | 11166 | 9033 | -2335.33 (-2461 to -2133) | better |
| New words to read | 175 | 146 | 176 | 132 | 110 | 88 | -31.67 (-44 to -22) | better |
| Boxes that moved | 27 | 17 | 17 | 10 | 25 | 19 | -7.67 (-10 to -6) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.07 | 0.14 | 0.08 | 0.35 | 0.31 | -0.05 (-0.07 to -0.03) | better |
| Click to first change (ms) | 60.7 | 81.15 | 67.4 | 59 | 67 | 76.1 | +7.05 (-8.4 to +20.45) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### x-of-targets

Exile Bo's Centaur Courser and Grizzly Bears with Curse of the Swine. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Curse of the Swine → card Centaur Courser @1 → card Grizzly Bears @1 → button Confirm X* → button Confirm payment
- B: hand Curse of the Swine → card Centaur Courser @1 → card Grizzly Bears @1 → button Confirm X*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8374 | 6053 | 8317 | 6077 | 6634 | 5084 | -2037 (-2321 to -1550) | better |
| New words to read | 215 | 163 | 219 | 172 | 115 | 78 | -45.33 (-52 to -37) | better |
| Boxes that moved | 22 | 19 | 21 | 16 | 10 | 10 | -2.67 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.13 | 0.13 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 84.4 | 67.9 | 78 | 86.25 | 47.2 | 76.4 | +6.98 (-16.5 to +29.2) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-ability

Unearth Cityscape Leveler from your graveyard. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Cityscape Leveler → button Confirm payment
- B: hand Cityscape Leveler

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 4857 | 2314 | 4860 | 2343 | 3954 | 1913 | -2367 (-2543 to -2041) | better |
| New words to read | 97 | 10 | 91 | 15 | 54 | 7 | -70 (-87 to -47) | better |
| Boxes that moved | 24 | 15 | 24 | 15 | 5 | 5 | -6 (-9 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.15 | 0.15 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 126.95 | 97.1 | 165.7 | 189.3 | 125.8 | 82.4 | -16.55 (-43.4 to +23.6) | no difference |
| Accessibility faults (axe) | 14 | 14 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 90 | 44 | 70 | 44 | 84 | +37.33 (+26 to +46) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-full-hand

Your hand is full. Unearth Cityscape Leveler from your graveyard. Fewest: 2 presses, 2 questions. Weight 1.

- A: css :is([data-slot="hand-beside"] button, [data-slot="pile-use"], [data-pile-card])[aria-label^="Cityscape Leveler"] → button Confirm payment
- B: css :is([data-slot="hand-beside"] button, [data-slot="pile-use"], [data-pile-card])[aria-label^="Cityscape Leveler"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 5033 | 2489 | 4977 | 2465 | 3992 | 1966 | -2360.67 (-2544 to -2026) | better |
| New words to read | 94 | 26 | 94 | 25 | 61 | 20 | -59.33 (-69 to -41) | better |
| Boxes that moved | 24 | 16 | 24 | 16 | 5 | 5 | -5.33 (-8 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.02 | 0.02 | 0.16 | 0.16 | +0 (+0 to +0) | no difference |
| Click to first change (ms) | 215.85 | 168.4 | 143.4 | 119.4 | 131.45 | 133.7 | -23.07 (-47.45 to +2.25) | no difference |
| Accessibility faults (axe) | 20 | 20 | 20 | 20 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 34 | 34 | 34 | 34 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-goals

Patchwork Beastie may attack once your graveyard has enough card types. Find out how many it asks for and how many there are. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Graveyard* @0
- B: button Graveyard* @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2542 | 2542 | 2519 | 2519 | 1980 | 1980 | 0 (0 to 0) | no difference |
| New words to read | 30 | 30 | 30 | 30 | 30 | 30 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 102.4 | 140.4 | 89.7 | 127.2 | 216.9 | 127.8 | -4.53 (-89.1 to +38) | unclear |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 27 | 27 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### quick-targets

Cast Coordinated Assault on both of your own creatures. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Coordinated Assault → button Select all owned → button Confirm targets → button Confirm payment
- B: hand Coordinated Assault → button Select all owned → button Confirm targets

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7989 | 5658 | 7896 | 5648 | 6126 | 4576 | -2043 (-2331 to -1550) | better |
| New words to read | 160 | 142 | 164 | 142 | 94 | 72 | -20.67 (-22 to -18) | better |
| Boxes that moved | 24 | 21 | 19 | 15 | 9 | 3 | -4.33 (-6 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.08 | 0.13 | 0.09 | 0.07 | 0.06 | -0.04 (-0.05 to -0.02) | no difference |
| Click to first change (ms) | 171.75 | 82.3 | 169.55 | 150.6 | 103.95 | 91.8 | -40.18 (-89.45 to -12.15) | unclear |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 27 | 27 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-cast

Cast Dawn, the other half of Dusk // Dawn, from your graveyard to return Grizzly Bears to your hand. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Dusk → button Confirm payment
- B: hand Dusk

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Questions one after another | 2 | 1 | 2 | 1 | 2 | 1 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 4857 | 2314 | 4860 | 2343 | 3954 | 1913 | -2367 (-2543 to -2041) | better |
| New words to read | 91 | 40 | 86 | 28 | 65 | 39 | -45 (-58 to -26) | better |
| Boxes that moved | 7 | 2 | 8 | 2 | 1 | 1 | -3.67 (-6 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.05 | 0.05 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 118.75 | 82.3 | 95.45 | 132.3 | 129.55 | 164.4 | +11.75 (-36.45 to +36.85) | no difference |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 90 | 44 | 70 | 44 | 84 | +37.33 (+26 to +46) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### exile-cast

Cast Swift End, the adventure of Murderous Rider, on Bo's Centaur Courser, then cast the Rider from exile. Fewest: 5 presses, 5 questions. Weight 2.

- A: hand Murderous Rider → button Swift End* → card Centaur Courser @1 → button Confirm payment → hand Murderous Rider → button Confirm payment
- B: hand Murderous Rider → button Swift End* → card Centaur Courser @1 → hand Murderous Rider

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 4 | 6 | 4 | 6 | 4 | -2 (-2 to -2) | better |
| Questions one after another | 6 | 4 | 6 | 4 | 6 | 4 | -2 (-2 to -2) | better |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 1 | -0.67 (-2 to 0) | unclear |
| Expert time (ms) | 13906 | 8786 | 13894 | 8815 | 11795 | 7634 | -4786.67 (-5120 to -4161) | better |
| New words to read | 220 | 133 | 217 | 126 | 146 | 85 | -79.67 (-91 to -61) | better |
| Boxes that moved | 27 | 22 | 26 | 18 | 19 | 18 | -4.67 (-8 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.08 | 0.08 | 0.44 | 0.42 | -0.01 (-0.02 to 0) | no difference |
| Click to first change (ms) | 107.45 | 84.4 | 127 | 91.4 | 97.2 | 79.4 | -25.48 (-35.6 to -17.8) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### equal-triggers

Cast Ravenous Chupacabra. Each of its two triggers destroys a creature: Centaur Courser and Grizzly Bears. Fewest: 4 presses, 4 questions. Weight 2.

- A: hand Ravenous Chupacabra → button Confirm payment → button Confirm* → card Centaur Courser @1 → card Grizzly Bears @1
- B: hand Ravenous Chupacabra → button Confirm* → card Centaur Courser @1 → card Grizzly Bears @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 11161 | 8874 | 11097 | 8890 | 9515 | 7724 | -2095 (-2287 to -1791) | better |
| New words to read | 195 | 153 | 190 | 169 | 116 | 86 | -31 (-42 to -21) | better |
| Boxes that moved | 33 | 28 | 25 | 23 | 24 | 22 | -3 (-5 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.17 | 0.1 | 0.42 | 0.41 | -0.02 (-0.07 to +0) | unclear |
| Click to first change (ms) | 190.3 | 87.45 | 133.1 | 101.3 | 73 | 84.5 | -41.05 (-102.85 to +11.5) | unclear |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### divided-by-a-trigger

Cast Fury and have it deal 3 damage to Centaur Courser and 1 damage to Llanowar Elves. Fewest: 5 presses, 3 questions. Weight 1.

- A: hand Fury → button Confirm payment → card Llanowar Elves @1 → card Centaur Courser @1 → card Centaur Courser @1 → card Centaur Courser @1 → button Confirm targets
- B: not finished
- B failed: step 6 (ChooseOption): "button Confirm targets" cannot be pressed
- B failed: step 2 (ChooseOption): "card Llanowar Elves @1" cannot be pressed

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | – | 7 | – | 7 | – | – | – |
| Questions one after another | 3 | – | 3 | – | 3 | – | – | – |
| Windows opened | 0 | – | 0 | – | 1 | – | – | – |
| Expert time (ms) | 8967 | – | 9005 | – | 7600 | – | – | – |
| New words to read | 247 | – | 237 | – | 124 | – | – | – |
| Boxes that moved | 23 | – | 20 | – | 11 | – | – | – |
| Boxes moving by themselves | 0 | – | 0 | – | 0 | – | – | – |
| Layout shift | 0.01 | – | 0.02 | – | 0.25 | – | – | – |
| Click to first change (ms) | 75.6 | – | 60.8 | – | 22.5 | – | – | – |
| Accessibility faults (axe) | 10 | – | 10 | – | 5 | – | – | – |
| Contrast faults (axe) | 0 | – | 0 | – | 0 | – | – | – |
| Smallest side pressed (px) | 44 | – | 44 | – | 44 | – | – | – |
| Controls under 44 px (touch) | – | – | – | – | 1 | – | – | – |

### divided-by-a-spell

Cast Fire, one half of Fire // Ice, and deal 1 damage to Llanowar Elves and 1 damage to Bo. Fewest: 5 presses, 4 questions. Weight 2.

- A: hand Fire → css button[aria-keyshortcuts="1"] → card Llanowar Elves @1 → player 1 → button Confirm payment
- B: hand Fire → css button[aria-keyshortcuts="1"] → card Llanowar Elves @1 → player 1 → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9917 | 9917 | 9842 | 9842 | 8483 | 8483 | 0 (0 to 0) | no difference |
| New words to read | 206 | 194 | 196 | 196 | 111 | 111 | -4 (-12 to 0) | unclear |
| Boxes that moved | 25 | 23 | 19 | 19 | 20 | 18 | -1.33 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.08 | 0.08 | 0.3 | 0.3 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 63.9 | 71.3 | 105.9 | 54.2 | 45.2 | 141.7 | +17.4 (-51.7 to +96.5) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### ninjutsu-early

Use Ninja of the Deep Hours by its ninjutsu this turn: attack with Llanowar Elves and swap the Ninja in. Fewest: 1 presses, 1 questions. Weight 1.

- A: hand Ninja of the Deep Hours
- B: hand Ninja of the Deep Hours

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2218 | 2218 | 2242 | 2242 | 1888 | 1888 | 0 (0 to 0) | no difference |
| New words to read | 93 | 93 | 93 | 93 | 92 | 92 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 0 | 1 | 1 | 0 | 0 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 12.4 | 58.7 | 50.2 | 23.2 | 172.6 | 135.9 | -5.8 (-36.7 to +46.3) | no difference |
| Accessibility faults (axe) | 9 | 9 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 5 | 5 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 90 | 90 | 70 | 70 | 84 | 84 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### spree-copy

Bo casts Lightning Bolt at your Serra Angel. Copy it with Return the Favor and aim the copy at Bo. Fewest: 5 presses, 5 questions. Weight 1.

- A: hand Return the Favor → button Copy target* → button Confirm modes → css [data-candidate] → button Confirm payment → player 1
- B: hand Return the Favor → button Copy target* → button Confirm modes → css [data-candidate] → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 5 | 6 | 5 | 6 | 5 | -1 (-1 to -1) | better |
| Questions one after another | 5 | 4 | 5 | 4 | 5 | 4 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 2 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 12163 | 9869 | 11979 | 9834 | 10898 | 8610 | -2242.33 (-2294 to -2145) | better |
| New words to read | 229 | 187 | 226 | 181 | 134 | 105 | -38.67 (-45 to -29) | better |
| Boxes that moved | 19 | 14 | 17 | 14 | 28 | 22 | -4.67 (-6 to -3) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.18 | 0.15 | 0.13 | 0.15 | 0.66 | 0.61 | -0.02 (-0.05 to +0.02) | no difference |
| Click to first change (ms) | 210.1 | 106.2 | 158.8 | 151.3 | 126.9 | 126.5 | -37.27 (-103.9 to -0.4) | unclear |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 123 | 113 | 121 | 108 | 66 | 57 | -10.67 (-13 to -9) | better |
| Boxes that moved | 16 | 14 | 13 | 11 | 4 | 14 | +2 (-2 to +10) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.17 | 0.22 | +0.02 (+0 to +0.05) | unclear |
| Click to first change (ms) | 135.9 | 76.4 | 128 | 142 | 126.3 | 119.3 | -17.5 (-59.5 to +14) | unclear |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 36 | 44 | 36 | 44 | 44 | -5.33 (-8 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### way-short

Return Bo's Centaur Courser to their hand with Cyclonic Rift. You have only two Islands. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Cyclonic Rift → card Centaur Courser @1 → button Confirm*
- B: hand Cyclonic Rift → css [data-slot=option-list] button → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6828 | 6516 | 6847 | 6529 | 5899 | 5668 | -287 (-318 to -231) | better |
| New words to read | 116 | 111 | 116 | 104 | 70 | 56 | -10.33 (-14 to -5) | better |
| Boxes that moved | 15 | 15 | 13 | 11 | 3 | 12 | +2.33 (-2 to +9) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.06 | 0.11 | +0.01 (+0 to +0.04) | no difference |
| Click to first change (ms) | 205.8 | 45.1 | 202 | 130.2 | 215.7 | 129.7 | -106.17 (-160.7 to -71.8) | better |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 36 | 44 | 36 | 44 | 44 | -5.33 (-8 to 0) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### evoke-only

Destroy Bo's Centaur Courser with Shriekmaw. You have only two Swamps. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Shriekmaw → button Confirm* → button Confirm order → card Centaur Courser @1
- B: hand Shriekmaw → css [data-slot=option-list] button → button Confirm order → card Centaur Courser @1
- B failed: step 1 (Priority): ENOSPC: no space left on device, write

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | – | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | – | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | – | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9217 | 9119 | 9195 | – | 7741 | 7987 | +74 (-98 to +246) | unclear |
| New words to read | 128 | 117 | 126 | – | 71 | 74 | -4 (-11 to +3) | unclear |
| Boxes that moved | 16 | 14 | 14 | – | 18 | 18 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | – | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.09 | – | 0.73 | 0.78 | +0.03 (+0 to +0.05) | unclear |
| Click to first change (ms) | 146.75 | 100.05 | 123.65 | – | 187.1 | 94.45 | -69.67 (-92.65 to -46.7) | better |
| Accessibility faults (axe) | 8 | 8 | 8 | – | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | – | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 36 | 44 | – | 44 | 44 | -4 (-8 to 0) | unclear |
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
| Expert time (ms) | 4687 | 4400 | 4687 | 4399 | 3898 | 3805 | -222.67 (-288 to -93) | better |
| New words to read | 61 | 35 | 65 | 32 | 45 | 35 | -23 (-33 to -10) | better |
| Boxes that moved | 5 | 2 | 5 | 2 | 1 | 1 | -2 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 187.2 | 132.95 | 88.2 | 68.7 | 136.4 | 51.5 | -52.88 (-84.9 to -19.5) | better |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 50 | 44 | 50 | 44 | 50 | +6 (+6 to +6) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### read-hand-card

Read Icatian Infantry in your hand to its last line without casting it. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Icatian Infantry → key r
- B: hand Icatian Infantry → key r

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2308 | 2308 | 2332 | 2332 | 3137 | 3137 | 0 (0 to 0) | no difference |
| New words to read | 76 | 76 | 74 | 74 | 76 | 76 | 0 (0 to 0) | no difference |
| Boxes that moved | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 58.1 | 75.4 | 61.5 | 170 | 19.1 | 338.8 | +148.5 (+17.3 to +319.7) | worse |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 91 | 91 | 71 | 71 | 85 | 85 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### read-target

Cast Lightning Bolt. Before you choose, read Wall of Caltrops to its last line, then hit Grizzly Bears. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → card Wall of Caltrops @1 → card Wall of Caltrops @1 → card Grizzly Bears @1 → button Confirm*
- B: hand Lightning Bolt → card Wall of Caltrops @1 → card Wall of Caltrops @1 → card Grizzly Bears @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 2 | 3 | 2 | 5 | 4 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7689 | 5222 | 7712 | 5272 | 7631 | 5517 | -2340.33 (-2467 to -2114) | better |
| New words to read | 138 | 120 | 132 | 118 | 94 | 73 | -17.67 (-21 to -14) | better |
| Boxes that moved | 6 | 5 | 6 | 3 | 7 | 4 | -2.33 (-3 to -1) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.08 | 0.08 | 0.29 | 0.27 | -0.01 (-0.02 to 0) | no difference |
| Click to first change (ms) | 39.6 | 118.4 | 118.7 | 206.7 | 82.6 | 241 | +108.4 (+78.8 to +158.4) | worse |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 91 | 44 | 71 | 44 | 85 | +38.33 (+27 to +47) | better |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### read-in-search

Cast Buried Alive. Read Icatian Infantry in the search to its last line, then put only Hill Giant into your graveyard. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Buried Alive → button Confirm* → pick Icatian Infantry → key Escape → pick Hill Giant → button Confirm*
- B: hand Buried Alive → pick Icatian Infantry → key Escape → pick Hill Giant → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 5 | 6 | 5 | 6 | 5 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 8786 | 6507 | 8679 | 6500 | 8396 | 6323 | -2177 (-2279 to -2073) | better |
| New words to read | 252 | 225 | 259 | 232 | 175 | 153 | -25.33 (-27 to -22) | better |
| Boxes that moved | 22 | 17 | 18 | 13 | 11 | 11 | -3.33 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.12 | 0.12 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 64 | 59 | 101.9 | 46.8 | 46.9 | 41.2 | -21.93 (-55.1 to -5) | unclear |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### card-commands

Put a +1/+1 counter on your Grizzly Bears by hand. Fewest: 2 presses, 1 questions. Weight 1.

- A: card Grizzly Bears @0 → menuitem Add a +1/+1 counter
- B: card Grizzly Bears @0 → menuitem Add a +1/+1 counter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4077 | 4077 | 4079 | 4079 | 4937 | 4937 | 0 (0 to 0) | no difference |
| New words to read | 62 | 62 | 62 | 62 | 53 | 53 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.01 | 0.01 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 34 | 11.4 | 9.1 | 39.3 | 39.1 | 38 | +2.17 (-22.6 to +30.2) | no difference |
| Accessibility faults (axe) | 8 | 8 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### two-studies

You have two Rhystic Studies and Bo casts Craw Wurm without paying for them. Draw both cards. Fewest: 2 presses, 2 questions. Weight 2.

- A: css [data-answer=yes] → css [data-answer=yes]
- B: css [data-answer=yes] → css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3938 | 3938 | 3915 | 3915 | 3619 | 3619 | 0 (0 to 0) | no difference |
| New words to read | 34 | 27 | 31 | 28 | 32 | 29 | -4.33 (-7 to -3) | unclear |
| Boxes that moved | 16 | 16 | 16 | 16 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.1 | 0.1 | 0.57 | 0.57 | +0 (+0 to +0) | no difference |
| Click to first change (ms) | 90.55 | 119.65 | 109.15 | 107.05 | 36.9 | 51.7 | +13.93 (-2.1 to +29.1) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 3 | 0 (0 to 0) | no difference |

### scry-two

Cast Preordain. Put the Swamp on the bottom of your library and draw Serra Angel. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand Preordain → button Confirm payment → button Send Swamp* → button Confirm*
- B: hand Preordain → button Send Swamp* → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 3 | 2 | 3 | 2 | 3 | 2 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 7710 | 5397 | 7661 | 5426 | 6752 | 4681 | -2206.33 (-2313 to -2071) | better |
| New words to read | 148 | 114 | 155 | 113 | 112 | 76 | -37.33 (-42 to -34) | better |
| Boxes that moved | 14 | 11 | 21 | 16 | 10 | 10 | -2.67 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.03 | 0.06 | 0.05 | 0.27 | 0.27 | -0.01 (-0.01 to +0) | no difference |
| Click to first change (ms) | 82.3 | 98.9 | 65.9 | 67.5 | 53.4 | 56.8 | +7.2 (+1.6 to +16.6) | no difference |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### surveil-one

Cast Notion Rain. Put Craw Wurm into your graveyard and keep the Island. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand Notion Rain → button Confirm payment → pick Craw Wurm → button Confirm*
- B: hand Notion Rain → button Confirm payment → pick Craw Wurm → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7657 | 7657 | 7607 | 7607 | 6718 | 6718 | 0 (0 to 0) | no difference |
| New words to read | 191 | 194 | 193 | 197 | 119 | 119 | +2.33 (0 to +4) | no difference |
| Boxes that moved | 17 | 18 | 16 | 18 | 10 | 11 | +1.33 (+1 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.03 | 0.03 | 0.22 | 0.22 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 92.15 | 53 | 138.95 | 140.45 | 71.15 | 52.75 | -18.68 (-39.15 to +1.5) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### take-a-pile

Cast Fact or Fiction, let Bo split the cards and take the pile with Serra Angel in it. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Fact or Fiction → button Confirm payment → button Bo* → css [data-answer]:has-text("Serra Angel")
- B: hand Fact or Fiction → button Bo* → css [data-answer]:has-text("Serra Angel")

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 2 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9107 | 6807 | 8970 | 6758 | 7823 | 5731 | -2201.33 (-2300 to -2092) | better |
| New words to read | 210 | 164 | 216 | 183 | 132 | 107 | -34.67 (-46 to -25) | better |
| Boxes that moved | 27 | 23 | 24 | 19 | 15 | 15 | -3 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.51 | 0.51 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 97.75 | 88 | 69.75 | 68.2 | 113.65 | 71.1 | -17.95 (-42.55 to -1.55) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### pay-for-a-study

Cast Grizzly Bears and pay for Rhystic Study, so that Bo draws nothing. Fewest: 3 presses, 3 questions. Weight 3.

- A: hand Grizzly Bears → button Confirm payment → css [data-answer=yes] → button Confirm payment
- B: hand Grizzly Bears → css [data-answer=yes] → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Questions one after another | 4 | 3 | 4 | 3 | 4 | 3 | -1 (-1 to -1) | better |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 1 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 9489 | 7157 | 9321 | 7062 | 7843 | 5830 | -2201.33 (-2332 to -2013) | better |
| New words to read | 139 | 105 | 145 | 106 | 115 | 86 | -34 (-39 to -29) | better |
| Boxes that moved | 29 | 26 | 26 | 22 | 9 | 9 | -2.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.03 | 0.03 | 0.11 | 0.11 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 135.5 | 105 | 137.95 | 112.2 | 97 | 32.6 | -40.22 (-64.4 to -25.75) | unclear |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### may-of-an-ability

Cast Reclamation Sage and leave your own Sol Ring alone, the only artifact there is. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Reclamation Sage → button Confirm payment → css [data-answer=no]
- B: hand Reclamation Sage → button Confirm payment → css [data-answer=no]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7045 | 7045 | 6964 | 6964 | 5665 | 5665 | 0 (0 to 0) | no difference |
| New words to read | 167 | 167 | 155 | 155 | 88 | 88 | 0 (0 to 0) | no difference |
| Boxes that moved | 23 | 23 | 19 | 19 | 2 | 3 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.09 | 0.09 | 0.04 | 0.03 | 0 (-0.01 to 0) | no difference |
| Click to first change (ms) | 88 | 109.3 | 107.6 | 123.5 | 76 | 42.5 | +1.23 (-33.5 to +21.3) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### play-last

Play the deck you played last, Mono-Red Burn, against two bots again. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play Mono-Red Burn
- B: button Play Mono-Red Burn

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2382 | 2382 | 2355 | 2355 | 1990 | 1990 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 3 | 0 | -1 (-3 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 44.9 | 54.9 | 48.6 | 80.9 | 35.1 | 41.7 | +16.3 (+6.6 to +32.3) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### friends-game

Set up a game for you and three friends and copy the link you send them. Fewest: 2 presses, 2 questions. Weight 3.

- A: link Create game → button Create game → button Copy invite link
- B: link Create game → button Create game → button Copy invite link

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 1 | 1 | 1 | 1 | 1 | -0.33 (-1 to 0) | unclear |
| Windows opened | 1 | 0 | 0 | 0 | 0 | 0 | -0.33 (-1 to 0) | unclear |
| Expert time (ms) | 6109 | 4759 | 4670 | 4670 | 3605 | 3605 | -450 (-1350 to 0) | unclear |
| New words to read | 221 | 220 | 199 | 198 | 158 | 95 | -21.67 (-63 to -1) | better |
| Boxes that moved | 0 | 0 | 0 | 0 | 1 | 0 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 33.3 | 71.9 | 66.5 | 49.2 | 42.9 | 52.4 | +10.27 (-17.3 to +38.6) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### import-play

You copied a deck list from another site. Bring it in and play it against bots. Fewest: 3 presses, 2 questions. Weight 2.

- A: button Import deck → css #import-text → button Save deck → button Play this deck
- B: button Import deck → css #import-text → button Save deck → button Play this deck

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 2 | 2 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7994 | 7994 | 7906 | 7906 | 6472 | 6472 | 0 (0 to 0) | no difference |
| New words to read | 108 | 106 | 108 | 106 | 70 | 59 | -5 (-11 to -2) | better |
| Boxes that moved | 3 | 3 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.19 | 0.19 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 39.35 | 62.95 | 88.3 | 109.45 | 95.95 | 92.3 | +13.7 (-3.65 to +23.6) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### swap-card

In your deck Mono-Red Burn, take out one Lava Spike, put in one Skullcrack and save it. Fewest: 6 presses, 4 questions. Weight 3.

- A: link Decks → link Edit Mono-Red Burn → button Remove one Lava Spike → css input[placeholder^="Search by name"] → button Add Skullcrack* → button Save
- B: link Decks → link Edit Mono-Red Burn → button Remove one Lava Spike → css input[placeholder^="Search by name"] → button Add Skullcrack* → button Save

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 10585 | 10585 | 10426 | 10426 | 8789 | 8789 | 0 (0 to 0) | no difference |
| New words to read | 124 | 157 | 171 | 125 | 102 | 137 | +7.33 (-46 to +35) | unclear |
| Boxes that moved | 2 | 0 | 46 | 40 | 0 | 0 | -2.67 (-6 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.2 | 0.24 | 0 | 0 | +0.02 (0 to +0.05) | no difference |
| Click to first change (ms) | 45.1 | 99.55 | 45.75 | 84.3 | 81.8 | 64.6 | +25.27 (-17.2 to +54.45) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### continue-game

You left a game with Bo in the middle. Go back to it. Fewest: 1 presses, 1 questions. Weight 3.

- A: link Continue your game with*
- B: link Continue your game with*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2406 | 2406 | 2380 | 2380 | 1951 | 1951 | 0 (0 to 0) | no difference |
| New words to read | 21 | 21 | 21 | 21 | 21 | 21 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 41.6 | 62.9 | 62.5 | 53.6 | 151.8 | 165.9 | +8.83 (-8.9 to +21.3) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### last-night

See again how your last game against Cy went. Fewest: 2 presses, 2 questions. Weight 2.

- A: link My games → css [data-game$="7b01"] a
- B: link My games → css [data-game$="7b01"] a

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3562 | 3562 | 3501 | 3501 | 2758 | 2758 | 0 (0 to 0) | no difference |
| New words to read | 190 | 87 | 75 | 72 | 100 | 98 | -36 (-103 to -2) | better |
| Boxes that moved | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 48.05 | 82.2 | 52.65 | 69.4 | 36.65 | 26.4 | +13.55 (-10.25 to +34.15) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### join-link

A friend sent you this link. Join the game as Ada. Fewest: 2 presses, 1 questions. Weight 3.

- A: css main input → button Join*
- B: css main input → button Join*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4530 | 4530 | 4398 | 4398 | 4091 | 4091 | 0 (0 to 0) | no difference |
| New words to read | 82 | 3 | 3 | 168 | 60 | 72 | +32.67 (-79 to +165) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 15.1 | 24 | 19.45 | 24.9 | 16.4 | 20.8 | +6.25 (+4.4 to +8.9) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### late-watch

A friend sent you this link, but you are late: the game is on. See how it goes, as Ada. Fewest: 3 presses, 2 questions. Weight 2.

- A: css main input → button Join* → link Watch*
- B: css main input → button Join* → link Watch*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5276 | 5276 | 5143 | 5143 | 4644 | 4644 | 0 (0 to 0) | no difference |
| New words to read | 28 | 28 | 28 | 28 | 28 | 28 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 20.2 | 36 | 23.8 | 24 | 13.3 | 33.2 | +11.97 (+0.2 to +19.9) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### out-watch

You are out of the game. Bo and Cy play on: look at the game from Cy’s side. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Watch from Cy's side*
- B: button Watch from Cy's side*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2460 | 2460 | 2409 | 2409 | 2130 | 2130 | 0 (0 to 0) | no difference |
| New words to read | 4 | 5 | 4 | 4 | 6 | 6 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 6 | 6 | 5 | 5 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.15 | 0.13 | 0.13 | 0.03 | 0.03 | +0 (0 to +0.01) | no difference |
| Click to first change (ms) | 260.2 | 464.7 | 435.5 | 322 | 270.4 | 205.2 | +8.6 (-113.5 to +204.5) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 24 | 24 | 24 | 24 | 24 | 24 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### sign-in

Sign in as Ada. Fewest: 4 presses, 2 questions. Weight 2.

- A: link Sign in → css input[name="username"] → css input[name="password"] → css main button[type="submit"]
- B: link Sign in → css input[name="username"] → css input[name="password"] → css main button[type="submit"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 13329 | 13329 | 13272 | 13272 | 12096 | 12096 | 0 (0 to 0) | no difference |
| New words to read | 69 | 69 | 109 | 109 | 53 | 53 | 0 (0 to 0) | no difference |
| Boxes that moved | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 18.85 | 12.95 | 13.6 | 15.05 | 11.6 | 16.45 | +0.13 (-5.9 to +4.85) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### lobby-deck-ready

Play the deck Mono Red Giants in this game and say that you are ready. Fewest: 2 presses, 1 questions. Weight 3.

- A: css [data-deck-option="mono-red"] → button Ready
- B: css [data-deck-option="mono-red"] → button Ready

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2860 | 2860 | 2831 | 2831 | 2699 | 2699 | 0 (0 to 0) | no difference |
| New words to read | 46 | 46 | 46 | 46 | 48 | 120 | +24 (0 to +72) | unclear |
| Boxes that moved | 1 | 1 | 1 | 1 | 9 | 4 | -1.67 (-5 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.08 | 0 | -0.03 (-0.08 to +0) | unclear |
| Click to first change (ms) | 175.25 | 215.65 | 177.45 | 206.95 | 143.8 | 65.5 | -2.8 (-78.3 to +40.4) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### cards-missing

Find out how many cards of the game play by themselves so far. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Card support
- B: link Card support

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2295 | 2295 | 2244 | 2244 | 4025 | 4025 | 0 (0 to 0) | no difference |
| New words to read | 40 | 40 | 40 | 40 | 46 | 46 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 29.1 | 43.9 | 49.9 | 53.6 | 140.45 | 148.75 | +8.93 (+3.7 to +14.8) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 56 | 56 | 56 | 56 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### watched-hide

Gina has started to watch your game. Keep Gina from seeing your cards. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Hide my hand from spectators
- B: button Hide my hand from spectators

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2488 | 2488 | 2438 | 2438 | 2026 | 2026 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 1 | 0 | 0 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 70.4 | 149.3 | 144.6 | 145.7 | 38.3 | 76.9 | +39.53 (+1.1 to +78.9) | unclear |
| Accessibility faults (axe) | 54 | 54 | 52 | 52 | 23 | 23 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 24 | 24 | 24 | 24 | 43 | 43 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 2 | 2 | 0 (0 to 0) | no difference |

### create-game

Start a new game to play with a friend. Fewest: 1 presses, 1 questions. Weight 3.

- A: link Create game → button Create game
- B: link Create game → button Create game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3558 | 3558 | 3511 | 3511 | 2820 | 2820 | 0 (0 to 0) | no difference |
| New words to read | 325 | 325 | 282 | 282 | 134 | 134 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 70.5 | 38.05 | 59.6 | 57.35 | 54.65 | 35.75 | -17.87 (-32.45 to -2.25) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### join-listed

Join Cy's game. Fewest: 3 presses, 2 questions. Weight 3.

- A: button Join Cy's game* → css [role="dialog"] input → button Join game
- B: button Join Cy's game* → css [role="dialog"] input → button Join game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7336 | 7336 | 7361 | 7361 | 6667 | 6667 | 0 (0 to 0) | no difference |
| New words to read | 33 | 33 | 33 | 33 | 63 | 63 | 0 (0 to 0) | no difference |
| Boxes that moved | 5 | 5 | 5 | 5 | 6 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.05 | 0.05 | 0.08 | 0.08 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 248.6 | 188.7 | 178.2 | 298.5 | 255.2 | 153.8 | -13.67 (-101.4 to +120.3) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### watch-game

Watch Gus's game without playing. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Watch Gus's game
- B: link Watch Gus's game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2903 | 2903 | 2864 | 2864 | 2489 | 2489 | 0 (0 to 0) | no difference |
| New words to read | 15 | 15 | 15 | 15 | 15 | 15 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 77.6 | 63.7 | 11.4 | 69.1 | 110.4 | 178.8 | +37.4 (-13.9 to +68.4) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### first-lesson

You are new here. Start the first lesson. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Start
- B: button Start

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2474 | 2474 | 2457 | 2457 | 2013 | 2013 | 0 (0 to 0) | no difference |
| New words to read | 113 | 89 | 116 | 116 | 51 | 51 | -8 (-24 to 0) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0.02 | 0.02 | 0.13 | 0.13 | 0 (-0.01 to +0) | no difference |
| Click to first change (ms) | 39.9 | 63.1 | 58.2 | 34.4 | 43.2 | 41.8 | -0.67 (-23.8 to +23.2) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### lobby-ready

You have your deck. Tell the others you are ready to start. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Ready
- B: button Ready

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2326 | 2326 | 2269 | 2269 | 2069 | 2069 | 0 (0 to 0) | no difference |
| New words to read | 23 | 23 | 23 | 23 | 14 | 14 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 146.1 | 222.3 | 139.3 | 79.4 | 105.3 | 98.2 | +3.07 (-59.9 to +76.2) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### lobby-deck

Play the deck Mono Red Giants in this game. Fewest: 1 presses, 1 questions. Weight 3.

- A: css [data-deck-option="mono-red"]
- B: css [data-deck-option="mono-red"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 1892 | 1892 | 1992 | 1992 | 2050 | 2050 | 0 (0 to 0) | no difference |
| New words to read | 23 | 23 | 23 | 23 | 28 | 46 | +6 (0 to +18) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 5 | 2 | -1 (-3 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.08 | 0 | -0.03 (-0.08 to 0) | unclear |
| Click to first change (ms) | 229.1 | 91.1 | 280.5 | 294.7 | 129.9 | 83.9 | -56.6 (-138 to +14.2) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 84 | 84 | 84 | 84 | 84 | 84 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### lobby-private

Make this game invite-only, so strangers cannot find it. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Invite only
- B: button Invite only

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2377 | 2377 | 2341 | 2341 | 1954 | 1954 | 0 (0 to 0) | no difference |
| New words to read | 15 | 15 | 15 | 15 | 14 | 14 | 0 (0 to 0) | no difference |
| Boxes that moved | 5 | 5 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.03 | 0.03 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 223.4 | 413.6 | 221.2 | 196.3 | 326.8 | 410.3 | +82.93 (-24.9 to +190.2) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### precon-play

Play the ready-made deck Arcane Wizardry. Fewest: 3 presses, 2 questions. Weight 2.

- A: button Play Arcane Wizardry → css [role="dialog"] input → button Start game
- B: button Play Arcane Wizardry → css [role="dialog"] input → button Start game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7927 | 7927 | 7899 | 7899 | 6707 | 6707 | 0 (0 to 0) | no difference |
| New words to read | 127 | 127 | 149 | 149 | 101 | 101 | 0 (0 to 0) | no difference |
| Boxes that moved | 17 | 17 | 4 | 4 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 45.2 | 59.3 | 45.8 | 96.1 | 148.5 | 96 | +3.97 (-52.5 to +50.3) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### precon-find

Find the ready-made deck Entropic Uprising by its name. Fewest: 1 presses, 1 questions. Weight 1.

- A: css main input
- B: css main input

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5485 | 5485 | 5465 | 5465 | 5032 | 5032 | 0 (0 to 0) | no difference |
| New words to read | 10 | 10 | 11 | 11 | 13 | 13 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.17 | 0.17 | 0.18 | 0.18 | 0.83 | 0.83 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 32 | 20.4 | 39.7 | 30 | 65.6 | 31 | -18.63 (-34.6 to -9.7) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### deck-edit

Change the cards of your deck Mono-Red Burn. Fewest: 1 presses, 1 questions. Weight 2.

- A: link Edit Mono-Red Burn
- B: link Edit Mono-Red Burn

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2439 | 2439 | 2686 | 2686 | 2427 | 2427 | 0 (0 to 0) | no difference |
| New words to read | 23 | 23 | 23 | 23 | 23 | 23 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 38.2 | 100.5 | 59.4 | 62 | 100.8 | 204.6 | +56.23 (+2.6 to +103.8) | worse |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 12 | 12 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 3 | 0 (0 to 0) | no difference |

### deck-delete

Get rid of your deck Kitchen Table Elves. Fewest: 2 presses, 2 questions. Weight 1.

- A: button Delete Kitchen Table Elves → button Delete deck
- B: button Delete Kitchen Table Elves → button Delete deck

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4827 | 4827 | 4812 | 4812 | 3916 | 3916 | 0 (0 to 0) | no difference |
| New words to read | 30 | 30 | 32 | 32 | 34 | 34 | 0 (0 to 0) | no difference |
| Boxes that moved | 21 | 21 | 15 | 15 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.03 | 0.03 | 0.09 | 0.09 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 172 | 150.65 | 146.95 | 173.3 | 160.05 | 250 | +31.65 (-21.35 to +89.95) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 3 | 0 (0 to 0) | no difference |

### deck-import

You have copied a deck list from another site. Open the place where you paste it. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Import deck
- B: button Import deck

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2465 | 2465 | 2446 | 2446 | 1995 | 1995 | 0 (0 to 0) | no difference |
| New words to read | 22 | 22 | 22 | 22 | 22 | 22 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 222.1 | 116.1 | 252 | 241.2 | 231.7 | 121.6 | -75.63 (-110.1 to -10.8) | better |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 3 | 0 (0 to 0) | no difference |

### builder-add

Add the card Delver of Secrets to this deck. Fewest: 2 presses, 2 questions. Weight 3.

- A: css input[placeholder^="Search by name"] → button Add Delver of Secrets*
- B: css input[placeholder^="Search by name"] → button Add Delver of Secrets*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5756 | 5756 | 5725 | 5725 | 5540 | 5540 | 0 (0 to 0) | no difference |
| New words to read | 64 | 64 | 57 | 57 | 52 | 52 | 0 (0 to 0) | no difference |
| Boxes that moved | 17 | 17 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.16 | 0.16 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 257.7 | 299.7 | 286.4 | 166.1 | 348.2 | 361 | -21.83 (-120.3 to +42) | unclear |
| Accessibility faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### builder-swap

Take one Goblin Rabblemaster out of this deck and put Delver of Secrets in. Fewest: 3 presses, 3 questions. Weight 2.

- A: button Remove one Goblin Rabblemaster → css input[placeholder^="Search by name"] → button Add Delver of Secrets*
- B: button Remove one Goblin Rabblemaster → css input[placeholder^="Search by name"] → button Add Delver of Secrets*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7505 | 7505 | 7471 | 7471 | 6972 | 6972 | 0 (0 to 0) | no difference |
| New words to read | 105 | 100 | 110 | 111 | 108 | 108 | -1.33 (-5 to +1) | unclear |
| Boxes that moved | 25 | 23 | 10 | 10 | 1 | 1 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.24 | 0.24 | 0.1 | 0.1 | 0.37 | 0.37 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 428.2 | 308.7 | 220.5 | 382.1 | 374.7 | 339.85 | +2.42 (-119.5 to +161.6) | unclear |
| Accessibility faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### deck-play

Play a game against bots with your deck Mono-Red Burn. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play Mono-Red Burn → button Start game
- B: button Play Mono-Red Burn → button Start game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 2 | 2 | 1 | 1 | 1 | 0 (-1 to +1) | unclear |
| Expert time (ms) | 4762 | 4762 | 4689 | 4689 | 3981 | 3981 | 0 (0 to 0) | no difference |
| New words to read | 20 | 24 | 24 | 24 | 24 | 20 | 0 (-4 to +4) | no difference |
| Boxes that moved | 1 | 0 | 0 | 0 | 0 | 1 | 0 (-1 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 108.5 | 40.3 | 73.95 | 37.9 | 50.05 | 46.25 | -36.02 (-68.2 to -3.8) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### deck-play-again

You always play against two bots. Play a game with your deck Kitchen Table Elves. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play Kitchen Table Elves
- B: button Play Kitchen Table Elves

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2369 | 2369 | 2341 | 2341 | 1918 | 1918 | 0 (0 to 0) | no difference |
| New words to read | 4 | 4 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 19.3 | 33 | 55.9 | 52.7 | 25.2 | 54.9 | +13.4 (-3.2 to +29.7) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### deck-opponents

Play your deck Kitchen Table Elves against three bots this time, not two. Fewest: 3 presses, 2 questions. Weight 1.

- A: button Choose opponents for Kitchen Table Elves → css input[name="players"][value="4"] → button Start game
- B: button Choose opponents for Kitchen Table Elves → css input[name="players"][value="4"] → button Start game

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 2 | 2 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5592 | 5592 | 5550 | 5550 | 4248 | 4248 | 0 (0 to 0) | no difference |
| New words to read | 21 | 21 | 25 | 25 | 25 | 25 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 22.9 | 39.5 | 30.3 | 21.4 | 24.4 | 39.9 | +7.73 (-8.9 to +16.6) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 42 | 42 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### import-typo

You copied a deck list with a misspelled card. Bring it in, put the misspelled card right and save the deck. Fewest: 4 presses, 3 questions. Weight 2.

- A: button Import deck → css #import-text → button Use Lightning Bolt for Lightening Bolt → button Save deck
- B: button Import deck → css #import-text → button Use Lightning Bolt for Lightening Bolt → button Save deck

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7625 | 7625 | 7591 | 7591 | 6287 | 6287 | 0 (0 to 0) | no difference |
| New words to read | 135 | 135 | 66 | 135 | 88 | 88 | +23 (0 to +69) | unclear |
| Boxes that moved | 8 | 8 | 7 | 8 | 7 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.1 | 0.1 | 0.36 | 0.36 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 48.5 | 92.5 | 64 | 38.15 | 83.9 | 76.55 | +3.6 (-25.85 to +44) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### old-game

Watch again the game you won against Cy last week. Fewest: 1 presses, 1 questions. Weight 2.

- A: css [data-game$="7b06"] a
- B: css [data-game$="7b06"] a

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2438 | 2438 | 2453 | 2453 | 2459 | 2459 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 37 | 37 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 76.1 | 45.4 | 47.7 | 53.8 | 27.9 | 30.7 | -7.27 (-30.7 to +6.1) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### invite-copy

Copy the link that brings your friends into this game. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Copy invite link
- B: button Copy invite link

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2406 | 2406 | 2362 | 2362 | 2009 | 2009 | 0 (0 to 0) | no difference |
| New words to read | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 25.6 | 55.2 | 28.8 | 26.9 | 201.2 | 23.1 | -50.13 (-178.1 to +29.6) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### invite-again

You made this game in another tab. Copy the link that brings your friends in. Fewest: 1 presses, 1 questions. Weight 2.

- A: button Copy invite link
- B: button Copy invite link

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2406 | 2406 | 2362 | 2362 | 2009 | 2009 | 0 (0 to 0) | no difference |
| New words to read | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 155.2 | 38.4 | 26.7 | 19.4 | 35.3 | 70.5 | -29.63 (-116.8 to +35.2) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### rematch

Play the same game again: the same deck against the same bot. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play again
- B: button Play again

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2270 | 2270 | 2281 | 2281 | 1871 | 1871 | 0 (0 to 0) | no difference |
| New words to read | 105 | 105 | 105 | 107 | 38 | 30 | -2 (-8 to +2) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0.01 | 0 | 0 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 44.2 | 69.3 | 46.9 | 78.4 | 15.4 | 38.8 | +26.67 (+23.4 to +31.5) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### again-friends

You played with Bo and Bo is still there. Play the next game with Bo. Fewest: 1 presses, 1 questions. Weight 3.

- A: button Play again
- B: button Play again

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2262 | 2262 | 2273 | 2273 | 1895 | 1895 | 0 (0 to 0) | no difference |
| New words to read | 2 | 96 | 2 | 2 | 2 | 2 | +31.33 (0 to +94) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 24.6 | 23.3 | 19.9 | 41.1 | 54.2 | 16.5 | -5.93 (-37.7 to +21.2) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### sounds-off

Somebody sleeps next door. Turn the sounds of the game off. Fewest: 2 presses, 1 questions. Weight 1.

- A: button Table menu → button Off
- B: button Table menu → button Off

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4639 | 4639 | 4594 | 4594 | 4019 | 4019 | 0 (0 to 0) | no difference |
| New words to read | 52 | 52 | 52 | 52 | 52 | 52 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 5 | 0 | 5 | 0 | 0 | +3.33 (0 to +5) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 279.1 | 276.3 | 244.05 | 349.6 | 295.45 | 229.9 | +12.4 (-65.55 to +105.55) | unclear |
| Accessibility faults (axe) | 54 | 54 | 52 | 52 | 23 | 23 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 2 | 2 | 0 (0 to 0) | no difference |

### feedback-send

Tell the people who make this that you would like a dark playmat. Your own words are enough. Fewest: 3 presses, 2 questions. Weight 1.

- A: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Send
- B: button Signed in as* → menuitem Feedback → button An idea → field What would you like? → button Send

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 2 | 2 | 3 | 2 | 2 | 0 (-1 to +1) | unclear |
| Windows opened | 2 | 1 | 1 | 2 | 1 | 1 | 0 (-1 to +1) | unclear |
| Expert time (ms) | 13237 | 11887 | 11855 | 13205 | 10537 | 10537 | 0 (-1350 to +1350) | unclear |
| New words to read | 67 | 67 | 67 | 67 | 67 | 67 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (+0 to +0) | no difference |
| Click to first change (ms) | 44.5 | 80.6 | 60.8 | 52.5 | 50.9 | 67.5 | +14.8 (-8.3 to +36.1) | no difference |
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
| Questions one after another | 3 | 3 | 2 | 3 | 3 | 3 | +0.33 (0 to +1) | unclear |
| Windows opened | 2 | 2 | 1 | 2 | 2 | 2 | +0.33 (0 to +1) | unclear |
| Expert time (ms) | 16277 | 16277 | 14895 | 16245 | 14921 | 14921 | +450 (0 to +1350) | unclear |
| New words to read | 86 | 86 | 85 | 92 | 86 | 93 | +4.67 (0 to +7) | unclear |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 103 | 101.6 | 124.5 | 103 | 108.6 | 93.2 | -12.77 (-21.5 to -1.4) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 42 | 42 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### stats-nemesis

Find the friend who beats you the most and open your games against that friend. Fewest: 2 presses, 2 questions. Weight 2.

- A: link Stats → link dario beats you the most*
- B: link Stats → link dario beats you the most*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3784 | 3784 | 3686 | 3686 | 5063 | 5063 | 0 (0 to 0) | no difference |
| New words to read | 5 | 43 | 6 | 5 | 116 | 116 | +12.33 (-1 to +38) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 57.5 | 83.1 | 109.05 | 96.25 | 286.5 | 301.3 | +9.2 (-12.8 to +25.6) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 51 | 51 | 51 | 51 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### stats-style

Look at how your friend bela likes to play. Fewest: 2 presses, 2 questions. Weight 2.

- A: link Stats → link bela
- B: link Stats → link bela

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3525 | 3525 | 3466 | 3466 | 5226 | 5226 | 0 (0 to 0) | no difference |
| New words to read | 138 | 138 | 84 | 76 | 129 | 80 | -19 (-49 to 0) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 85.6 | 82.5 | 122.4 | 88.05 | 244.2 | 127.3 | -51.45 (-116.9 to -3.1) | better |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 22 | 22 | 22 | 22 | 22 | 22 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### builder-stats

See how the mana costs of this deck are spread. Fewest: 1 presses, 1 questions. Weight 1.

- A: tab Stats*
- B: tab Stats*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2314 | 2314 | 2198 | 2198 | 1925 | 1925 | 0 (0 to 0) | no difference |
| New words to read | 36 | 36 | 33 | 33 | 26 | 26 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.27 | 0.27 | 0.28 | 0.28 | 0.64 | 0.64 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 925.3 | 1074.2 | 1311.5 | 1290 | 1304.6 | 854.7 | -107.5 (-449.9 to +148.9) | unclear |
| Accessibility faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-forward

You are watching a finished game. Go one step forward. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Step forward
- A failed: start: locator.waitFor: Timeout 15000ms exceeded.
- B: button Step forward

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | – | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | – | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | – | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2410 | 2410 | – | 2355 | 2045 | 2045 | 0 (0 to 0) | no difference |
| New words to read | 2 | 2 | – | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | – | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | – | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | – | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 1364.9 | 1379.7 | – | 691 | 374.8 | 552.3 | +96.15 (+14.8 to +177.5) | worse |
| Accessibility faults (axe) | 93 | 93 | – | 44 | 25 | 25 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | – | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | – | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-turn

You are watching a finished game. Go on to the start of the next turn, Ada’s. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Turn forward
- B: button Turn forward

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2423 | 2423 | 2372 | 2372 | 2043 | 2043 | 0 (0 to 0) | no difference |
| New words to read | 20 | 30 | 15 | 22 | 29 | 28 | +5.33 (-1 to +10) | unclear |
| Boxes that moved | 10 | 10 | 8 | 8 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.11 | 0.11 | 0.02 | 0.02 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 285.8 | 489.5 | 421.5 | 430.3 | 404.9 | 437.6 | +81.73 (+8.8 to +203.7) | worse |
| Accessibility faults (axe) | 11 | 11 | 6 | 6 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-moment

You are watching a finished game. See how Ada nearly lost: she was down to 1 life. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Ada lives at 1*
- B: button Ada lives at 1*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2413 | 2413 | 2362 | 2362 | 2563 | 2563 | 0 (0 to 0) | no difference |
| New words to read | 54 | 57 | 55 | 40 | 46 | 51 | -2.33 (-15 to +5) | unclear |
| Boxes that moved | 15 | 15 | 16 | 16 | 9 | 9 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.01 | 0.01 | 0.09 | 0.08 | 0 (0 to +0) | no difference |
| Click to first change (ms) | 1741.2 | 1519.8 | 1373.8 | 1149.4 | 882.2 | 994.4 | -111.2 (-224.4 to +112.2) | unclear |
| Accessibility faults (axe) | 11 | 11 | 6 | 6 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-highlights

You are watching a finished game and have a minute. Play only its best moments. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Highlights
- B: button Highlights

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2550 | 2550 | 2518 | 2518 | 2075 | 2075 | 0 (0 to 0) | no difference |
| New words to read | 34 | 67 | 34 | 69 | 24 | 24 | +22.67 (0 to +35) | unclear |
| Boxes that moved | 25 | 25 | 26 | 26 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.07 | 0.07 | 0.03 | 0.03 | 0.09 | 0.09 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 999.7 | 1352.3 | 903.7 | 1325.6 | 493.8 | 444 | +241.57 (-49.8 to +421.9) | unclear |
| Accessibility faults (axe) | 11 | 11 | 6 | 6 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-link

Copy a link for a friend that shows how Ada nearly lost, at 1 life. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Copy link to this moment: Ada lives at 1
- B: button Copy link to this moment: Ada lives at 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2445 | 2445 | 2389 | 2389 | 2565 | 2565 | 0 (0 to 0) | no difference |
| New words to read | 0 | 0 | 0 | 0 | 9 | 9 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 3 | 3 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 80.6 | 82.1 | 87 | 58.3 | 57 | 73.2 | -3.67 (-28.7 to +16.2) | no difference |
| Accessibility faults (axe) | 11 | 11 | 6 | 6 | 11 | 11 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### replay-play-on

You are watching a finished game of yours at a turn you would play another way. Play it from here yourself, against bots. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Play on* → button Play
- A failed: step 1 (no question): page.screenshot: Target crashed 
- B: button Play on* → button Play

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | – | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | – | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | – | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | – | 4942 | 4865 | 4865 | 4068 | 4068 | 0 (0 to 0) | no difference |
| New words to read | – | 52 | 81 | 66 | 62 | 52 | -12.5 (-15 to -10) | better |
| Boxes that moved | – | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | – | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | – | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | – | 138.6 | 57.65 | 797.15 | 658.4 | 113.8 | +97.45 (-544.6 to +739.5) | unclear |
| Accessibility faults (axe) | – | 22 | 18 | 18 | 17 | 17 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | – | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | – | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### best-moment

See again how Ada nearly lost at 1 life, in whichever of her games that was. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Ada lives at 1*
- B: link Ada lives at 1*
- B failed: step 1 (no question): "link Ada lives at 1*" cannot be pressed

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | – | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | – | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | – | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2637 | – | 2623 | 2623 | 2314 | 2314 | 0 (0 to 0) | no difference |
| New words to read | 94 | – | 105 | 88 | 0 | 0 | -8.5 (-17 to 0) | unclear |
| Boxes that moved | 0 | – | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | – | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | – | 0 | 0.03 | 0 | 0 | +0.01 (0 to +0.03) | no difference |
| Click to first change (ms) | 78.8 | – | 71.3 | 53.3 | 90.3 | 29 | -39.65 (-61.3 to -18) | unclear |
| Accessibility faults (axe) | 0 | – | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | – | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 56 | – | 56 | 56 | 56 | 56 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### end-moment

Your game is over and you won. See again how you nearly lost, at 1 life. Fewest: 1 presses, 1 questions. Weight 1.

- A: link Alice lives at 1*
- B: link Alice lives at 1*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2250 | 2250 | 2272 | 2272 | 1964 | 1964 | 0 (0 to 0) | no difference |
| New words to read | 86 | 86 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 86.9 | 36.1 | 108.4 | 96.9 | 187.2 | 210.5 | -13 (-50.8 to +23.3) | unclear |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 0 | 0 | 0 (0 to 0) | no difference |

### boss-attack

Attack the boss, Cy, with Pelakka Wurm. Keep the others home. Fewest: 3 presses, 1 questions. Weight 1.

- A: card Pelakka Wurm @0 → player 2 → button Confirm*
- B: card Pelakka Wurm @0 → player 2 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4166 | 4166 | 4336 | 4336 | 3775 | 3775 | 0 (0 to 0) | no difference |
| New words to read | 54 | 54 | 55 | 55 | 17 | 17 | 0 (0 to 0) | no difference |
| Boxes that moved | 3 | 3 | 37 | 37 | 41 | 41 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0 | 0 | +0 (0 to +0) | no difference |
| Click to first change (ms) | 283.3 | 344.7 | 319.4 | 418.1 | 331.2 | 369.7 | +66.2 (+38.5 to +98.7) | worse |
| Accessibility faults (axe) | 132 | 132 | 96 | 96 | 33 | 33 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 55 | 55 | 34 | 34 | 13 | 13 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 7 | 7 | 0 (0 to 0) | no difference |

### boss-ability

Find out what the ability Brood III of the boss does. Fewest: 1 presses, 1 questions. Weight 1.

- A: button Brood III*
- B: button Brood III*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Questions one after another | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 2576 | 2576 | 2545 | 2545 | 2126 | 2126 | 0 (0 to 0) | no difference |
| New words to read | 25 | 25 | 25 | 25 | 25 | 25 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 65.4 | 37.9 | 35.1 | 81.9 | 38 | 46.7 | +9.33 (-27.5 to +46.8) | no difference |
| Accessibility faults (axe) | 132 | 132 | 96 | 96 | 33 | 33 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 55 | 55 | 34 | 34 | 13 | 13 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 28 | 28 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 7 | 7 | 0 (0 to 0) | no difference |
