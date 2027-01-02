How many of the cards people play are wrong although they are proven, in a second sample, which causes the faults had, and what a program now looks for on every card.

## Order
Each card is read from its text and rulings by a reader who has not seen its rules file, who writes down three situations, one with something in the way (a stolen permanent, an owner who leaves the game, a second combat or turn, a copy, a token, a teammate, a player with hexproof, a cost that changed), and then plays them. `writers-20-blind.tsv` holds the verdicts. The 200 cards are drawn at random (seed 20270103) from the 2,009 proven cards among the 5,000 most played that no blind reader had read. The plays are in `cl20_proven_0.play` to `cl20_proven_3.play`, those of the causes with a near miss in `cl20_rulings.play`.

## Rates
Wilson intervals at 95 %, before any mend. The sample of `writers-19.md` stands beside it.

| reading | cards | wrong | in plain play | only with something in the way |
|---|---|---|---|---|
| `writers-20` | 200 | 16, 8.0 % (5.0 to 12.6) | 2, 1.0 % (0.3 to 3.6) | 14, 7.0 % (4.2 to 11.4) |
| `writers-19` | 150 | 16, 10.7 % (6.7 to 16.6) | 1, 0.7 % (0.1 to 3.7) | 15, 10.0 % (6.2 to 15.8) |
| both | 350 | 32, 9.1 % (6.6 to 12.6) | 3, 0.9 % (0.3 to 2.5) | 29, 8.3 % |

The intervals overlap: the two samples do not tell whether the share fell. One more card of the 200 is unsure (Restoration Seminar, a copied spell with paradigm) and counts as not wrong. In 11 of the 16 the rules file is right and the engine was wrong.
