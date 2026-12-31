What stops a player in whole games, how often, whether they used it, what is mended by its cause, and what the owner may decide.

## How it is measured

- **In the browser**: the evening of `docs/ui-measure.md`, twelve games with fixed seeds: four-seat Commander with precons, duels, Two-Headed Giant and a boss fight, each at 1400x900, 390x844 and 844x390. `web/bench/evening/interruptions.mjs` counts them. The player is a script that passes most stops, so its presses and seconds are a floor.
- **On the server**: 48 games of Normal bots (twelve of each kind, 41 printed precons, at most 40 turns) through the server's own windows (`running/interruptions.rs`). Each stop tells what the seat could do and whether it acted; each question tells how many different tables up to 17 answers lead to.
- **Moments lost**: 24 of those games in Full Control, where everything is asked, with a mark wherever the table would have answered.
- **Readers**: three readers who play Magic judged 56 stops of the recorded games without knowing what was asked of them: how often would a player want this one (0 never, 1 under one in 20, 2 sometimes, 3 often)?

All intervals are 95 % and resample whole games. A turn is the turn of any seat; browser numbers are those of one player, server numbers those of all seats together.

## What stops a player

### The same games, question by question

Forty-eight games in Full Control (1,242 turns, 58,795 questions) are played alike under the old and the new rules, so each question is compared with itself. In 100 turns:

|                                               | Before                 | After                 | Less                |
| --------------------------------------------- | ---------------------- | --------------------- | ------------------- |
| Payments asked                                | 142.6 (127.9 to 159.1) | 112.3 (99.3 to 127.3) | 30.3 (25.6 to 35.0) |
| Of them, every answer leads to the same table | 53.3 (47.2 to 60.3)    | 23.0 (19.3 to 27.2)   | 30.3 (25.8 to 35.3) |

This is the number to trust: outside Full Control one question less changes what the bots draw from their random numbers, and the games go apart.

### Games as people set them up

Bots, 44 games of each (the four games of seed 8 are left out on both sides, since `giant-8` stops in a debug build, see What is left), in 100 turns:

| Kind                             | Before                   | After                    |
| -------------------------------- | ------------------------ | ------------------------ |
| All stops and questions          | 1088.9 (946.1 to 1244.2) | 1051.4 (903.5 to 1202.3) |
| stop: own Main1                  | 311.1 (276.1 to 350.8)   | 313.9 (279.7 to 352.3)   |
| stop: another's on the stack     | 176.8 (125.2 to 230.5)   | 159.0 (107.7 to 210.4)   |
| pay-mana                         | 130.2 (114.5 to 147.6)   | 104.1 (90.0 to 120.2)    |
| stop: own on the stack           | 87.7 (74.2 to 103.9)     | 91.6 (76.9 to 108.3)     |
| declare-attackers                | 68.3 (60.0 to 77.4)      | 67.6 (59.6 to 76.4)      |
| choose-targets                   | 59.4 (48.5 to 71.0)      | 59.2 (49.0 to 69.4)      |
| yes-no                           | 47.9 (40.0 to 56.2)      | 46.0 (38.1 to 55.5)      |
| choose-cards                     | 45.0 (35.8 to 56.2)      | 52.1 (38.8 to 71.0)      |
| stop: own Main2                  | 30.2 (25.4 to 35.1)      | 29.8 (24.6 to 35.3)      |
| declare-blockers                 | 25.1 (21.6 to 28.9)      | 25.0 (21.3 to 28.7)      |
| mulligan                         | 17.1 (14.8 to 19.5)      | 17.1 (14.9 to 19.7)      |
| stop: own DeclareBlockers        | 14.9 (11.5 to 19.0)      | 14.1 (10.8 to 18.0)      |
| stop: own DeclareAttackers       | 14.3 (11.1 to 18.2)      | 13.6 (10.5 to 17.4)      |
| order-triggers                   | 12.5 (9.0 to 16.7)       | 12.7 (8.9 to 17.5)       |
| choose-option                    | 9.6 (6.3 to 14.2)        | 9.3 (6.7 to 12.4)        |
| stop: another's DeclareBlockers  | 8.4 (5.4 to 11.4)        | 7.6 (5.1 to 10.3)        |
| stop: another's DeclareAttackers | 6.1 (4.2 to 8.5)         | 5.9 (3.9 to 8.2)         |
| choose-number                    | 4.7 (3.2 to 6.2)         | 4.1 (2.9 to 5.4)         |

### In the browser

Twelve games of each, 306 and 316 turns. The games go apart: a player who cast 11 spells before cast 32 after, in the same seat of the same table. **These games show no fewer interruptions**; the totals below overlap.

| A turn                     | Before               | After                 |
| -------------------------- | -------------------- | --------------------- |
| Interruptions              | 3.33 (2.63 to 4.12)  | 4.03 (2.81 to 5.16)   |
| Of them stops              | 2.30 (1.79 to 2.83)  | 2.71 (1.95 to 3.43)   |
| Presses                    | 3.69 (2.87 to 4.61)  | 4.28 (3.01 to 5.42)   |
| Seconds at questions       | 5.57 (4.32 to 7.05)  | 8.90 (6.48 to 10.96)  |
| Seconds waiting for others | 9.11 (6.36 to 12.20) | 10.93 (7.57 to 14.38) |

The seconds are not comparable: compilers ran beside the second evening, which also ran before two lands like Mutavault were told apart. Where the two games of a pair went alike, the questions are the same or fewer: 65 and 61 (`boss-1400`), 41 and 40 (`boss-844`), 171 and 171, 53 and 53, 31 and 31 (the duels).

A reveal, a die or a coin stood for 6.0 s in the middle of the cases before and 3.5 s after, at the longest 11.9 s and 5.9 s. The time one stands over a question did not fall: 0.15 s (0.05 to 0.32) a turn before, 0.16 s (0.05 to 0.30) after.

Every kind in 100 turns, with the seconds it costs:

| Kind                                 | Before                 | Seconds                 | After                  | Seconds                  |
| ------------------------------------ | ---------------------- | ----------------------- | ---------------------- | ------------------------ |
| The page moves by itself             | 198.7 (136.9 to 266.5) | 0.0 (0.0 to 0.0)        | 258.9 (169.0 to 360.1) | 0.0 (0.0 to 0.0)         |
| Wait: the others play                | 141.5 (108.4 to 181.6) | 910.9 (636.2 to 1220.0) | 164.9 (120.1 to 218.7) | 1093.4 (756.7 to 1438.0) |
| Stop: your first main phase          | 88.2 (69.8 to 109.8)   | 118.3 (92.0 to 149.4)   | 98.4 (77.8 to 118.9)   | 191.9 (158.1 to 226.4)   |
| Stop: another's on the stack         | 48.4 (25.8 to 69.1)    | 52.0 (25.6 to 77.4)     | 54.1 (27.7 to 84.0)    | 73.5 (39.3 to 103.5)     |
| Covers a question: fx-spotlight      | 48.0 (23.4 to 76.4)    | 33.7 (17.5 to 50.4)     | 38.9 (23.6 to 56.6)    | 18.9 (5.4 to 34.0)       |
| Stop: your second main phase         | 38.9 (31.5 to 46.6)    | 50.2 (41.1 to 60.1)     | 41.8 (35.2 to 49.4)    | 74.4 (64.3 to 86.3)      |
| Stop: your own on the stack          | 28.1 (16.3 to 41.7)    | 39.1 (22.4 to 57.8)     | 50.9 (25.0 to 72.5)    | 89.1 (45.9 to 123.6)     |
| Question: PayMana                    | 24.8 (16.5 to 34.5)    | 39.3 (26.4 to 54.2)     | 29.4 (14.3 to 43.1)    | 64.0 (33.6 to 91.8)      |
| A list scrolls by itself             | 23.2 (2.4 to 54.4)     | 0.0 (0.0 to 0.0)        | 32.6 (6.2 to 66.1)     | 0.0 (0.0 to 0.0)         |
| Question: YesNo                      | 17.6 (4.2 to 37.8)     | 39.1 (8.9 to 85.0)      | 24.1 (6.7 to 48.1)     | 61.7 (17.9 to 122.3)     |
| Question: DeclareAttackers           | 16.3 (13.7 to 19.3)    | 55.6 (47.2 to 64.5)     | 16.5 (12.3 to 20.8)    | 69.5 (53.4 to 85.6)      |
| Stop: your combat                    | 14.4 (10.6 to 18.7)    | 18.0 (13.9 to 22.0)     | 14.2 (11.3 to 17.6)    | 26.2 (21.3 to 31.1)      |
| Question: ChooseTargets              | 12.7 (9.4 to 16.9)     | 34.9 (24.8 to 46.6)     | 16.1 (11.5 to 21.0)    | 54.4 (38.4 to 69.3)      |
| Stop: another's combat               | 11.1 (1.4 to 24.0)     | 13.2 (1.5 to 29.0)      | 10.4 (1.6 to 23.1)     | 18.1 (2.5 to 40.8)       |
| Question: DeclareBlockers            | 8.5 (5.5 to 12.2)      | 32.6 (20.0 to 48.9)     | 6.3 (3.6 to 9.4)       | 29.9 (16.3 to 46.5)      |
| Covers a question: moment            | 8.5 (3.0 to 17.2)      | 14.7 (4.6 to 32.4)      | 7.6 (2.1 to 14.5)      | 16.0 (5.3 to 29.9)       |
| Question: ChooseCards                | 6.5 (2.4 to 11.0)      | 18.6 (6.7 to 31.7)      | 16.5 (3.8 to 32.6)     | 57.0 (14.6 to 109.9)     |
| Covers a question: table-notices     | 5.9 (0.0 to 14.4)      | 7.1 (0.0 to 17.1)       | 5.1 (0.0 to 11.7)      | 7.9 (0.0 to 18.0)        |
| Question: Mulligan                   | 4.9 (3.8 to 6.5)       | 15.7 (12.7 to 19.8)     | 4.7 (3.7 to 6.4)       | 20.7 (17.1 to 26.3)      |
| Wait: the table answers a press      | 4.6 (0.3 to 10.8)      | 3.7 (0.2 to 9.1)        | 7.3 (4.3 to 10.3)      | 5.1 (2.6 to 7.9)         |
| Question: Scry                       | 3.9 (0.6 to 9.0)       | 9.0 (1.3 to 20.6)       | 6.3 (1.6 to 11.7)      | 18.1 (5.1 to 32.8)       |
| Question: ChooseOption               | 3.3 (1.1 to 5.7)       | 9.0 (3.1 to 15.5)       | 5.4 (1.5 to 10.0)      | 16.5 (5.4 to 29.4)       |
| Question: ChooseMode                 | 2.3 (0.6 to 4.3)       | 6.4 (1.9 to 12.1)       | 2.2 (0.9 to 3.9)       | 7.7 (3.2 to 13.1)        |
| Focus moves by itself                | 2.0 (0.0 to 5.1)       | 0.0 (0.0 to 0.0)        | 0.9 (0.0 to 2.0)       | 0.0 (0.0 to 0.0)         |
| Covers a question: card-box          | 1.3 (0.0 to 3.3)       | 1.9 (0.0 to 4.9)        | 1.9 (0.0 to 3.7)       | 3.5 (0.0 to 7.0)         |
| Question: AssignDamage               | 1.0 (0.0 to 2.5)       | 2.3 (0.0 to 5.9)        | 1.9 (0.4 to 3.7)       | 5.7 (1.1 to 11.4)        |
| Question: OrderTriggers              | 1.0 (0.0 to 2.5)       | 2.4 (0.0 to 5.8)        | 2.5 (0.4 to 5.3)       | 7.7 (1.6 to 14.7)        |
| Covers a question: fall-banner       | 0.7 (0.0 to 2.1)       | 0.7 (0.0 to 2.4)        | 0.9 (0.0 to 3.2)       | 0.9 (0.0 to 3.1)         |
| Covers a question: phase-banner      | 0.7 (0.0 to 2.2)       | 0.3 (0.0 to 0.9)        | 0.6 (0.0 to 2.2)       | 0.2 (0.0 to 0.8)         |
| Stop: another step of another's turn | 0.7 (0.0 to 2.3)       | 0.7 (0.0 to 2.5)        | 0.6 (0.0 to 2.3)       | 1.1 (0.0 to 3.9)         |
| Question: Discard                    | 0.3 (0.0 to 1.1)       | 0.9 (0.0 to 3.0)        | 0.6 (0.0 to 1.4)       | 2.1 (0.0 to 4.7)         |

## Which of them are needless

Three readers scored each stop; the middle score of the three decides. They agree on the same side of "sometimes" in 77 %, 82 % and 95 % of the stops, pair by pair.

| Stop                                 | Shown | Never wanted | Rarely | Sometimes or often | Acted on by the bots |
| ------------------------------------ | ----- | ------------ | ------ | ------------------ | -------------------- |
| Your own object on the stack         | 14    | 10           | 2      | 2                  | 0 of 1,208           |
| Another player's object on the stack | 14    | 13           | 1      | 0                  | 83 of 2,468          |
| Your own attackers declared          | 7     | 4            | 1      | 2                  | 0 of 189             |
| Your own creatures blocked           | 7     | 6            | 0      | 1                  | 21 of 198            |
| Another player's combat              | 7     | 4            | 2      | 1                  | 16 of 196            |
| Your second main phase               | 7     | 1            | 4      | 2                  | 102 of 409           |

A bot that never acts at a stop is no proof that a person would not: the readers want two of the fourteen stops at an own spell (Rootha copies it, a Guildmage makes a creature larger before Overwhelming Stampede counts it).

A payment whose answers all lead to the same table is needless without a reader: 624 of 1,723.

## What is mended

| Cause                                                                                                                                                      | Mend                                                                                                                                                                                                                                                                   | Where                                |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ |
| A payment was asked although it could be made in one way, as soon as an artifact, a land for two mana, a land with another use or a Signet took part       | It is made at once when exactly one set of lands and mere artifacts pays and what is left over is the same mana. Creatures, sacrifices, life, floating mana and a land that pays for its own ability stay a question; so do two Mutavaults of which one came this turn | `mana_sole.rs`                       |
| A stop came for an ability that would do nothing: a counter or a bonus for "each" of a set that is empty (Oran-Rief, the Vastwood and about 26 more cards) | It is no reason to stop. The seat waits as every seat waits, so nobody sees why                                                                                                                                                                                        | `draw_answers.rs`, both `windows.rs` |
| A reveal, a die or a coin stood over the table for up to 12 s while its viewer played on                                                                   | The next answer, or a press on a board, ends it once it has stood 2 s                                                                                                                                                                                                  | `moment/store.ts`                    |
| On a phone on its side a reveal covered the words of the question                                                                                          | It leaves the controls free                                                                                                                                                                                                                                            | `GameTable.tsx`                      |

## Moments lost

Counted in the 48 games in Full Control, where every moment is offered:

| Mend                            | Answered by the table now and not before | Moments acted on among them            |
| ------------------------------- | ---------------------------------------- | -------------------------------------- |
| Payments in one way             | 376                                      | 0: all their answers lead to one table |
| Abilities that would do nothing | 32                                       | 0                                      |

The table already held back stops whose only answer is a draw that can wait (`docs/server.md`); it does so 127 times here and the bots drew at four of them. That rule is as it was.

## What the owner may decide

The default asks at everything on the stack (`stack_stops`: all). These are the stops another default would leave out, in 100 turns of the 48 games; nothing of it is built.

| A seat is not asked at                                                                                      | Stops in 100 turns            | Acted there | What the readers say                                                                                                       |
| ----------------------------------------------------------------------------------------------------------- | ----------------------------- | ----------- | -------------------------------------------------------------------------------------------------------------------------- |
| Its own object on the stack                                                                                 | 97.7 (80.6 to 117.7) of 701.8 | 0 of 1,208  | Two of fourteen are wanted, so leaving all of them out loses moments                                                       |
| Its own object, unless something it could play or activate now can aim at a spell or ability, or copies one | 92.2 (76.3 to 109.9)          | 0 of 1,141  | Keeps Rootha's copy, and loses the Guildmage that makes a creature larger in response to its owner's Overwhelming Stampede |
| Another player's object in its own main phase                                                               | 80.4 (46.5 to 116.9)          | 7 of 994    | Not advised: they acted there                                                                                              |
| Its own attack, once declared                                                                               | 15.3 (12.0 to 19.0)           | 0 of 189    | Two of seven are wanted (Key to the City). Not advised                                                                     |

Proposal: a third choice beside "all" and "none", **when I could answer it**, which is the second row, offered in the stops menu and not made the default. It takes about 13 % of all stops away. The rare moment it loses is why it is the player's own choice; Full Control gives that moment back for one spell (us80a).

## Waits and movement

- A question stands on the screen 14 ms after it arrives in the middle of the cases, 60 ms in 95 of 100, 208 ms at the longest. No animation holds a question back.
- The table answers a press in 30 ms in the middle of the cases, 129 ms in 95 of 100. The longest is 2.0 s, on a machine busy with four games.
- After a press in the own turn the next question comes last where bots think or seats wait one after another. Beyond the longest of the seats, waiting one after another takes 160 s in 100 turns of a four-seat game, 270 s in Two-Headed Giant, 102 s with a boss and nothing in a duel. Letting them wait side by side changes what the pace tells, so it is an item of its own (us80b).
- At 844x390 the hand moves to its middle again after a draw and the controls grow upwards; the pass button keeps its place. On wide screens the log follows its newest line. The focus moves by itself twice in 100 turns.

## What is left

- us80a to us80d: the choice above, seats that wait side by side, payments with a painland, abilities that matter only in a later combat.
- us80e: in game `giant-8` the layers keep Carrion Grub's old power after a draw; a debug build stops there, a release build has no such check and would show the old number until the next change.
- us80f: at 390 px a chosen card of a nine-card hand rises over the strip of the next one. A person can press lower down; the scripted player could not and got stuck once.
- Payments that tap a creature, sacrifice something or cost life stay a question, also when nothing else pays.
