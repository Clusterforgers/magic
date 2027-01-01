Where the table makes a player wait between two of their decisions, what shortens it, and what stays long on purpose.

## How it is measured

Ten games with fixed seeds (three of four-seat Commander, three boss fights, two Two-Headed Giant, two duels; 1400x900, 390x844 and 844x390) played in real browsers at the live pace, twelve minutes at most, each on both servers side by side with the same page and nothing else on the machine (`web/bench/evening.mjs`). `web/bench/evening/waits.mjs` adds up the time between two batches while no question stands, by what the table waited for. Seven of the ten games end by themselves on the one server, nine on the other. Intervals are 95 % and resample whole games.

## The page holds nothing back

A question is drawn as it arrives. Flights, arrows, banners, reveals and dice run beside it, and none delays a question or takes its presses. So every second here is the server's: bots that play, and the waits that hide who cannot act.

## Seconds in 100 turns

| Waited for | Each question waits | From the last thing shown |
| --- | --- | --- |
| All | 1,015 (770 to 1,290) | 830 (642 to 1,017) |
| Passes over the stack | 320 (225 to 425) | 302 (211 to 404) |
| A bot's play | 277 (206 to 360) | 168 (131 to 204) |
| A bot's choice in a resolution (cards, yes or no, option, scry) | 112 | 76 |
| A pass nobody is named for | 80 (53 to 100) | 74 (53 to 89) |
| Passes in combat | 70 | 69 |
| A bot's attack and block | 54 | 46 |
| Passes over one more trigger like the one before | 28 (15 to 41) | 26 (12 to 43) |
| The end step | 21 (13 to 26) | 20 (13 to 26) |

In the same seeds a turn waits 13.7 % less (9.3 to 17.5), and nine of ten games wait less.

## What changed

A bot answered each question 800 ms after it was asked. A spell with a target, a mode and a payment took that time for each, while the table saw nothing of it; a "may" of a trigger took it again, though the trigger had stood on the stack. A bot now plays 800 ms after the table last showed something (`shows` in `bots.rs`). Passes, steps and the course of a resolution show nothing new. Whatever is shown still stands for 800 ms before a bot's next play covers it, in every mode.

## What stays

- **The waits over the stack** (250 to 700 ms a pass) hide whether a seat could have answered. Shorter ones would tell it, since a person who can act takes at least that long.
- **The first seat's own wait.** Were every seat asked as soon as a spell is cast, the order and length of the passes would tell who could act (`pace_leak.rs` fails on it), and players are asked about a stack its caster still adds to.
- **Like triggers one after another.** A bot that passes at once over its own trigger like the one before would save about 1 %, and two different triggers of one card look alike.
- **A bot's pass over its own spell.** Without it a spell nobody can answer would stand for 250 ms, too short to read.
