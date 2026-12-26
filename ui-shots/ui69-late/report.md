# origin/stage-v230 against HEAD

- A: `origin/stage-v230` (49a2c15e, 2026-12-26)
- B: `HEAD` (7931bfd0, 2026-12-26)
- 173 flows at 1400x900, 1280x720, 390x844, 1 plays each

**B is better than A.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict |
| --- | --- | --- |
| Clicks * | -0.28 (-0.59 to -0.01) | better |
| Questions one after another * | -0.14 (-0.35 to -0.01) | better |
| Windows opened * | 0 (-0.02 to +0.01) | no difference |
| Expert time * | -338.74 (-718.53 to -20.84) | better |
| New words to read | -4.6 (-8.6 to -1.48) | better |
| Boxes that moved | -0.56 (-1.76 to +0.56) | unclear |
| Boxes moving by themselves | 0 (0 to 0) | no difference |
| Layout shift | 0 (0 to +0) | no difference |
| Frames over 50 ms | -0.39 (-0.99 to +0.1) | no difference |
| Click to first change | +1.65 (-0.67 to +4.26) | no difference |
| Accessibility faults (axe) | -0.13 (-0.34 to 0) | unclear |
| Contrast faults (axe) | +0 (0 to +0.01) | no difference |
| Smallest side pressed | +0.18 (-0.05 to +0.61) | no difference |
| Controls under 44 px (touch) | -0.02 (-0.05 to 0) | no difference |

\* main measure

## Flows that got worse (4)

| Flow | Weight | Worse in |
| --- | --- | --- |
| feedback-table | 1 | Questions one after another 0 at 1280x720; Windows opened 0 at 1280x720; Expert time 0 at 1280x720 |
| piles | 2 | Windows opened +0.33 at 390x844 |
| take-a-pile | 1 | Windows opened +0.33 at 390x844 |
| late-block | 2 | Layout shift +0.1 |

## Worst flows of A

Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.

| Flow | Weight | Presses too many | Questions too many | Windows | Expert time | First click right | Understood | Score |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| late-wipe | 2 | 13 | 14 | 0.33 | 28.42 s | – | – | 58.6 |
| late-yes | 3 | 9 | 3.67 | 0 | 13.47 s | – | – | 36.45 |
| late-attack | 2 | 11 | 0 | 0 | 14.46 s | – | – | 17.6 |
| cast-keep-island | 3 | 2 | 2 | 0.33 | 6.09 s | – | – | 12.9 |
| two-colors | 3 | 2 | 2 | 0.33 | 6.11 s | – | – | 12.9 |
| late-stack | 2 | 3 | 3 | 0.67 | 9.93 s | – | – | 12.9 |
| attack-all | 3 | 2 | 1 | 0 | 4.56 s | – | – | 8.85 |
| spare-creature-land | 2 | 2 | 2 | 0.33 | 6.09 s | – | – | 8.6 |
| may-trigger | 2 | 2 | 2 | 0.33 | 8.77 s | – | – | 8.6 |
| counter-spell | 2 | 2 | 2 | 0.67 | 6.67 s | – | – | 8.6 |
| sacrifice-and-return | 2 | 2 | 2 | 0.67 | 10.9 s | – | – | 8.6 |
| late-equip-token | 2 | 2 | 2 | 0.67 | 8.46 s | – | – | 8.6 |
| cast-creature | 3 | 1 | 1 | 0.33 | 4.42 s | – | – | 6.45 |
| removal | 3 | 1 | 1 | 0.33 | 6.59 s | – | – | 6.45 |
| attack-one | 3 | 1 | 1 | 0 | 4.79 s | – | – | 6.45 |
| pay-for-a-study | 3 | 1 | 1 | 0.67 | 8.88 s | – | – | 6.45 |
| deck-play | 3 | 1 | 1 | 1.67 | 4.48 s | – | – | 6.45 |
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
| two-studies | 2 | 1 | 1 | 0 | 3.82 s | – | – | 4.3 |
| scry-two | 2 | 1 | 1 | 0.67 | 7.37 s | – | – | 4.3 |
| surveil-one | 2 | 1 | 1 | 0.67 | 7.33 s | – | – | 4.3 |
| read-target | 2 | 0.67 | 1 | 0.33 | 7.68 s | – | – | 3.77 |
| removal-keys | 1 | 3 | 1 | 0.33 | 5.45 s | – | – | 3.75 |
| attack-all-keys | 1 | 3 | 1 | 0 | 3.82 s | – | – | 3.75 |
| attack-one-keys | 1 | 3 | 1 | 0 | 4.1 s | – | – | 3.75 |
| read-in-search | 2 | 2 | 0 | 0.67 | 8.62 s | – | – | 3.2 |
| team-attack | 1 | 2 | 1 | 0 | 4.07 s | – | – | 2.95 |
| cast-creature-keys | 1 | 2 | 1 | 0.33 | 3.54 s | – | – | 2.95 |
| burn-player-keys | 1 | 2 | 1 | 0.33 | 5.17 s | – | – | 2.95 |
| modal-spell-keys | 1 | 2 | 1 | 0.67 | 6.8 s | – | – | 2.95 |
| pay-any-amount | 1 | 2 | 1 | 1 | 10.56 s | – | – | 2.95 |
| one-from-each-graveyard | 1 | 2 | 1 | 0.67 | 10.65 s | – | – | 2.95 |
| cast-choose-lands | 2 | 0 | 1 | 0.33 | 7.35 s | – | – | 2.7 |
| feedback-table | 1 | 2 | 0.67 | 1.67 | 13.98 s | – | – | 2.5 |
| station | 1 | 1.33 | 1 | 1 | 6.07 s | – | – | 2.42 |
| search-two-places | 3 | 1 | 0 | 0.67 | 7.96 s | – | – | 2.4 |
| friends-game | 3 | 1 | 0 | 1 | 5.69 s | – | – | 2.4 |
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
| replay-play-on | 1 | 1 | 1 | 1 | 4.63 s | – | – | 2.15 |
| end-turn | 3 | 0.33 | 0.33 | 0.33 | 2.89 s | – | – | 2.15 |
| feedback-me-too | 1 | 2 | 0.33 | 1.33 | 14.91 s | – | – | 2.05 |
| card-commands | 1 | 0.33 | 1 | 1 | 4.36 s | – | – | 1.62 |
| mulligan | 2 | 1 | 0 | 0.67 | 7.15 s | – | – | 1.6 |
| x-of-targets | 2 | 1 | 0 | 0.33 | 7.78 s | – | – | 1.6 |
| divided-by-a-trigger | 1 | 2 | 0 | 0.33 | 8.52 s | – | – | 1.6 |
| import-play | 2 | 1 | 0 | 1.67 | 7.46 s | – | – | 1.6 |
| feedback-send | 1 | 2 | 0 | 1 | 11.43 s | – | – | 1.6 |
| discard-hand-size | 1 | 1.33 | 0.33 | 0.33 | 5.98 s | – | – | 1.52 |
| take-a-pile | 1 | 0 | 1 | 0.67 | 8.63 s | – | – | 1.35 |
| sounds-off | 1 | 0 | 1 | 1 | 4.42 s | – | – | 1.35 |
| late-upkeep | 2 | 0.67 | 0 | 0 | 3.75 s | – | – | 1.07 |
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
| may-of-an-ability | 2 | 0 | 0 | 0.33 | 6.56 s | – | – | 0 |
| late-block | 2 | 0 | 0 | 0 | 7.77 s | – | – | 0 |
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
| replay-forward | 1 | 0 | 0 | 0 | 2.27 s | – | – | 0 |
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
| New words to read | 18 | 19 | 17 | 18 | 15 | 17 | +1.33 (+1 to +2) | no difference |
| Boxes that moved | 12 | 12 | 12 | 12 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.02 | 0.02 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 2 | 2 | 1 | 2 | 0 | 2 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 63.7 | 69.2 | 68.4 | 51 | 15.2 | 45.9 | +6.27 (-17.4 to +30.7) | no difference |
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
| New words to read | 110 | 113 | 109 | 112 | 53 | 53 | +2 (0 to +3) | no difference |
| Boxes that moved | 22 | 22 | 22 | 22 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.04 | 0.05 | 0.04 | 0.02 | 0.02 | 0 (-0.01 to 0) | no difference |
| Frames over 50 ms | 1 | 2 | 8 | 2 | 2 | 1 | -2 (-6 to +1) | unclear |
| Click to first change (ms) | 21.85 | 33.45 | 60.45 | 23.35 | 22.2 | 14.15 | -11.18 (-37.1 to +11.6) | no difference |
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
| New words to read | 23 | 19 | 20 | 16 | 17 | 13 | -4 (-4 to -4) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0.01 | 0.01 | 0.04 | 0.04 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 3 | 3 | 2 | 2 | 2 | 3 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 50.6 | 21.1 | 33 | 29.8 | 39.6 | 35 | -12.43 (-29.5 to -3.2) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 91 | 91 | 71 | 71 | 85 | 85 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-creature

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Fewest: 1 presses, 1 questions. Weight 3.

- A: hand Grizzly Bears → button Confirm*
- B: hand Grizzly Bears → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4687 | 4687 | 4687 | 4687 | 3898 | 3898 | 0 (0 to 0) | no difference |
| New words to read | 80 | 78 | 76 | 74 | 48 | 53 | +0.33 (-2 to +5) | unclear |
| Boxes that moved | 16 | 16 | 12 | 12 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.13 | 0.13 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 5 | 5 | 5 | 4 | 5 | 5 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 51.8 | 60.05 | 34.95 | 80.85 | 58.75 | 71.65 | +22.35 (+8.25 to +45.9) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 125 | 122 | 118 | 115 | 87 | 91 | -0.67 (-3 to +4) | no difference |
| Boxes that moved | 34 | 34 | 27 | 23 | 6 | 6 | -1.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.05 | 0.01 | 0.17 | 0.16 | -0.02 (-0.05 to 0) | no difference |
| Frames over 50 ms | 8 | 5 | 5 | 4 | 4 | 4 | -1.33 (-3 to 0) | unclear |
| Click to first change (ms) | 33.6 | 26.7 | 19.7 | 36.8 | 12.8 | 40.9 | +12.77 (-6.9 to +28.1) | no difference |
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
| New words to read | 156 | 157 | 155 | 149 | 91 | 92 | -1.33 (-6 to +1) | unclear |
| Boxes that moved | 38 | 38 | 42 | 38 | 7 | 7 | -1.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.03 | 0.04 | 0.05 | 0.16 | 0.16 | 0 (-0.01 to +0.01) | no difference |
| Frames over 50 ms | 3 | 6 | 4 | 4 | 2 | 2 | +1 (0 to +3) | unclear |
| Click to first change (ms) | 25.2 | 25.4 | 21.6 | 33.1 | 16.1 | 13.45 | +3.02 (-2.65 to +11.5) | no difference |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 38 | 38 | 32 | 32 | 40 | 40 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### removal

Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands. Fewest: 2 presses, 2 questions. Weight 3.

- A: hand Doom Blade → card Centaur Courser @1 → button Confirm*
- B: hand Doom Blade → card Centaur Courser @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6855 | 6855 | 6869 | 6869 | 6032 | 6032 | 0 (0 to 0) | no difference |
| New words to read | 113 | 114 | 111 | 112 | 75 | 75 | +0.67 (0 to +1) | no difference |
| Boxes that moved | 12 | 12 | 12 | 12 | 7 | 9 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.23 | 0.18 | 0.15 | 0.15 | 0.17 | 0.17 | -0.02 (-0.05 to 0) | no difference |
| Frames over 50 ms | 5 | 5 | 4 | 6 | 4 | 2 | 0 (-2 to +2) | no difference |
| Click to first change (ms) | 61.7 | 32.5 | 26.8 | 35.9 | 39.2 | 20.5 | -12.93 (-29.2 to +9.1) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 124 | 125 | 122 | 118 | 131 | 132 | -0.67 (-4 to +1) | no difference |
| Boxes that moved | 14 | 14 | 14 | 10 | 36 | 36 | -1.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.32 | 0.3 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 6 | 5 | 6 | 8 | 5 | 3 | -0.33 (-2 to +2) | no difference |
| Click to first change (ms) | 37.6 | 43.6 | 51.5 | 59.4 | 33.8 | 25.5 | +1.87 (-8.3 to +7.9) | no difference |
| Accessibility faults (axe) | 22 | 22 | 21 | 21 | 12 | 12 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-player

Deal 3 damage to Bo with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 1 → button Confirm*
- B: hand Lightning Bolt → player 1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6969 | 6969 | 6919 | 6919 | 6143 | 6143 | 0 (0 to 0) | no difference |
| New words to read | 102 | 100 | 101 | 99 | 61 | 59 | -2 (-2 to -2) | no difference |
| Boxes that moved | 16 | 16 | 12 | 12 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.05 | 0.05 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 4 | 5 | 6 | 3 | 4 | 4 | -0.67 (-3 to +1) | unclear |
| Click to first change (ms) | 28.8 | 34.4 | 42.7 | 27.6 | 32.3 | 37.5 | -1.43 (-15.1 to +5.6) | no difference |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### two-targets

Tap Bo's Hill Giant and Centaur Courser with A Good Day to Pie. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand A Good Day to Pie → card Hill Giant @1 → card Centaur Courser @1 → button Confirm*
- B: hand A Good Day to Pie → card Hill Giant @1 → card Centaur Courser @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7504 | 7504 | 7484 | 7484 | 6495 | 6495 | 0 (0 to 0) | no difference |
| New words to read | 155 | 156 | 160 | 154 | 93 | 94 | -1.33 (-6 to +1) | unclear |
| Boxes that moved | 14 | 13 | 13 | 11 | 4 | 4 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.13 | 0.13 | 0.12 | 0.12 | 0.1 | 0.1 | +0 (+0 to +0) | no difference |
| Frames over 50 ms | 5 | 4 | 5 | 3 | 3 | 2 | -1.33 (-2 to -1) | no difference |
| Click to first change (ms) | 28.2 | 32.55 | 28.9 | 28.1 | 33.15 | 26.6 | -1 (-6.55 to +4.35) | no difference |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-one-of-three

Deal 3 damage to Di with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → player 3 → button Confirm*
- B: hand Lightning Bolt → player 3 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7021 | 7021 | 7082 | 7082 | 5728 | 5728 | 0 (0 to 0) | no difference |
| New words to read | 107 | 105 | 106 | 104 | 65 | 63 | -2 (-2 to -2) | no difference |
| Boxes that moved | 16 | 16 | 10 | 12 | 2 | 2 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.01 | 0.01 | 0.06 | 0.06 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 7 | 4 | 1 | 5 | 5 | 7 | +1 (-3 to +4) | unclear |
| Click to first change (ms) | 50.4 | 36.6 | 32.4 | 51.6 | 67 | 74.2 | +4.2 (-13.8 to +19.2) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### steal

Steal Bo's 4/5 with Control Magic and pay for it with your lands. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Control Magic → card Earth Elemental @1 → button Confirm*
- B: hand Control Magic → card Earth Elemental @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6855 | 6855 | 6869 | 6869 | 6032 | 6032 | 0 (0 to 0) | no difference |
| New words to read | 107 | 108 | 103 | 104 | 63 | 64 | +1 (+1 to +1) | no difference |
| Boxes that moved | 14 | 14 | 13 | 14 | 10 | 8 | -0.33 (-2 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.13 | 0.11 | 0.13 | 0.1 | 0.1 | +0.01 (0 to +0.02) | no difference |
| Frames over 50 ms | 5 | 4 | 4 | 5 | 3 | 6 | +1 (-1 to +3) | unclear |
| Click to first change (ms) | 45.2 | 36.3 | 29.6 | 48.1 | 31.8 | 43.7 | +7.17 (-8.9 to +18.5) | no difference |
| Accessibility faults (axe) | 13 | 13 | 12 | 12 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 133 | 134 | 123 | 124 | 91 | 84 | -1.67 (-7 to +1) | unclear |
| Boxes that moved | 27 | 27 | 21 | 22 | 7 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.16 | 0.13 | 0.1 | 0.1 | -0.01 (-0.03 to +0) | no difference |
| Frames over 50 ms | 2 | 4 | 5 | 6 | 3 | 3 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 27.7 | 35 | 46.2 | 43.1 | 26.8 | 30.5 | +2.63 (-3.1 to +7.3) | no difference |
| Accessibility faults (axe) | 16 | 16 | 15 | 15 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### commander-cast

Cast your commander, Giada, Font of Hope. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Giada → button Confirm*
- B: hand Giada → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4720 | 4720 | 4719 | 4719 | 3926 | 3926 | 0 (0 to 0) | no difference |
| New words to read | 92 | 93 | 85 | 86 | 66 | 67 | +1 (+1 to +1) | no difference |
| Boxes that moved | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.15 | 0.15 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 4 | 3 | 4 | 6 | 3 | 4 | +0.67 (-1 to +2) | no difference |
| Click to first change (ms) | 40.15 | 37.4 | 55.85 | 80.3 | 34 | 68.6 | +18.77 (-2.75 to +34.6) | no difference |
| Accessibility faults (axe) | 14 | 14 | 13 | 13 | 9 | 9 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### modal-spell

Use Boros Charm to deal 4 damage to Bo. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Boros Charm → row 4 damage → player 1 → button Confirm*
- B: hand Boros Charm → row 4 damage → player 1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9156 | 9156 | 9080 | 9080 | 8053 | 8053 | 0 (0 to 0) | no difference |
| New words to read | 170 | 169 | 167 | 164 | 109 | 108 | -1.67 (-3 to -1) | no difference |
| Boxes that moved | 21 | 21 | 14 | 14 | 19 | 19 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.02 | 0.01 | 0.02 | 0.3 | 0.31 | +0.01 (+0 to +0.01) | no difference |
| Frames over 50 ms | 8 | 5 | 7 | 6 | 5 | 4 | -1.67 (-3 to -1) | unclear |
| Click to first change (ms) | 35.2 | 37.4 | 48.55 | 22.3 | 33.65 | 36.05 | -7.22 (-26.25 to +2.4) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### x-spell

Kill Bo's Centaur Courser with a Blaze for exactly 3. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Blaze → button 3, total cost* → card Centaur Courser @1 → button Confirm*
- B: hand Blaze → button 3, total cost* → card Centaur Courser @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8974 | 8974 | 8958 | 8958 | 7804 | 7804 | 0 (0 to 0) | no difference |
| New words to read | 128 | 129 | 127 | 128 | 84 | 85 | +1 (+1 to +1) | no difference |
| Boxes that moved | 12 | 12 | 13 | 13 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.04 | 0.04 | 0.28 | 0.28 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 6 | 5 | 7 | 5 | 5 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 23.6 | 29.45 | 35.85 | 45.45 | 46.3 | 39.15 | +2.77 (-7.15 to +9.6) | no difference |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### divide-damage

Use Arc Lightning: 2 damage to Bo's Grizzly Bears and 1 to Bo's Llanowar Elves. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → card Grizzly Bears @1 → button Confirm*
- B: hand Arc Lightning → card Grizzly Bears @1 → card Llanowar Elves @1 → card Grizzly Bears @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8027 | 8027 | 8048 | 8048 | 6867 | 6867 | 0 (0 to 0) | no difference |
| New words to read | 198 | 194 | 204 | 199 | 95 | 96 | -2.67 (-5 to +1) | unclear |
| Boxes that moved | 13 | 13 | 13 | 13 | 11 | 13 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.25 | 0.09 | 0.09 | 0.34 | 0.34 | +0.04 (0 to +0.11) | unclear |
| Frames over 50 ms | 7 | 7 | 5 | 6 | 8 | 7 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 43.5 | 30.5 | 21.2 | 37.4 | 58.8 | 28.1 | -9.17 (-30.7 to +16.2) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### kicker

Kill Bo's 4/4 Serra Angel with Burst Lightning. Pay the extra cost (kicker) so that it deals 4. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Burst Lightning → row With kicker → card Serra Angel @1 → button Confirm*
- B: hand Burst Lightning → row With kicker → card Serra Angel @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8994 | 8994 | 8978 | 8978 | 7805 | 7805 | 0 (0 to 0) | no difference |
| New words to read | 158 | 154 | 156 | 157 | 92 | 93 | -0.67 (-4 to +1) | no difference |
| Boxes that moved | 10 | 9 | 11 | 11 | 18 | 16 | -1 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.12 | 0.04 | 0.04 | 0.28 | 0.28 | +0.02 (+0 to +0.06) | unclear |
| Frames over 50 ms | 7 | 7 | 6 | 7 | 6 | 6 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 77.05 | 48.85 | 40.8 | 29.1 | 32.5 | 30.05 | -14.12 (-28.2 to -2.45) | no difference |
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
| New words to read | 107 | 108 | 99 | 100 | 80 | 81 | +1 (+1 to +1) | no difference |
| Boxes that moved | 19 | 19 | 19 | 19 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.16 | 0.16 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 4 | 5 | 4 | 3 | 4 | -0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 29.8 | 31.4 | 47.9 | 34.1 | 26.2 | 34.3 | -1.37 (-13.8 to +8.1) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### enters-color

Cast Painter's Servant and choose blue for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Painter's Servant → button Confirm* → button Blue*
- B: hand Painter's Servant → button Confirm* → button Blue*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7108 | 7108 | 7025 | 7025 | 5987 | 5987 | 0 (0 to 0) | no difference |
| New words to read | 130 | 129 | 127 | 125 | 68 | 65 | -2 (-3 to -1) | no difference |
| Boxes that moved | 24 | 24 | 20 | 20 | 14 | 14 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.22 | 0.22 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 7 | 5 | 6 | 5 | 5 | 4 | -1.33 (-2 to -1) | no difference |
| Click to first change (ms) | 52.6 | 22.6 | 32.3 | 39.7 | 24.8 | 34.4 | -4.33 (-30 to +9.6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### sacrifice-cost

Cast Village Rites and sacrifice your Llanowar Elves for it. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Village Rites → card Llanowar Elves @0 → button Confirm*
- B: hand Village Rites → card Llanowar Elves @0 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6646 | 6646 | 6633 | 6633 | 5883 | 5883 | 0 (0 to 0) | no difference |
| New words to read | 114 | 115 | 109 | 110 | 78 | 80 | +1.33 (+1 to +2) | no difference |
| Boxes that moved | 11 | 11 | 9 | 11 | 5 | 5 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.08 | 0.08 | 0.07 | 0.06 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 6 | 7 | 5 | 6 | 6 | 7 | +1 (+1 to +1) | no difference |
| Click to first change (ms) | 61.5 | 43.8 | 52.5 | 44.7 | 44.7 | 43.1 | -9.03 (-17.7 to -1.6) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### flashback

Cast Faithless Looting from your graveyard and throw away your two Mountains. Fewest: 4 presses, 2 questions. Weight 1.

- A: hand Faithless Looting → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*
- B: hand Faithless Looting → button Confirm* → hand Mountain → hand Mountain #2 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8971 | 8971 | 8976 | 8976 | 7008 | 7008 | 0 (0 to 0) | no difference |
| New words to read | 174 | 166 | 160 | 160 | 107 | 104 | -3.67 (-8 to 0) | unclear |
| Boxes that moved | 35 | 35 | 31 | 31 | 15 | 18 | +1 (0 to +3) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.03 | 0.02 | 0.18 | 0.17 | -0.01 (-0.02 to 0) | no difference |
| Frames over 50 ms | 9 | 8 | 7 | 10 | 5 | 5 | +0.67 (-1 to +3) | unclear |
| Click to first change (ms) | 70.3 | 50 | 49.4 | 51.4 | 48.8 | 38.8 | -9.43 (-20.3 to +2) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 2 | 1 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 81.8 | 56.9 | 33.2 | 193.1 | 83.1 | 46.5 | +32.8 (-36.6 to +159.9) | unclear |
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
| Frames over 50 ms | 1 | 0 | 1 | 0 | 1 | 1 | -0.67 (-1 to 0) | no difference |
| Click to first change (ms) | 47.6 | 46.2 | 50.7 | 25.6 | 87.7 | 71.1 | -14.37 (-25.1 to -1.4) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 50.1 | 50.2 | 54.2 | 102.6 | 43.6 | 51.1 | +18.67 (+0.1 to +48.4) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### scry-bottom

Cast Opt. You have enough lands, so put the Island you look at on the bottom of your library. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Opt → button Confirm* → button Send Island* → button Confirm*
- B: hand Opt → button Confirm* → button Send Island* → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7650 | 7650 | 7597 | 7597 | 6661 | 6661 | 0 (0 to 0) | no difference |
| New words to read | 152 | 150 | 144 | 142 | 113 | 109 | -2.67 (-4 to -2) | no difference |
| Boxes that moved | 24 | 24 | 26 | 25 | 10 | 11 | 0 (-1 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.06 | 0.06 | 0.13 | 0.12 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 5 | 6 | 10 | 5 | 7 | +2 (0 to +4) | unclear |
| Click to first change (ms) | 30.85 | 24.4 | 21.15 | 38.05 | 34.1 | 43.95 | +6.77 (-6.45 to +16.9) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### search-land

Cast Rampant Growth and fetch a Swamp. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Rampant Growth → button Confirm* → pick Swamp → button Confirm*
- B: hand Rampant Growth → button Confirm* → pick Swamp → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7712 | 7712 | 7633 | 7633 | 6687 | 6687 | 0 (0 to 0) | no difference |
| New words to read | 170 | 162 | 169 | 161 | 91 | 89 | -6 (-8 to -2) | better |
| Boxes that moved | 23 | 23 | 19 | 19 | 10 | 9 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.02 | 0.02 | 0.02 | 0.13 | 0.13 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 7 | 7 | 9 | 5 | 5 | 3 | -2 (-4 to 0) | unclear |
| Click to first change (ms) | 65.55 | 52.75 | 80.25 | 36.1 | 39.85 | 30.6 | -22.07 (-44.15 to -9.25) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### order-top

Cast Index and arrange the cards so that you draw Serra Angel next. Fewest: 3 presses, 2 questions. Weight 1.

- A: hand Index → button Confirm* → button Put Serra Angel first → button Confirm*
- B: hand Index → button Confirm* → button Put Serra Angel first → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7734 | 7734 | 7570 | 7570 | 6771 | 6771 | 0 (0 to 0) | no difference |
| New words to read | 152 | 154 | 149 | 151 | 111 | 112 | +1.67 (+1 to +2) | no difference |
| Boxes that moved | 24 | 24 | 29 | 29 | 23 | 23 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.04 | 0.04 | 0.16 | 0.16 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 5 | 4 | 2 | 4 | 3 | 1 | -0.33 (-2 to +2) | no difference |
| Click to first change (ms) | 18.4 | 30.4 | 17.2 | 18.75 | 31.8 | 16.45 | -0.6 (-15.35 to +12) | no difference |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### may-trigger

Cast Reclamation Sage and use it to destroy Bo's Bonesplitter. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Reclamation Sage → button Confirm* → card Bonesplitter @1 → button Destroy
- B: hand Reclamation Sage → button Confirm* → card Bonesplitter @1 → button Destroy

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9067 | 9067 | 9109 | 9109 | 8126 | 8126 | 0 (0 to 0) | no difference |
| New words to read | 157 | 158 | 151 | 152 | 76 | 77 | +1 (+1 to +1) | no difference |
| Boxes that moved | 17 | 17 | 18 | 17 | 11 | 11 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.03 | 0.07 | 0.28 | 0.24 | 0 (-0.04 to +0.04) | no difference |
| Frames over 50 ms | 8 | 8 | 9 | 8 | 11 | 7 | -1.67 (-4 to 0) | unclear |
| Click to first change (ms) | 25.15 | 33.8 | 40.9 | 64.85 | 37.45 | 55.25 | +16.8 (+8.65 to +23.95) | no difference |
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
| Layout shift | 0 | 0.03 | 0.01 | 0.01 | 0.15 | 0.15 | +0.01 (0 to +0.03) | no difference |
| Frames over 50 ms | 3 | 3 | 3 | 3 | 2 | 0 | -0.67 (-2 to 0) | no difference |
| Click to first change (ms) | 89.5 | 111.8 | 74 | 87.9 | 34 | 24.5 | +8.9 (-9.5 to +22.3) | no difference |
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
| New words to read | 19 | 20 | 19 | 20 | 15 | 16 | +1 (+1 to +1) | no difference |
| Boxes that moved | 3 | 3 | 3 | 3 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.14 | 0.13 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 3 | 1 | 1 | 2 | 1 | 2 | 0 (-2 to +1) | no difference |
| Click to first change (ms) | 51.3 | 68.9 | 44 | 52.7 | 33 | 65.5 | +19.6 (+8.7 to +32.5) | no difference |
| Accessibility faults (axe) | 12 | 12 | 11 | 11 | 10 | 10 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 184 | 184 | 184 | 184 | 100 | 100 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 5 | 5 | 0 (0 to 0) | no difference |

### name-card

Cast Sorcerous Spyglass, look at Bo's hand and name Garruk Wildspeaker. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Sorcerous Spyglass → button Confirm* → button Garruk Wildspeaker
- B: hand Sorcerous Spyglass → button Confirm* → button Garruk Wildspeaker

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7082 | 7082 | 6990 | 6990 | 5987 | 5987 | 0 (0 to 0) | no difference |
| New words to read | 113 | 114 | 111 | 112 | 62 | 64 | +1.33 (+1 to +2) | no difference |
| Boxes that moved | 14 | 14 | 14 | 14 | 12 | 12 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.33 | 0.33 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 3 | 5 | 4 | 4 | 5 | 4 | +0.33 (-1 to +2) | no difference |
| Click to first change (ms) | 29.4 | 28.4 | 30.4 | 38.1 | 38.4 | 40.6 | +2.97 (-1 to +7.7) | no difference |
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
| New words to read | 57 | 53 | 57 | 53 | 51 | 47 | -4 (-4 to -4) | no difference |
| Boxes that moved | 16 | 16 | 12 | 12 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0.04 | 0.06 | 0.06 | 0.03 | 0.03 | +0.01 (0 to +0.04) | no difference |
| Frames over 50 ms | 2 | 4 | 1 | 1 | 1 | 1 | +0.67 (0 to +2) | no difference |
| Click to first change (ms) | 30.85 | 59.35 | 37.5 | 23.7 | 35.25 | 32.55 | +4 (-13.8 to +28.5) | no difference |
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
| New words to read | 93 | 94 | 93 | 94 | 45 | 46 | +1 (+1 to +1) | no difference |
| Boxes that moved | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.01 | 0.01 | 0.09 | 0.09 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 3 | 6 | 6 | 4 | 5 | -0.33 (-2 to +1) | no difference |
| Click to first change (ms) | 51.5 | 35.3 | 43.1 | 59.5 | 28.1 | 36.8 | +2.97 (-16.2 to +16.4) | no difference |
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
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.02 | 0.02 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 0 | 1 | 0 | 0 | 1 | 0 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 16.6 | 12.8 | 21.2 | 15 | 19.9 | 21.6 | -2.77 (-6.2 to +1.7) | no difference |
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
| New words to read | 57 | 55 | 57 | 55 | 46 | 44 | -2 (-2 to -2) | no difference |
| Boxes that moved | 13 | 13 | 18 | 18 | 3 | 1 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.09 | 0.09 | 0.12 | 0.06 | 0.06 | +0.01 (+0 to +0.03) | no difference |
| Frames over 50 ms | 3 | 1 | 2 | 3 | 1 | 2 | 0 (-2 to +1) | no difference |
| Click to first change (ms) | 58.8 | 31.6 | 46.6 | 44.8 | 31.6 | 37.6 | -7.67 (-27.2 to +6) | no difference |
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
| New words to read | 79 | 72 | 79 | 72 | 39 | 37 | -5.33 (-7 to -2) | better |
| Boxes that moved | 9 | 9 | 18 | 18 | 3 | 3 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.02 | 0.02 | 0.05 | 0.05 | 0.05 | +0.01 (0 to +0.03) | no difference |
| Frames over 50 ms | 1 | 2 | 2 | 3 | 2 | 1 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 30.8 | 38.1 | 27.4 | 35.5 | 33.8 | 37.1 | +6.23 (+3.3 to +8.1) | no difference |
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
| New words to read | 147 | 134 | 135 | 134 | 70 | 69 | -5 (-13 to -1) | better |
| Boxes that moved | 18 | 18 | 21 | 21 | 17 | 19 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.14 | 0.12 | 0.12 | 0.07 | 0.07 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 3 | 2 | 3 | 4 | 5 | 3 | -0.67 (-2 to +1) | no difference |
| Click to first change (ms) | 36.2 | 36.75 | 36.6 | 35.8 | 40.4 | 37.35 | -1.1 (-3.05 to +0.55) | no difference |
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
| New words to read | 20 | 18 | 20 | 18 | 16 | 14 | -2 (-2 to -2) | no difference |
| Boxes that moved | 9 | 9 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.04 | 0.04 | 0.01 | 0.01 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 20.9 | 21.9 | 18.1 | 44.8 | 30.1 | 50.1 | +15.9 (+1 to +26.7) | no difference |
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
| New words to read | 95 | 90 | 91 | 87 | 58 | 59 | -2.67 (-5 to +1) | unclear |
| Boxes that moved | 6 | 6 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.09 | 0.08 | 0.13 | 0.13 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 3 | 3 | 5 | 2 | 3 | 3 | -1 (-3 to 0) | unclear |
| Click to first change (ms) | 38.45 | 39.55 | 59.05 | 43.95 | 74.55 | 41.5 | -15.68 (-33.05 to +1.1) | no difference |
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
| New words to read | 106 | 106 | 103 | 103 | 52 | 60 | +2.67 (0 to +8) | unclear |
| Boxes that moved | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.1 | 0.11 | 0.16 | 0.12 | -0.01 (-0.04 to +0) | no difference |
| Frames over 50 ms | 6 | 3 | 3 | 2 | 3 | 3 | -1.33 (-3 to 0) | unclear |
| Click to first change (ms) | 54.7 | 35.1 | 62.6 | 29.6 | 33 | 46.8 | -12.93 (-33 to +13.8) | no difference |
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
| New words to read | 80 | 68 | 78 | 73 | 23 | 23 | -5.67 (-12 to 0) | unclear |
| Boxes that moved | 6 | 4 | 10 | 10 | 4 | 4 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.03 | 0.03 | 0.01 | 0.01 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 3 | 4 | 3 | 5 | 3 | 3 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 36.8 | 31.4 | 33.4 | 70.7 | 54.9 | 45 | +7.33 (-9.9 to +37.3) | no difference |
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
| New words to read | 37 | 38 | 34 | 35 | 25 | 23 | 0 (-2 to +1) | no difference |
| Boxes that moved | 3 | 3 | 3 | 3 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.04 | 0.04 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 0 | 1 | 1 | 2 | 1 | 2 | +1 (+1 to +1) | no difference |
| Click to first change (ms) | 36.3 | 19.4 | 25.6 | 65.5 | 16.2 | 44.9 | +17.23 (-16.9 to +39.9) | no difference |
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
| Expert time (ms) | 2410 | 2409 | 2392 | 2390 | 2072 | 2072 | -1 (-2 to 0) | no difference |
| New words to read | 55 | 59 | 55 | 59 | 31 | 35 | +4 (+4 to +4) | no difference |
| Boxes that moved | 11 | 11 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.04 | 0.03 | 0.03 | 0.24 | 0.24 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 2 | 2 | 2 | 2 | 3 | +0.67 (0 to +1) | no difference |
| Click to first change (ms) | 37.7 | 55.6 | 43.5 | 57.6 | 31.4 | 50.8 | +17.13 (+14.1 to +19.4) | no difference |
| Accessibility faults (axe) | 7 | 7 | 6 | 6 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 5 | 4 | -1 (-1 to -1) | better |

### combat-trick

Your Grizzly Bears are blocked by a 3/3. Save them with Giant Growth. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Giant Growth → card Grizzly Bears @0 → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @0 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6646 | 6646 | 6633 | 6633 | 5883 | 5883 | 0 (0 to 0) | no difference |
| New words to read | 125 | 123 | 123 | 121 | 76 | 74 | -2 (-2 to -2) | no difference |
| Boxes that moved | 18 | 18 | 16 | 16 | 8 | 6 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.15 | 0.14 | 0.14 | 0.14 | 0.19 | 0.19 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 5 | 7 | 4 | 5 | 2 | 5 | +2 (+1 to +3) | unclear |
| Click to first change (ms) | 35.9 | 29.7 | 33.3 | 32.1 | 30.7 | 24 | -4.7 (-6.7 to -1.2) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### counter-spell

Bo casts Hill Giant. Stop it with Counterspell. Fewest: 1 presses, 1 questions. Weight 2.

- A: hand Counterspell → pick Hill Giant → button Confirm*
- B: hand Counterspell → pick Hill Giant → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7066 | 7066 | 6971 | 6971 | 5972 | 5972 | 0 (0 to 0) | no difference |
| New words to read | 104 | 104 | 99 | 100 | 80 | 80 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 10 | 10 | 10 | 10 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.01 | 0 | 0.29 | 0.29 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 8 | 6 | 4 | 5 | 3 | 3 | -0.33 (-2 to +1) | no difference |
| Click to first change (ms) | 48.7 | 40.7 | 45.5 | 36.6 | 29 | 32.5 | -4.47 (-8.9 to +3.5) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 23 | 24 | 18 | 19 | 16 | 17 | +1 (+1 to +1) | no difference |
| Boxes that moved | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0.01 | 0 | 0.01 | 0.13 | 0.13 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 1 | 2 | 2 | 1 | 2 | 2 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 17.1 | 41.8 | 46.1 | 19.6 | 32.7 | 68.9 | +11.47 (-26.5 to +36.2) | no difference |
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
| New words to read | 20 | 20 | 18 | 18 | 26 | 25 | -0.33 (-1 to 0) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.08 | 0.08 | 0.06 | 0.06 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 2 | 2 | 2 | 2 | 3 | +0.67 (0 to +1) | no difference |
| Click to first change (ms) | 14.1 | 4.6 | 20.3 | 17.8 | 49.1 | 88.7 | +9.2 (-9.5 to +39.6) | no difference |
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
| New words to read | 71 | 68 | 70 | 67 | 45 | 45 | -2 (-3 to 0) | no difference |
| Boxes that moved | 29 | 29 | 27 | 27 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.02 | 0.03 | 0.06 | 0.06 | 0 (0 to +0.01) | no difference |
| Frames over 50 ms | 7 | 2 | 3 | 5 | 3 | 6 | 0 (-5 to +3) | unclear |
| Click to first change (ms) | 9.8 | 10.4 | 18.3 | 28.4 | 27.05 | 52.9 | +12.18 (+0.6 to +25.85) | no difference |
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
| Layout shift | 0 | 0 | 0 | 0 | 0.13 | 0.14 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 2 | 3 | 3 | 3 | 2 | 2 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 98.4 | 29.4 | 102.1 | 55.5 | 38.1 | 18.2 | -45.17 (-69 to -19.9) | unclear |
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
| New words to read | 36 | 25 | 24 | 25 | 20 | 21 | -3 (-11 to +1) | unclear |
| Boxes that moved | 4 | 4 | 4 | 4 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 3 | 2 | 1 | 3 | 1 | 1 | +0.33 (-1 to +2) | no difference |
| Click to first change (ms) | 41.8 | 55.5 | 42.3 | 46.1 | 29.3 | 18.9 | +2.37 (-10.4 to +13.7) | no difference |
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
| New words to read | 50 | 54 | 50 | 51 | 36 | 40 | +3 (+1 to +4) | no difference |
| Boxes that moved | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.19 | 0.2 | 0.17 | 0.17 | 0.28 | 0.3 | +0.01 (0 to +0.02) | no difference |
| Frames over 50 ms | 1 | 1 | 2 | 3 | 1 | 3 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 20 | 12.1 | 9.1 | 42.9 | 18.4 | 10.5 | +6 (-7.9 to +33.8) | no difference |
| Accessibility faults (axe) | 8 | 8 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 40 | 40 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 6 | 5 | -1 (-1 to -1) | better |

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
| New words to read | 15 | 16 | 15 | 16 | 14 | 15 | +1 (+1 to +1) | no difference |
| Boxes that moved | 6 | 6 | 6 | 6 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.16 | 0.16 | 0.14 | 0.14 | 0.13 | 0.13 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 0 | 2 | 1 | 2 | 1 | 1 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 27 | 28.9 | 42.9 | 36.85 | 20.85 | 34.35 | +3.12 (-6.05 to +13.5) | no difference |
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
| New words to read | 57 | 54 | 57 | 54 | 42 | 39 | -3 (-3 to -3) | no difference |
| Boxes that moved | 13 | 13 | 17 | 17 | 2 | 4 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.15 | 0.13 | 0.15 | 0.15 | 0.06 | 0.07 | 0 (-0.02 to +0.02) | no difference |
| Frames over 50 ms | 4 | 4 | 9 | 6 | 4 | 4 | -1 (-3 to 0) | unclear |
| Click to first change (ms) | 37.6 | 90 | 84.3 | 63.9 | 52 | 62.7 | +14.23 (-20.4 to +52.4) | unclear |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 6 | 6 | 6 | 6 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### team-burn

Deal 3 damage to the other team with Lightning Bolt. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Lightning Bolt → player 1 → button Confirm*
- B: hand Lightning Bolt → player 1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7072 | 7072 | 7133 | 7133 | 6089 | 6089 | 0 (0 to 0) | no difference |
| New words to read | 97 | 95 | 104 | 102 | 82 | 80 | -2 (-2 to -2) | no difference |
| Boxes that moved | 16 | 16 | 10 | 10 | 12 | 12 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.41 | 0.41 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 10 | 8 | 9 | 7 | 7 | 7 | -1.33 (-2 to 0) | no difference |
| Click to first change (ms) | 61.5 | 44.7 | 88.6 | 86.9 | 101 | 53.8 | -21.9 (-47.2 to -1.7) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### team-help

Make your teammate Cy's Grizzly Bears bigger with Giant Growth. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Giant Growth → card Grizzly Bears @2 → button Confirm*
- B: hand Giant Growth → card Grizzly Bears @2 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6825 | 6825 | 6844 | 6844 | 5955 | 5955 | 0 (0 to 0) | no difference |
| New words to read | 89 | 93 | 89 | 87 | 67 | 62 | -1 (-5 to +4) | unclear |
| Boxes that moved | 16 | 16 | 10 | 10 | 12 | 14 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.42 | 0.42 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 8 | 6 | 10 | 9 | 5 | 7 | -0.33 (-2 to +2) | no difference |
| Click to first change (ms) | 33.5 | 52.4 | 59.4 | 69.5 | 38.6 | 35.3 | +8.57 (-3.3 to +18.9) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| Frames over 50 ms | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 13.3 | 19.8 | 20.9 | 14.8 | 25.8 | 19.55 | -1.95 (-6.25 to +6.5) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 49 | 37.85 | 69.4 | 61.25 | 41.9 | 49.95 | -3.75 (-11.15 to +8.05) | no difference |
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
| Questions one after another | 3 | 3 | 2 | 3 | 3 | 2 | 0 (-1 to +1) | unclear |
| Windows opened | 2 | 2 | 1 | 2 | 2 | 1 | 0 (-1 to +1) | unclear |
| Expert time (ms) | 14952 | 14952 | 13557 | 14907 | 13422 | 12072 | 0 (-1350 to +1350) | unclear |
| New words to read | 119 | 119 | 119 | 126 | 119 | 119 | +2.33 (0 to +7) | unclear |
| Boxes that moved | 15 | 15 | 15 | 1 | 15 | 15 | -4.67 (-14 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 2 | 1 | 1 | 2 | 1 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 31.6 | 18.4 | 14.3 | 29.7 | 26.1 | 18.4 | -1.83 (-13.2 to +15.4) | no difference |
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
| Frames over 50 ms | 1 | 1 | 0 | 0 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 49.3 | 42 | 34.3 | 24.1 | 39 | 47.1 | -3.13 (-10.2 to +8.1) | no difference |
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
| Frames over 50 ms | 0 | 0 | 0 | 1 | 1 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 76.2 | 139.2 | 63.2 | 91.8 | 281 | 185.1 | -1.43 (-95.9 to +63) | unclear |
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
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 49 | 221.8 | 105.2 | 285 | 39.7 | 33.1 | +115.33 (-6.6 to +179.8) | unclear |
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
| New words to read | 18 | 19 | 17 | 18 | 15 | 17 | +1.33 (+1 to +2) | no difference |
| Boxes that moved | 12 | 12 | 12 | 12 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0.01 | 0.02 | 0.02 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 1 | 1 | 2 | 3 | 1 | 0 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 42.1 | 49.3 | 53.4 | 50.7 | 32.5 | 23.8 | -1.4 (-8.7 to +7.2) | no difference |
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
| New words to read | 23 | 19 | 20 | 16 | 17 | 13 | -4 (-4 to -4) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0 | 0 | 0.04 | 0.04 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 4 | 2 | 2 | 2 | -0.33 (-2 to +1) | no difference |
| Click to first change (ms) | 26.1 | 38.6 | 64.2 | 14.1 | 33.1 | 19.6 | -17.03 (-50.1 to +12.5) | unclear |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### cast-creature-keys

Cast Grizzly Bears with your two Forests and get it onto the battlefield. Use only the keyboard. Fewest: 1 presses, 1 questions. Weight 1.

- A: hand Grizzly Bears → key Enter
- B: hand Grizzly Bears → key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 3540 | 3540 | 3540 | 3540 | 3540 | 3540 | 0 (0 to 0) | no difference |
| New words to read | 80 | 78 | 76 | 74 | 55 | 52 | -2.33 (-3 to -2) | no difference |
| Boxes that moved | 16 | 15 | 11 | 11 | 5 | 5 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0.01 | 0 | 0 | 0.13 | 0.13 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 3 | 4 | 6 | 2 | 2 | 0 (-2 to +2) | no difference |
| Click to first change (ms) | 55.15 | 49.85 | 61.35 | 68 | 22.9 | 30.5 | +2.98 (-5.3 to +7.6) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### removal-keys

Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands. Use only the keyboard. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Doom Blade → card Centaur Courser @1 → key Enter
- B: hand Doom Blade → card Centaur Courser @1 → key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5450 | 5450 | 5450 | 5450 | 5450 | 5450 | 0 (0 to 0) | no difference |
| New words to read | 113 | 114 | 111 | 112 | 75 | 75 | +0.67 (0 to +1) | no difference |
| Boxes that moved | 12 | 12 | 12 | 10 | 7 | 9 | 0 (-2 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.18 | 0.18 | 0.15 | 0.15 | 0.13 | 0.11 | -0.01 (-0.02 to +0) | no difference |
| Frames over 50 ms | 6 | 6 | 5 | 6 | 3 | 5 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 39.9 | 58.6 | 36.8 | 28.6 | 26.5 | 50.1 | +11.37 (-8.2 to +23.6) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### burn-player-keys

Deal 3 damage to Bo with Lightning Bolt. Use only the keyboard. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Lightning Bolt → key 1 → key Enter
- B: hand Lightning Bolt → key 1 → key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5170 | 5170 | 5170 | 5170 | 5170 | 5170 | 0 (0 to 0) | no difference |
| New words to read | 102 | 100 | 101 | 99 | 61 | 59 | -2 (-2 to -2) | no difference |
| Boxes that moved | 16 | 14 | 10 | 12 | 2 | 2 | 0 (-2 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0 | 0 | 0.06 | 0.06 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 6 | 5 | 3 | 2 | 5 | 3 | -1.33 (-2 to -1) | no difference |
| Click to first change (ms) | 20.5 | 20.5 | 37.8 | 16.1 | 36.4 | 25.3 | -10.93 (-21.7 to 0) | no difference |
| Accessibility faults (axe) | 7 | 7 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### modal-spell-keys

Use Boros Charm to deal 4 damage to Bo. Use only the keyboard. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Boros Charm → key 1 → key 1 → key Enter
- B: hand Boros Charm → key 1 → key 1 → key Enter

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6800 | 6800 | 6800 | 6800 | 6800 | 6800 | 0 (0 to 0) | no difference |
| New words to read | 170 | 169 | 167 | 166 | 109 | 108 | -1 (-1 to -1) | no difference |
| Boxes that moved | 19 | 19 | 12 | 12 | 19 | 19 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.01 | 0.02 | 0.02 | 0.28 | 0.29 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 5 | 4 | 3 | 7 | 5 | 6 | +1.33 (-1 to +4) | unclear |
| Click to first change (ms) | 26.25 | 27.55 | 14.8 | 20.5 | 32.2 | 28.1 | +0.97 (-4.1 to +5.7) | no difference |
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
| New words to read | 25 | 25 | 23 | 19 | 19 | 19 | -1.33 (-4 to 0) | no difference |
| Boxes that moved | 12 | 12 | 5 | 5 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.05 | 0.05 | 0.01 | 0.01 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 1 | 0 | 2 | 0 | 1 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 27.7 | 35.8 | 34.6 | 12.9 | 16.5 | 25.8 | -1.43 (-21.7 to +9.3) | no difference |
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
| New words to read | 57 | 55 | 57 | 55 | 46 | 44 | -2 (-2 to -2) | no difference |
| Boxes that moved | 13 | 13 | 18 | 18 | 3 | 3 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.12 | 0.09 | 0.06 | 0.06 | -0.01 (-0.03 to +0) | no difference |
| Frames over 50 ms | 5 | 4 | 3 | 4 | 3 | 3 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 50 | 52.5 | 38.1 | 41.6 | 56.6 | 61.6 | +3.67 (+2.5 to +5) | no difference |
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
| New words to read | 78 | 72 | 78 | 72 | 71 | 65 | -6 (-6 to -6) | better |
| Boxes that moved | 9 | 10 | 18 | 18 | 2 | 2 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.04 | 0.03 | 0.05 | 0.09 | +0.01 (-0.01 to +0.04) | no difference |
| Frames over 50 ms | 2 | 3 | 8 | 2 | 4 | 4 | -1.67 (-6 to +1) | unclear |
| Click to first change (ms) | 29 | 58.2 | 59.1 | 43.8 | 38.9 | 57.7 | +10.9 (-15.3 to +29.2) | no difference |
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
| New words to read | 93 | 90 | 90 | 87 | 73 | 73 | -2 (-3 to 0) | no difference |
| Boxes that moved | 6 | 6 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.04 | 0.07 | 0.07 | 0.13 | 0.19 | +0.01 (-0.01 to +0.06) | unclear |
| Frames over 50 ms | 3 | 6 | 4 | 3 | 8 | 3 | -1 (-5 to +3) | unclear |
| Click to first change (ms) | 43.45 | 87.35 | 78.5 | 35.55 | 91.7 | 59.8 | -10.32 (-42.95 to +43.9) | no difference |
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
| New words to read | 20 | 20 | 18 | 18 | 20 | 20 | 0 (0 to 0) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.08 | 0.08 | 0.08 | 0.04 | 0.05 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 5 | 2 | 3 | 2 | 3 | 3 | -1.33 (-3 to 0) | unclear |
| Click to first change (ms) | 8.6 | 10.1 | 8.9 | 41.9 | 21.1 | 32 | +15.13 (+1.5 to +33) | no difference |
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
| New words to read | 72 | 68 | 71 | 67 | 38 | 39 | -2.33 (-4 to +1) | no difference |
| Boxes that moved | 28 | 28 | 26 | 26 | 4 | 4 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.04 | 0.03 | 0.06 | 0.06 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 5 | 3 | 5 | 5 | 6 | 3 | -1.67 (-3 to 0) | unclear |
| Click to first change (ms) | 44 | 42.3 | 38.3 | 76.8 | 19.6 | 7.9 | +8.37 (-11.7 to +38.5) | no difference |
| Accessibility faults (axe) | 12 | 12 | 10 | 10 | 10 | 10 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### vote-permanent

Cast Council's Judgment and vote for Centaur Courser. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Council's Judgment → button Confirm payment → card Centaur Courser @1
- B: hand Council's Judgment → button Confirm payment → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7028 | 7028 | 7118 | 7118 | 5943 | 5943 | 0 (0 to 0) | no difference |
| New words to read | 153 | 150 | 146 | 144 | 137 | 132 | -3.33 (-5 to -2) | unclear |
| Boxes that moved | 26 | 22 | 18 | 18 | 15 | 15 | -1.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.19 | 0.2 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 7 | 9 | 6 | 7 | 7 | 7 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 62.6 | 74.7 | 91.4 | 55.5 | 52.4 | 54 | -7.4 (-35.9 to +12.1) | no difference |
| Accessibility faults (axe) | 20 | 20 | 14 | 14 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### sacrifice-and-return

Return Serra Angel and Craw Wurm from your graveyard with Victimize. Sacrifice Grizzly Bears for it. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Victimize → pick Serra Angel → pick Craw Wurm → button Confirm payment → button Resolve* → card Grizzly Bears @0
- B: hand Victimize → pick Serra Angel → pick Craw Wurm → button Confirm payment → button Resolve* → card Grizzly Bears @0

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 11258 | 11258 | 11178 | 11178 | 10271 | 10271 | 0 (0 to 0) | no difference |
| New words to read | 313 | 307 | 301 | 275 | 161 | 162 | -10.33 (-26 to +1) | unclear |
| Boxes that moved | 35 | 35 | 29 | 29 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.11 | 0.11 | 0.36 | 0.36 | 0 (-0.01 to +0.01) | no difference |
| Frames over 50 ms | 10 | 11 | 11 | 15 | 7 | 8 | +2 (+1 to +4) | unclear |
| Click to first change (ms) | 42.25 | 35.75 | 42.2 | 57.7 | 35.85 | 43.4 | +5.52 (-6.5 to +15.5) | no difference |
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
| New words to read | 158 | 157 | 150 | 150 | 99 | 101 | +0.33 (-1 to +2) | no difference |
| Boxes that moved | 26 | 26 | 21 | 21 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.07 | 0.06 | 0.05 | 0.04 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 8 | 7 | 7 | 6 | 4 | 6 | 0 (-1 to +2) | no difference |
| Click to first change (ms) | 82.7 | 73.1 | 47.6 | 39.3 | 31.7 | 70.4 | +6.93 (-9.6 to +38.7) | no difference |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### search-two-places

Cast Cultivate: find a Forest and an Island, put the Forest onto the battlefield and the Island into your hand. Fewest: 4 presses, 3 questions. Weight 3.

- A: hand Cultivate → button Confirm payment → pick Forest → pick Island → button Confirm*
- B: hand Cultivate → button Confirm payment → pick Forest → pick Island → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8440 | 8440 | 8318 | 8318 | 7122 | 7122 | 0 (0 to 0) | no difference |
| New words to read | 193 | 190 | 191 | 187 | 109 | 110 | -2 (-4 to +1) | no difference |
| Boxes that moved | 18 | 18 | 18 | 18 | 8 | 8 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.11 | 0.11 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 6 | 8 | 8 | 6 | 4 | 4 | 0 (-2 to +2) | no difference |
| Click to first change (ms) | 28.9 | 44.4 | 51.7 | 36.8 | 35.5 | 14.6 | -6.77 (-20.9 to +15.5) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### copy-new-target

Bo casts Lightning Bolt at your Serra Angel. Copy it with Narset's Reversal and aim the copy at Bo. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Narset's Reversal → css [data-candidate] → button Confirm payment → player 1
- B: hand Narset's Reversal → css [data-candidate] → button Confirm payment → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9287 | 9287 | 9143 | 9143 | 8117 | 8117 | 0 (0 to 0) | no difference |
| New words to read | 170 | 165 | 165 | 166 | 100 | 103 | -0.33 (-5 to +3) | unclear |
| Boxes that moved | 15 | 15 | 15 | 13 | 20 | 20 | -0.67 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.1 | 0.1 | 0.11 | 0.08 | 0.36 | 0.36 | -0.01 (-0.03 to +0) | no difference |
| Frames over 50 ms | 8 | 11 | 12 | 8 | 10 | 7 | -1.33 (-4 to +3) | unclear |
| Click to first change (ms) | 67.95 | 83.85 | 64.1 | 52.15 | 91.3 | 42.15 | -15.07 (-49.15 to +15.9) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### gift

Cast Dawn's Truce and promise Bo a card as the gift. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Dawn's Truce → button Gift a card to Bo* → button Confirm payment
- B: hand Dawn's Truce → button Gift a card to Bo* → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6985 | 6985 | 6966 | 6966 | 6007 | 6007 | 0 (0 to 0) | no difference |
| New words to read | 147 | 148 | 145 | 145 | 89 | 89 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 21 | 21 | 20 | 20 | 16 | 16 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.05 | 0.04 | 0.36 | 0.36 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 6 | 7 | 6 | 6 | 4 | 5 | +0.67 (0 to +1) | no difference |
| Click to first change (ms) | 47.1 | 18.8 | 28.4 | 63.3 | 29.3 | 45.7 | +7.67 (-28.3 to +34.9) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### up-to-one-mode

Cast Opt. Use Hullbreaker Horror to return Bo's Centaur Courser to their hand. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Opt → button Confirm payment → button Return target nonland* → card Centaur Courser @1
- B: hand Opt → button Confirm payment → button Return target nonland* → card Centaur Courser @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 3 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9101 | 9101 | 9054 | 9054 | 7891 | 7891 | 0 (0 to 0) | no difference |
| New words to read | 203 | 201 | 201 | 199 | 124 | 121 | -2.33 (-3 to -2) | no difference |
| Boxes that moved | 9 | 9 | 9 | 9 | 22 | 22 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.12 | 0.12 | 0.11 | 0.42 | 0.42 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 8 | 8 | 7 | 6 | 7 | 6 | -0.67 (-1 to 0) | no difference |
| Click to first change (ms) | 57.75 | 60.25 | 26.8 | 40.6 | 40.15 | 59.1 | +11.75 (+2.5 to +18.95) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### foretell

Exile Delayed Blast Fireball from your hand for {2}, so that you can cast it for less on a later turn. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Delayed Blast Fireball → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment
- B: hand Delayed Blast Fireball → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6789 | 6789 | 6758 | 6758 | 5750 | 5750 | 0 (0 to 0) | no difference |
| New words to read | 95 | 93 | 90 | 88 | 66 | 63 | -2.33 (-3 to -2) | no difference |
| Boxes that moved | 17 | 17 | 13 | 13 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 4 | 3 | 4 | 5 | 2 | 2 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 50.7 | 38.3 | 72.4 | 71.1 | 32.3 | 35.6 | -3.47 (-12.4 to +3.3) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### suspend

Suspend Search for Tomorrow for one green mana. Fewest: 2 presses, 2 questions. Weight 1.

- A: hand Search for Tomorrow → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment
- B: hand Search for Tomorrow → css [data-slot=ability-chooser] [role=menuitem] >> nth=1 → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 6789 | 6789 | 6758 | 6758 | 5750 | 5750 | 0 (0 to 0) | no difference |
| New words to read | 92 | 90 | 89 | 87 | 65 | 63 | -2 (-2 to -2) | no difference |
| Boxes that moved | 14 | 14 | 10 | 10 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.03 | 0.03 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 4 | 3 | 6 | 3 | 3 | 3 | -1.33 (-3 to 0) | unclear |
| Click to first change (ms) | 51.2 | 46.4 | 48.6 | 49.3 | 49.3 | 47 | -2.13 (-4.8 to +0.7) | no difference |
| Accessibility faults (axe) | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 102 | 103 | 80 | 81 | 51 | 52 | +1 (+1 to +1) | no difference |
| Boxes that moved | 2 | 2 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0.01 | 0.04 | 0.03 | 0.03 | 0.03 | +0 (-0.01 to +0.01) | no difference |
| Frames over 50 ms | 4 | 3 | 2 | 3 | 4 | 4 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 28.7 | 39.4 | 37 | 29.4 | 40.8 | 34.15 | -1.18 (-7.6 to +10.7) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 66 | 66 | 66 | 66 | 32 | 32 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### mutate

Mutate Gemrazer onto your Centaur Courser, put it on top, and destroy Bo's Sol Ring. Fewest: 5 presses, 5 questions. Weight 1.

- A: hand Gemrazer → button Mutate* → card Centaur Courser @0 → button Confirm payment → css [data-answer=yes] → card Sol Ring @1
- B: hand Gemrazer → button Mutate* → card Centaur Courser @0 → button Confirm payment → css [data-answer=yes] → card Sol Ring @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 13204 | 13204 | 13144 | 13144 | 11824 | 11824 | 0 (0 to 0) | no difference |
| New words to read | 209 | 209 | 201 | 201 | 120 | 120 | 0 (0 to 0) | no difference |
| Boxes that moved | 35 | 35 | 32 | 32 | 28 | 28 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.17 | 0.16 | 0.19 | 0.17 | 0.4 | 0.35 | -0.02 (-0.05 to 0) | no difference |
| Frames over 50 ms | 10 | 11 | 10 | 11 | 6 | 10 | +2 (+1 to +4) | unclear |
| Click to first change (ms) | 48.8 | 33.65 | 38.2 | 58.8 | 36.55 | 43.05 | +3.98 (-15.15 to +20.6) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### spree

Cast Requisition Raid and destroy both Bo's Sol Ring and Smothering Tithe. Fewest: 6 presses, 5 questions. Weight 1.

- A: hand Requisition Raid → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment
- B: hand Requisition Raid → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 12590 | 12590 | 12571 | 12571 | 11166 | 11166 | 0 (0 to 0) | no difference |
| New words to read | 184 | 184 | 181 | 181 | 118 | 108 | -3.33 (-10 to 0) | unclear |
| Boxes that moved | 24 | 24 | 17 | 18 | 23 | 26 | +1.33 (0 to +3) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.08 | 0.09 | 0.07 | 0.09 | 0.3 | 0.34 | +0.02 (+0.01 to +0.04) | no difference |
| Frames over 50 ms | 11 | 10 | 12 | 11 | 10 | 9 | -1 (-1 to -1) | no difference |
| Click to first change (ms) | 38.9 | 37.1 | 28.3 | 42.2 | 31.6 | 32.6 | +4.37 (-1.8 to +13.9) | no difference |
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
| New words to read | 141 | 142 | 137 | 138 | 108 | 109 | +1 (+1 to +1) | no difference |
| Boxes that moved | 16 | 16 | 11 | 16 | 15 | 15 | +1.67 (0 to +5) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.06 | 0.05 | 0.32 | 0.33 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 7 | 8 | 4 | 5 | 6 | 6 | +0.67 (0 to +1) | no difference |
| Click to first change (ms) | 49.3 | 35.6 | 34.1 | 56.9 | 58 | 48.8 | -0.03 (-13.7 to +22.8) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### piles

Cast Fact or Fiction. Bo splits the cards: take the pile with Serra Angel and Lightning Bolt. Fewest: 3 presses, 3 questions. Weight 2.

- A: hand Fact or Fiction → button Confirm payment → css [data-answer=yes]
- B: hand Fact or Fiction → button Confirm payment → css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 2 | +0.33 (0 to +1) | unclear |
| Expert time (ms) | 6740 | 6740 | 6677 | 6677 | 5921 | 5921 | 0 (0 to 0) | no difference |
| New words to read | 129 | 127 | 127 | 125 | 97 | 123 | +7.33 (-2 to +26) | unclear |
| Boxes that moved | 17 | 17 | 13 | 13 | 2 | 10 | +2.67 (0 to +8) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0.01 | 0 | 0.01 | 0.06 | 0.11 | +0.02 (+0 to +0.05) | no difference |
| Frames over 50 ms | 3 | 5 | 4 | 4 | 3 | 7 | +2 (0 to +4) | unclear |
| Click to first change (ms) | 63.1 | 50 | 49.7 | 52.1 | 37.5 | 41.8 | -2.13 (-13.1 to +4.3) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 111 | 109 | 107 | 105 | 83 | 82 | -1.67 (-2 to -1) | no difference |
| Boxes that moved | 29 | 29 | 25 | 21 | 4 | 4 | -1.33 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.18 | 0.19 | 0.2 | 0.2 | 0.09 | 0.09 | +0 (+0 to +0) | no difference |
| Frames over 50 ms | 5 | 3 | 7 | 4 | 1 | 2 | -1.33 (-3 to +1) | unclear |
| Click to first change (ms) | 37.65 | 32.85 | 47.1 | 33.9 | 35.6 | 33.05 | -6.85 (-13.2 to -2.55) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### pay-any-amount

Cast Minds Aglow and pay 3 mana for it as it resolves, so that each player draws three cards. Fewest: 3 presses, 3 questions. Weight 1.

- A: hand Minds Aglow → button Confirm payment → field How much mana do you pay? → css [data-slot=number-confirm] → button Confirm payment
- B: hand Minds Aglow → button Confirm payment → field How much mana do you pay? → css [data-slot=number-confirm] → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 3 | 0 (0 to 0) | no difference |
| Expert time (ms) | 11248 | 11248 | 11089 | 11089 | 9341 | 9341 | 0 (0 to 0) | no difference |
| New words to read | 166 | 168 | 159 | 160 | 124 | 125 | +1.33 (+1 to +2) | no difference |
| Boxes that moved | 11 | 11 | 11 | 11 | 11 | 12 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.11 | 0.11 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 6 | 8 | 7 | 7 | 7 | 5 | 0 (-2 to +2) | no difference |
| Click to first change (ms) | 45.1 | 62.4 | 37.6 | 20.6 | 41.8 | 26.7 | -4.93 (-17 to +17.3) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### one-from-each-graveyard

Cast Sepulchral Primordial and put Serra Angel, Craw Wurm and Hill Giant from the other graveyards onto the battlefield under your control. Fewest: 5 presses, 3 questions. Weight 1.

- A: hand Sepulchral Primordial → button Confirm payment → pick Serra Angel → pick Craw Wurm → pick Hill Giant → button Confirm targets → css [data-answer=yes]
- B: hand Sepulchral Primordial → button Confirm payment → pick Serra Angel → pick Craw Wurm → pick Hill Giant → button Confirm targets → css [data-answer=yes]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 11353 | 11353 | 10973 | 10973 | 9614 | 9614 | 0 (0 to 0) | no difference |
| New words to read | 385 | 375 | 367 | 375 | 173 | 171 | -1.33 (-10 to +8) | unclear |
| Boxes that moved | 43 | 43 | 25 | 25 | 15 | 17 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.14 | 0.02 | 0.02 | 0.39 | 0.4 | +0.03 (0 to +0.09) | unclear |
| Frames over 50 ms | 12 | 8 | 11 | 8 | 6 | 9 | -1.33 (-4 to +3) | unclear |
| Click to first change (ms) | 26.3 | 24.4 | 53.9 | 23.1 | 23.9 | 23.6 | -11 (-30.8 to -0.3) | no difference |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### escalate

Cast Collective Resistance and destroy both Bo's Sol Ring and Smothering Tithe. Fewest: 6 presses, 5 questions. Weight 1.

- A: hand Collective Resistance → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment
- B: hand Collective Resistance → button Destroy target artifact* → button Destroy target enchantment* → button Confirm modes → card Sol Ring @1 → card Smothering Tithe @1 → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 12590 | 12590 | 12571 | 12571 | 11166 | 11166 | 0 (0 to 0) | no difference |
| New words to read | 192 | 192 | 180 | 188 | 120 | 113 | +0.33 (-7 to +8) | unclear |
| Boxes that moved | 24 | 24 | 20 | 15 | 24 | 26 | -1 (-5 to +2) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.13 | 0.12 | 0.12 | 0.35 | 0.35 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 9 | 6 | 9 | 9 | 5 | 8 | 0 (-3 to +3) | unclear |
| Click to first change (ms) | 33.2 | 30.1 | 24.7 | 37.6 | 29.3 | 35.1 | +5.2 (-3.1 to +12.9) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### x-of-targets

Exile Bo's Centaur Courser and Grizzly Bears with Curse of the Swine. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Curse of the Swine → card Centaur Courser @1 → card Grizzly Bears @1 → button Confirm X* → button Confirm payment
- B: hand Curse of the Swine → card Centaur Courser @1 → card Grizzly Bears @1 → button Confirm X* → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8374 | 8374 | 8317 | 8317 | 6634 | 6634 | 0 (0 to 0) | no difference |
| New words to read | 219 | 217 | 225 | 216 | 115 | 113 | -4.33 (-9 to -2) | unclear |
| Boxes that moved | 24 | 24 | 21 | 21 | 10 | 10 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0.01 | 0.01 | 0.13 | 0.1 | -0.01 (-0.03 to +0) | no difference |
| Frames over 50 ms | 7 | 8 | 4 | 8 | 6 | 6 | +1.67 (0 to +4) | unclear |
| Click to first change (ms) | 35.3 | 36.3 | 29.4 | 29.8 | 23.4 | 35 | +4.33 (+0.4 to +11.6) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-ability

Unearth Cityscape Leveler from your graveyard. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Cityscape Leveler → button Confirm payment
- B: hand Cityscape Leveler → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4857 | 4857 | 4860 | 4860 | 3954 | 3954 | 0 (0 to 0) | no difference |
| New words to read | 97 | 98 | 91 | 92 | 60 | 61 | +1 (+1 to +1) | no difference |
| Boxes that moved | 24 | 24 | 16 | 24 | 5 | 5 | +2.67 (0 to +8) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.15 | 0.15 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 4 | 4 | 4 | 5 | 2 | 4 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 55.75 | 42.75 | 123.4 | 82.4 | 35.25 | 42.95 | -15.43 (-41 to +7.7) | no difference |
| Accessibility faults (axe) | 14 | 14 | 13 | 13 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-full-hand

Your hand is full. Unearth Cityscape Leveler from your graveyard. Fewest: 2 presses, 2 questions. Weight 1.

- A: css :is([data-slot="hand-beside"] button, [data-slot="pile-use"], [data-pile-card])[aria-label^="Cityscape Leveler"] → button Confirm payment
- B: css :is([data-slot="hand-beside"] button, [data-slot="pile-use"], [data-pile-card])[aria-label^="Cityscape Leveler"] → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 5033 | 5033 | 4977 | 4977 | 3992 | 3992 | 0 (0 to 0) | no difference |
| New words to read | 98 | 98 | 98 | 98 | 61 | 61 | 0 (0 to 0) | no difference |
| Boxes that moved | 24 | 24 | 16 | 16 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.01 | 0.02 | 0.02 | 0.11 | 0.16 | +0.02 (0 to +0.05) | unclear |
| Frames over 50 ms | 5 | 5 | 6 | 4 | 5 | 4 | -1 (-2 to 0) | no difference |
| Click to first change (ms) | 75.65 | 66.45 | 83.6 | 47.65 | 74.3 | 38.7 | -26.92 (-35.95 to -9.2) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 54.4 | 47.1 | 97.6 | 105.9 | 52.2 | 60.1 | +2.97 (-7.3 to +8.3) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 27 | 27 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### quick-targets

Cast Coordinated Assault on both of your own creatures. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Coordinated Assault → button Select all owned → button Confirm targets → button Confirm payment
- B: hand Coordinated Assault → button Select all owned → button Confirm targets → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7989 | 7989 | 7896 | 7896 | 6126 | 6126 | 0 (0 to 0) | no difference |
| New words to read | 168 | 168 | 171 | 165 | 94 | 94 | -2 (-6 to 0) | unclear |
| Boxes that moved | 23 | 23 | 18 | 19 | 9 | 9 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.1 | 0.1 | 0.13 | 0.1 | 0.06 | 0.07 | -0.01 (-0.03 to +0.01) | no difference |
| Frames over 50 ms | 8 | 5 | 11 | 7 | 5 | 6 | -2 (-4 to +1) | unclear |
| Click to first change (ms) | 50.2 | 30.1 | 67.9 | 70.75 | 31.5 | 42.85 | -1.97 (-20.1 to +11.35) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 27 | 27 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### graveyard-cast

Cast Dawn, the other half of Dusk // Dawn, from your graveyard to return Grizzly Bears to your hand. Fewest: 2 presses, 2 questions. Weight 2.

- A: hand Dusk → button Confirm payment
- B: hand Dusk → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4857 | 4857 | 4860 | 4860 | 3954 | 3954 | 0 (0 to 0) | no difference |
| New words to read | 90 | 90 | 86 | 87 | 66 | 67 | +0.67 (0 to +1) | no difference |
| Boxes that moved | 8 | 8 | 7 | 3 | 2 | 1 | -1.67 (-4 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.04 | 0.05 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 3 | 4 | 5 | 4 | 5 | 3 | -0.67 (-2 to +1) | no difference |
| Click to first change (ms) | 68.1 | 40.85 | 63.2 | 77.05 | 61.85 | 68.15 | -2.37 (-27.25 to +13.85) | no difference |
| Accessibility faults (axe) | 11 | 11 | 10 | 10 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### exile-cast

Cast Swift End, the adventure of Murderous Rider, on Bo's Centaur Courser, then cast the Rider from exile. Fewest: 5 presses, 5 questions. Weight 2.

- A: hand Murderous Rider → button Swift End* → card Centaur Courser @1 → button Confirm payment → hand Murderous Rider → button Confirm payment
- B: hand Murderous Rider → button Swift End* → card Centaur Courser @1 → button Confirm payment → hand Murderous Rider → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 3 | 0 (0 to 0) | no difference |
| Expert time (ms) | 13906 | 13906 | 13894 | 13894 | 11795 | 11795 | 0 (0 to 0) | no difference |
| New words to read | 220 | 234 | 226 | 230 | 161 | 159 | +5.33 (-2 to +14) | unclear |
| Boxes that moved | 28 | 30 | 28 | 28 | 20 | 19 | +0.33 (-1 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.06 | 0.04 | 0.04 | 0.35 | 0.44 | +0.01 (-0.06 to +0.09) | unclear |
| Frames over 50 ms | 12 | 15 | 15 | 11 | 11 | 11 | -0.33 (-4 to +3) | unclear |
| Click to first change (ms) | 53.65 | 49.15 | 62.15 | 62.25 | 58.25 | 37.95 | -8.23 (-20.3 to +0.1) | no difference |
| Accessibility faults (axe) | 11 | 11 | 11 | 11 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### equal-triggers

Cast Ravenous Chupacabra. Each of its two triggers destroys a creature: Centaur Courser and Grizzly Bears. Fewest: 4 presses, 4 questions. Weight 2.

- A: hand Ravenous Chupacabra → button Confirm payment → button Confirm* → card Centaur Courser @1 → card Grizzly Bears @1
- B: hand Ravenous Chupacabra → button Confirm payment → button Confirm* → card Centaur Courser @1 → card Grizzly Bears @1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 11161 | 11161 | 11097 | 11097 | 9515 | 9515 | 0 (0 to 0) | no difference |
| New words to read | 217 | 218 | 217 | 212 | 147 | 149 | -0.67 (-5 to +2) | unclear |
| Boxes that moved | 30 | 29 | 22 | 21 | 24 | 27 | +0.33 (-1 to +3) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.04 | 0.16 | 0.17 | 0.41 | 0.35 | 0 (-0.06 to +0.03) | unclear |
| Frames over 50 ms | 11 | 12 | 12 | 12 | 7 | 11 | +1.67 (0 to +4) | unclear |
| Click to first change (ms) | 50.5 | 44.8 | 61.6 | 62.5 | 32.1 | 34.2 | -0.9 (-5.7 to +2.1) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### divided-by-a-trigger

Cast Fury and have it deal 3 damage to Centaur Courser and 1 damage to Llanowar Elves. Fewest: 5 presses, 3 questions. Weight 1.

- A: hand Fury → button Confirm payment → card Llanowar Elves @1 → card Centaur Courser @1 → card Centaur Courser @1 → card Centaur Courser @1 → button Confirm targets
- B: hand Fury → button Confirm payment → card Llanowar Elves @1 → card Centaur Courser @1 → card Centaur Courser @1 → card Centaur Courser @1 → button Confirm targets

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 7 | 7 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8967 | 8967 | 9005 | 9005 | 7600 | 7600 | 0 (0 to 0) | no difference |
| New words to read | 238 | 238 | 243 | 234 | 124 | 122 | -3.67 (-9 to 0) | unclear |
| Boxes that moved | 23 | 24 | 15 | 14 | 10 | 9 | -0.33 (-1 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.25 | 0.24 | 0 (-0.01 to 0) | no difference |
| Frames over 50 ms | 7 | 9 | 10 | 11 | 6 | 6 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 36.1 | 45.4 | 37.2 | 38.6 | 29.4 | 35.4 | +5.57 (+1.4 to +9.3) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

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
| New words to read | 206 | 199 | 210 | 204 | 111 | 121 | -1 (-7 to +10) | unclear |
| Boxes that moved | 25 | 25 | 21 | 21 | 20 | 20 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.12 | 0.08 | 0.08 | 0.32 | 0.25 | 0 (-0.07 to +0.06) | unclear |
| Frames over 50 ms | 9 | 8 | 8 | 10 | 5 | 7 | +1 (-1 to +2) | no difference |
| Click to first change (ms) | 56.6 | 51.3 | 43.6 | 42.7 | 28.6 | 44.1 | +3.1 (-5.3 to +15.5) | no difference |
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
| New words to read | 93 | 92 | 93 | 92 | 92 | 92 | -0.67 (-1 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 0 | 1 | 1 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 4.7 | 9.4 | 11.5 | 3.8 | 122.8 | 87.5 | -12.77 (-35.3 to +4.7) | no difference |
| Accessibility faults (axe) | 9 | 9 | 7 | 7 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 5 | 5 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 90 | 90 | 70 | 70 | 84 | 84 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### spree-copy

Bo casts Lightning Bolt at your Serra Angel. Copy it with Return the Favor and aim the copy at Bo. Fewest: 5 presses, 5 questions. Weight 1.

- A: hand Return the Favor → button Copy target* → button Confirm modes → css [data-candidate] → button Confirm payment → player 1
- B: hand Return the Favor → button Copy target* → button Confirm modes → css [data-candidate] → button Confirm payment → player 1

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 3 | 3 | 0 (0 to 0) | no difference |
| Expert time (ms) | 12163 | 12163 | 11979 | 11979 | 10898 | 10898 | 0 (0 to 0) | no difference |
| New words to read | 233 | 240 | 233 | 234 | 138 | 139 | +3 (+1 to +7) | unclear |
| Boxes that moved | 21 | 19 | 17 | 17 | 30 | 28 | -1.33 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.12 | 0.09 | 0.12 | 0.18 | 0.63 | 0.64 | +0.01 (-0.03 to +0.06) | unclear |
| Frames over 50 ms | 11 | 9 | 11 | 9 | 8 | 10 | -0.67 (-2 to +2) | no difference |
| Click to first change (ms) | 34.8 | 38.2 | 53.1 | 51.7 | 34.75 | 54.25 | +7.17 (-1.4 to +19.5) | no difference |
| Accessibility faults (axe) | 12 | 12 | 12 | 12 | 7 | 7 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 36 | 36 | 36 | 36 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 76 | 69 | 74 | 69 | 69 | 76 | -1.67 (-7 to +7) | unclear |
| Boxes that moved | 3 | 1 | 3 | 1 | 4 | 4 | -1.33 (-2 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0.01 | 0 | 0 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 1 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 22.9 | 26.6 | 17.2 | 12.1 | 201 | 194.2 | -2.73 (-6.8 to +3.7) | no difference |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 91 | 91 | 71 | 71 | 85 | 85 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### read-target

Cast Lightning Bolt. Before you choose, read Wall of Caltrops to its last line, then hit Grizzly Bears. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand Lightning Bolt → card Wall of Caltrops @1 → card Wall of Caltrops @1 → card Grizzly Bears @1 → button Confirm*
- B: hand Lightning Bolt → card Wall of Caltrops @1 → card Wall of Caltrops @1 → card Grizzly Bears @1 → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 3 | 3 | 3 | 3 | 5 | 5 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7689 | 7689 | 7712 | 7712 | 7631 | 7631 | 0 (0 to 0) | no difference |
| New words to read | 145 | 139 | 144 | 138 | 105 | 106 | -3.67 (-6 to +1) | unclear |
| Boxes that moved | 8 | 8 | 8 | 8 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.04 | 0.04 | 0.22 | 0.22 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 7 | 7 | 7 | 8 | 9 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 22.7 | 30.4 | 31.3 | 25.9 | 27 | 79.8 | +18.37 (-5.4 to +52.8) | unclear |
| Accessibility faults (axe) | 9 | 9 | 8 | 8 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### read-in-search

Cast Buried Alive. Read Icatian Infantry in the search to its last line, then put only Hill Giant into your graveyard. Fewest: 4 presses, 3 questions. Weight 2.

- A: hand Buried Alive → button Confirm* → pick Icatian Infantry → key Escape → pick Hill Giant → button Confirm*
- B: hand Buried Alive → button Confirm* → pick Icatian Infantry → key Escape → pick Hill Giant → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 6 | 6 | 6 | 6 | 6 | 6 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8786 | 8786 | 8679 | 8679 | 8396 | 8396 | 0 (0 to 0) | no difference |
| New words to read | 256 | 254 | 259 | 253 | 178 | 176 | -3.33 (-6 to -2) | unclear |
| Boxes that moved | 22 | 23 | 18 | 18 | 12 | 12 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.1 | 0.1 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 6 | 6 | 9 | 7 | 4 | 5 | -0.33 (-2 to +1) | no difference |
| Click to first change (ms) | 37 | 50 | 45.15 | 37.25 | 20.9 | 24 | +2.73 (-7.9 to +13) | no difference |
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
| Frames over 50 ms | 1 | 1 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 3.4 | 6.5 | 11.8 | 11.8 | 14.4 | 31.7 | +6.8 (0 to +17.3) | no difference |
| Accessibility faults (axe) | 8 | 8 | 7 | 7 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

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
| New words to read | 34 | 24 | 31 | 21 | 32 | 23 | -9.67 (-10 to -9) | better |
| Boxes that moved | 16 | 8 | 16 | 8 | 8 | 6 | -6 (-8 to -2) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.05 | 0.1 | 0.06 | 0.58 | 0.53 | -0.03 (-0.05 to -0.01) | unclear |
| Frames over 50 ms | 5 | 6 | 8 | 5 | 1 | 6 | +1 (-3 to +5) | unclear |
| Click to first change (ms) | 41.8 | 71.1 | 85.85 | 47.6 | 29.15 | 14.1 | -8 (-38.25 to +29.3) | no difference |
| Accessibility faults (axe) | 13 | 13 | 13 | 13 | 8 | 8 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 3 | 2 | -1 (-1 to -1) | better |

### scry-two

Cast Preordain. Put the Swamp on the bottom of your library and draw Serra Angel. Fewest: 3 presses, 2 questions. Weight 2.

- A: hand Preordain → button Confirm payment → button Send Swamp* → button Confirm*
- B: hand Preordain → button Confirm payment → button Send Swamp* → button Confirm*

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 3 | 3 | 3 | 3 | 3 | 3 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 7710 | 7710 | 7661 | 7661 | 6752 | 6752 | 0 (0 to 0) | no difference |
| New words to read | 150 | 150 | 155 | 155 | 114 | 114 | 0 (0 to 0) | no difference |
| Boxes that moved | 15 | 15 | 21 | 20 | 10 | 10 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.03 | 0.06 | 0.06 | 0.27 | 0.26 | -0.01 (-0.01 to 0) | no difference |
| Frames over 50 ms | 6 | 5 | 2 | 4 | 4 | 5 | +0.67 (-1 to +2) | no difference |
| Click to first change (ms) | 31.95 | 35.35 | 29.1 | 17.85 | 33.7 | 25.55 | -5.33 (-11.25 to +3.4) | no difference |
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
| New words to read | 195 | 195 | 197 | 191 | 122 | 122 | -2 (-6 to 0) | unclear |
| Boxes that moved | 18 | 18 | 18 | 17 | 10 | 10 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.02 | 0.22 | 0.22 | +0 (0 to +0.01) | no difference |
| Frames over 50 ms | 5 | 7 | 5 | 11 | 5 | 4 | +2.33 (-1 to +6) | unclear |
| Click to first change (ms) | 34.85 | 46.75 | 31.1 | 51.6 | 42.5 | 53.45 | +14.45 (+10.95 to +20.5) | no difference |
| Accessibility faults (axe) | 10 | 10 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### take-a-pile

Cast Fact or Fiction, let Bo split the cards and take the pile with Serra Angel in it. Fewest: 4 presses, 3 questions. Weight 1.

- A: hand Fact or Fiction → button Confirm payment → button Bo* → css [data-answer]:has-text("Serra Angel")
- B: hand Fact or Fiction → button Confirm payment → button Bo* → css [data-answer]:has-text("Serra Angel")

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 3 | +0.33 (0 to +1) | unclear |
| Expert time (ms) | 9107 | 9107 | 8970 | 8970 | 7823 | 7823 | 0 (0 to 0) | no difference |
| New words to read | 226 | 224 | 216 | 217 | 135 | 133 | -1 (-2 to +1) | no difference |
| Boxes that moved | 29 | 29 | 20 | 21 | 17 | 15 | -0.33 (-2 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.39 | 0.53 | +0.05 (0 to +0.14) | unclear |
| Frames over 50 ms | 6 | 4 | 10 | 7 | 6 | 8 | -1 (-3 to +2) | unclear |
| Click to first change (ms) | 37.95 | 43.5 | 44.45 | 34.95 | 38.7 | 53.35 | +3.57 (-9.5 to +14.65) | no difference |
| Accessibility faults (axe) | 10 | 10 | 10 | 10 | 5 | 5 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 40 | 40 | 40 | 40 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### pay-for-a-study

Cast Grizzly Bears and pay for Rhystic Study, so that Bo draws nothing. Fewest: 3 presses, 3 questions. Weight 3.

- A: hand Grizzly Bears → button Confirm payment → css [data-answer=yes] → button Confirm payment
- B: hand Grizzly Bears → button Confirm payment → css [data-answer=yes] → button Confirm payment

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 9489 | 9489 | 9321 | 9321 | 7843 | 7843 | 0 (0 to 0) | no difference |
| New words to read | 151 | 149 | 150 | 148 | 117 | 115 | -2 (-2 to -2) | no difference |
| Boxes that moved | 30 | 30 | 22 | 25 | 9 | 9 | +1 (0 to +3) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.02 | 0.02 | 0.11 | 0.11 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 6 | 6 | 8 | 7 | 8 | 7 | -0.67 (-1 to 0) | no difference |
| Click to first change (ms) | 56.7 | 61.9 | 48.8 | 54.85 | 48 | 44.05 | +2.43 (-3.95 to +6.05) | no difference |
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
| New words to read | 167 | 165 | 160 | 158 | 98 | 96 | -2 (-2 to -2) | no difference |
| Boxes that moved | 23 | 23 | 19 | 19 | 3 | 2 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.08 | 0.08 | 0.04 | 0.04 | 0 (-0.01 to 0) | no difference |
| Frames over 50 ms | 5 | 8 | 5 | 7 | 2 | 2 | +1.67 (0 to +3) | unclear |
| Click to first change (ms) | 57.9 | 61.1 | 42.7 | 72.9 | 16.8 | 25.9 | +14.17 (+3.2 to +30.2) | no difference |
| Accessibility faults (axe) | 9 | 9 | 9 | 9 | 6 | 6 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

### late-equip-token

Put Skullclamp on one of your Goblin tokens that has already attacked (a tapped one). Fewest: 2 presses, 2 questions. Weight 2.

- A: card Skullclamp @0 → css [data-seat-area="0"] button[data-object-id][data-tapped][aria-label^="Goblin,"] → button Confirm* → css [data-slot="primary-action"]
- B: card Skullclamp @0 → css [data-seat-area="0"] button[data-object-id][data-tapped][aria-label^="Goblin,"] → button Confirm* → css [data-slot="primary-action"]

| Measure | 1400x900 A | 1400x900 B | 1280x720 A | 1280x720 B | 390x844 A | 390x844 B | B minus A | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Clicks | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Questions one after another | 4 | 4 | 4 | 4 | 4 | 4 | 0 (0 to 0) | no difference |
| Windows opened | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Expert time (ms) | 8641 | 8641 | 8649 | 8649 | 8086 | 8086 | 0 (0 to 0) | no difference |
| New words to read | 122 | 122 | 133 | 133 | 137 | 137 | 0 (0 to 0) | no difference |
| Boxes that moved | 38 | 37 | 50 | 49 | 46 | 46 | -0.67 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.02 | 0.13 | 0.13 | 0.29 | 0.3 | +0 (+0 to +0) | no difference |
| Frames over 50 ms | 10 | 13 | 8 | 6 | 8 | 11 | +1.33 (-2 to +3) | unclear |
| Click to first change (ms) | 91.05 | 97.25 | 74.8 | 72.9 | 77.95 | 84.35 | +3.57 (-1.9 to +6.4) | no difference |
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
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4312 | 4312 | 4221 | 4221 | 2728 | 2728 | 0 (0 to 0) | no difference |
| New words to read | 34 | 30 | 33 | 67 | 19 | 22 | +11 (-4 to +34) | unclear |
| Boxes that moved | 30 | 30 | 25 | 27 | 19 | 19 | +0.67 (0 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.02 | 0.06 | 0.01 | 0.07 | 0.11 | 0.11 | +0.03 (+0 to +0.06) | unclear |
| Frames over 50 ms | 6 | 9 | 2 | 7 | 3 | 8 | +4.33 (+3 to +5) | worse |
| Click to first change (ms) | 23.9 | 45.1 | 34.3 | 34.5 | 28.7 | 59.3 | +17.33 (+0.2 to +30.6) | no difference |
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
| New words to read | 198 | 198 | 163 | 188 | 155 | 155 | +8.33 (0 to +25) | unclear |
| Boxes that moved | 35 | 34 | 54 | 56 | 47 | 47 | +0.33 (-1 to +2) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.13 | 0.13 | 0.3 | 0.29 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 10 | 10 | 13 | 11 | 8 | 6 | -1.33 (-2 to 0) | no difference |
| Click to first change (ms) | 103.3 | 105 | 87.2 | 110 | 51.5 | 51.9 | +8.3 (+0.4 to +22.8) | no difference |
| Accessibility faults (axe) | 53 | 53 | 53 | 53 | 16 | 16 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 44 | 44 | 44 | 44 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 349 | 118 | 330 | 128 | 126 | 65 | -164.67 (-231 to -61) | better |
| Boxes that moved | 93 | 27 | 57 | 35 | 115 | 25 | -59.33 (-90 to -22) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.03 | 0.04 | 0.04 | 0.06 | 0.04 | -0.01 (-0.02 to +0) | no difference |
| Frames over 50 ms | 25 | 5 | 19 | 7 | 14 | 4 | -14 (-20 to -10) | better |
| Click to first change (ms) | 57.45 | 108.35 | 54.05 | 85.7 | 46.65 | 58.4 | +31.43 (+11.75 to +50.9) | unclear |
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
| New words to read | 274 | 113 | 275 | 70 | 58 | 71 | -117.67 (-205 to +13) | unclear |
| Boxes that moved | 35 | 126 | 25 | 80 | 73 | 65 | +46 (-8 to +91) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.27 | 0.1 | 0.13 | 0.12 | 0.14 | +0.1 (+0.02 to +0.23) | worse |
| Frames over 50 ms | 9 | 13 | 6 | 17 | 8 | 5 | +4 (-3 to +11) | unclear |
| Click to first change (ms) | 53.8 | 64.5 | 82.2 | 69.9 | 113.2 | 54.9 | -19.97 (-58.3 to +10.7) | unclear |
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
| New words to read | 214 | 166 | 197 | 168 | 139 | 118 | -32.67 (-48 to -21) | better |
| Boxes that moved | 59 | 20 | 39 | 18 | 13 | 12 | -20.33 (-39 to -1) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.15 | 0.1 | 0.15 | 0.05 | 0.51 | 0.17 | -0.16 (-0.33 to -0.05) | better |
| Frames over 50 ms | 54 | 13 | 54 | 11 | 36 | 11 | -36.33 (-43 to -25) | better |
| Click to first change (ms) | 163.3 | 60.15 | 98.2 | 70 | 89.1 | 38.9 | -60.52 (-103.15 to -28.2) | better |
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
| Questions one after another | 3 | 1 | 5 | 1 | 6 | 1 | -3.67 (-5 to -2) | better |
| Windows opened | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Expert time (ms) | 12692 | 2388 | 15957 | 2373 | 11753 | 2069 | -11190.67 (-13584 to -9684) | better |
| New words to read | 102 | 14 | 154 | 14 | 103 | 9 | -107.33 (-140 to -88) | better |
| Boxes that moved | 24 | 2 | 23 | 2 | 47 | 12 | -26 (-35 to -21) | better |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0 | 0.04 | 0 | 0.07 | 0 | -0.05 (-0.07 to -0.04) | unclear |
| Frames over 50 ms | 12 | 2 | 13 | 2 | 21 | 5 | -12.33 (-16 to -10) | better |
| Click to first change (ms) | 36.8 | 152 | 44.45 | 72 | 47.3 | 110.4 | +68.62 (+27.55 to +115.2) | worse |
| Accessibility faults (axe) | 45 | 45 | 43 | 43 | 17 | 17 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 10 | 44 | 28 | 44 | 44 | 44 | +16.67 (0 to +34) | unclear |
| Controls under 44 px (touch) | – | – | – | – | 2 | 1 | -1 (-1 to -1) | better |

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
| New words to read | 0 | 0 | 140 | 3 | 3 | 54 | -28.67 (-137 to +51) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.01 | 0 | 0 | 0 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 0 | 0 | 4 | 0 | 0 | 5 | +0.33 (-4 to +5) | unclear |
| Click to first change (ms) | 37.3 | 21.1 | 10.2 | 28.6 | 19.9 | 25.4 | +2.57 (-16.2 to +18.4) | no difference |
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
| Questions one after another | 2 | 2 | 2 | 1 | 2 | 1 | -0.67 (-1 to 0) | unclear |
| Windows opened | 1 | 1 | 1 | 0 | 1 | 0 | -0.67 (-1 to 0) | unclear |
| Expert time (ms) | 6109 | 6109 | 6020 | 4670 | 4955 | 3605 | -900 (-1350 to 0) | unclear |
| New words to read | 403 | 395 | 352 | 387 | 146 | 158 | +13 (-8 to +35) | unclear |
| Boxes that moved | 1 | 1 | 1 | 1 | 2 | 1 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 6 | 3 | 3 | 2 | 1 | +1.33 (-1 to +5) | unclear |
| Click to first change (ms) | 32 | 56.7 | 23 | 31.6 | 26.4 | 20.9 | +9.27 (-5.5 to +24.7) | no difference |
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
| New words to read | 108 | 229 | 240 | 108 | 118 | 59 | -23.33 (-132 to +121) | unclear |
| Boxes that moved | 3 | 3 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.04 | 0.04 | 0.06 | 0.05 | 0.19 | 0.19 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 3 | 4 | 8 | 3 | 7 | 3 | -2.67 (-5 to +1) | unclear |
| Click to first change (ms) | 36.8 | 18.35 | 23.15 | 35.5 | 37.7 | 32.1 | -3.9 (-18.45 to +12.35) | no difference |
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
| New words to read | 124 | 166 | 170 | 171 | 138 | 138 | +14.33 (0 to +42) | unclear |
| Boxes that moved | 2 | 1 | 46 | 46 | 1 | 1 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.2 | 0.24 | 0 | 0 | +0.02 (0 to +0.05) | no difference |
| Frames over 50 ms | 4 | 3 | 2 | 3 | 3 | 2 | -0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 36.2 | 20.05 | 21.9 | 22.3 | 32.2 | 19.7 | -9.42 (-16.15 to +0.4) | no difference |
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
| Frames over 50 ms | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 17.1 | 28.2 | 17.3 | 21.8 | 80.8 | 93.9 | +9.57 (+4.5 to +13.1) | no difference |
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
| New words to read | 232 | 233 | 207 | 207 | 113 | 113 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 2 | 1 | 1 | 1 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 17.65 | 26.65 | 17.5 | 28.8 | 9.85 | 10.55 | +7 (+0.7 to +11.3) | no difference |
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
| New words to read | 175 | 175 | 168 | 168 | 79 | 79 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 1 | 0 | 1 | 0 | 0 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 5.6 | 9.25 | 14.2 | 11.65 | 12.7 | 7.75 | -1.28 (-4.95 to +3.65) | no difference |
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
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 11.4 | 11 | 15.9 | 9 | 7.7 | 13.2 | -0.6 (-6.9 to +5.5) | no difference |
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
| Boxes that moved | 6 | 6 | 5 | 5 | 4 | 3 | -0.33 (-1 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.14 | 0.15 | 0.13 | 0.15 | 0.03 | 0.02 | +0.01 (-0.01 to +0.02) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 168.9 | 173.3 | 93.3 | 118.7 | 124.6 | 139.4 | +14.87 (+4.4 to +25.4) | no difference |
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
| New words to read | 69 | 142 | 69 | 69 | 53 | 53 | +24.33 (0 to +73) | unclear |
| Boxes that moved | 5 | 5 | 5 | 5 | 5 | 5 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0.02 | 0.02 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 0 | 0 | 1 | 0 | 1 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 10.95 | 8.45 | 13.45 | 9.65 | 5.55 | 13.55 | +0.57 (-3.8 to +8) | no difference |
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
| New words to read | 49 | 49 | 49 | 49 | 120 | 48 | -24 (-72 to 0) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 4 | 9 | +1.67 (0 to +5) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0 | 0.08 | +0.03 (0 to +0.08) | unclear |
| Frames over 50 ms | 0 | 1 | 1 | 1 | 0 | 4 | +1.67 (0 to +4) | unclear |
| Click to first change (ms) | 38.05 | 67.2 | 49.45 | 51 | 36.05 | 95.35 | +30 (+1.55 to +59.3) | unclear |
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
| New words to read | 40 | 40 | 40 | 40 | 46 | 49 | +1 (0 to +3) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 6 | +2 (0 to +6) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 0 | 2 | 0 | 0 | 1 | -0.33 (-2 to +1) | no difference |
| Click to first change (ms) | 12.5 | 21.7 | 36.9 | 28.9 | 38.55 | 51.7 | +4.78 (-8 to +13.15) | no difference |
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
| Boxes that moved | 59 | 1 | 0 | 0 | 0 | 0 | -19.33 (-58 to 0) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 0 | 1 | 0 | 1 | 0 | -0.67 (-1 to 0) | no difference |
| Click to first change (ms) | 30.2 | 26.6 | 57.5 | 21.3 | 52.9 | 42 | -16.9 (-36.2 to -3.6) | no difference |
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
| New words to read | 325 | 325 | 191 | 282 | 135 | 135 | +30.33 (0 to +91) | unclear |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 0 | 1 | 1 | 0 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 14.75 | 17.25 | 17.85 | 24.25 | 10.7 | 19.8 | +6 (+2.5 to +9.1) | no difference |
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
| Boxes that moved | 5 | 6 | 5 | 5 | 7 | 8 | +0.67 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.05 | 0.05 | 0.05 | 0.05 | 0.08 | 0.08 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 73.6 | 67.3 | 90.8 | 71.4 | 95.2 | 111.2 | -3.23 (-19.4 to +16) | no difference |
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
| Frames over 50 ms | 0 | 0 | 1 | 1 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 22.7 | 29 | 33.1 | 29.5 | 62.3 | 66.3 | +2.23 (-3.6 to +6.3) | no difference |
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
| New words to read | 113 | 103 | 116 | 107 | 51 | 54 | -5.33 (-10 to +3) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0 | 0.02 | 0.01 | 0.13 | 0.13 | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | 2 | 2 | 2 | 1 | 1 | 1 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 36.9 | 36.1 | 38.6 | 23.3 | 16.8 | 13.5 | -6.47 (-15.3 to -0.8) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 60.7 | 52.2 | 80.5 | 83.5 | 42.3 | 33.8 | -4.67 (-8.5 to +3) | no difference |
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
| New words to read | 12 | 12 | 12 | 12 | 46 | 46 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 2 | 1 | 2 | 2 | 3 | 0 | -1.33 (-3 to 0) | unclear |
| Click to first change (ms) | 82.7 | 115.3 | 94.6 | 74.3 | 97.2 | 41.8 | -14.37 (-55.4 to +32.6) | unclear |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 185.6 | 239 | 155.3 | 147.6 | 159.8 | 118.7 | +1.53 (-41.1 to +53.4) | unclear |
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
| Frames over 50 ms | 2 | 3 | 1 | 3 | 2 | 2 | +1 (0 to +2) | no difference |
| Click to first change (ms) | 29.3 | 58.5 | 26.6 | 47.2 | 37.7 | 45.1 | +19.07 (+7.4 to +29.2) | no difference |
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
| Frames over 50 ms | 2 | 1 | 0 | 1 | 1 | 2 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 24.8 | 19.7 | 13.7 | 14.6 | 13.3 | 8.9 | -2.87 (-5.1 to +0.9) | no difference |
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
| Frames over 50 ms | 0 | 1 | 1 | 0 | 0 | 1 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 42 | 40.1 | 15.7 | 45.7 | 54.2 | 61 | +11.63 (-1.9 to +30) | no difference |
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
| New words to read | 30 | 30 | 32 | 32 | 34 | 35 | +0.33 (0 to +1) | no difference |
| Boxes that moved | 21 | 21 | 15 | 15 | 6 | 7 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0.03 | 0.03 | 0.03 | 0.09 | 0.09 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 3 | 3 | 4 | 3 | 4 | 2 | -1 (-2 to 0) | no difference |
| Click to first change (ms) | 62.35 | 98.55 | 61.3 | 77.8 | 65.1 | 55.95 | +14.52 (-9.15 to +36.2) | no difference |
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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 51.2 | 84.4 | 120.7 | 98.9 | 94.2 | 101.8 | +6.33 (-21.8 to +33.2) | no difference |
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
| Frames over 50 ms | 2 | 1 | 1 | 1 | 2 | 2 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 125.8 | 151.85 | 105.3 | 107.25 | 178.3 | 157.4 | +2.37 (-20.9 to +26.05) | no difference |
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
| New words to read | 98 | 98 | 116 | 109 | 108 | 108 | -2.33 (-7 to 0) | unclear |
| Boxes that moved | 25 | 25 | 10 | 10 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.24 | 0.24 | 0.1 | 0.1 | 0.37 | 0.37 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 2 | 3 | 3 | 3 | 3 | 3 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 139.4 | 138.1 | 136.1 | 102 | 158.45 | 133.9 | -19.98 (-34.1 to -1.3) | no difference |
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
| Windows opened | 2 | 2 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 4762 | 4762 | 4689 | 4689 | 3981 | 3981 | 0 (0 to 0) | no difference |
| New words to read | 150 | 173 | 20 | 24 | 81 | 20 | -11.33 (-61 to +23) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 2 | 4 | 1 | 0 | 2 | 0 | -0.33 (-2 to +2) | no difference |
| Click to first change (ms) | 22.05 | 16.4 | 29.3 | 27.1 | 27.85 | 16.45 | -6.42 (-11.4 to -2.2) | no difference |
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
| New words to read | 142 | 134 | 142 | 4 | 60 | 0 | -68.67 (-138 to -8) | better |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to +0) | no difference |
| Frames over 50 ms | 4 | 3 | 4 | 0 | 3 | 0 | -2.67 (-4 to -1) | unclear |
| Click to first change (ms) | 19.9 | 9.2 | 20.1 | 11.9 | 22.4 | 9.4 | -10.63 (-13 to -8.2) | no difference |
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
| New words to read | 183 | 174 | 21 | 21 | 82 | 80 | -3.67 (-9 to 0) | unclear |
| Boxes that moved | 0 | 0 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 4 | 5 | 1 | 0 | 3 | 4 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 14.7 | 11.4 | 17.4 | 12.8 | 14.9 | 16.7 | -2.03 (-4.6 to +1.8) | no difference |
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
| New words to read | 135 | 135 | 135 | 135 | 88 | 76 | -4 (-12 to 0) | unclear |
| Boxes that moved | 8 | 8 | 8 | 8 | 7 | 22 | +5 (0 to +15) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.05 | 0.1 | 0.36 | 0.36 | +0.02 (0 to +0.05) | no difference |
| Frames over 50 ms | 2 | 1 | 1 | 3 | 4 | 2 | -0.33 (-2 to +2) | no difference |
| Click to first change (ms) | 26.05 | 25.65 | 15.1 | 25.05 | 33.45 | 34.3 | +3.47 (-0.4 to +9.95) | no difference |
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
| New words to read | 0 | 0 | 0 | 0 | 58 | 37 | -7 (-21 to 0) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 4 | +1.33 (0 to +4) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 2 | 0 | 1 | 1 | 0 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 18.8 | 17.6 | 17.9 | 44.2 | 26.6 | 18.9 | +5.8 (-7.7 to +26.3) | no difference |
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
| Boxes that moved | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 28 | 20.9 | 12 | 17.8 | 32.8 | 34.4 | +0.1 (-7.1 to +5.8) | no difference |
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
| Boxes that moved | 0 | 0 | 0 | 0 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 13.1 | 18.7 | 19.6 | 61.4 | 41.5 | 22.7 | +9.53 (-18.8 to +41.8) | no difference |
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
| New words to read | 105 | 98 | 105 | 98 | 38 | 37 | -5 (-7 to -1) | better |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 0 | 0 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 5.3 | 7.2 | 8.5 | 12.3 | 9 | 26.7 | +7.8 (+1.9 to +17.7) | no difference |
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
| New words to read | 110 | 110 | 91 | 91 | 64 | 64 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0.1 | 0.1 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 1 | 0 | 0 | 1 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 8.4 | 27.4 | 11.6 | 5.7 | 20 | 16.7 | +3.27 (-5.9 to +19) | no difference |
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
| Boxes that moved | 0 | 0 | 20 | 32 | 1 | 35 | +15.33 (0 to +34) | unclear |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 2 | 1 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 54.95 | 62.85 | 53.1 | 74.7 | 112.9 | 62.6 | -6.93 (-50.3 to +21.6) | unclear |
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
| Questions one after another | 2 | 2 | 2 | 2 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 11887 | 11887 | 11855 | 11855 | 10537 | 10537 | 0 (0 to 0) | no difference |
| New words to read | 67 | 67 | 67 | 67 | 67 | 67 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 0 | 1 | 1 | 1 | 0 | 0 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 17.9 | 18.9 | 19.7 | 14.3 | 13 | 15.3 | -0.7 (-5.4 to +2.3) | no difference |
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
| Questions one after another | 2 | 2 | 3 | 3 | 2 | 2 | 0 (0 to 0) | no difference |
| Windows opened | 1 | 1 | 2 | 2 | 1 | 1 | 0 (0 to 0) | no difference |
| Expert time (ms) | 14927 | 14927 | 16245 | 16245 | 13571 | 13571 | 0 (0 to 0) | no difference |
| New words to read | 85 | 85 | 85 | 85 | 85 | 85 | 0 (0 to 0) | no difference |
| Boxes that moved | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 1 | 1 | 1 | 1 | +0.33 (0 to +1) | no difference |
| Click to first change (ms) | 19.9 | 14.3 | 34.6 | 15.5 | 24.1 | 20.4 | -9.47 (-19.1 to -3.7) | no difference |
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
| New words to read | 169 | 169 | 146 | 146 | 117 | 117 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 0 | 0 | 0 | 1 | 0 | -0.67 (-1 to 0) | no difference |
| Click to first change (ms) | 12 | 18.6 | 22.65 | 11.75 | 42.8 | 41.9 | -1.73 (-10.9 to +6.6) | no difference |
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
| New words to read | 217 | 217 | 160 | 160 | 130 | 130 | 0 (0 to 0) | no difference |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 0 | 1 | 2 | 1 | +0.33 (-1 to +1) | no difference |
| Click to first change (ms) | 9.85 | 12.95 | 14.95 | 9.1 | 52 | 34.9 | -6.62 (-17.1 to +3.1) | no difference |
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
| Layout shift | 0.27 | 0.27 | 0.28 | 0.28 | 0.64 | 0.64 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 123 | 131 | 216.1 | 263.7 | 117.7 | 126.6 | +21.5 (+8 to +47.6) | no difference |
| Accessibility faults (axe) | 1 | 1 | 1 | 1 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 1 | 1 | 0 (0 to 0) | no difference |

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
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 175.9 | 163.3 | 189.1 | 203.2 | 163.2 | 108.7 | -17.67 (-54.5 to +14.1) | unclear |
| Accessibility faults (axe) | 93 | 93 | 44 | 44 | 25 | 25 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 32 | 32 | 32 | 32 | 44 | 44 | 0 (0 to 0) | no difference |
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
| New words to read | 30 | 30 | 22 | 22 | 29 | 29 | 0 (0 to 0) | no difference |
| Boxes that moved | 10 | 10 | 8 | 8 | 2 | 2 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.11 | 0.11 | 0.02 | 0.02 | 0.02 | 0.02 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 1 | 1 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 63 | 89.2 | 97.6 | 107.9 | 92.3 | 91.9 | +12.03 (-0.4 to +26.2) | no difference |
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
| New words to read | 44 | 44 | 40 | 40 | 36 | 36 | 0 (0 to 0) | no difference |
| Boxes that moved | 15 | 15 | 16 | 16 | 9 | 9 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.09 | 0.09 | 0.01 | 0.01 | 0.08 | 0.08 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 2 | 2 | 1 | 1 | 1 | 1 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 208.5 | 217.1 | 307.1 | 285.5 | 243.2 | 139.7 | -38.83 (-103.5 to +8.6) | unclear |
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
| New words to read | 34 | 34 | 34 | 34 | 24 | 24 | 0 (0 to 0) | no difference |
| Boxes that moved | 25 | 25 | 26 | 26 | 7 | 7 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.06 | 0.06 | 0.01 | 0.01 | 0.09 | 0.09 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 2 | 1 | 1 | 1 | 1 | 1 | -0.33 (-1 to 0) | no difference |
| Click to first change (ms) | 174.1 | 155.9 | 241.3 | 158.2 | 91.3 | 89.2 | -34.47 (-83.1 to -2.1) | unclear |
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
| Frames over 50 ms | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Click to first change (ms) | 20.4 | 7.4 | 23.6 | 19.6 | 14.2 | 21.2 | -3.33 (-13 to +7) | no difference |
| Accessibility faults (axe) | 11 | 11 | 6 | 6 | 11 | 11 | 0 (0 to 0) | no difference |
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
| Frames over 50 ms | 2 | 1 | 2 | 2 | 1 | 2 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 27.05 | 22.65 | 36.25 | 49.75 | 33.8 | 50.75 | +8.68 (-4.4 to +16.95) | no difference |
| Accessibility faults (axe) | 22 | 22 | 19 | 19 | 17 | 17 | 0 (0 to 0) | no difference |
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
| New words to read | 145 | 0 | 129 | 129 | 49 | 69 | -41.67 (-145 to +20) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.03 | 0 | 0.03 | 0 | 0 | 0 | -0.02 (-0.03 to 0) | no difference |
| Frames over 50 ms | 4 | 0 | 3 | 1 | 2 | 1 | -2.33 (-4 to -1) | unclear |
| Click to first change (ms) | 14.7 | 40.8 | 26.7 | 22.2 | 44.7 | 38.5 | +5.13 (-6.2 to +26.1) | no difference |
| Accessibility faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 56 | 56 | 56 | 56 | 56 | 56 | 0 (0 to 0) | no difference |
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
| New words to read | 0 | 113 | 104 | 78 | 0 | 42 | +43 (-26 to +113) | unclear |
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0.03 | 0 | 0 | 0 | -0.01 (-0.03 to 0) | no difference |
| Frames over 50 ms | 1 | 3 | 4 | 2 | 1 | 3 | +0.67 (-2 to +2) | no difference |
| Click to first change (ms) | 31.4 | 33.7 | 40.1 | 41.3 | 92 | 128.7 | +13.4 (+1.2 to +36.7) | no difference |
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
| New words to read | 54 | 50 | 55 | 51 | 17 | 18 | -2.33 (-4 to +1) | no difference |
| Boxes that moved | 3 | 3 | 37 | 37 | 41 | 41 | 0 (0 to 0) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0.01 | 0.01 | 0.01 | 0.01 | 0 | 0 | +0 (0 to +0) | no difference |
| Frames over 50 ms | 5 | 4 | 7 | 5 | 3 | 3 | -1 (-2 to 0) | no difference |
| Click to first change (ms) | 164 | 177.2 | 179 | 155.1 | 194.2 | 155.5 | -16.47 (-38.7 to +13.2) | no difference |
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
| Boxes that moved | 0 | 0 | 0 | 0 | 0 | 1 | +0.33 (0 to +1) | no difference |
| Boxes moving by themselves | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Layout shift | 0 | 0 | 0 | 0 | 0 | 0 | 0 (0 to 0) | no difference |
| Frames over 50 ms | 0 | 1 | 2 | 1 | 1 | 1 | 0 (-1 to +1) | no difference |
| Click to first change (ms) | 18.2 | 36.1 | 30.3 | 18.7 | 24 | 21.3 | +1.2 (-11.6 to +17.9) | no difference |
| Accessibility faults (axe) | 132 | 132 | 96 | 96 | 33 | 33 | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 55 | 55 | 34 | 34 | 13 | 13 | 0 (0 to 0) | no difference |
| Smallest side pressed (px) | 28 | 28 | 28 | 28 | 28 | 28 | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | – | – | – | – | 7 | 7 | 0 (0 to 0) | no difference |
