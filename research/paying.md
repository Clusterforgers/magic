How often a payment leaves its player something to decide, what the choice is about, and what the table does in each case.

## How it is counted

- **Games**: the 120 games of bots of [once.md](once.md) through the server's own windows, 24 each of Commander precons, built decks, duels, Two-Headed Giant and boss fights, 3,273 turns of any seat and 37,822 questions (`STOPS_ONCE=1 STOPS_OUT=<file> STOPS_GAMES=24 cargo test -p mtg-server --lib interruptions::count -- --ignored`, field `paying`; `STOPS_ALL=1` counts the payments the table makes by itself too).
- **Cards**: every card of the corpus and every draft that plays automatically, on the boards of the card walks (`WALK_REPORT=<path> cargo test -p mtg-testkit --test walks once::`). The boards are rich in lands and the hand is small, so the walks tell which cards can ask such a question, not how often.
- Two payments differ in **what stays**: the cards in hand, in the command zone and elsewhere that the player may cast this turn, and the abilities of their permanents, each alone and two at a time, that the mana left still pays for (`Engine::payment_stakes`, `mtg_testkit::once::Pays`). One payment is compared for each different set of sources.

## What a payment asks

Payments that reach the player, out of Full Control and with every setting as it is at first: 2,386, or 72.9 in 100 turns. 711 of them follow another question of the same play at once (21.7).

| The payment                                                                                  | In 100 turns            | After another question | Cards of the walks |
| -------------------------------------------------------------------------------------------- | ----------------------- | ---------------------- | ------------------ |
| Every way leaves the same of what the player holds                                           | 39.4                    | 11.1                   | 2,242              |
| The ways differ, and the proposed one leaves all that any other does                         | 13.8                    | 3.5                    | 1,049              |
| It takes more than plain mana (a creature, a land with an ability, a Treasure, life, a card) | 11.8                    | 3.4                    | 80                 |
| One way keeps one thing and another way another                                              | 5.3                     | 1.6                    | 23                 |
| Not compared: a cost of a resolution, or more than 256 sets of sources                       | 2.5                     | 2.2                    | 1,124              |
| One way only                                                                                 | 68.7, made by the table | 17.0                   | 823                |
| One that leaves untapped all that any other leaves                                           | 19.3, made by the table | 6.5                    | 197                |

- The last two rows are from the same games with every question asked (3,294 turns, 5,418 payments, 164.5 in 100 turns): the table makes more than half of all payments by itself.
- **Nothing to decide**: 1,743 of the 2,386, or 73 of 100 payments that are asked.
- **The choice matters** in 17.1 of 100 turns. 248 times it is a creature or a land with an ability that pays, 116 times a card in hand or the command zone that loses its mana, 75 times a Treasure or another permanent that is used up, 52 times a source that costs mana or does more than add it, 33 times an ability, 25 times two cards of which one can still be cast, 7 times convoke or improvise, 4 times life.

## What the table does

| The payment                          | What happens                                                                                                                                                                    |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| One way, or one that leaves the most | Made at once (`Running::pays_without_loss`). It reads the sources and the cost, which every player sees. "Always show the payment" asks all the same                            |
| Nothing to decide                    | Asked, with the best payment laid out and one press to confirm. "Pay for me when nothing I hold needs the mana" (off at first) makes it after the wait that hides an empty hand |
| The choice matters                   | Asked, with the payment that keeps the most laid out and what is at stake in words: "Leaves no {U} for Counterspell.", "Keeps mana for Counterspell.", "It uses up Treasure."   |
| Anything plain mana pays             | Made at once with "Always pay for me", whatever it costs the hand                                                                                                               |

- The setting reads the hand, which the others do not see. A payment made at once where nothing hangs on it, and asked where something does, would tell them which of the two it was. So it waits 250 to 700 ms first, as a pass of a seat that cannot act does, and the same messages reach the others either way (`tests/it/pace_leak.rs`).
- What was tapped stands in the log and on the board, and the cast is taken back as one the player paid for by hand.
