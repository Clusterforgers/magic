How many cards are wrong before a blind reading, and how many a second reader still finds.

## Order
Rules are written, then a reader who has seen neither the rules nor a play writes down from Oracle text and rulings what must happen in three situations, one of them with something in the way, and plays them. A card is promoted after that reading only. `writers-16-blind.tsv` holds the first readings, `writers-16-second.tsv` the sample of a second reader: the 7 cards that joined the proven ones and 23 drawn at random (seed 20270101) from those of the pack before, which had one reading. The plays are `clblind_r0.play` to `clblind_r12.play`.

## Rates
Wilson intervals at 95 %, before any mend.

| reading | cards | wrong |
|---|---|---|
| first reader, drafts before promotion | 80 | 11 of 80, 13.8 % (7.9 to 23.0) |
| `writers-15-blind.tsv`, cards already promoted | 108 | 13 of 108, 12.0 % (7.2 to 19.5) |
| `unproven-87.tsv`, proven before their writers went | 87 | 12 of 87, 13.8 % (8.1 to 22.6) |
| second reader, after promotion | 30 | 1 of 30, 3.3 % (0.6 to 16.7) |

Rules are wrong in one card of eight before the first reading, whoever wrote them. The second reading finds fewer, and the intervals still overlap.

## What the readers found
| cause | cards | state |
|---|---|---|
| a choice the text makes is left open, or one it leaves open is made | Creeping Dread, Forger's Foundry, Green Sun's Twilight, Prishe's Wanderings, Thieves' Auction, Chaos Mutation | mended in the drafts |
| "whenever" played as a part of the prevention, with no trigger | Judgment of Alexander, Samite Ministration | mended, the dealer bound before the trigger |
| a spell counted by what its card is, not by what was cast | Hurkyl, Master Wizard and the proven cards that count spells of a type | mended in the engine |
| a changeling is no Dragon for the mana spent on it | Jade Orb of Dragonkind, Haven of the Spirit Dragon | mended in the engine |
| a loss that ends the game at once is replaced | Lich's Mirror | mended for a concession and another's win; teams are `clteam` |
| excess damage sent on is lost when the rest is prevented | Ram Through, Flame Spill, Gandalf's Sanction, Pigment Storm, Ravenous Tyrannosaurus | mended in the engine |
| a second target takes the first again | The Trickster-God's Heist | mended, found by reading each proven card whose rules say "other" and whose words do not |
| a token counted as a card | Yuma, Proud Protector | mended |
| "first time each turn" counts from when the card came | Desert Were-Worm | open, `clfrst` |
