Which questions of a whole game are needless, which of them the game answers now, what that saves and that no moment is lost by it.

## How it is measured

- **Every question**: bot games of five kinds of table (four-seat Commander with precons, four seats with decks that players built, a duel, Two-Headed Giant, a boss fight) through the server's own windows (`running/interruptions.rs`; `docs/ui-measure.md`, Interruptions).
- **The same games twice**: in Full Control everything is asked, so a seed plays the same game under both rules and each question is compared with itself.
- **Moments lost**: for a payment, whether any card of the player's hand, board or library that some other payment would still have left them able to pay is out of reach after the one that was made. For a stop, whether what the seat could do there can still be done when it is asked next, and whether the bot acted at it.
- **In the browser**: evenings with fixed seeds (`web/bench/evening.mjs`), each version twice, with nothing beside them.

All intervals are 95 % and resample whole games. A turn is the turn of any seat; browser numbers are those of one player, server numbers those of all seats.

## Every question by its kind

Sixty games (twelve of each kind, seeds 1 to 12, 1,701 turns) with everything asked:

| Question | In 100 turns | Differ |
| --- | --- | --- |
| pay-mana | 165.7 (152.3 to 182.5) | 1342 of 2818 |
| choose-targets | 66.3 (58.4 to 74.5) | 845 of 1127 |
| declare-attackers | 63.3 (57.4 to 69.7) | 1006 of 1076 |
| yes-no | 52.3 (43.1 to 61.9) | 713 of 889 |
| choose-cards | 43.4 (31.9 to 60.9) | 674 of 739 |
| declare-blockers | 23.2 (19.8 to 27.0) | 1 of 395 |
| mulligan | 15.6 (14.0 to 17.4) | 265 of 265 |
| order-triggers | 13.2 (9.2 to 18.0) | 3 of 224 |
| choose-option | 10.4 (8.1 to 13.1) | 66 of 177 |
| discard | 4.1 (2.7 to 5.6) | 70 of 70 |
| scry | 3.8 (2.8 to 5.0) | 16 of 65 |
| choose-mode | 3.4 (2.2 to 4.8) | 52 of 58 |
| choose-number | 3.2 (2.1 to 4.3) | 50 of 54 |
| assign-damage | 3.0 (1.8 to 4.3) | 46 of 51 |
| choose-costs | 1.8 (1.2 to 2.6) | 11 of 31 |
| order-cards | 1.1 (0.4 to 1.9) | 0 of 19 |
| bottom-cards | 1.0 (0.6 to 1.5) | 17 of 17 |

A question "differs" when its first answers lead to different tables in the eyes of the player. What a block, an order or a number does shows only later, so the row says nothing of blocks, orders of triggers, orders of cards and numbers.

## What the game answers now

The same sixty games under both rules, in 100 turns:

| | Before | After | Less |
| --- | --- | --- | --- |
| Payments asked | 96.4 (84.9 to 110.1) | 74.3 (63.6 to 85.9) | 22.1 (17.9 to 26.9) |
| of them commander | 73.2 (65.7 to 81.5) | 57.1 (49.5 to 65.4) | 16.0 (11.2 to 21.0) |
| built decks | 61.3 (53.0 to 70.1) | 47.9 (39.1 to 55.9) | 13.5 (8.7 to 19.0) |
| duel | 95.6 (78.1 to 111.6) | 72.2 (50.2 to 93.1) | 23.4 (12.8 to 35.5) |
| Two-Headed Giant | 164.5 (137.4 to 196.3) | 128.2 (96.9 to 164.6) | 36.3 (22.0 to 50.2) |
| boss | 136.8 (104.8 to 172.2) | 102.9 (70.4 to 142.4) | 33.9 (21.3 to 45.2) |
| Stops at another player's object | 125.5 (91.3 to 167.6) | 123.2 (90.9 to 164.8) | 2.4 (0.5 to 5.0) |
| Payments made that put a card out of reach | | 0 of 376 | |
| Stops held back at which the bot acted | | 1 of 40 | |

- **Payments** (`mana_best.rs`): where one payment leaves untapped whatever any other would leave, it is made. It is judged from the sources and the cost, which every player sees, because a payment that is asked takes time the others notice. The payment stands under Undo, and "Always show the payment" asks each one beforehand.
- **Stops at another player's object** (`draw_answers.rs`): an ability that only brings its player cards waits, as a draw did before: a land fetched tapped, a scry, a look at the top of the library; and an ability that would do nothing because its number is not reached. The seat then waits a dwell like every other seat. It is asked at the end step before its own turn, whatever it holds, while it could still fetch or look: the land and the source untap at once. That question is new and the table above does not count it.
- A pass given ahead can be taken back until it takes effect.

## What stays a question, and why

| Question | Why |
| --- | --- |
| A payment after which two lands could each do something the other does not | The answer may matter for a card in hand. In 1,181 of the 1,263 that are left (94 %) nothing in the hand, on the board or in the library tells the two apart, but only the player's own cards say so, and the table would show by its pace that they do |
| A payment with a creature, a Treasure, life or mana in the pool | What is given up is worth more than mana |
| A stop for a card to cycle | It is worth most at the end of the turn before one's own, and a stop kept for it there would show the hand |
| A stop at one's own spell | A response may be worth it. "My own only if I can respond" leaves out those with none ([own-stops.md](own-stops.md)) |
| The order of triggers | A player who responds between two of them finds the one that is done. "Order my triggers by timestamp" answers it beforehand |
| One target or one card that is legal | The press says that the player saw it, and a hidden zone may be the reason |

The one stop held back at which a bot acted is a Burnished Hart, whose two lands can be fetched just as well after the spell it answered.

## Evenings in the browser

Six games with fixed seeds (`commander-1400`, `commander-390`, `giant-1400`, `giant-844`, `boss-1400`, `duel-390`), six minutes each, played twice with each version in the order after, before, before, after, with nothing beside them; 297 turns before and 300 after. In 100 turns, for the one player:

| | Before | After | Less |
| --- | --- | --- | --- |
| Stops | 188.2 (159.0 to 228.3) | 191.0 (150.4 to 242.9) | -2.8 (-16.2 to 9.9) |
| of them at another player's object | 39.7 (23.6 to 51.0) | 35.3 (19.7 to 48.8) | 4.4 (-6.1 to 13.9) |
| Presses at those | 40.1 (23.3 to 51.3) | 29.7 (16.1 to 43.8) | 10.4 (-1.8 to 20.9) |
| Payments asked | 10.8 (4.3 to 19.5) | 9.0 (4.0 to 16.8) | 1.8 (-0.4 to 3.6) |
| Every press | 276.1 (227.2 to 343.9) | 276.7 (216.4 to 350.2) | -0.6 (-16.6 to 14.0) |

No row is a difference that six games can prove: the two versions leave each other's game after the first question that one of them does not ask, and stops and presses in all stay as they were. Most of what is left are a player's own main phases (about 118 stops), their own objects (18) and attacks, none of which this changes. The evenings play the version that also let a card to cycle wait and did not yet ask before one's own turn.

