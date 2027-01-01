How right cards with long texts are: a blind sample of 100, each read by two, its fault rates and what became of each fault.

## Draw
`research/sample-4.tsv` holds the draw (seed 20261231, Python `random.sample` over the sorted slugs, in the order of the table) and the verdicts. The pool is that of `research/sample-3.md`: every corpus card that is legal in Commander, has rules text outside reminder text, is no basic land and is no card of `research/sample-2.tsv`, 17,782 cards. The frame is the fifth of the pool with the most clauses (sentences and lines; ties by length of the text), 3,556 cards, without the 108 that `research/sample-3.tsv` holds: 3,448. The 100 cards all come from this frame, the group `long` of the sample before.

Two readers have each card, in different orders and halves, and neither sees the other's verdict or what is expected. Each writes down what the card does by its Oracle text, its rulings and the CR before opening its rules, then plays it: 99 cards are played, Animus of Predation is read, since it needs a draft. `faulty` is a difference a player sees in a game, `edge` one that needs an unlikely table. `second` holds both readers' words, `verdict` the settled one.

## Rates
Wilson intervals at 95 %. The rates are those of the draw, before any mend.

| sample | faulty | rate | edge | faulty or edge |
|---|---|---|---|---|
| this one | 2 of 100 | 2.0 % (0.6 to 7.0) | 5 | 7.0 % (3.4 to 13.7) |
| `long` of sample 3 | 5 of 100 | 5.0 % (2.2 to 11.2) | 3 | 8.0 % (4.1 to 15.0) |
| both | 7 of 200 | 3.5 % (1.7 to 7.0) | 8 | 7.5 % (4.6 to 12.0) |

The two samples do not differ measurably.

## The two readers
They agree on right against not right for 97 of 100 cards (91.5 to 99.0 %), and on the exact word for the same 97. The three splits are cards one reader calls right: Grifter's Blade is settled as `faulty`, since its question lets the player choose nothing each time it is cast; Angel of Destiny and Jin-Gitaxias as `edge`, by the ruling and the rule the other reader names. Of the seven, four are found by both and three by one alone.

## Faults, and what became of each
| kind | card | what a player sees | state |
|---|---|---|---|
| engine | Jester's Scepter | a card exiled face down and put into a graveyard as a cost has no name, so nothing is countered | mended in `resolve/value.rs`: such a card is known by where it went |
| engine | Grifter's Blade | the host may be left unchosen | mended in `replace/r109_enters_attached.rs` |
| engine, edge | Pick-a-Beeble | a die result lowered to 0 makes no Treasure | mended in `roll_dice.rs`: a row from 1 with no end holds for every result; 15 cards have one |
| writer, edge | Stensian Sanguinist | "this combat" goes on in a second combat | mended in the card; a check over all cards |
| writer, edge | Misfortune Teller | a card that is a creature and a land makes the Rogue alone | mended in the card; a check over all cards |
| engine, edge | Angel of Destiny | damage to its own controller gives two life-gaining events | open, `sm4a` |
| writer, edge | Jin-Gitaxias | a land card with an Adventure is not among the "spells" it offers | open, `sm4b` |

The check is `cl_idle_readings.rs` in the tests of `mtg-cards`; the plays are `cl_idle_sample4.play`.
