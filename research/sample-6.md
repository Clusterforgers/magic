How right the most played proven cards are: a blind reading of 40, played, beside the two before, and what became of each fault.

## Draw
`research/sample-6.tsv` holds the verdicts: 40 proven cards drawn at random (seed 20270101) among the ten thousand most played, without those played with something in the way in the same piece (`research/stand-ins-2.tsv`). A reader writes down from Oracle text and rulings what must happen before any play or rules file, plays every ability and the thing most likely to be in the way, and reads the rules file last: 125 plays of 40 cards (`clw_blind.play`). `edge` is a difference that needs an unlikely table.

## Rates
Wilson intervals at 95 %, before any mend.

| reading | cards | faulty | edge | faulty or edge |
|---|---|---|---|---|
| this one | 40 proven | 0 of 40, 0 % (0.0 to 8.8) | 3 | 3 of 40, 8 % (2.6 to 19.9) |
| `sample-5.md`, proven | 20 proven | 1 of 20, 5 % (0.9 to 23.6) | 3 | 4 of 20, 20 % (8.1 to 41.6) |
| `sample-5.md`, both groups | 20 proven, 20 touched | 3 of 40, 8 % (2.6 to 19.9) | 7 | 10 of 40, 25 % (14.2 to 40.2) |
| `writers-14-blind.tsv` | 40 proven | 6 of 40, 15 % (7.1 to 29.1) | | |

The intervals overlap, so 40 cards do not show a fall. One reader has each card, so a fault no situation meets is missed.

## Faults, and what became of each
| kind | card | what a player sees | state |
|---|---|---|---|
| engine, edge | Saffi Eriksdotter | the creature she watches does not return when it is only a land as it is destroyed | mended in `prim/clw_named_object.rs`, for Spiritualize, Niko Aris, Vigorous Charge, Long River Lurker and Hunter's Insight too |
| card, edge | Alandra, Sky Dreamer | taken over in response, the Drakes grow and she does not | mended in the card and its writer |
| engine, edge | Mantle of the Ancients | an Equipment that cannot be attached enters unattached, against the card's own ruling | open, `clmant` |
