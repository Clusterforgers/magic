How many of the cards of this pack are wrong before a blind reading, what they share, and how many a second reader still finds.

## Order
As in `writers-16.md`: a reader writes down from Oracle text and rulings alone what must happen in three situations, one of them with something in the way, plays them, and only then opens the rules. `writers-17-blind.tsv` holds the 150 first readings, `writers-17-second.tsv` the second readings of 30 cards drawn at random (seed 17) from the 86 promoted after the first. The plays are in `cl17_readings.play`, those of the shared causes with a near miss in `cl17_rulings.play`.

## Rates
Wilson intervals at 95 %, before any mend.

| reading | cards | wrong |
|---|---|---|
| first reader, drafts before promotion | 150 | 20 of 150, 13.3 % (8.8 to 19.7); 2 more unsure |
| second reader, after promotion | 30 | 1 of 30, 3.3 % (0.6 to 16.7) |

Both shares are those of `writers-16.md`.

## What the readers found
| cause | cards | state |
|---|---|---|
| "targets only" read as "has a single target": a spell that names one creature three times was left out, and its targets did not change together | Silver Wyvern, Torchling, Muck Drubb, Chef's Kiss, Rebound, Zevlor | mended in the cards and the engine; the checker asks for it |
| "if you cast this spell during your main phase" held for a spell taken over, and in some for a copy | the 15 cards that say it | mended; the checker asks for it |
| "the next turn's upkeep" came in a second upkeep of the same turn | the 55 proven cards that say it, Library of Lat-Nam | mended with `later_turn`; the checker asks for it |
| a target player who became illegal still put the card onto the battlefield | The Beamtown Bullies and every move "under target player's control" | mended in the engine |
| the permanent that gave an ability counted itself once its bearer had left | Animal Friend and every ability a permanent gives | mended in the engine |
| two players named together acted one after the other | Eumidian Wastewaker, Model of Unity | mended in the engine |
| one search for several cards, each card told as a search of its own | Shard Convergence and 13 more | mended in the engine |
| manifest dread in another order than its rule | Unnatural Summons and 34 more rules files | mended |
| a face-down card keeps what it was made when it is turned up | Cybership, Yedora and 4 more | mended in the engine |
| a source that is a spell taken for a card of that type | Pyromancer's Gauntlet and 4 proven cards | mended |
| a creature put onto the battlefield blocking counts as declared | Ride Down | open, `clride` |
| "the next end step" counted from the damage, not from the spell | Sacred Boon, Scars of the Veteran | open, `clprev` |
| a modal double-faced card an effect plays offers no land on its back | Ziatora's Envoy and the 18 proven cards that let a card be played as they resolve | open, `clmdbk` |

## What is left
Of the 150 drafts read, 68 stay drafts although their rules are right or mended: the words of most stand on no second card, 4 have a clause that is done by hand, and 1 names cards outside the game. `state` in `writers-17-blind.tsv` says which. Of `unproven.txt` 35 cards are left, each read in `unproven-87.tsv` and right.
