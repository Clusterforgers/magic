How right the cards of the last piece and the most played proven ones are: a blind reading of 40, 20 of each, and what became of each fault.

## Draw
`research/sample-5.tsv` holds the draw (seed 20270101, Python `random.sample` over the sorted slugs) and the verdicts. `touched` are cards whose rules file or draft the piece changed or played; `proven` come from the 5,633 corpus cards among the ten thousand most played that were not touched, not played with something in the way (`research/stand-ins.md`) and not judged before. The cards are mixed, ten to a reader, and no reader knows which group a card is from.

A reader writes down from Oracle text, rulings and the CR what must happen in three to five situations, one of them always with something in the way, before opening any file, then plays them: 459 situations of 40 cards. `faulty` is a difference a player sees in a game, `edge` one that needs an unlikely table.

## Rates
Wilson intervals at 95 %, before any mend.

| group | faulty | edge | faulty or edge |
|---|---|---|---|
| touched | 2 of 20, 10 % (2.8 to 30.1) | 4 | 6 of 20, 30 % (14.5 to 51.9) |
| proven | 1 of 20, 5 % (0.9 to 23.6) | 3 | 4 of 20, 20 % (8.1 to 41.6) |
| both | 3 of 40, 8 % (2.6 to 19.9) | 7 | 10 of 40, 25 % (14.2 to 40.2) |

The groups do not differ measurably, and 40 cards can't tell the share of faults from the 6 of 40 (7.1 to 29.1 %) of the reading before. One reader has each card, so a fault no situation meets is missed.

## Faults, and what became of each
| kind | card | what a player sees | state |
|---|---|---|---|
| engine | Wulfgar of Icewind Dale | "whenever you attack", "attacks alone" and "attacks a player" trigger once; the Ring's loot twice | mended in `triggers/detect.rs`, for Isshin and Windcrag Siege too |
| card | Braids, Arisen Nightmare | after a token or an animated land is sacrificed, the wrong permanents are offered | mended in the card, and in Descendants' Fury |
| engine | Abundance | the second draw is asked about before the first card is in hand; the cards drawn are right | open, `clabu` |
| engine, edge | Nest of Scarabs, Gatta and Luzzu | counters put in place of damage count as put by who dealt it | mended in `replace/w5d_instead.rs`, for Vigor and the Hydras too |
| engine, edge | Semester's End, Turntimber Symbiosis, Uncivil Unrest | Hardened Scales adds one to each of two lots of entering counters, Vorinclex halves each | mended in `replace.rs`: what a permanent enters with is one event |
| engine, edge | Doppelgang | an Aura token may enchant a creature token that enters with it | mended in `prim/create_token.rs` |
| card, edge | Lae'zel's Acrobatics | a card Containment Priest kept in exile does not return at the end step | mended in the draft |

The plays are `clp_blind.play`.
