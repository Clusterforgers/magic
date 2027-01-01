What a player knows at the start of their turn of what the others did meanwhile, where the answer was on the screen when they did not, and what the recap of the round changes.

## How it is measured

- **Rounds**: 16 of the 85 rounds in ten recorded games (`web/bench/evening.mjs`): twelve of four-seat Commander, four each early (turns 10 to 14), middle (15 to 19) and late (21 to 31), two of Two-Headed Giant and two of a boss fight. The others' turns take 8 to 46 seconds and show 13 to 36 cards.
- **The same rounds twice**: `web/bench/evening/since.mjs` plays the recorded frames of the server into the page of any commit at the pace they came. Nine pictures a round: six while the others play, as a player glances, three in the first seconds of the own turn. At 1400x900 and 390x844.
- **Questions**: what left the table and why, what came that matters, who attacked whom, what changed on the own side and by what, what could kill you before your next turn.
- **Truth**: `sinceTruth.mjs` lists from the frames what there was to know, 142 facts in all rounds; that nothing happened is a fact too.
- **Readers**: fresh language models with the pictures alone, two a round and size and version, none sees a round twice. One half gets all nine pictures. The other looked away while the others played and gets the three of the own turn.
- **Judges**: the answers of all versions in one shuffled pile, by judges who do not know that there are versions. A fact that has a cause counts with its cause alone. Intervals are 95 % over the rounds.

## What is known

The share of the facts known, the older page (`32682243d`) against the one with the recap:

| Reader                    | Size | Older page        | With the recap     |
| ------------------------- | ---- | ----------------- | ------------------ |
| sees the table nine times | 390  | 81 % (73 to 88)   | 95 % (92 to 98)    |
| the same                  | 1400 | 100 % (99 to 100) | 100 % (100 to 100) |
| looked away               | 390  | 48 % (38 to 58)   | 90 % (86 to 95)    |
| the same                  | 1400 | 82 % (73 to 90)   | 98 % (96 to 100)   |

Claims the truth contradicts fall from 63 to 13 with nine pictures and from 31 to 4 for who looked away (284 facts a size).

By question, both sizes, for who looked away:

| Question                       | Older page      | With the recap     |
| ------------------------------ | --------------- | ------------------ |
| what left the table and why    | 47 % (34 to 59) | 96 % (91 to 100)   |
| what came that matters         | 85 % (77 to 93) | 93 % (85 to 99)    |
| who attacked whom              | 46 % (35 to 57) | 88 % (82 to 94)    |
| what changed on the own side   | 80 % (70 to 90) | 100 % (100 to 100) |
| what could kill you, how close | 82 % (71 to 94) | 99 % (95 to 100)   |

The 1400 row with nine pictures is and its share of the wrong claims are of the page before its last words (a quiet round, the strongest side), which only add. Judges differ on an attack told without the attacking card ("Bo attacked Cy"): most of what is still counted as missed among the attacks is this.

## Where the answer was when it was missed

On the older page, 390x844, from what the readers say of where they looked:

- **Off the screen.** A phone shows one other board. What died, came or stands on the two others is a number on their chip ("2 new"), and the power of a side has to be added up over cards that are not there.
- **Gone after seconds.** The strip said what the others did ("Earlier · Bo: cast Opt") for three seconds as the turn began, spells only: no attack, no loss, no cause.
- **Told for the viewer alone.** The note in the dock said what cost the viewer something, never what the others lost or whom they attacked, and left out a creature that died of damage.
- **Behind a press.** The log holds all of it, in the sheet on a phone. Nobody in the pictures opens it; on the desktop it stands open, and there readers of nine pictures miss nothing.
- **Cut off.** The log of the page keeps 500 events. Six of the 85 rounds hold more (median 215, most 747), and its summary then lacks deeds of whole players and a loss of the viewer's own.
- **Never said.** That nothing happened, and what threatens: readers look, find nothing and cannot tell.

## What mends it

One recap of the round (`docs/web.md`, The round before a turn), from the start of the turn to the first play: in the note of a phone's dock, in the empty strip elsewhere, and with every name in the log. Kept event by event, so no limit cuts it; made of public events alone; no press, no wait, nothing that moves.

What is still missed on a phone: the end of the list of what came, where the recap is longer than four lines (three of the 16 rounds), and the names inside a wipe, which is told in numbers.

## Tried and turned down

- **The full words of the log in the dock**: longer than the four lines of a phone, about 250 letters, so the end, who attacked whom, is cut. Losses over four are numbers there and the attacks one item.
- **The dock of a phone on its side**: beside the Stops button its lines are so short that half of the recap is cut, while the strip stands empty. It stands in the strip there.
- **The older line "Earlier ·" beside it**: says less, and the same. It goes.
- **No word for nothing**: readers of a quiet round answered "cannot tell" to what left and who attacked; "Attacks, losses: none" and the strongest side's power raise who looked away on a phone from 83 % (76 to 89) to 90 % (86 to 95).

## What it costs the table

`web/bench/run.mjs` over 215 flows at three sizes, one play each, the older page against the one with the recap, weighted over all flows:

| Measure                           | With the recap minus without |
| --------------------------------- | ---------------------------- |
| Presses                           | 0 (0 to 0.01)                |
| Questions one after another       | 0 (0 to 0.01)                |
| Windows opened                    | 0 (-0.01 to 0)               |
| Expert time                       | +6 ms (0 to 18)              |
| New words to read                 | +0.3 (-2.3 to 3.2)           |
| Boxes that move                   | -0.1 (-0.4 to 0)             |
| Boxes that move by themselves     | 0 (0 to 0)                   |
| Accessibility and contrast faults | 0 (-0.02 to 0.01)            |

The one flow with many more words is a seat that comes back to a game (`seat-back`, 90 more): the recap is what it reads. The server and its clocks are the same, so nobody waits longer.
