How right the cards called Verified are: a blind sample of 240, its fault rates and its faults by kind.

## Draw
`research/sample-2.tsv` holds the draw (seed 20261225) and the verdict of each card. The three groups do not overlap; 80 cards come from each.

| group | frame | cards in the frame |
|---|---|---|
| writers | cards the merges of the packs `cl-writers` to `cl-writers8` added to the corpus | 3,078 |
| text | cards the compiler reproduces from their text, without the other two frames | 3,498 |
| played | nonbasic cards in three or more of the 51 decks of `mtg-campaign/content/decks` | 309 |

A card is judged by its Oracle text, its rulings and the CR, then played (`checked`: `played`; `read` for eight plain cards judged without a play of their own). `faulty` is a difference a player sees in a game, `edge` one that needs an unlikely table.

## Rates
Wilson intervals at 95 %.

| group | faulty | rate | edge | faulty or edge |
|---|---|---|---|---|
| writers | 4 of 80 | 5.0 % (2.0 to 12.2) | 2 | 7.5 % (3.5 to 15.4) |
| text | 2 of 80 | 2.5 % (0.7 to 8.7) | 2 | 5.0 % (2.0 to 12.2) |
| played | 1 of 80 | 1.2 % (0.2 to 6.7) | 1 | 2.5 % (0.7 to 8.7) |
| all | 7 of 240 | 2.9 % (1.4 to 5.9) | 5 | 5.0 % (2.9 to 8.5) |

The intervals overlap: the sample does not show that one group is worse than another. The last row pools equal groups and is no estimate for the whole corpus.

## Faults by kind, the commonest in play first
| kind | cards | what a player sees |
|---|---|---|
| engine | Amped Raptor | a price in energy equal to the card's mana value is never charged, and the question does not name it: every cast from the hand |
| engine | Contempt, Liliana, Heretical Healer | an ability that names its own card finds it again in the graveyard it went to before the ability resolved |
| writer | Hungering Yeti | flash for the card itself is accepted without the zone it works in: never in the hand |
| writer | Hagra Mauling | "an opponent controls no X" is counted over all opponents together |
| writer | Stinging Study | "a commander you own" is always the one of the greatest mana value |
| engine | Swirl the Mists | a spell being cast chooses targets by its printed color word |
| rules, edge | The Tale of Tamiyo, Forgotten Ancient, Goldwardens' Gambit, Feather, the Redeemed | milled cards exiled by Rest in Peace are not seen; counters and Equipment move one after the other; a stolen spell is exiled |
| writer, edge | Graveyard Shift | flash works in the hand only |

## State
`state` in the table says `mended`, or names the open line of `docs/cards-backlog.md`. The rates above are those of the draw, before any mend.

| fault | what holds now | other cards of the same shape |
|---|---|---|
| Amped Raptor | an amount of the price that reads a name of the effect is counted before the cast is offered; the question names the price | 1: Bismuth Mindrender (life) |
| Contempt, Liliana | an ability finds its card after a zone change only by CR 400.7e, 400.7f and 400.7j | 123 corpus cards and 17 drafts have a trigger on another event that moves or exiles the card itself (last chapters, end steps, upkeeps) |
| Hungering Yeti | the checker refuses a permission to cast the card itself that works on the battlefield only | 1: Quilled Greatwurm, never castable from the graveyard by its file |
| Hagra Mauling | "an opponent controls no X" reads and writes as the fewest one opponent controls; the pooled count is refused | 0 |
| Stinging Study | "a commander you own" is chosen; the greatest value is refused | 0 |
| The Tale of Tamiyo (edge) | a milled card is found in the graveyard or in exile (CR 701.17c), one "put into a graveyard this way" in the graveyard alone; the checker refuses either for the other | 12 with the graveyard alone (First Contact, Greensleeves, Grist, Oko, Lorwyn Liege, Rampant Frogantua, Rosheen, Tazri, Temporal Anomaly, Terra, Transwarp Hub, Vorinclex, The Cyber-Controller; the pack `cl-engine5` mends the same cards, and promotes the last), 1 the other way round (Song of Blood) |

Six of the seven faulty cards are mended, and one of the five edge cases. The plays are `crates/mtg-testkit/tests/plays/scripts/cls2_*.play`, the near misses `compile/read/tests/cls2_misses.rs` and `tests/it/gf1_bindings.rs` of `mtg-cards`.
