What the choice "Skip stops with nothing new to do" spares, where the next useful moment comes after a stop that was not used, and which plays it asks a player to announce.

## How it is measured

Sixty bot games (twelve each of four-seat Commander with precons, decks that players built, a duel, Two-Headed Giant and a boss fight; seeds 1 to 12) through the server's own windows (`running/interruptions.rs`; `docs/ui-measure.md`, Interruptions). Every seat holds the lasting stops an account starts with: the own declare attackers step and the own second main phase. A turn is the turn of any seat, a number is that of all seats together in 100 turns, and intervals are 95 % and resample whole games.

## The stops nobody uses

| | Stops | Not used | Spared by the choice |
| --- | --- | --- | --- |
| Commander, precons | 594.4 (545.4 to 641.7) | 360.9 (322.1 to 398.5) | 141.1 (130.3 to 151.7) |
| Commander, built decks | 507.0 (452.5 to 573.5) | 302.3 (256.3 to 360.3) | 163.8 (146.9 to 183.2) |
| Duel | 698.4 (543.1 to 835.4) | 443.9 (314.9 to 556.3) | 122.0 (102.1 to 145.1) |
| Two-Headed Giant | 1393.6 (1238.0 to 1555.7) | 923.6 (800.4 to 1055.9) | 297.3 (256.9 to 340.9) |
| Boss fight | 1005.8 (825.4 to 1188.4) | 658.9 (502.6 to 813.3) | 212.9 (187.3 to 246.4) |
| All | 753.6 (665.7 to 839.9) | 476.6 (410.0 to 539.7) | 176.5 (161.0 to 193.1) |

- The own second main phase with an empty stack is the largest single place: 2,018 stops in 1,629 turns. In 1,593 of them (79 %) the seat can do nothing at all, and it used 103 (5 %).
- After a lasting stop nobody used, the next useful moment is the seat's own next first main phase in three of four cases (2,592 of 3,370). In 130 (4 %) it is the second main phase of the same turn, in 47 a block of the same turn.

## The choice on beside off

The same seeds with the choice on for every seat (1,600 turns beside 1,629; the games part where a stop is spared). In 100 turns:

| | Off | On |
| --- | --- | --- |
| All stops | 753.6 (665.7 to 839.9) | 569.3 (485.6 to 645.1) |
| Stops not used | 476.6 (410.0 to 539.7) | 297.8 (237.1 to 354.0) |
| Own second main phase, empty stack | 2,018 stops, 103 used | 278 stops, 83 used |

## The plays a player announces

The choice passes a second main phase only while the turn is quiet. In 814 quiet ones a seat could act in 118, and a bot acted in 15. In all 118 everything it could do there was open to it in its first main phase as well: nothing was new. Three ways lead to the phase all the same:

- play it in the first main phase,
- set a stop for this turn on the phase (one press on the ladder; the lasting one is not needed),
- hold Full Control for the next window.

So no play is out of reach. One that is best kept until after combat, with nothing in combat to show for it, has to be announced.

## Why no opponent can tell

- Whether the phase is passed at once is read from the log since the first main phase, which every seat holds. A seat with a full hand and one with an empty hand pass alike.
- Elsewhere the choice asks a seat that can act and lets one that cannot wait the 250 to 700 ms of every window.
- `pace_leak.rs` plays both sides of each case (the own second main phase, the own combat damage step, the end step of another turn; quiet or with something that happened) and compares what every other seat is sent and when.
