What the ways from an idea to a deck in a game cost a player, where they stumble, and what each stumble comes from.

## How it is measured

Seven ways, each walked whole by a script in a real browser against the real server with Postgres, 18,366 cards and three made-up precons (`web/bench/deck-ways.mjs`, `web/bench/decks/ways.mjs`), at 1400x900, 390x844 and 844x390, on the stage version and on this one. A press is a click, a tap or a key that acts. Seconds are those of an expert who makes no mistake and never has to think about what to press (`web/bench/lib/klm.mjs`), with the whole name of every card typed; a person who reads is slower. Words are those that come into sight. Card pictures are drawn by the script, since the measuring machine reaches no picture site. One walk a cell: the presses repeat exactly, seconds and words vary by a few per cent.

## Before and after

| Way | Size | Presses | Expert seconds | Words | Scrolls |
| --- | --- | --- | --- | --- | --- |
| A Commander deck of 100 cards from an empty one (68 names, 33 Swamps) | 1400x900 | 178 → 145 | 426 → 411 | 1,712 → 1,524 | 1 → 1 |
| | 390x844 | 180 → 147 | 458 → 445 | 1,158 → 1,183 | 1 → 1 |
| | 844x390 | 180 → 147 | 485 → 471 | 720 → 618 | 4 → 2 |
| Ten cards of a precon changed | 1400x900 | no way → 35 | 74 | 670 | 9 |
| | 390x844 | no way → 37 | 75 | 561 | 10 |
| | 844x390 | no way → 37 | 80 | 379 | 11 |
| A list of 100 lines with five faults, mended, into a game | 1400x900 | 12 → 9 | 23 → 15 | 673 → 615 | 1 → 0 |
| | 390x844 | 14 → 9 | 21 → 13 | 693 → 647 | 1 → 1 |
| | 844x390 | 14 → 9 | 23 → 13 | 655 → 598 | 3 → 1 |
| A marked deck understood and mended | 1400x900 | 9 → 7 | 18 → 8 | 335 → 281 | 3 → 0 |
| | 390x844 | 11 → 7 | 17 → 7 | 280 → 199 | 4 → 1 |
| | 844x390 | 11 → 7 | 18 → 7 | 198 → 198 | 4 → 1 |
| A deck tuned after a lost game, three cards swapped | 1400x900 | 13 → 12 | 29 → 24 | 352 → 285 | 3 → 0 |
| | 390x844 | 15 → 14 | 29 → 26 | 279 → 298 | 4 → 2 |
| | 844x390 | 15 → 14 | 31 → 27 | 160 → 167 | 4 → 2 |
| A stored deck into a game | 1400x900 | 3 → 3 | 7 → 7 | 39 → 39 | 0 → 0 |
| | 390x844 | 3 → 3 | 6 → 6 | 38 → 38 | 0 → 0 |
| | 844x390 | 3 → 3 | 6 → 6 | 48 → 48 | 0 → 0 |
| A guest plays a precon | 1400x900 | 5 → 5 | 13 → 13 | 200 → 200 | 0 → 0 |

The guest's second walk also presses "Sign in to change cards" and comes back, one press more (6), 15 seconds and 309 words; without that look the way is the same.

## Where a player stopped, by weight

| Stumble | Way | What the player has to do | Cause | Now |
| --- | --- | --- | --- | --- |
| A precon cannot be changed | precon, guest | go back, copy the list, import it, or give up | the window of a precon offers Play and no deck of one's own | "Change cards" makes it a deck and opens it; a guest reads "Sign in to change cards" and comes back to the precon |
| A card the rules do not let lead is refused | paste, build | guess which card the page wants | the command zone took a card only after a check said yes (`judgeCommander`) | any card leads at once; the check says what is wrong and offers the way out |
| The search finds nothing after the commander | build | work out that a filter stands, clear it, type again | "Find a commander" sets the type filter and leaves it | the filter goes when a commander is chosen |
| The warning says what is wrong and not what to do | paste, mend | find the card among a hundred, press minus | the issues were words without an act | each issue the page can mend has its button: Remove, Keep one copy, Lead with, Move to the main deck, Add n lands |
| 33 Swamps are 32 presses | build | press plus 32 times | the count was a figure between two buttons | the count is a field |
| Changes are gone after a reload or a closed tab | build, precon, mend | do it again | the draft lived in the page | each deck's unsaved changes are kept in the browser, said so on return and in the deck list |
| A pasted list is gone when its window closes | paste | copy it again | the window's state died with it | the window holds list, name and format until the deck is saved |
| A lost game says nothing about the deck | tune | remember, or open the replay | no page tied a game to the deck that played it | "Change this deck" on the end screen; the deck names the cards that were still in the hand at the end, each with Take out |
| An unknown set goes by without a word | paste | find out later that the art is another | the import dropped a printing it does not hold | the review names the cards that get their usual art |

## What stays

- **Typing 68 names** is three quarters of the time of a deck built from nothing. A list pasted in is the quick way; the search takes a name by Enter.
- **The cards still in the hand** are known when the game ends with the player at the table. Who gives up at a table of four and leaves before the others end has no such list.
- **A banned card or a wrong size** is a warning. No way ends at a card.
