How often a rule goes wrong in 24 whole games of bots with decks people built, judged turn by turn by a reader, beside the rates of `judge-1.md`, `judge-2.md` and `judge-3.md`.

The games are 401 to 424: 16 four-seat Commander pods (401 to 416), four Two-Headed Giants (417 to 420) and four duels (421 to 424), dealt from one pile of 24 lists; no list plays twice before each has played. One seat of each game takes one decision in six at random among the plays it is offered. The lists are private and are named nowhere. `judge-4b.tsv` has every judged turn: game, turn, events judged, plays drawn, findings. The other 24 games of the round are judged apart.

**The cards.** The lists hold 1570 different cards. The engine plays all of them automatically. 43 are not confirmed: 14 are translations (Arcane Denial, Avatar's Wrath, Bonecache Overseer, Cache Grab, Clive, Ifrit's Dominant, Comet Storm, Follow the Lumarets, Guardian Project, Mirror Shield, Neyam Shai Murad, Rites of Initiation, Sovereign Okinec Ahau, Terastodon, The Sentry, Golden Guardian) and 29 are drafts no player has read (Abundance, Aetherspouts, Anoint with Affliction, Augusta, Order Returned, Auntie Ool, Cursewretch, Aurelia's Fury, Comeuppance, Cybernetica Datasmith, Eumidian Wastewaker, Improvisation Capstone, Inkshield, Liliana of the Veil, Magnanimous Magistrate, Magus Lucea Kane, Overencumbered, Quintorius, Loremaster, Ram Through, Return to Dust, Sakashima of a Thousand Faces, Sasaya, Orochi Ascendant, Shadrix Silverquill, Suspend Aggression, Swarmyard Massacre, The Creation of Avacyn, The First Tyrannic War, Ultima, Origin of Oblivion, Wedding Ring, Windgrace's Judgment, Zariel, Archduke of Avernus). No fault of the round is on one of the 43.

## Measure

833 turns (the opening of each game counts as one), 19 300 events and 195 drawn plays on 124 turns. All games end with a winner, without a panic or a refused answer. A script counts the events from the record; on two games of round three it counts 365 where that round has 373. A fault is one cause in one game; "times" counts each turn it shows on. The intervals are 95 % and resample whole games.

| Kind | Faults | Games | Per game | Per 100 events | Times | Times per 100 events |
|---|---|---|---|---|---|---|
| Engine | 5 | 5 | 0.21 (0.04 to 0.38) | 0.026 (0.006 to 0.047) | 8 | 0.04 (0.01 to 0.08) |
| Card rules | 3 | 3 | 0.13 (0.00 to 0.25) | 0.016 (0.000 to 0.033) | 3 | 0.02 (0.00 to 0.03) |
| Interaction of two cards | 1 | 1 | 0.04 (0.00 to 0.13) | 0.005 (0.000 to 0.016) | 3 | 0.02 (0.00 to 0.05) |
| Offer | 14 | 12 | 0.58 (0.33 to 0.83) | 0.073 (0.040 to 0.114) | 23 | 0.12 (0.05 to 0.21) |
| All | 23 | 17 | 0.96 (0.67 to 1.25) | 0.119 (0.082 to 0.163) | 37 | 0.19 (0.12 to 0.29) |
| All, round three | 34 | 25 | 0.71 (0.50 to 0.94) | 0.091 (0.061 to 0.123) | 87 | 0.23 (0.13 to 0.36) |
| All, round two | 32 | 25 | 0.67 (0.46 to 0.90) | 0.067 (0.046 to 0.090) | 76 | 0.16 (0.10 to 0.23) |
| All, round one | 20 | 16 | 0.83 (0.54 to 1.12) | 0.075 (0.049 to 0.105) | 152 | 0.57 (0.12 to 1.29) |
| Noticed by a player | 16 | 13 | 0.67 (0.42 to 0.96) | 0.083 (0.049 to 0.124) | 23 | 0.12 (0.06 to 0.19) |
| Noticed, round three | 25 | 22 | 0.52 (0.35 to 0.69) | 0.067 (0.044 to 0.093) | 73 | 0.19 (0.09 to 0.32) |
| Noticed, round two | 17 | 15 | 0.35 (0.19 to 0.52) | 0.035 (0.020 to 0.054) | 46 | 0.10 (0.04 to 0.16) |
| Noticed, round one | 6 | | 0.25 (0.08 to 0.42) | 0.023 | | |

- The 23 faults have 10 causes. One, the list of creature types, makes nine of them: it held words such as "The" and "Etiquette" and missed types that only tokens have. Without it 14 faults remain, 0.58 a game (0.33 to 0.83).
- One fault changes what lies on the table (tokens of the wrong color, game 405), one gives a counter too many (407), one shows hidden cards to the wrong player (408, 414). No game would have ended otherwise.
- By kind of game: pods 17 faults (1.06 a game, 0.69 to 1.44), Two-Headed Giants 3 (0.75), all of them the order of a team's triggers, duels 3 (0.75, 0.00 to 1.50).
- 7 games have no fault.

## Whether the rate has fallen

Not shown. The point is above round three by 0.25 a game (-0.12 to +0.62), above round two by 0.29 (-0.08 to +0.65) and above round one by 0.13 (about -0.4 to +0.6); each interval holds zero, so no rise is shown either. Noticed faults stand higher than in any round before: by 0.42 a game against round one (0.10 to 0.74), 0.32 against round two (0.00 to 0.64) and 0.15 against round three (-0.17 to +0.47), by the normal approximation. The first is a rise the interval shows, the second is at its edge; the list of creature types makes nine of the 16, and without it 0.29 a game remain.

What the other decks do to the comparison:

- The lists hold many cards that name a creature type. The faulty list of types is older than this round and stood in the games before, where few cards asked for it or no reader wrote it down. That one cause carries the whole difference: without it the rate is 0.12 below round three (-0.46 to +0.23). To leave out the most frequent cause of one round alone favors that round, so this is no fall either.
- People's lists repeat staples and themes, so one cause meets many games. The rounds before took cards no judged game had shown first, which spreads causes thin.
- 24 games are half a round: the intervals are wider than those of rounds two and three.
- Two causes count here as they do in the other half of the round, though round one took the like for no fault: a spell that is not offered because its mana needs an ability with a cost (Life from the Loam), and triggers of one ability about different objects put on the stack unasked. Without the two the rate is 0.83 (0.54 to 1.13).

## Agreement

- 22 claims without a verdict went to second readers: 15 findings, each cause that counts among them, and seven made up. They reject the seven and one finding (an instant "not offered" in another player's turn, which the record does not show), and confirm 14. A cause that shows in several games went to them once; words and gaps of the record did not go to them.
- Four confirmed claims count in no rate. Mirrodin's Core gave up its counter in a payment the bot laid out itself; the game's own payment spares such a counter. Soratami Mirror-Mage and an explore ask in another order than the text, with the same result. A cost says "from your graveyard" of a permanent (Selfless Glyphweaver).
- The readers differ on whether a player would notice for one fault (407); it counts as not noticed.
- Two games drawn by lot (403, 413; 72 turns) read twice, the second time without the first notes. On the faults that count they agree on 67 turns (93 %): the first reader of game 403 did not write down the triggers of Ingris Stingerquill that are put on the stack unasked on five turns. With every note a reader wrote down they agree on 60 turns (83 %, Cohen's kappa 0.59).
- All readers are the same model with the same texts, so the rates are a lower bound.

## Causes

| Cause | Kind | Seen in game | Cards that share it | State | Check that finds it without a judge |
|---|---|---|---|---|---|
| The creature types to choose from were gathered from printed type lines, joke cards among them (CR 205.3m) | offer | 401, 405, 407, 410, 412, 414, 416, 421, 423 | 104 cards that ask for a type, and "every creature type" | mended: one list in `mtg-core`, for the reader and the engine | Corpus test: the list against every legal creature, kindred card and token |
| A forage asks for one to three objects, whatever can pay (CR 701.61a) | offer | 403, 423 | 9 cards that forage | mended | The bounds of a question against its least and greatest legal answer |
| The members of a team do not order their triggers together (CR 805.7) | engine | 417, 418, 419 | every trigger of two teammates at once | open: clj4b1 (on `cl-judge4a`) | `mates` with a permanent under each teammate |
| Triggers of one ability about different objects are put on the stack unasked (CR 603.3b) | offer | 402, 403 | about 370 cards | mended on `cl-judge4a` for different players and amounts | Unit cases by what the ability reads |
| A land tapped for mana does not count as one to sacrifice to another source of the same payment (CR 601.2g) | offer | 411 | 17 cards | mended on `cl-judge4a` | Walk `floated` there |
| An Aura returned "attached to" its target enters alone, and the player is asked again (CR 303.4f) | card | 402 | 1 card | mended | The checker: "attached to" in the text against an attachment after the move |
| The controller looks at the cards another player is to look at (CR 701.62a) | card | 408, 414 | 4 cards | mended | The checker: a look by one player, a choice by another |
| An ability on the stack is read from the card and not from its changed text (CR 612.1) | interaction | 405 | 13 cards that change text, beside every trigger and activated ability with such a word | mended | None |
| "Cards leave your graveyard" triggers on the return of its own source (CR 603.6) | engine | 407 | 32 cards | mended | Each trigger on a move, with its own source as what moves |
| Storied waits for the state-based actions (ruling: the story comes before the permanent leaves) | engine | 404 | 8 cards | mended, as ascend | A designation held in the middle of a resolution |

Beside these, most notes are words: a label in an order question was cut at the comma of a card's name ("The Blade Reforged attacks, ..."), seen in several games and mended; an ability of a keyword or of another permanent shows an empty line (clj4b2); a refusal counts mana that can't pay (clj4c on `cl-judge4a`).

## What the checks find

| Check | What it finds |
|---|---|
| Corpus test `clj4b_creature_types`: the types to choose from against every legal creature, kindred card and token | nothing on the new list; the old one fails |
| Shape `attached_late` of the checker | Gryff's Boon |
| Shape `looks_for_another` of the checker | Unwanted Remake, Fear of Impostors, Unidentified Hovership, Explore the Vastlands |
| Plays of `clj4b_judged_games.play` and unit tests of the four engine causes | each mended cause fails on the engine before |

## Beside `cl-judge4a`

- The recorder and the words of a trigger in an order question (`named.rs`, `effect_words`) are that branch's, word for word.
- The list of creature types (`mtg-core`, `CREATURE_TYPES`, the 377 types of Scryfall's catalog) is the same on both branches.
- `triggers/queue.rs` differs in `named`: here it is `mtg_cards::named`, which closes clj4g there. The order of triggers about different players or amounts is that branch's alone.
