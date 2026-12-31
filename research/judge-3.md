How often a rule goes wrong in 48 whole games of bots as they meet at a table, duels and Two-Headed Giant among them, judged turn by turn by a reader, beside the rates of `judge-1.md` and `judge-2.md`.

The games are 73 to 120 of `cargo run -p mtg-testkit --example judge_record`: eight duels (73 to 80), eight Two-Headed Giants (81 to 88) and 32 four-seat Commander pods (89 to 120), no deck twice. One seat of each game takes one decision in six at random among the plays it is offered. `judge-3.tsv` has every judged turn: game, turn, events judged, plays drawn, findings.

**The decks are not all printed precons.** The repository holds 41 printed Commander decks, all in the pool of the first two rounds, and the cloud has no download of others. Games 73 to 86 and one seat of game 87 play printed decks; all others play decks *shaped* like a precon: the cards of one Commander product in one color identity, the lands and staples such a deck has, then what is played most, cards no judged game has shown first.

## Measure

1748 turns (the opening of each game counts as one), 37 500 events and 490 drawn plays on 330 turns. The events are counted by a script from the record, not by the readers. A fault is one cause in one game; "times" counts each turn it shows on. The intervals are 95 % and resample whole games.

| Kind | Faults | Games | Per game | Per 100 events | Times | Times per 100 events |
|---|---|---|---|---|---|---|
| Engine | 13 | 12 | 0.27 (0.15 to 0.42) | 0.035 (0.017 to 0.056) | 26 | 0.07 (0.02 to 0.13) |
| Card rules | 11 | 10 | 0.23 (0.10 to 0.38) | 0.029 (0.014 to 0.047) | 37 | 0.10 (0.02 to 0.21) |
| Interaction of two cards | 2 | 2 | 0.04 (0.00 to 0.10) | 0.005 (0.000 to 0.014) | 6 | 0.02 (0.00 to 0.05) |
| Offer | 8 | 7 | 0.17 (0.06 to 0.29) | 0.021 (0.008 to 0.038) | 18 | 0.05 (0.01 to 0.10) |
| All | 34 | 25 | 0.71 (0.50 to 0.94) | 0.091 (0.061 to 0.123) | 87 | 0.23 (0.13 to 0.36) |
| All, round two | 32 | 25 | 0.67 (0.46 to 0.90) | 0.067 (0.046 to 0.090) | 76 | 0.16 (0.10 to 0.23) |
| All, round one | 20 | 16 | 0.83 (0.54 to 1.12) | 0.075 (0.049 to 0.105) | 152 | 0.57 (0.12 to 1.29) |
| Noticed by a player | 25 | 22 | 0.52 (0.35 to 0.69) | 0.067 (0.044 to 0.093) | 73 | 0.19 (0.09 to 0.32) |
| Noticed, round two | 17 | 15 | 0.35 (0.19 to 0.52) | 0.035 (0.020 to 0.054) | 46 | 0.10 (0.04 to 0.16) |
| Noticed, round one | 6 | | 0.25 (0.08 to 0.42) | 0.023 | | |

- By kind of game: duels 6 faults (0.75 a game, 0.25 to 1.38), of which four are the free first mulligan; Two-Headed Giants 5 (0.62), three of them the shared turn or the shared blocks; pods 23 (0.72). Without the mulligan 30 faults remain, 0.62 a game (0.42 to 0.85).
- Drawn plays: 1 fault in 490, 0.2 per 100 plays: Last Chance cast at random, whose loss goes on the stack twice (game 97). The other 33 come from plays the bots chose.
- 23 games have no fault. The 34 faults have 27 causes; two show in several games: the free mulligan (four duels) and a yes that does nothing (four games).
- No mended cause of the first two rounds shows on the cards it was mended for. One kind shows again: "yes" to what can't be done, now where the means are looked for in play or in a graveyard.

## Whether the rate has fallen

Not shown. Round three is above round two by 0.04 a game (-0.27 to +0.35) and below round one by 0.12 (about -0.5 to +0.25); both intervals hold zero. Per 100 events the point is higher (0.091 beside 0.067 and 0.075) and the intervals overlap.

The rounds can't be set against each other closely, for three reasons:

- The decks are drawn otherwise. Round two took themes that strain the rules; this round takes the mix of a precon, with unseen cards first. The first favors faults, the second ordinary play, and unseen cards favor faults again.
- Sixteen of the games are of two kinds no round had. Their own causes (mulligan, shared turn) could not show before.
- The events are counted by a script here and by readers before, which moves the rates per event, not those per game.

## Agreement

- 172 claims without a verdict, 13 of them made up: the second readers reject the 13 and confirm all 159 findings. They differ on whether a player would notice in two of the 34 faults (101, 118); those count as not noticed.
- Most confirmed findings are no fault of the rules and count in no rate: 77 are words or gaps of the record, and 43 are questions that take only "no" or a right refusal with the wrong reason ("Cost" for a card short of mana). A mana ability announced as an ability resolves before anyone may act, by design.
- Four games drawn by lot (85, 108, 109, 119; 166 turns) read twice, the second time without the first notes. On the faults that count the two readers agree on every turn: Flickerform in 108, Mogg Assassin in 109, none in 85 and 119. With every offer and refusal a reader wrote down they agree on 154 turns of 166 (92.8 %, Cohen's kappa 0.68); eight of the twelve differences are the refusal "Cost" in game 119.
- All readers are the same model with the same texts, so the rates are a lower bound.

## Causes

| Cause | Kind | Seen in game | Cards that share it | State | Check that finds it without a judge |
|---|---|---|---|---|---|
| The first mulligan is free in a two-player Commander game (`format/commander.rs`, CR 103.5c) | engine | 76, 77, 79, 80 | every duel | mended | The opening of each format by number of players |
| Teammates share the turn, and "your turn", "your step" and the untap step were judged for one of them (CR 805.4) | engine | 88 (twice) | every ability on a step or a turn | mended | `mates`: a permanent under either player of a team |
| A team's blocks triggered once for each teammate (`combat.rs`) | engine | 87 | every trigger on blocks | mended | The same, in combat |
| A permanent turned over since its ability was set up is turned again (CR 701.27f) | engine | 107 | transforming permanents with a delayed or stacked turn | mended | Each "transform" resolved twice |
| A target gone makes illegal the one chosen with it (CR 608.2b) | engine | 112 | 9 cards | mended | Each target of a set removed in response |
| A mana rule until end of turn ends as its source leaves (`mana_replace.rs`) | engine | 117 | mana rules with a duration | mended | `leaves` on what outlasts the source |
| "Only once each turn" is spent by a yes that casts nothing | engine | 101 | 1 card of 32 with the words | mended | The yes to every question without the means for it (clj2b) |
| "Remove a counter from among" is paid without asking which | engine | 104 | 19 cards | open: clj3b | Each cost with two ways to pay it asks |
| The two titles of two creatures that hit the monarch are not ordered by the player, though one creature goes back to the monarch as the title leaves (`triggers/queue.rs`) | engine | 114 | 1 card (Garland, Royal Kidnapper) | mended | Two titles at once, one dealer held while another player is the monarch |
| An entering permanent is not yet of the type chosen for it (`mp6_entering.rs`, CR 614.12) | interaction | 77 | 17 cards that choose a type | mended | None |
| A card is drawn for a commander that went to the command zone | interaction | 113 | 1 card (draft) | open: clj3e | Each zone change of a commander, both answers |
| A yes that does nothing is taken | offer | 88, 101, 115, 118 | clj2b | mended on `cl-engine9` | clj2b |
| Mana with a rider only (snow, "when you spend this mana") does not pay for filter lands and Signets | offer | 102 | every such source beside 60 filters | mended | The same board with and without riders: proptest in `mana_cost.rs` |
| A first target that leaves no legal second is offered (`unmet_in_turn`) | offer | 112 | 9 cards | mended on `cl-legal` | Every offered target leads to an announcement: `offered` with two targets |
| A set of cards short of the types asked for is taken | offer | 79 | 1 card | mended | The least answer against the words |
| Dungeon of the Mad Mage is not offered | offer | 115 | every venture | open: r2da-c-e4 | The three dungeons at each first venture |
| An artifact subtype is taken for a creature type (Heartwood, Vibranium, Quest; the check adds six planeswalker types) | card | 89 | 14 cards | mended | Corpus test: each printed subtype goes with its card type |
| The loss after an extra turn uses the stack twice, and not at all without an upkeep | card | 97 | 3 cards | mended | Corpus test: no wait for a step only to wait for a step |
| "Search" without "may" asks first | card | 118 | 1 card | mended | Corpus test: a question wants a word that leaves a choice |
| A waterbend cost asked as a spell resolves can't be paid with helpers | card | 97 | the waterbend costs asked in a resolution | mended | Each helper keyword at each place a cost is paid |
| "Exactly two" takes fewer | card | 98 | 2 cards | mended | "Exactly" in a search against its least answer |
| The copy that is cast is not what "it" names | card | 100 | cards that cast a copy and go on | mended | None |
| The host is not found once a step before has moved it | card | 108 | 1 card | mended | None |
| The cards exiled with a source are looked for in play | card | 110 | 3 cards | mended | Each selector `ExiledWith` with a card in exile |
| The opponent does not choose the second target | card | 109 | 1 card | mended | "Opponent chooses target" in the text against the chooser |
| X in the cost of a mana ability is not picked by the payer | card | 83 | mana abilities with X in a tap, a sacrifice or an exile | mended | Each X of a cost asks |
| The type is asked before the look at the hand | card | 111 | 1 card | mended | The order of the words against the order of the questions |

## What the checks find

| Check | What it finds |
|---|---|
| Corpus test `clj3_subtypes`: each subtype printed on a card or token that is no creature is known as one of its card type (CR 205.3) | Heartwood on six cards, Vibranium and Quest on one each; six planeswalker types (Arzakon, Feroz, Greensleeves, Sifa, Thomil, Worzel) and the dungeon type Undercity, all taken for creature types |
| Corpus test `clj3_words`: a yes-no question wants a word in the text that leaves a choice | Last Light of Durin's Day, which the checker accepts since and which is a corpus card now |
| Corpus test `clj3_words`: no delayed trigger that waits for a step only to wait for another | Last Chance, Final Fortune, Warrior's Oath |
| Proptest in `mana_cost.rs`: a board with riders on some of its mana pays what the same board without them pays | nothing on the mended engine; not run on the engine before |
| Walk `mates`: the abilities of a permanent that wait for a step, under either player of a Two-Headed Giant team | nothing in 2093 cards on the mended engine; not run on the engine before |

`mates` hears abilities as they go on the stack. It does not see what a duration or a skipped step does for a teammate, which is where the faults of games 87 and 88 lay; the plays of `clj3_judged_games.play` hold those.

## Beside the other branches

- `cl-gate`: no conflict. It holds the mends of the eight tests that are red here: `r120_01_cards` (Matoc, Lavamancer, two hits side by side; three cases), `r282_cards` (Kaito, Bane of Nightmares), `r302_cards` (Teferi's Time Twist) and `r5513_cards` (three near misses: Karplusan Minotaur, Cuombajj Witches, Nova Pentacle).
- `cl-engine9`: conflicts in `assemble.rs` (the same condition under two names: either), `price.rs` and `pay.rs` (the waterbend cost of a resolution is mended on both branches: take `helped` and `waterbend_help` of `cl-engine9`, drop `clj3_asked` and `clj3_helpers`), `walks/main.rs` (keep `mates` and `means`), `docs/cards-backlog.md` and `docs/testing.md` (keep both). Its general mend of a yes that does nothing reaches further than `nothing_to_choose` in `may.rs`.
- `cl-same`: one conflict in `mana.rs`: its loop over `after_help` around the outcome, with `restricted: Vec::new()` in the step, and inside `Ok` the lines with `clj3_riders_paid` and the `used` handed to `split_spent`.

The walks over the mended engine: `mates`, `doubled`, `alone`, `silent`, `ways` and `logs` whole and without a finding; 28 of the 103 parts of `zones` and `offered` and 18 parts of `leaves` without a finding, the other parts not run.
