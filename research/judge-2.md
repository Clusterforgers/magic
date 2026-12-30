How often a rule goes wrong in 48 more whole four-seat Commander games of bots, judged turn by turn by a reader, beside the rates of `judge-1.md`.

The games are 25 to 72 of `cargo run -p mtg-testkit --example judge_record`: eight for each of six kinds (theft and copies, enchantments that change rules, graveyard and reanimation, counters and planeswalkers, tokens and sacrifice, spells cast out of turn and from other zones), with decks no game of round one used, built from cards no judged game has shown. One seat of each game takes one decision in six at random among the plays it is offered. `judge-2.tsv` has every judged turn: game, turn, events judged, plays drawn, findings.

## Measure

2450 turns (the opening of each game counts as one), 47 928 events and 585 drawn plays on 377 turns. A fault is one cause in one game; "times" counts each turn it shows on. The intervals are 95 % and resample whole games.

| Kind | Faults | Games | Per game | Per 100 events | Times | Times per 100 events |
|---|---|---|---|---|---|---|
| Engine | 17 | 14 | 0.35 (0.19 to 0.52) | 0.035 (0.019 to 0.054) | 26 | 0.05 (0.03 to 0.09) |
| Card rules | 9 | 8 | 0.19 (0.08 to 0.31) | 0.019 (0.008 to 0.031) | 34 | 0.07 (0.02 to 0.14) |
| Interaction of two cards | 1 | 1 | 0.02 (0.00 to 0.06) | 0.002 (0.000 to 0.007) | 5 | 0.01 (0.00 to 0.03) |
| Offer | 5 | 5 | 0.10 (0.02 to 0.19) | 0.010 (0.002 to 0.020) | 11 | 0.02 (0.00 to 0.05) |
| All | 32 | 25 | 0.67 (0.46 to 0.90) | 0.067 (0.046 to 0.090) | 76 | 0.16 (0.10 to 0.23) |
| All, round one | 20 | 16 | 0.83 (0.54 to 1.12) | 0.075 (0.049 to 0.105) | 152 | 0.57 (0.12 to 1.29) |
| Noticed by a player | 17 | 15 | 0.35 (0.19 to 0.52) | 0.035 (0.020 to 0.054) | 46 | 0.10 (0.04 to 0.16) |
| Noticed, round one | 6 | | 0.25 (0.08 to 0.42) | 0.023 | | |

- Seats that play as bots: 30 faults, 0.62 a game (0.42 to 0.85), 0.063 per 100 events. Drawn plays: 2 faults in 585, 0.3 per 100 plays (0.0 to 0.9). Both are the same offer, an ability on the stack as a source of damage. The two bases differ, plays and events, so the rates can't be set against each other.
- 23 games have no fault. The 32 faults have 24 causes; two show in three games each (the combat steps, the stickers) and four in two (the Cases, a counter of any kind, a source of damage, yes to what can't be done).
- No mended cause of round one shows on the cards it was mended for. Two of its kinds show again elsewhere: abilities that go on the stack before the actions of their step (blocks, game 71) and a player who finishes before the next begins (The Second Doctor, game 26).

## Whether the rate has fallen

Not shown. The rate per game is lower by 0.17, and the interval of the difference (-0.6 to +0.2) holds zero; per 100 events the rounds are 0.067 and 0.075. The games differ too: these decks hold the cards no judge had seen, which favors faults. With the spread seen here (variance 0.6 to 0.8 a game), a fall from 0.83 to 0.67 shows in 80 of 100 tries with about 400 games a round; a fall by a third with about 140; a fall by half with about 65. The decks of both rounds have to be drawn the same way.

## Agreement

- Four games drawn by lot (37, 60, 61, 71; 182 turns) read twice, the second time without the first notes: the turns agree at 97.8 % (Cohen's kappa 0.74). The second reader finds one fault more (game 37) and does not name the deck of game 71.
- 47 claims without a verdict, nine of them made up: the second reader confirms 37 of the 38 findings and rejects the nine and one finding (game 29, a question whose yes was never taken).
- Six confirmed claims are faults of the record, not of the engine, and count in no rate: a creature that changed control not shown as summoning sick (games 46, 65, 70), an Attraction or a melded card in a library (64, 71) and a declined exert that is not shown (34). The record is mended for the first two.
- The readers differ on whether a player would notice in two of the 32 faults (47, 51). Both are the same model with the same texts, so the rates are a lower bound.
- The readers count the objects that leave with a player in two ways, one event each or one for all, about 200 a game. This moves the rates per event by up to a fifth, and not the rates per game.

## Causes

| Cause | Kind | Seen in game | Cards that share it | State | Check that finds it without a judge |
|---|---|---|---|---|---|
| With every attacker dead the blockers and the damage steps are skipped (`steps.rs`, CR 508.8) | engine | 48, 60, 64 | every combat | mended | The steps of a turn against CR 506.1 |
| "You may put a sticker" is offered without one to put (`may.rs`) | engine | 47, 51, 58 | 32 cards | mended | The yes to every question without the means for it |
| A "may" whose choice is among nothing takes a yes (`may.rs`, CR 608.2d) | engine | 37, 60 | 102 cards | mended: from a hand only no is accepted, elsewhere nobody is asked | The same |
| "Remove a counter" of any kind is never offered (`parts`) | offer | 34, 40 | 14 cards | mended | Every ability in play is offered or refused with a reason: `silent` |
| An ability on the stack is offered as a source of damage, and its red source is not (`clj2_sources.rs`, CR 609.7a) | offer | 38, 53 | 66 cards | mended | A play of each question with an ability on the stack |
| The solved ability of a Case works unsolved | card | 28, 50 | 5 cards | mended | "Solved —" in the text wants the condition in the rules; the corpus test does it now |
| The card cast is discarded at random for its own cost (`parts/random.rs`, CR 601.2a) | engine | 69 | 4 cards | mended | Each additional cost with the spell alone in the hand |
| A trigger goes on the stack before every defending player has blocked, or before the discard and what wears off in the cleanup step (`steps.rs`, CR 509.2, 514.3a) | engine | 71 | 39 cards on unblocked creatures, 4 on the cleanup step | mended | The order of the log: `logs` finds the cleanup step |
| A permanent that leaves the game with its owner triggers nothing (`triggers/detect.rs`, CR 603.6c) | engine | 59 | 171 triggers on leaving the battlefield | mended | The ways to leave the battlefield, a lost player among them |
| The copy of a spell for each creature is judged for the caster of the original (`copy_spell.rs`) | engine | 25 | cards that copy for each other target | mended | A play with shroud, hexproof and protection for each |
| "Put a counter on it" also takes the player bound with the permanent (`put_counters.rs`) | engine | 28 | 3 cards | mended | The kinds of what a step takes against its words |
| A permanent phased in holds nothing in that untap step (`steps.rs`, CR 502.1) | engine | 38 | every untap restriction that phases | mended | The untap step after each way to phase |
| Clash: the clashing player decides first, not the active one (`w9b_clash.rs`, CR 701.30) | engine | 64 | 21 cards | mended | Each question to two players in the turn of the other |
| A delayed trigger "for as long as it remains tapped" ends at once (`delayed.rs`) | engine | 52 | 1 card | mended | Every duration on a delayed trigger outlives its own resolution |
| What lies face down is not shown as its owner leaves (`sba.rs`, CR 708.9) | engine | 51 | every face-down card | mended | The end of a game against CR 708.9 |
| One foretell cost for both halves of a split card (`r110_foretell.rs`) | interaction | 30 | 1 card beside the split cards | mended | Each cost made from "its mana cost" on a card with two |
| Reconfigure is not offered while attached (`reconfigure.rs`, CR 702.151a) | offer | 43 | 11 cards | mended | The reminder text of each keyword as a play |
| "Other" in a spell leaves out the spell, not the object it names | card | 32 | 4 cards (Spreading Plague, Incremental Blight, In Oketra's Name, Hit // Run) | mended | "Other" among permanents in an instant or a sorcery; the corpus test does it now |
| Two targets of which one says "another" may be the same | card | 28 | 1 card | mended | The word "another" binds a target; the corpus test does it now |
| "Of an opponent's choice" without the controller's choice of the opponent | card | 57 | 5 cards | mended | The words against the one form that asks |
| "Search your library and graveyard" asks which to search | card | 51 | 7 cards | mended | "And" beside "and/or" in a search |
| Each player draws before the next has chosen | card | 26 | 2 cards | mended | `rounds` |
| A token named after a card has no mana value | card | 35 | 1 token | mended | A token that is a copy by name against the card |
| The top card is not among the cards to choose from | card | 36 | 1 card | mended | None |

## What the checks find

The checks built from the column "Check that finds it without a judge" of `judge-1.md`, over every card of the corpus and every draft (`docs/testing.md`, Card walks).

| Check | What it finds |
|---|---|
| `ways`: a trigger on a card that changes zones, by 25 ways | nothing new |
| `logs`: the order of each step's log against the rules | the abilities of the cleanup step go on the stack before the discard and before what wears off (CR 514.3a) |
| `rounds`: each player finishes a step before the next step begins | nothing on the engine with clj1a and The Second Doctor mended; not run on the engine before |
| `least`: the empty answer to a question of the turn's own actions | nothing new; three questions take no card by the rules |
| `silent`: an ability in play neither offered nor refused | nothing on the engine with the counter costs mended; not run on the engine before |
| Corpus test: "Solved", "a second target", "a third target" in the text want their form in the rules | the five Cases, Tidus and Incremental Blight |
| Corpus test: "other" among permanents in an instant or a sorcery | In Oketra's Name, Hit // Run; the compiler wrote both, and Spreading Plague, and reads them right now |

The five walks take ten minutes of processor time together over the whole pool and find nothing on the mended engine.
