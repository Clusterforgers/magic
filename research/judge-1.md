How often a rule goes wrong in whole four-seat Commander games of bots, judged turn by turn by a reader: rates, causes and what could find each cause without a judge.

The games are the 24 of `cargo run -p mtg-testkit --example judge_record` (fixed seeds, no deck twice, played to their end). `judge-1.tsv` has every judged turn: game, turn, events judged, findings. An event is a line of the protocol that says something happened; offers, questions and tables are not counted. The seats are bots, so ways of playing no bot chooses are not judged.

## Measure

1101 turns (the opening of each game counts as one) and 26 576 events. A fault is one cause in one game; "times" counts each turn it shows on. The intervals are 95 % and resample whole games.

| Kind | Faults | Games | Per game | Per 100 events | Times | Times per 100 events |
|---|---|---|---|---|---|---|
| Engine | 11 | 9 | 0.46 (0.21 to 0.75) | 0.041 (0.018 to 0.071) | 107 | 0.40 (0.05 to 1.09) |
| Card rules | 7 | 7 | 0.29 (0.12 to 0.50) | 0.026 (0.011 to 0.043) | 43 | 0.16 (0.02 to 0.43) |
| Interaction of two cards | 2 | 2 | 0.08 (0.00 to 0.21) | 0.008 (0.000 to 0.020) | 2 | 0.01 (0.00 to 0.02) |
| Offer | 0 | 0 | 0 | 0 | 0 | 0 |
| All | 20 | 16 | 0.83 (0.54 to 1.12) | 0.075 (0.049 to 0.105) | 152 | 0.57 (0.12 to 1.29) |

- Eight games have no fault. Two permanents that act every turn, Winter Orb (78) and Quest for Ula's Temple (33), make 111 of the 152 times.
- A player would notice 6 of the 20 (0.25 a game, 0.08 to 0.42) by the first reader's word. Four faults are missing events: two triggers, a question and mana.
- Twice a castable card is not listed because its mana needs an ability with a cost of its own (Victory Chimes, Lake of the Dead). The player activates it by hand and casts the card, so this counts as no fault.
- A panic of the layers in debug builds ended game 23 before it could be judged. It counts in no rate: a static ability that names a graveyard was lost once an effect on the card had ended.

## Agreement

- Four games (7, 9, 12, 16; 156 turns) read twice, the second time without the first notes: both name the same three faults on the same turns. The first reader also names two turns of a short listing. The turns agree at 98.7 % (Cohen's kappa 0.83); the second reader sees nothing the first does not.
- 24 claims without a verdict, two of them made up and one withdrawn: the second reader confirms all 19 faults, calls both listings short and rejects the other three.
- Whether a player would notice is less certain: the readers differ on Tymna, Wave of Vitriol, Moxite Refinery and Winter Orb.
- Both readers are the same model with the same texts, so what one overlooks the other may overlook too. The rates are a lower bound.

## Causes

| Cause | Kind | Seen in game | Cards that share it | State | Check that finds it without a judge |
|---|---|---|---|---|---|
| A card cast from a graveyard counts as no card that leaves it (`triggers/detect.rs`) | engine | 22 | 33 triggers on leaving a graveyard | mended as `cl-rul6` mends it | For each zone-change trigger, a walk that makes the card leave by every way there is, casting included |
| "The number of opponents that ..." this turn forgets a player who left (`resolve/value`) | engine | 11, 14 | 19 cards that count players by a tally of the turn | mended | The rulings of each amount played again with one of the players gone (`cls3b`) |
| Artifact and enchantment types missing from the vocabulary (Book, Communicator, Plan, Vengeance) are taken for creature types | engine | 5 | 39 cards | mended | Every printed subtype against its card type; the corpus test does it now |
| A land token has no mana ability of its basic land types (`assemble.rs`) | engine | 15 | 4 cards (Overlord of the Hauntwoods, Jyoti, Verdant Kraken and copies of their tokens) | mended | Characteristics of a token against those of a card with the same type line |
| "Mana of any type can be spent" turns colored symbols into generic ones before delve and reductions take their part (`any_mana.rs`) | interaction | 7 | 76 cards with those words, beside delve, convoke, improvise or a reduction | mended | Property: a way of paying never makes a spell cheaper than its colored symbols |
| A shield over "a permanent that player controls" keeps the permanents of its first moment (`prim/shield.rs`, CR 611.2c) | engine | 10 | 1 card; 36 other shields judge later permanents already | mended | A walk that adds a permanent after each effect that lasts |
| The abilities of a draw step or main phase go on the stack before the draw or the lore counter (`flow.rs`, CR 504.1) | engine | 16 | every ability of those two moments beside one the draw or the counter triggers | mended | The order of the log in each step against the order of the CR |
| Waiting triggers outlive the end of the turn (`prim/end_turn.rs`, CR 723.1a) | engine | 22 | 8 cards that end the turn, 1 that ends combat | mended as `cl-rul6` mends it | The rulings of Day's Undoing and Time Stop as plays |
| A player may untap fewer permanents than an untap limit allows (`steps.rs`) | engine | 19 | 9 cards of the kind of Winter Orb | mended | The empty answer to every question of the turn's own actions |
| Rad counters mill without the stack | engine | 21, 22 | every card with rad counters | mended on `cl-engine8` | Every "triggered" of the CR has a trigger event in the log |
| "He's a 3/4 creature" leaves the type planeswalker | card | 12 | 2 cards (Kaito, Grand Master of Flowers) | mended | The words "becomes" and "is a" without "in addition" or "still" want the old types gone |
| An intervening if written as the condition of the effects | card | 24 | 1 card | mended | Text with ", if" between event and effect wants an `if` in the trigger; the corpus test does it now |
| Each player finishes before the next begins | card | 8 | 12 cards | Infernal Offering mended, the rest is `clj1a` | A loop over players with more than one step, where the text says "each player ... Each player" |
| A player who sacrificed no land is asked to search | card | 13 | 1 card | mended | A play of each "for each ... this way" with a player who has none |
| "Do this once each turn" spent by a step that did nothing | card | 14 | 1 card | `clj1c` | The text "if you haven't added mana with this ability" against the words of the limit |
| Counters of one cost from several permanents | card | 18 | 1 card | `clj1d` | The singular "an artifact or creature" beside X |
| Random pairs instead of chosen ones | card | 1 | 1 card | `clj1e` | "At random" in the rules without those words in the text |
| Creatures that connive together make one discard (`resolve/mod.rs`) | interaction | 24 | 35 cards that connive, where several creatures do | mended; their order is `clj1b` | The rulings with "one at a time" |

The largest open group is the loop over players (`clj1a`).
