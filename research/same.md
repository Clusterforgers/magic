Games that must end alike, played twice and compared: the relations, what each found, what it costs, and which mended faults it sees when they are put back.

The walks are `same.rs` and `twins.rs` of `mtg-testkit/tests/walks` (`docs/testing.md`, Card walks). Every answer of the first game is given in the second in the names of the second; after each answer the events, the question and, at set points, the table are compared.

## Relations in the repository

| Relation | Rule | Compared | Exceptions, written into the relation |
|---|---|---|---|
| `needless` | a permission to spend mana as any color changes nothing while every land gives any color (CR 609.4b) | events without the payment, kinds of questions, what is offered | the first mana or mana ability of another color ends the comparison (609.4b); cards that count the colors spent are left out, since the engine picks the lands |
| `copied` | a permanent put into play and a token that is its copy do the same (CR 111.10, 707.2) | events, kinds of questions, the table | a token that left stays gone (111.7, 111.8); texts about tokens; a permanent that is a copy of something else by then (707.2); numbers of effects and timestamps |
| `phased` | a permanent that phases in as the untap step begins acts as one that phased in just before (CR 502.1, 702.26) | the table at the upkeep, then events, questions and table | phasing of its own (702.26a) and triggers on phasing in, which come in another step; a field that differs after the turn between; a skipped step (614.10) |
| turned games | whole games of four bots with the seats and the starting player one place further round (CR 101.4, 103.1) | every event and question in the names of the seats | chance (701.9b, 701.24a), the order of the same trigger twice (603.3b), triggers limited a turn (603.2h), copies of a spell (707.10) |

## Measures

| Relation | Games over the pool | Causes found | False alarms, each now an exception | Time for the pool | Put back, seen of 16 |
|---|---|---|---|---|---|
| `needless` | 38,952 (2.2 million answers) | 2 | rewound announcements, cards that count colors | 26 min CPU | 1 (`any_mana`: 7 of 40 cards) |
| `copied` | 13,978 (0.9 million) | 3 | the graveyard after it left, tokens in the text, order of effects | 8 min CPU | 0 |
| `phased` | 12,806 (1.5 million) | 2 | phasing of its own, a field that differs, skipped steps | 16 min CPU | 1 (`phased`: 17 of 40 cards) |
| turned games | 192 at 4 a part | 2 | random order, borrowed abilities, a trigger twice | 3.5 min CPU | 0 |

- The faults put back are causes of `judge-1.md` and `judge-2.md`: attackers that died, phased permanents, triggers before the draw, cards of a player who left, casts from a graveyard, copies judged, clash, shields, mana as any color, connive, the end of the turn, tallies, "you may", putting counters, land tokens and delayed triggers. Each relation of cards plays the first 40 cards that use the cause, with and without the fault; the turned games play 24 games a fault from the same cards. The counts are of the relations before their last exceptions.
- Fourteen of the 16 faults stay unseen: they go wrong in the same way in both games. A comparison of two games of one engine finds only what depends on where a thing comes from, whose turn it is or how it is paid. The judges stay the way to find the rest.
- No relation has a finding left over the whole pool. A quarter of it, the gate's slice, takes under two minutes on eight cores.
- `ways` sees two more of the 16, casts from a graveyard and cards that left the game.

## Causes found, all mended with a play that failed first (`same_games.play`)

| Cause | By | Cards |
|---|---|---|
| "Doesn't untap during its next untap step" is used up by the step a phased permanent waits out (CR 611.2b, 702.26f) | `phased` | Lead Golem and all with such an effect |
| What phases in as the untap step begins counts in that step (CR 502.1, 502.3) | `phased` | Smoke, Static Orb and all untap limits; Bewitching Leechcraft |
| A token copy of a battle enters with defense counters (CR 310.4b) | `copied` | 23 cards that copy any permanent: Flash Photography, Replication Technique, Doppelgang, Mythos of Illuna, See Double |
| A creature changed alone keeps the power of the hone counters on its Equipment (CR 613.4c) | `copied`, by the check of the layers | Sting, Bilbo's Sword; Dwalin, Weaponmaster |
| A token of a land of the chosen type is asked for the type and the life (CR 305.7, 614.12) | `copied` | Multiversal Passage |
| Creatures that convoke pay no color they lack when mana may be spent as any color (CR 609.4b, 702.51a) | `needless` | every spell with convoke beside Chromatic Orrery and its like |
| A player who assists pays generic mana only, under the same permission (CR 702.132a) | `needless` | The Crowd Goes Wild and every spell with assist |
| A repeated step takes the players in turn order (CR 101.4) | turned games | Killing Wave and 11 more |
| Players whose permanents leave together are asked in turn order which replacement comes first (CR 101.4, 616.1) | turned games | two of Ravenloft Adventurer and any two replacements of one death |

The draft of Killing Wave asked each controller for an X of their own as they paid; it takes the X of the spell now.

## Relations tried and left out

| Relation | Why |
|---|---|
| hands and field laid the other way round (CR 400.5) | 192 games, no fault, sees none of the 16; alarms where the engine picks one of two equal things |
| a game taken up from its log | 480 games, no difference; `fuzz` replays logs already |
| the seats turned for each card alone | only alarms; whole games see more |
| a permanent stolen and given back | 16 differences, all by rule: Auras fall off (704.5m), triggers on a change of control |
| an ability granted instead of printed | over 40, all by rule: a copy lacks what an effect granted (707.2), ascend and start your engines act by being there |
| a card without text beside the game | 219 in 10 parts: another possible blocker or target changes the bots' answers |
| a player more who has left | 4, all by rule: cards that count the players who lost |
| the same step written as two effects | 2 in one part, both alarms |
| a card that arrives by an effect or by hand | no difference, sees none |
| the log turned off | the engine has no such switch: its state is the fold of its log |
