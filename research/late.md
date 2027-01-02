What makes a long game slow, restless and noisy, what is mended by its cause, and what is left.

## How it is measured

`web/bench/late.mjs` (`docs/performance.md`, Late in a game) opens five boards of thirty permanents and more on the real server and plays them for three minutes each with a scripted person and three bots, at 1400x900 and at 390x844, with the processor slowed four times. Two games run at a time, so the times compare with each other and not with another machine. A move nobody asked for is a part of the page that changes its place or size more than half a second after the last press. The bots' own thinking and the pace of the server are part of the waiting.

Five tables: `precons` (129 permanents), `built` (131 to 135), `copies` (many of one card), `others` (as `precons` with other decks) and `tokens` (decks that make tokens of many kinds). The numbers below are of the first four.

## Before and after

Four tables of three minutes at each size, every time the mended page after the old one. Two mends are later than these numbers: the lowest line of a phone's dock, and the ticker that gives way to a stack (the measured page kept its room free instead):

| | Before, 390x844 | After, 390x844 | Before, 1400x900 | After, 1400x900 |
| --- | --- | --- | --- | --- |
| Minutes of play | 12.3 | 12.3 | 12.1 | 12.2 |
| Presses | 253 | 267 | 240 | 246 |
| Frames over 50 ms, a minute | 132 | 104 | 142 | 124 |
| Time in them, a minute | 19.3 s | 13.4 s | 19.2 s | 14.7 s |
| Of it style and layout, a minute | 9.4 s | 5.9 s | 5.3 s | 3.9 s |
| Moves nobody asked for, a minute | 37.0 | 21.2 | 84.2 | 52.0 |
| Lists that scroll by themselves, a minute | 10.2 | 2.0 | 0.0 | 0.0 |
| Waiting for the others, a minute | 26.9 s | 26.7 s | 25.7 s | 26.1 s |
| Of it with nothing new to see, a minute | 16.2 s | 15.0 s | 14.5 s | 15.1 s |
| A slow frame: middle, 95 % | 116, 327 ms | 107, 295 ms | 121, 272 ms | 103, 254 ms |
| Press to the first change: middle, 95 % | 92, 237 ms | 89, 181 ms | 113, 252 ms | 83, 160 ms |
| Press to the frame that shows it: middle, 95 % | 128, 359 ms | 149, 330 ms | 187, 498 ms | 143, 414 ms |
| Question heard to question shown: middle, 95 % | 80, 247 ms | 91, 195 ms | 129, 333 ms | 98, 260 ms |

The speed of the machine drifts: the same old page needs 103 and 162 ms to the first change in two runs of one table. So times are also compared on `others` in the order old, mended, mended, old (two games of three minutes each, without the last mends of the strip):

| | Old, 390x844 | Mended, 390x844 | Old, 1400x900 | Mended, 1400x900 |
| --- | --- | --- | --- | --- |
| Time in frames over 50 ms, a minute | 28.4 s | 19.6 s | 23.3 s | 18.8 s |
| Press to the first change: middle, 95 % | 148, 233 ms | 134, 204 ms | 138, 221 ms | 114, 180 ms |
| Press to the frame that shows it: middle, 95 % | 248, 400 ms | 230, 353 ms | 211, 419 ms | 172, 381 ms |

- The slow frames and the moves are fewer in both comparisons. On the phone the middle time to the frame that shows a press is longer in the first (128 to 149 ms) and shorter in the second (248 to 230 ms): no gain is shown there.
- A wait is as long as before, and more than half of it shows nothing new: the bots and the pace make it, not the page.
- No animation holds up a press: an answer is taken while cards still fly (`TableFx.test.tsx`, `TableSpotlight.test.tsx`).

## What made it slow, and what is mended

| Cause | Mended by |
| --- | --- |
| Every batch moves the turn clock, and the clock drew each pod with all its parts anew | The parts that show no clock read the player without it (`usePlayer.ts`); equal parts of a view keep their identity (`shareParts`) |
| The large opponent board of a phone was another one at every pass of priority: 22 cards mounted each time | It follows who has the top item of the stack or fights, and otherwise stays (`defaultFocus`) |
| Card rows measured every card at every batch to find what slid | A row measures only when its layout changed (`useFlip`) |
| The stack measured its chips at every batch | It measures when their words, count or room changed (`StackChips`) |
| A known picture set state again when its address loaded a second time | It sets none (`CardImage`) |

## What moved unasked, and what is mended

| Part | Cause | Mended by |
| --- | --- | --- |
| The own board | Piles that priority opens closed between two questions, and every card changed size from 46 to 40 px and back | They stay open until the turn ends (`useLaidApart`) |
| The Stops button of a phone | The Stack chip came and went before it and pushed it 86 px into the place of Pass | It keeps its corner; the chip stands before it |
| The strip over a stack | The status is as wide as the name waited for, and the ticker of the last batch pushes it and the chips 224 px aside | On a wide strip the status keeps its room, and the ticker, which the top chip and the log say too, gives way to a stack at every size |
| What waits below the top of the stack, in a phone's dock | It stood under one to three lines of the top item (66 of the 260 moves the table counts after the mends) | It has the lowest line of its box |
| The button that enlarges a board | The sign "deciding" comes and goes before it and moves it 60 px at every pass | It stands before the signs |

## The five largest needless interruptions

Counts in 100 turns are those of the evening in `research/smooth.md`; the waits read aloud are counted from the server's messages in six of the recorded games above (every change of the seat that holds priority).

| | What | Count | Tells nothing because | Proposal |
| --- | --- | --- | --- | --- |
| 1 | A wait read aloud | 609 in 18 minutes, 543 gone within 1.5 s | Priority goes round the table with every spell | Built: shown at once, read aloud when it has lasted 1.5 s |
| 2 | The page moves by itself | 259 | A pass changes nothing the player decides on | Built: the parts above |
| 3 | The second main phase with nothing new | 42, 74 s | In 79 % of them the seat can do nothing | A setting, off at first: "Skip stops with nothing new to do" exists |
| 4 | "You cast" stands over the next question | A part of the 39 spotlights over a question, 19 s (the count does not tell the own ones apart; `watch.mjs` does) | The player has just cast it | Built: the viewer's next question ends it; another seat's stays |
| 5 | A payment with nothing to decide | 21 of 29 (73 %), 64 s in all | Every answer leads to the same table | A setting, off at first: "Pay for me when nothing I hold needs the mana" exists |

None of the built ones changes a rule, a stop or the pace, and none depends on what a hand holds. The stop over the own object on the stack (51, 89 s; bots acted at 0 of 1,208) is a setting as well (`stack_stops`).

## Three evenings

`four-dark`, `bots-light` and `duel-dark` of `web/bench/friends.mjs`, each from the invitation to the next game, on the old and the mended page:

- On the mended page nobody is stuck in 181 answers; on the old one a question for a number holds the walker 12 times.
- Both show the same kinds of findings: folded lands the walker takes for missing, the list "Legality issues" in a slit, a cut first line of the decision bar, and steps of the walker that find no control in time (going back a step, another deck).
- Two more stand once each on the mended page alone: a reaction cut at the edge of its bubble and a count of a library outside its row, both for a moment.
- Once on the mended page "Stop passing" is cut by a long question on a phone on its side, in a part of the dock both pages share.

## What is left

- The room the strip keeps costs the top chip up to 80 px at 1400x900 with the log open: a long name is cut a few letters sooner, whole in its tooltip and in the Stack tab.
- Most of a slow frame is one batch drawn at once (`DOMWebSocket.onmessage`).
  - Of the time in slow frames at 1400x900 (`--profile`, 132 permanents) about 46 % is React: 22 % draws components, 14 % runs their layout effects, 7 % changes the page. The rest is the browser's: style, layout, paint and layers. No component stands out: the largest single function takes 4 %.
  - Sizes read in layout effects force about a sixth of it: the chips of the stack (`fitOf`), the question's box (`isClamped`), the log that follows its newest line, the places the lines are drawn to (`placesIn`, `measure`).
  - Two of these reads put off to the frame (the question's box, the log) gain nothing that shows: 10.5 s of slow frames a minute before and after at 1400x900, 9.3 and 8.7 s at 390x844, two minutes of play each. The layout they force is the one the frame needs, so only fewer layouts a batch would help.
- Of the moves left, the Log and Stack tab beside the table follow their newest line, the small words of the strip change with each name, and "Passing for you" changes its place in a phone's dock (36 of 260 moves there).
