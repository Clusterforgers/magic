# ui57-board: what the board, the lists and a payment tell

Every pair is `<name>-before.png` (`origin/stage-r215`) and `<name>-after.png`. The cards are stand-ins with the real name, type and text. `report.md` holds the measure.

- `board-two`: two seats, 1400x900: the copy says "Was Clone", the counters of Arcbound Ravager are words with "2 more" instead of "+3", the blessing has its word, every mark is whole.
- `board-four`: four seats, 1400x900: the same marks on smaller cards; the clock stands beside the life and every zone chip is inside its pod.
- `board-four-1440`: four seats, 1440x900: the second seat's chips end inside its pod.
- `board-four-1280`: four seats, 1280x720: the names stay whole, a chosen value and "Was Clone" are read on 60 px cards.
- `board-phone`: two seats, 390 px, touch: the blessing has its word beside the name.
- `board-2hg`: Two-Headed Giant: the team's badge keeps the name row, the blessing and the clock stand in the rows under it.
- `board-boss`: the Delves boss table.
- `exile`: your exile: the cards stand under who may play them and which permanent holds them.
- `exile-phone`: the same list at 390 px.
- `in-effect`: the list of what lasts: Fog says what it does, not only until when.
- `in-effect-phone`: the same list at 390 px.
- `costs`: several extra costs: the foot says the whole cost with those taken.
- `cost-one`: one extra cost: both lines name the whole cost of the spell.
- `mode-barred`: a mode without a legal target stands at its place with the reason and takes no press.
- `mode-barred-phone`: the same question at 390 px.
- `pay-creature-land`: a payment that needs Mutavault says that the land can do more than make mana.
- `spare-creature-land`: a real game, Grizzly Bears with a Forest, a Mountain and Mutavault: the payment laid out leaves Mutavault untapped.
- `name-card`: a real game, Sorcerous Spyglass enters: the question stands under the line of the card that asks it.

## Measure

`report.md` compares `origin/stage-r215` with this branch over all 62 flows, one play each: mixed.

- Better: `spare-creature-land` takes 3 presses for 7 (6 on a phone) and 3.5 s less.
- Over all flows no main measure is worse and none is better beyond doubt: one flow in 62 has a main measure that moves.
- `name-card` has 13 to 16 more words to read: the line of the card that asks, which `asking.text` adds.
- `may-trigger` reads worse in layout shift in this run; played again, the two versions do not differ (-0.01).

## Readers

Two fresh readers per version answered the questions of `docs/ui-measure.md` on the board, the exile list and the list of what lasts.

| | Right of 22, reader one | Right of 22, reader two | What the copy was printed as |
| --- | --- | --- | --- |
| Before | 19 | 19 | 0 of 2 |
| After | 22 | 21 | 2 of 2 |

- Wrong before: the city's blessing, what Fog does, which counters stand on a card.
- Wrong after: one reader does not tell that "Trap!" is a room of a dungeon. Both remark that the crown and the flag have no word beside them (`docs/ROADMAP.md`, dm7).
