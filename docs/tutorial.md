# Tutorial

The Learn course (seven short lessons at a scripted table with a coach that lights what to press and holds back everything else) and the tours that share its coach.

## Principles

- One lesson teaches one idea in two to three minutes and starts its own scripted game, so no lesson depends on an earlier one.
- A step asks for one thing: the coach lights one element, and pressing it is the only input that passes.
- What is lit is named by an anchor, never by a CSS path; a layout change moves the anchor with its element or fails a test.
- Steps follow the game state, never a timer. A step that only explains shows while the game waits on the learner.
- One wording serves mouse and touch: "choose" a card, "press" a button. A button's name in a text is read from the button.
- The coach follows [ui-design.md](ui-design.md) (Feel): one focus at a time, an answer within 400 ms, one obvious next action, at most twelve steps a lesson, 44 px targets, still under reduced motion.

## Course

`/learn` shows the lessons as a numbered path whose next lesson is the one primary button, then "The app": the manual-panel lesson and the page tours ([web.md](web.md), Learn). A finished lesson offers "Next lesson" and "Back to lessons".

| # | Id | Lesson | Teaches |
|---|---|---|---|
| 1 | `seat` | Your seat | opening hand and Keep, your pod and life, the opponent, the turn badge, the land drop, the decision's home, passing |
| 2 | `mana` | Mana and spells | reading a cost, casting, the payment laid out, choosing the lands yourself, power and toughness, summoning sickness, a mana ability |
| 3 | `combat` | Combat | attackers, unblocked damage, blocking, creature damage, the graveyard, a tapped creature cannot block, winning |
| 4 | `stack` | The stack | the stack, priority, a trigger, holding mana open, an instant in response, a target, until end of turn |
| 5 | `turn` | Turns and stops | the steps of a turn, why the game skips, a stop, End turn, Full Control |
| 6 | `commander` | Commander | 40 life, the command zone, casting and returning the commander, commander tax, commander damage |
| 7 | `help` | Finding help | the card preview, keywords, the log, the rules lexicon, the Commands tab, the table menu |

## Scripted table

`POST /api/tutorial` takes `{lesson, replaces?}` and answers 201 `{game, seat, token}`: a two-seat Commander game that is never recorded or listed ([server.md](server.md), Tutorial table). A learner has one at a time: a new lesson replaces the one before, leaving ends its game, and a game with no learner connected ends after 3 minutes (`MTG_PRACTICE_ALONE_SECS`). A lesson is one entry of `tutorial::LESSONS`:

| Field | Meaning |
|---|---|
| `id` | the lesson's id, shared with the web |
| `setup` | a `GameSetup` with fixed hands, libraries (top card first), permanents and life; every card is a Verified corpus card with its printing |
| `stops` | the stops the learner's seat holds, so each scripted decision arrives and no other |
| `bot` | the bot's script `(turn, step, act)`: `Keep`, `Land`, `Cast` (with its target), `Attack`, `Block`; anything else is a pass, no attack, no block, the engine's payment |
| `script` | the learner's script `(turn, step, decision kind, act)` for every decision the learner is sent |

- Lesson 1 starts at the mulligan with `GameSetup::stacked` (libraries dealt in order, seat 0 first); the others start with `Start::At` in the state they need.
- The bot answers after a beat (`MTG_TUTORIAL_BEAT_MS`, 700 ms by default, 0 in tests). The table starts with Full Control and automatic payment off, every payment shown, the lesson's stops and no saved preferences. The learner's seat is named after the account, else "Guest".

### States

| Lesson | Start | Learner | Stops | Bot |
|---|---|---|---|---|
| `seat` | mulligan | hand Forest ×3, Plains, Grizzly Bears, Llanowar Elves, Giant Growth; library of Forests | none | keeps; plays a Swamp |
| `mana` | turn 3, first main | Forest ×2; hand Forest, Grizzly Bears, Llanowar Elves | own second main | plays a Swamp, casts Dregscape Zombie |
| `combat` | turn 5, first main | four lands, Grizzly Bears, Serra Angel (summoning sick), no hand | own first main, declare attackers, second main | 8 life, Dregscape Zombie ×2; never blocks, attacks with both |
| `stack` | turn 5, second main | Forest ×3, Plains, Grizzly Bears; hand Hero in Training, Giant Growth | none | Dregscape Zombie; attacks with it |
| `turn` | turn 5, first main | four lands, Grizzly Bears (summoning sick); hand Giant Growth | none; the learner sets the opponent's end step | plays a Swamp |
| `commander` | turn 5, first main | Plains ×3, Forest; Giada, Font of Hope in the command zone | own second main | Swamp ×3; casts Doom Blade on Giada |
| `help` | turn 3, end step | four lands, Serra Angel, Grizzly Bears | none | plays a Swamp, casts Dregscape Zombie on turn 4 |

## Steps

A lesson is a list of steps in `web/src/features/learn/lessons/<id>.ts`, where the step texts live.

| Field | Meaning |
|---|---|
| `kind` | `read` (explains, left with Next), `do` (waits for the learner's presses), `watch` (the bot acts; moves on by itself) |
| `title`, `text` | at most 28 and 160 characters (`TITLE_MAX`, `TEXT_MAX`); `{@anchor}` is the words on that anchor's element now, `{look}` is "Hover over" or "Press and hold", `{read}` says how all of a card is read, `{menu}` is "right-click it" or "press and hold it, then press the three dots", `[[term]]` links the lexicon |
| `lit` | a `read` or `watch` step's anchors, at most two |
| `presses` | a `do` step's anchors in press order; the coach lights one at a time and moves on at a press inside it |
| `allow` | the input that passes: `keep`, `land(name)`, `cast(name)`, `pass`, `pay('tap' \| 'auto')`, `endTurn`, `attack(names)`, `block(pairs)`, `target(name)`, `choose(answer)`, `stop(side, step)`, `manual` or `look` (no game input) |
| `done` | a test over the lesson facts (turn, step, pending decision, zones, combat, life, result) and the page facts (an anchor shown or enabled) |
| `hint` | what the coach says when another input is tried |

The cursor is the first step not done (`read` steps count once left) and is kept in `sessionStorage`, so a reload returns to it. A `read` or `do` step starts only while a decision of the learner is pending or the game is over; until then the coach shows the `watch` step before it, or "The game moves on".

## Table tour

The Help menu's "Table tour" (`features/table/tour`, `tourSteps.ts`) walks a seated player round a live table in eleven read steps and starts by itself once per browser. `TourCoach` draws it with the coach's light and card, without a lesson or a gate.

- A step names its anchors in order (`at`) and lights the first that resolves, so one step serves every layout (`own.mana` falls back to `own.pod`, `board:*` to `hand:*`).
- A step on a side tab brings the tab up first and folds a rail or sheet it opened when the tour ends.
- The card shows the step dots ("n of 11" on a phone), Skip tour, Back and Next; the arrow keys and Escape do the same. The table under it takes no presses.

## Page tours

The tours of "The app" (`pageTours.ts`; [web.md](web.md), Learn) run on the same coach card and light (`CoachTour`), drawn by `PageTourHost` over every page.

- A stop names page anchors in order (`decks.*`, `builder.*`, `create.*`, `lobby.*`, `review.*`, `lexicon.*`), the first drawn lit; with none drawn the card centres unlit. A lit part outside the window is scrolled into it.
- The page stays usable: the layer takes no pointer but on its card, which is no modal dialog. On a phone the card is a bar under the header.
- A part on another page shows "Continue the tour" with where to go and "Waiting for the page" in place of Next.

## Anchors

`web/src/features/learn/anchors.ts` is the registry: each anchor's id, what it names, a default label and its opener. An element carries `data-coach="<id>"` through `anchor(id)`; a zone of cards carries `data-coach-zone` and a card is found in it by `data-object-id`.

| Anchor | Names | Opener when hidden |
|---|---|---|
| `opening.hand`, `opening.keep`, `opening.mulligan` | the opening hand and its two answers | |
| `own.pod`, `own.life`, `own.board`, `own.graveyard`, `own.mana` | the learner's pod, life, board, graveyard, untapped sources and pool | |
| `own.lands` | the learner's lands | `own.lands-chip` (folded lands) |
| `opponents`, `shared`, `opp.pod`, `opp.life`, `opp.board`, `opp.graveyard` | the opponents' area, the middle strip and the bot's parts | |
| `turn.badge`, `turn.ladder` | the turn badge and the step ladder | `turn.badge` under 1024 px |
| `ask`, `ask.question`, `ask.card`, `ask.primary` | the drawn decision home, its question, the asking chip, its primary answer | |
| `stack`, `stack.top` | the stack chips, the Stack panel's top item | |
| `pass.primary`, `pass.end-turn`, `pass.more` | the primary button, End turn, the more-passing menu | `pass.more` where the dock is narrow |
| `hand`, `hand.menu`, `command`, `command.tax` | the hand dock, the hand order menu, the command slot and its tax | `table.menu` opens the hand order |
| `pay.tap`, `pay.auto`, `pay.clear`, `pay.confirm`, `pay.meter` | the first source's Tap, Pay for me, Clear, Confirm, the cost meter | `side.tab.stack` off a phone, `sheet.grab` on one |
| `attack.*`, `block.*`, `targets.confirm`, `commander.return` | the combat, target and commander-return answers | |
| `stops.side.theirs`, `stops.step.<Step>`, `fullcontrol` | the stops switch, a step's stop, Full Control | `stops.open` |
| `side.tab.log`, `side.tab.commands`, `side.tab.stack`, `log`, `commands` | side tabs and their panels | `side.open` on a rail or phone |
| `help.menu`, `help.lexicon`, `lexicon`, `lexicon.close`, `table.menu`, `preview`, `preview.keywords` | Help, the lexicon, the table menu, the card preview | `help.menu` |
| `hand:<name>`, `command:<name>`, `board:<name>`, `opp:<name>`, `stack:<name>` | the first card of that name (`*`: any) the pending decision can use, else the first | |

- An anchor resolves to exactly one drawn element, inside the window and on top at its centre. None or several is an error in development and tests; in production the coach centres its card and lights nothing.
- A hidden anchor with an opener lights the opener and reads "Open {opener's label} first", so steps name the same anchor in every layout.
- Each id is drawn once; a source test requires every registry id to occur once in `web/src` and no `data-coach` outside the registry.

## Gate

A lesson wraps its `Session` in `lessonSession` (`features/learn/lessonSession.ts`), which the game page creates in place of the plain session.

- `answer` passes only what the step's `allow` accepts; anything else is not sent and the coach says the step's `hint` or the default ("Not yet: play the Forest first").
- Everything that changes the game outside a decision is held unless allowed: manual actions, Concede, Full Control, stops, yields, automatic choices, take-backs. Preview, chat and resync pass.
- The table reads the pending decision narrowed (`narrow(decision, allow)`): a card the step does not ask for carries the hand reason `Lesson` ("Later"), and the primary button is disabled while `pass` is held.
- A selection that never reaches the server (an attacker picked, a source tapped) is free; its answer is checked when sent.
- A `do` step whose anchor does not resolve, or whose decision kind is not pending, for 3 s shows "This lesson lost its place" with Restart lesson; tests require it never shows.
- "Leave lesson" returns to Learn; "Play on without the coach" drops the gate and the coach.

The gate is a client teaching aid; the server runs an ordinary game and checks every answer.

## Coach

`features/learn/Coach.tsx` draws one layer over the table that takes no pointer except on its card; its light (`coachLight.tsx`) and placing (`coachLook.ts`, `coachPlace`) also draw the tours.

- Light: a 40 % scrim with a hole at each lit box, a 3 px ring in `--coach` (a hue no table ring uses) that pulses twice and rests, and a pointer that bobs toward the ring without covering it or page text (`pointerPlace`, `pointerChoices`).
- Card: the lesson's name, step dots, title, text and one foot line (Next, "Your move" or "Watch"); a menu with Leave lesson, Restart lesson and Play on without the coach; Back returns to earlier read steps.
- Place: beside the lit box on the first side with room, never over a lit box, the decision's answers, the primary button, an open sheet or the card preview; else the corner farthest from the lit box. On a phone a bar of at most three lines, under the top bar or above the hand dock, folding to its title on a press.
- Feedback: a finished step shows a tick for 300 ms; a held input shakes the card and shows the reason for 3 s in a polite live region; under reduced motion both are a colour change.
- A lesson table holds the card preview closed while the coach lights anything but a card to look at (`holdPreview`).
- The root carries `data-coach-step`, `data-coach-kind`, `data-coach-lit` (joined by `|`), `data-coach-press` and `data-coach-moment`, which the tests read.

## Tests

- Server (`crates/mtg-server/tests/it/tutorial.rs`): plays every lesson by its script (each decision is the scripted one, each answer legal, the game ends where the lesson's last step says), checks the cards (Verified, printed, nothing by hand) and that the game is unlisted. It writes `web/src/features/learn/traces/<id>.json` and fails while a committed trace is stale.
- Steps (`lessons.test.ts`): walking each trace, every decision meets a `do` step whose `allow` accepts the scripted act and refuses every other option; each `read` step is entered while a decision is pending; every step is reached; limits and anchors hold.
- Gate (`gate.test.ts`): decision kinds against allowed and refused answers; `narrow` keeps exactly the allowed options; every game-changing `Session` method is held by default.
- Tours: `tour.test.tsx` and `PageTourHost.test.tsx` (word limits, anchors, one lit anchor, keys, tabs); `e2e/help-tour.spec.ts` (every table-tour step at 1400, 1024 and 390 px with two and four seats; the lexicon and Create tours).
- Anchors (`e2e/learn-anchors.spec.ts`): every lesson at 1920 × 1080, 1366 × 768 and 390 × 844 with touch; each lit anchor is one element in the window and on top, the ring's box equals it, and the coach card covers no lit box or kept-clear part.
- Course (`e2e/learn-course.spec.ts`): the same three layouts play every lesson to its end with one generic walker (`learnWalker.ts`): Next on a read step, the ring's centre on a do step, wait on a watch step; before each do step it tries the held inputs and requires the game unchanged and the reason shown. It presses only once the page is still (`settle`).
