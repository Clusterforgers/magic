What the stack stops level "My own only if I can respond" takes away, what the table no longer asks at another player's spell, and that no moment is lost by either.

## How it is measured

Sixty bot games (twelve each of four-seat Commander with precons, decks that players built, a duel, Two-Headed Giant and a boss fight; seeds 1 to 12) through the server's own windows (`running/interruptions.rs`; `docs/ui-measure.md`, Interruptions). A turn is the turn of any seat, and a number is that of all seats together. Intervals are 95 % and resample whole games.

## The level on beside off

On the server, the same seeds with every seat at "Every spell and ability" and with every seat at "My own only if I can respond", each twice; the two runs of a level give the same numbers. In 100 turns:

| | Off (1,733 turns) | On (1,752 turns) | Difference |
| --- | --- | --- | --- |
| Stops at one's own object | 93.6 (78.0 to 110.4) | 55.0 (42.2 to 69.9) | -38.6 (-50.8 to -28.1) |
| All stops | 565.8 (488.3 to 654.1) | 521.7 (453.8 to 592.8) | -44.2 (-84.2 to -14.6) |
| All questions, each at least one press | 906.0 (800.4 to 1024.5) | 862.9 (769.5 to 965.9) | -43.1 (-92.2 to -4.3) |

**Moments lost**: with everything asked a seed plays one game under both rules. Of 1,597 stops at an own object the level leaves out 599 (38 %), and a bot acted at none of them. It acted at none of the 998 that are kept either, so the bots prove little: what is left out rests on the rules of the cards (`own_answers.rs`) and its tests.

What is kept is mostly doubt: an object that counts or changes the table, an outlet or protection while one's own creature could be hit, and a trigger that hears a spell.

### In the browser

Three games with fixed seeds (`commander-1400`, `giant-844`, `duel-390`), six minutes each, played twice at each level (`web/bench/evening.mjs --stack-stops Answerable`), 163 turns off and 162 on. In 100 turns, for the one player:

| | Off | On |
| --- | --- | --- |
| Stops at one's own object, one press each | 12.3 (9.0 to 16.5) | 8.6 (4.0 to 15.9) |
| Seconds at those | 17.7 (12.9 to 23.8) | 12.7 (5.9 to 23.5) |
| All stops | 163.2 | 148.1 |
| Presses at stops and questions | 233.6 | 232.2 |

The intervals overlap: three seeds prove no difference by themselves. The sixty games above do.

## Another player's spell

The most frequent stop that has no use is the one at another player's object (119 in 100 turns; readers wanted none of fourteen). Among its causes, one loses nothing by a rule every player can read: the seat's only answers bring it cards or matter in combat alone, and the object

- handles its controller's own cards (a scry, a draw, a search), whose outcome is hidden and was therefore asked at, or
- stands in an upkeep, a draw step or an end step, where an ability for combat does nothing yet or nothing more.

The same sixty games with everything asked (1,761 turns), in 100 turns:

| | Before | After | Less |
| --- | --- | --- | --- |
| Stops at another player's object with something to do | 119.0 (86.9 to 158.8) | 116.0 (83.7 to 154.9) | 3.0 (1.5 to 4.7) |

It holds back 52 stops, and a bot acted at none of them.

## What is left

- An ability for combat that costs a card of the hand (Key to the City, Ghostly Pilferer: 85 stops in five games) stays a question: the discard may be what its player wants.
- A counter put on a land to store mana (Crucible of the Spirit Dragon) stays a question at another player's object.
