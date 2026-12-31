How often a rule goes wrong in 24 whole games of bots with decks people have saved, judged turn by turn by a reader, beside the rates of `judge-1.md`, `judge-2.md` and `judge-3.md`. It is one half of the fourth round.

The games are 301 to 324 of `cargo run -p mtg-testkit --example judge_record -- <folder> 301 324 --lists <decks> --tables pod*16,giant*4,duel*4`: sixteen four-seat Commander pods (301 to 316), four Two-Headed Giants (317 to 320) and four duels (321 to 324), no deck twice before all have played. One seat of each game takes one decision in six at random among the plays it is offered. The lists are private and stand in no file here; `judge-4a.tsv` has every judged turn: game, turn, events, plays drawn, findings.

## How far the engine plays the decks

The 24 decks hold 1578 different cards. The engine plays 1518 of them by a proved reading and 59 by one no player has confirmed (15 taken from another program's card files, 44 drafts); 1 is not automatic: Sex Appeal.

## Measure

735 turns (the opening of each game counts as one), 22 194 events and 212 drawn plays on 142 turns. A fault is one cause in one game; "times" counts each turn it shows on. The intervals are 95 % and resample whole games.

| Kind | Faults | Games | Per game | Per 100 events | Times | Times per 100 events |
|---|---|---|---|---|---|---|
| Engine | 3 | 3 | 0.12 (0.00 to 0.29) | 0.014 (0.000 to 0.031) | 4 | 0.02 (0.00 to 0.04) |
| Card rules, interaction | 0 | 0 | 0.00 | 0.000 | 0 | 0.00 |
| Offer | 15 | 12 | 0.62 (0.33 to 0.96) | 0.068 (0.036 to 0.106) | 35 | 0.16 (0.08 to 0.26) |
| All | 18 | 12 | 0.75 (0.42 to 1.17) | 0.081 (0.041 to 0.132) | 39 | 0.18 (0.08 to 0.30) |
| All but the order of one ability's triggers | 10 | 8 | 0.42 (0.17 to 0.71) | 0.045 (0.017 to 0.082) | 18 | 0.08 (0.03 to 0.15) |
| All, round three | 34 | 25 | 0.71 (0.50 to 0.94) | 0.091 (0.061 to 0.123) | 87 | 0.23 (0.13 to 0.36) |
| All, round two | 32 | 25 | 0.67 (0.46 to 0.90) | 0.067 (0.046 to 0.090) | 76 | 0.16 (0.10 to 0.23) |
| All, round one | 20 | 16 | 0.83 (0.54 to 1.12) | 0.075 (0.049 to 0.105) | 152 | 0.57 (0.12 to 1.29) |
| Noticed by a player | 8 | 7 | 0.33 (0.12 to 0.58) | 0.036 (0.013 to 0.065) | 16 | 0.07 (0.03 to 0.13) |
| Noticed, round three | 25 | 22 | 0.52 (0.35 to 0.69) | 0.067 (0.044 to 0.093) | 73 | 0.19 (0.09 to 0.32) |
| Noticed, round two | 17 | 15 | 0.35 (0.19 to 0.52) | 0.035 (0.020 to 0.054) | 46 | 0.10 (0.04 to 0.16) |
| Noticed, round one | 6 | | 0.25 (0.08 to 0.42) | 0.023 | | |

- By kind of game: pods 11 faults (0.69 a game), Two-Headed Giants 5 (1.25), duels 2 (0.50).
- Eight of the 18 faults are one cause: triggers of one ability that speak of different players or amounts go on the stack without the question for their order. The readers of the rounds before met such triggers and did not count them, so the row without it is the one to set beside them.
- One fault changes life totals (Citadel of Pain, game 318), one the order of play (Wheel and Deal, game 301). No fault changes who wins.
- Drawn plays: 1 fault in 212, the empty card name (Disruptor Flute, game 301), which the client does not send.

## Whether the rate has fallen

Not shown. The round is above round three by 0.04 a game (-0.38 to +0.50) and above round two by 0.08 (-0.33 to +0.54). Without the order of one ability's triggers it is below round three by 0.29 (-0.62 to +0.08) and below round two by 0.25 (-0.58 to +0.12). Every one of these intervals holds zero.

What the other decks do to the comparison:

- Decks people build repeat what is popular. 96 % of their cards have a proved reading, and popular cards have had the most eyes on them, so faults of a card's own rules are likely to be rarer here than among the unseen cards round three took first. None shows, beside 11 in round three; the mended faults of three rounds and the easier cards can't be told apart.
- 24 games are half a round, so the intervals are wider than those of rounds two and three.
- The events are counted by a script of this round's own, which counts more kinds of lines than round three's: the rate per game is the one to compare.

## Agreement

- 74 claims without a verdict, 6 of them made up: the second readers reject the 6. They confirm that all 68 others happened and hold none of them right as it is.
- On what counts they differ from the first reader in three of 68: a question that shows only optional costs the player can't pay (games 308 and 313; the record leaves out the barred ones, the client shows them with the reason) and a creature goaded six times by one player (game 324; the engine reads it as goaded by one). None of the three counts. Both readers name a mana ability that is not in the record's lists (Three Tree Mascot, game 301) with low confidence; the record lists none that costs mana, so it doesn't count either.
- They differ on whether a player notices the missing order question in four of eight games; none of the eight counts as noticed.
- Two games drawn by lot (309 and 324, 44 turns) read twice, the second time without the first notes: both readers find no fault that counts in either.
- Fifty findings count in no rate: nearly all are words, of the record, of a question or of a refusal that is right (clj4c and clj4d in `docs/cards-backlog.md`).
- All readers are the same model with the same texts, so the rates are a lower bound.

## Causes

"Cards" counts the corpus and the drafts, 19 575 cards, by the words that share the cause; for the shared turn it counts the cards whose rules file names the active player in a trigger of a step.

| Cause | Kind | Seen in game | Cards that share it | State | Check that finds it without a judge |
|---|---|---|---|---|---|
| Triggers of one ability about different players or amounts are put on the stack unasked (`triggers/queue.rs`, CR 603.3b) | offer | 301, 303, 304, 305, 313, 316, 318, 319 | about 370 | mended; the question says whom or how much each is about | Unit cases by what the ability reads |
| A player may choose words that are no creature type ("The", "Elves") and not Army, Germ and 15 more (`mtg-core`, `subtypes.rs`, CR 205.3m) | offer | 301, 313, 321 | 104 | mended | Corpus tests `clj4b_creature_types` and `clj3_subtypes`: the list is what type lines and tokens print |
| A mana ability that costs counters, life or energy and no tap counts once for a payment (`mana_ability.rs`) | offer | 302 | 6 | mended | Walk `floated` |
| A land tapped for mana is not there to sacrifice to another source of the same payment (`mana_takes.rs`, CR 601.2g) | offer | 317 | 17 | mended | Walk `floated` |
| The one source a cost needs for its mana is offered to sacrifice, and the play is taken back (`announce/ce7_payable.rs`, CR 118.3) | offer | 322 | 167 | mended | None: `firsts` on a board with one source |
| In a shared turn "that player" of "each player's end step" is the first of the team (`resolve/value.rs`, CR 805.4) | engine | 318 | 22 | mended | Walk `mates`: two boards exchanged |
| Several targeted players act in the order they were chosen (`resolve/value.rs`, CR 101.4) | engine | 301 | 31 | mended | None: targets chosen in both orders end alike |
| The players of a team are not asked for one order of all their triggers (CR 805.7) | engine | 319 | every trigger of a team | open: clj4b1 | None |
| An empty card name is taken (`choose/name.rs`, CR 201.3) | offer | 301 (drawn) | 163 | open: clj4b | The least answer of each question is one a player may give |

The list of creature types is the one of the other half of the round (`judge-4b.md`), and that half has the words of triggers whose source has a comma in its name from this one.

## What the checks find

| Check | What it finds |
|---|---|
| Corpus tests `clj4b_creature_types` and `clj3_subtypes`: the creature types a player may choose are those cards and tokens print | 17 types left out and the words of un-cards and names taken for types, before the mend |
| Walk `floated`: what a player floats by hand, lands first, then the card's own mana abilities, pays for a spell that is offered before anything is tapped | among 838 permanents that make mana, five lands that tap for mana and also spend storage counters without tapping (Calciform Pools and four like it), whose two abilities a payment counts both (`mana_repeat.rs`); three more are right (Lion's Eye Diamond, Diamond Lion, Nikya of the Old Ways) |
| Walk `mates`, second test: with the boards of two teammates exchanged, what a step of the other team's permanent does to them is exchanged | Noetic Scales judges one teammate alone and Well of Ideas gives one of them a card, among 2093 permanents; both mended, with Ludevic, Necro-Alchemist and Kitt Kanto, Mayhem Diva, whose rules files say it as Noetic Scales does |
