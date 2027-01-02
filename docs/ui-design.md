# UI design

The rules the web client is built to. How they are built is in [web.md](web.md).

| Topic                                                                 | Section                                                                                                               |
| --------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| What every screen follows; motion and timing of a press               | [Principles](#principles), [Feel](#feel)                                                                              |
| Pick a colour, a size, a radius, a breakpoint                         | [Design system](#design-system)                                                                                       |
| Where a part of the table stands and how cards fit                    | [Table layout](#table-layout); a player's pod: [ui-seat.md](ui-seat.md)                                               |
| Show whose turn and which phase it is                                 | [Turn and focus](#turn-and-focus)                                                                                     |
| Show what was played: moves, marks, stack, arrows                     | [Playing is legible](#playing-is-legible)                                                                             |
| Where a question stands, its window, its keys                         | [Decisions](#decisions), [Detail and windows](#detail-and-windows), [Keys](#keys)                                     |
| Say what an effect or a combat will do                                | [Forecast](#forecast)                                                                                                 |
| Word and shape a question; when a press answers and when Confirm does | [Flows of several steps](#flows-of-several-steps), [Each kind](#each-kind)                                            |
| Take back a step of a cast                                            | [The line of steps](#the-line-of-steps), [The way back](#the-way-back)                                                |
| Say why a card cannot be played                                       | [The hand](#the-hand)                                                                                                 |
| Draw an Aura, a state, a counter, a ring                              | [Attachments](#attachments), [States of a card](#states-of-a-card), [Marks that can be seen](#marks-that-can-be-seen) |
| Do by hand what the engine does not run                               | [Manual commands panel](#manual-commands-panel)                                                                       |
| Change Play, the lobby or a page beside the table                     | [What people come for](#what-people-come-for), [Game browser and lobby](#game-browser-and-lobby)                      |
| Keep the pace from telling a hand                                     | [Priority, stops and information leaks](#priority-stops-and-information-leaks)                                        |
| Why a rule is what it is                                              | [What the rules rest on](#what-the-rules-rest-on)                                                                     |
| Finish a change                                                       | [Definition of done](#definition-of-done)                                                                             |

## Principles

| Principle                     | Applied here                                                                                                                                                                                                                                                                                 |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Visibility of system status   | Turn, phase, connection and automatic passes are always on screen                                                                                                                                                                                                                            |
| Consistency, real-world words | One token set, button hierarchy and row pattern; Magic's words, Arena's pass labels; a question keeps its form whatever the number of cards                                                                                                                                                  |
| Control and freedom           | Concede, Stop passing, Not ready and Leave are one reversible step                                                                                                                                                                                                                           |
| Error prevention              | Confirm only what cannot be taken back (Concede; Close game, Leave game and Remove in the lobby); a disabled Join says why; illegal cards dim                                                                                                                                                |
| Minimalism, disclosure        | One primary action per region; the rest one menu level down; key hints on buttons                                                                                                                                                                                                            |
| Visual hierarchy              | Hand, pass button and life are biggest; state colour only for turn, phase, priority and legal                                                                                                                                                                                                |
| Proximity                     | A seat pod groups name, life and zones; 8 px inside a group, 16 between                                                                                                                                                                                                                      |
| Contrast and focus            | 4.5:1 text, 3:1 edges and rings, focus never covered, colour never alone                                                                                                                                                                                                                     |
| Motion and timing             | 100 to 300 ms, ease-out in; nothing delays an answer; a working state past 1 s                                                                                                                                                                                                               |
| Nothing hidden, nothing jumps | A decision moves no board: it is answered in a home of fixed size ([Decisions](#decisions)) and the middle strip is one line at all times; only a window for cards not on the table covers boards, and V shows the table through it; a line too long is cut with its whole text in a tooltip |
| Fair share                    | Every board stays readable: the boss's cards are at least about two thirds of yours where its board is like theirs                                                                                                                                                                           |

### Feel

The rules of motion and interaction for the table, lobby, deck pages and Delves. Motion is CSS transforms, opacity and filters, or the Web Animations API, never a re-render per frame; nothing waits for it, input stays live, and `prefers-reduced-motion: reduce` turns it into still marks.

| Rule                | Here                                                                                                                                                                                                                                                                                                         |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Squash and stretch  | A press squashes a control or card to 0.97; an attacker stretches 4 % along its lunge; a hit squashes to 0.94; a Delves vote or shop buy beats the chosen card and its count pops (`beat`, `TickingCount`)                                                                                                   |
| Anticipation        | An attacker that taps lies down first and lunges after (`fx-tap-lunge`); attackers and strikes draw back first; a flying card dips to 0.94 as it leaves                                                                                                                                                      |
| Staging             | The newest stack chip is raised and rises in, older chips sit at 0.8; an attacked seat flinches and lights; during the viewer's board choice everything outside it dims to 0.4, otherwise nothing below 0.8                                                                                                  |
| Pose to pose        | Every move is three to six keyframes (leave, peak, land, settle) in `fx.css` or `travel.ts`                                                                                                                                                                                                                  |
| Follow through      | A landing card and an entering permanent overshoot about 4 % and settle; a released press springs back past 1                                                                                                                                                                                                |
| Slow in, slow out   | Card legs ease per keyframe; entrances ease out, exits ease in; linear only for clocks                                                                                                                                                                                                                       |
| Arcs                | A card in flight bows off the straight line by 12 % of the way, 24 to 96 px (`arcBow`); a card added in the builder flies into its line and a removed line slides out (`deckTravel`)                                                                                                                         |
| Secondary action    | The hit flashes and its number floats; an attacker's edge glows; a resolved spell's mark rides on it                                                                                                                                                                                                         |
| Timing              | Presses 60 ms in and 220 ms back, card legs 380 ms, attacks 500, hits 550, strikes 1.1 s there and back; a batch's whole sequence under 1.7 s                                                                                                                                                                |
| Exaggeration        | A hit flashes (brightness 1.9) and shakes 5 px; a life total pops to 1.25 with a coloured flash                                                                                                                                                                                                              |
| Solid drawing       | Cards cast a shadow on the felt, a lifted hand card a deeper one; a tap turns the face about its centre; the coin turns in 3D                                                                                                                                                                                |
| Appeal              | One look, one set of motion tokens, the same moves in every layout                                                                                                                                                                                                                                           |
| Fitts and hit areas | Pass, Next, Resolve and Attack are the largest buttons, bottom right; under a coarse pointer every button and chip has a 44 px hit area, under a mouse 24 px (`hit-area`, a pseudo-element, never the layout), and the step ladder opens below the bar with named stops of 56 by 44 px (`StepLadder` `zoom`) |
| Hick                | One primary answer and at most about six choices at once; more go to a window with a search. Six is a habit and no limit: nine abilities in view are better than six and a "more" button                                                                                                                     |
| Miller              | Groups of at most about seven: stack chips fold into "×N" and "+N more", lands fold into counts, deck lists group by type                                                                                                                                                                                    |
| Doherty             | A press shows in the same frame; an answer closes its prompt at once (`answerPending`); an answer unanswered after 400 ms shows a quiet ring in the strip (`WorkingMark`); a card cast or played leaves its slot on the press and returns on a refusal (`handLeaving`)                                       |
| Postel              | Deck import takes Arena, MTGO, Moxfield and plain lists; search ignores case and accents; number fields take typing and steppers                                                                                                                                                                             |
| Jakob               | Arena's layout and words: hand at the bottom in an arc, opponents across, the pass button bottom right, Space to pass; a card dragged up out of the hand onto the table is played                                                                                                                            |
| Frequency           | Pass, Next, Resolve and Attack are gold and swell once when they come to the viewer; stops one press away; manual commands in the side panel; rare actions in menus                                                                                                                                          |
| Sound               | A batch's public events only, so every seat hears the same and no sound tells a hidden card; at most three a batch, none for a snapshot; nothing waits for a sound                                                                                                                                           |
| Reduced motion      | Nothing travels, scales or shakes: marks and outlines stand for the effect's time                                                                                                                                                                                                                            |

## Design system

The look is Spellforge, a dark fantasy table: a lit green felt with a dark rim, warm plaques for pods, tiles and the strip, a brass hairline on seat frames and docks, cards that cast shadows, ivory text, Cinzel for life, seat names and page titles, and a gold main action with a glow. Each seat has its own hue on its pod's top edge and life figure.

Tokens are CSS variables in `index.css`, mapped by `@theme inline`; shadcn's names stay. `tokens.test.ts` checks the contrast of every text, edge and ring pair in both themes and the scales below; `tokenUse.test.ts` keeps hard-coded colours, sizes and off-scale text out of `components/` and the pages beside the table. A state tint (`bg-success/12`) is for the page, panels and menus, not the table.

| Role                                                    | Use                                                                                                                                                                               |
| ------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `background`, `surface`, `table`, `raised`              | page; panels and rows; boards and sunken zones; menus and dialogs                                                                                                                 |
| `foreground`, `muted-foreground`                        | text (15:1 or more); secondary text (5.7:1)                                                                                                                                       |
| `border`, `border-strong`, `ring`                       | separators; field and control edges (3.7:1); focus, 2 px plus 2 px offset, set once for `:focus-visible`                                                                          |
| `primary`, `on-primary`                                 | main action, current page, selection                                                                                                                                              |
| `turn-you`, `on-turn-you`, `turn-you-edge`, `turn-them` | your-turn pill and banner (gold); pod edge and ring; opponent turn marker                                                                                                         |
| `phase-<id>`, `-soft`, `on-phase-<id>`                  | accent, tint and text of the four phases; the live `phase`, `phase-soft`, `on-phase` follow `data-phase`                                                                          |
| `success`, `warning`, `destructive`                     | ready; urgent clock; lethal and Concede                                                                                                                                           |
| `selected`, `on-selected`                               | a chosen card or target: crimson, apart from `destructive` and the attackers' gold, with a check badge                                                                            |
| `mana-<colour>`, `on-mana-<colour>`                     | pip fill and ink, the same in both themes, 5.6:1 or more                                                                                                                          |
| `felt`, `felt-rim`, `brass`                             | the table's felt and rim (text on both at 4.5:1); the hairline of frames and docks                                                                                                |
| seat hue                                                | `seatHue(seat)` as `--seat-hue`: the seat dot, a 2 px top edge on its pod and tile (`SEAT_EDGE`) and its life figure (`SEAT_LIFE`, 4.5:1 at every hue); a boss keeps its own edge |

| Token       | Scale                                                                                                                                                                                                                                                                                                              |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Spacing     | 4 px base: 4, 8, 12, 16, 24, 32, 48, 64                                                                                                                                                                                                                                                                            |
| Type        | Geist; Cinzel (`font-display`) for life, seat names and titles. `text-label` 11/16 card labels only, `text-xs` 12/16, `text-sm` 14/20 UI, `text-base` 16/24, `text-lg` 18/28, `text-2xl` 24/32, `text-life` 36/40 tabular, `text-display` 32 to 48; weights 400, 500, 600. Card text on the table is 12 px or more |
| Radius      | `rounded-md` card 6, `rounded-lg` control 8, `rounded-xl` panel 12, `rounded-full` pill                                                                                                                                                                                                                            |
| Elevation   | e1 rows, e2 menus, e3 dialogs; dark lifts the `raised` surface instead. On the table: `plaque` (pods, tiles, strip), card shadows, `dock` (hand and controls) under a brass hairline, `action-glow` on the main action                                                                                             |
| Motion      | `duration-fast` 100 ms, `base` 200, `slow` 300; table effects at most 600 ms (`fx.css`); `ease-out` in, `ease-in` out; under `reduce` opacity only                                                                                                                                                                 |
| Icons       | lucide-react: 16 px in dense rows, 20 in controls, 24 in menus; always a label or `aria-label`; mana symbols in `ManaPips`                                                                                                                                                                                         |
| Breakpoints | XS under 640, S 640 to 1023, M 1024 to 1279, L 1280 to 1599, XL 1600 up; `aside` 87rem (a 16rem column fits beside a `page` column); container queries and `clamp()` inside the table                                                                                                                              |
| Page width  | `narrow` 28rem (a form), `page` 48rem (reading), `wide` 72rem (a table of rows), `wider` 90rem (the builder)                                                                                                                                                                                                       |

- Button heights 24, 32, 36 and 44 px (44 under `pointer: coarse`). A component draws no focus style of its own.
- Every control has default, hover, active, focus-visible, `aria-disabled`, loading, invalid with text, empty, error and offline states.

## Table layout

The table is a `100dvh` grid that never scrolls the page: opponents on top, the hand on the bottom edge, the pass buttons bottom right, as in Arena.

```
+-----------------------------------------------+------+
| top bar: turn badge, step ladder, menu |     |
+-----------------------------------------------+ side |
| opponents: pods and boards | tabs |
+-----------------------------------------------+ Cmds |
| shared: stack chips, status, ticker (one line) | Log |
+-----------------------------------------------+ Chat |
| own: pod, lanes: creatures; lands, other | Stack |
+-----------------------------------------------+      |
| hand dock | controls dock |     |
+-----------------------------------------------+------+
```

| Region         | Content                                                                                                                                                                                          |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| top bar        | home, turn badge, step ladder (from 1024 px), menu; 44 px                                                                                                                                        |
| opponents, own | a pod and board per seat; the rows share the room by what their boards hold                                                                                                                      |
| shared         | one status line of fixed height (36 px, 28 on a phone): stack chips, the waiting line and notes, the ticker; it asks nothing ([Decisions](#decisions))                                           |
| hand dock      | whole cards in one gentle arc, overlapping into rows only when they do not fit; hover or focus lifts a card and opens the preview                                                                |
| controls dock  | a quiet head line (take-backs, the passing line, the Stops button), the decision's sentence and the pass buttons, primary bottom right; one form at every width; on a phone a bar under the hand |
| side           | Commands, Log, Chat and Stack tabs with unread counts: L, XL a 272 to 304 px column the viewer can fold to a 44 px rail; M a rail opening a panel over the table; S, XS a sheet from the top bar |

- Lanes: a board draws lands, creatures and other permanents in lanes; creatures face the middle of the table, lands left, others right, an opponent's board mirrored. Lanes never overlap, an empty lane takes no room, and the command zone, graveyard and exile are in the pod.
- Fit: the largest card width at which some band shape fits every lane; cards shrink in steps of about 8 %, hold their size until they no longer fit or clearly have room for a larger one, and at the 44 px floor the zone scrolls with an edge fade and a "+N" count. Creatures are the largest cards on a board.
- A hand that scrolls says at its edge how many cards stand past it ("+2"); a press brings them into view.
- Stacks: permanents equal in everything a card shows merge with a ×N badge (lands and tokens at once, others under 64 px); a stack opens in place while a prompt needs a member; one that priority opened stays open until the turn ends, so a pass moves and resizes nothing.
- Lands fold: on a grid and a phone every board carries a lands chip ("Lands 7"); a desktop grid shows lands, a phone folds them, the menu's "Show lands" turns every board, and a prompt beyond priority that marks a land lays them out.
- Seats: 2 draws one wide opponent board beside a pod column; 3 and 4 columns of line pods; 5 or more, or a column under 280 px, a tile strip and one focused board that follows the active seat (Focus mode) and in your own turn shows the opponent whose spell is on top of the stack or who fights, else the one shown last: a pass of priority changes no board. A pressed board stays until "Follow the turn" on a wide table, and until the next turn begins on a phone, where the acting player would else be out of sight.
- Room between boards: opponent boards shrink before yours; at a grid your creatures keep 60 px first and reach 90 px before the opponents' boards keep their last step of size; no opponent's cards are wider than yours. A row keeps the height its boards draw cards in, and your board takes what the opponents' cannot use.
- Your pod column also takes the corner the strip leaves beside it, so it is 44 px higher than your board's row and keeps its place while a choice overlay trades the strip and your board.
- Pods hold still: each row is one line of fixed height (what does not fit whole is counted in a "+N" that lists it), slots stay for what comes and goes, and a pod column's parts follow from its height and the cards in its piles; it fills its column. What it says and what gives way: [ui-seat.md](ui-seat.md).
- Teams: pods and tiles carry the team chip in the team's colour; in Two-Headed Giant the shared life is large on the team's first seat and small with "shared" on the teammate's.
- Boss mode: the boss's side on top with its abilities as chips, the party's boards over yours; the boss's side keeps its pod and an empty board from the start so nothing jumps ([web.md](web.md), Delves).
- Empty boards: an opponents' row keeps at least a quarter of the room and says "No permanents on the battlefield"; your row is never smaller than theirs.
- Opening hands (off a phone): the hand, the question and Keep and Mulligan stand in one panel centred over the table, clear of your pod; only the opponents dim.
- Phone (XS): top bar, a pod strip, the focused opponent board, your board, the strip, the hand dock and the decision bar; lands folded, no card under 64 px (the board scrolls), card prompts in a window.

## Turn and focus

Whose turn it is stays on screen. Cues decorate the batch that arrived: none waits, delays an answer or adds a cadence, and their text comes from public events, the same for every seat ([Priority, stops and information leaks](#priority-stops-and-information-leaks)).

| Cue         | When                            | Shows                                                                                                                                                                                                                                                                                                                                                | Reduced motion           |
| ----------- | ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ |
| Turn badge  | always, in the top bar          | the phase icon, "Your turn · 5 · Precombat main" (accent fill) or "Bo's turn · …" (tint, accent edge), "Bo left · …" while the turn goes on without its player                                                                                                                                                                                       | unchanged                |
| Turn banner | the turn or active seat changes | "Your turn" or "Bo's turn" in the top bar's free room; 250 ms in, 600 held, 150 out; no pointer                                                                                                                                                                                                                                                      | 100 ms fades, held 1.5 s |
| Active seat | during its turn                 | the seat's name on a filled plate and a 3 px frame around its pod and board, gold on your turn, blue on another seat's (`TURN_PLATE`, `TURN_FRAME`); its tile has a 3 px inner edge; a dot after a priority holder who is not active; your pod's `your-turn-cue` pulses twice and rests; Focus mode follows the active seat with a 150 ms cross-fade | static ring              |
| Ticker      | every batch                     | the newest non-minor log line, plus "Skipped Upkeep, Draw" when the viewer's steps passed without a window                                                                                                                                                                                                                                           | static                   |
| Ladder      | a step changes                  | the current step lit in the phase accent, passed steps filled, a skipped step dashed for 1 s                                                                                                                                                                                                                                                         | no sweep                 |

- The plate's room is kept on every turn and the frame is an outline, so a change of turn moves nothing.
- Only your own skips are explained ("You had no plays"); another seat's pass never says whether it was automatic, how long it took or who is deciding.
- The feed is pure over the batch; a leak test requires equal feeds for games that differ in one hidden card ([web.md](web.md), Turn cues).
- A polite live region announces the banner, and whom the game waits for once the wait has lasted 1.5 s: priority goes round the table with every spell; the tab title carries "Your turn · ".

### Phase themes

Four themes mark the phase; a step maps to one by the step alone (`turn/phase.ts`), with an icon and a name beside the hue.

| Phase     | Steps                                | Icon    | Hue            |
| --------- | ------------------------------------ | ------- | -------------- |
| Beginning | untap, upkeep, draw                  | sunrise | blue           |
| Main      | precombat and postcombat main        | wand    | bluish green   |
| Combat    | beginning of combat to end of combat | swords  | vermillion     |
| Ending    | end step, cleanup                    | moon    | reddish purple |

The table root carries `data-phase` and `phase.css` points `phase`, `phase-soft` and `on-phase` at that set on the bar and the strip (neutral outside turns). The theme reaches the top bar's 3 px rule, the turn badge, the ladder, the strip's 2 px edge and a wash of 5 % over the table.

- Never colour alone: the badge and ladder carry the icon and name. The hues follow Okabe and Ito; none is yellow or orange, the gold of your turn.
- Text on accent and tint 4.5:1; the accent against every surface 3:1; any two accents, and an accent and the gold, differ by CIEDE2000 12 or more under full vision and the three dichromacies (`phaseTokens.test.ts`).
- A theme change fades in 200 ms, at once under reduced motion.

## Playing is legible

Every play reads on the table without the log: what was played, from where, at what and what it did. A cost in a sentence (a reason, a log line, a question, a chip) is drawn as the mana symbols of a card's cost, at the height of its words. The moves decorate the batch that arrived and come from public events only, as the effects of [web.md](web.md) (Table feedback).

### Moments

A move is a picture of the card (a card back where the viewer may not identify it) flying on an `aria-hidden` layer. A place is a card (`data-object-id`) or a zone anchor (`data-fx-anchor`, a pod's `data-zone` chip). A mark is a still attribute on a card (`data-fx`).

| Moment                       | Comes from                                                  | Moves                                        | Marks                                                           |
| ---------------------------- | ----------------------------------------------------------- | -------------------------------------------- | --------------------------------------------------------------- |
| Cast                         | `SpellCast`                                                 | source to stack                              | spotlight, then target arrows                                   |
| Activate, trigger            | `AbilityActivated`, `AbilityTriggered`, `AbilityPutOnStack` | an ability chip from the source to the stack | `activated`, `triggered`                                        |
| Target                       | `ObjectView.targets`                                        | none                                         | `targeted` while on the stack; arrows                           |
| Resolve, counter, fizzle     | `ResolutionEnded`                                           | stack to battlefield or graveyard            | `resolved`, `countered`, `fizzled`                              |
| Enter                        | `Entered`                                                   | from its last zone unless the stack          | `entered`                                                       |
| Die, exile, bounce           | `CreatureDied`, `ZoneChanged`                               | ghost, then to graveyard, exile or hand      | `died`, `exiled`, `bounced`; an arrow from the resolving object |
| Draw, play land, other moves | `CardDrawn`, `LandPlayed`, `ZoneChanged`                    | old zone to new zone                         | `drawn`, `entered`                                              |

- A spell cast and resolved in one batch plays both legs with the spotlight between, so no spell happens unseen.
- A batch plays its moves in event order, `--fx-stagger-ms` apart, at most `MAX_MOVES` (8); the rest are marks only. A newer batch finishes an older one's moves at once.

### Motion tokens

| Token               | ms  | Use                                                                          |
| ------------------- | --- | ---------------------------------------------------------------------------- |
| `--fx-travel-ms`    | 380 | one leg of a move                                                            |
| `--fx-spotlight-ms` | 900 | the large spell after another seat's cast; the viewer's own stands 0.6 of it, and their next question ends it |
| `--fx-stagger-ms`   | 120 | between the moves of one batch                                               |
| `--fx-arrow-ms`     | 250 | an arrow draws in                                                            |
| `--fx-mark-ms`      | 600 | a mark                                                                       |
| `--fx-arrive-ms`    | 300 | the newest stack chip and a drawn card rise and settle                       |

A whole sequence stays under 1.7 s; `--fx-slow` stretches all of them. Under reduced motion nothing travels or scales: marks, the spotlight and arrows appear without motion.

### The stack

- While priority goes round the table nothing in the strip moves: over a stack a wide strip keeps the room of the waiting line and leaves out the ticker, which the top chip and the log say too (`SharedStrip`), and the button that enlarges a board stands before the signs that come and go on a pod.
- Stack chips carry the spell's picture (an ability its icon); the top chip adds a targets line ("→ Hill Giant, Bo", at most 3 names) and its controller's dot; a screen reader hears ", targeting Hill Giant and Bo".
- The top chip of an ability says after the name what it does (`abilitySays`): the effect alone, without what triggers it, its cost, reminders or an ability word. The words take the line's room: beside them the strip leaves out who has priority and what just happened, which only say the name again. The name is cut only when the words need its room.
- A phone's strip, upright or on its side, has the room for who and at whom alone. Where more than two play, its top chip names the controller ("Dee:", "You:") and the player of each target ("→ Cy's Hill Giant, you +1", at most 2 named), for a dot and an arrow do not name a player who is off the screen.
- What the ability does stands in a phone's dock instead (`StackNote`): "Dee → Cy's Hill Giant: Destroy target creature." and under it what waits, "Then Soul Warden ×3, then 2 more". It has one place whether the seat is asked or passed for, is read whole up to about 150 letters, says of a keyword alone what it means, gives way to every question but priority and its last line to a clock, and opens the Stack tab at a press. A window of revealed cards may lie over the strip, never over the note. While something is on the stack the strip of a phone leaves out what just happened; upright its dock says whom the game waits for.
- The same place says what cost the viewer life or a permanent since the last question over an empty stack, and by what: "Cy's Goblin Trashmaster: you lost Arcane Signet. Combat: −4 life by Goblin ×2." (`happenedSince`, the newest first; under the words of the stack it takes the lines they leave). It tells public events only and leaves out what the viewer's own cards did and what paid for a cost; a watcher and a replay have none.
- From the start of your turn to your first play the same place tells the round of the others (`RecapWords`): "Cy's creatures: 29 power, you have 10 life. You: −21 life (Cy's attack). Di's Blasphemous Act: Bo lost 3, Cy lost 4 (Hakbal). Attacks: Bo → Cy; Cy → you, Di. New: Di's Teferi." A table wide enough and a phone on its side say it on the two lines of the strip, which is empty then. It adds up what every seat sees, in one order: what threatens you, what it cost you and by whom, who is out, who lost what, who attacked whom, what came. One loss is a name and twenty are a number; "none" stands where nothing happened. It asks nothing, moves nothing and has no press of its own but the log behind it; a stack takes its place for as long as it stands. While an answer is on its way the words of the wait are for a screen reader alone, so the recap keeps its lines. ([since.md](../research/since.md))
- A crowded stack stays one row: a run of one source's ability folds into "×N", and chips past the strip's width give way to "+N more: <name>", which names the next item where the strip is 50rem wide and opens the Stack tab; the name has one width, so which item folds never changes what fits. An item that leaves fades over the chip that followed it, which stays in its place on show.
- Arrows run from the top chip to each target while it is on the stack (at most 6); hover or focus on a chip draws that item's. A target that is gone drops out; an item with none left says "no legal target".
- The spotlight is the card large over the strip with a caption (who casts, name, targets); it takes no pointer and never stays.
- A mark is a badge with an icon and a word (`FxMark`), its colour from a token; `markTokens.test.ts` holds the contrast.
- The Stack tab shows the top item large with its text, targets and forecast, outlined as what resolves next; a question it asks this seat stands under it.

### Decisions

Every decision has one home that holds its question and answers; who asks and the layout choose it. The board shows what can be chosen and what will happen.

| Asked by | Kinds                                                                         | Home                                                                              |
| -------- | ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| the game | priority, the opening hand, cards to the bottom, discard, attackers, blockers | the controls dock                                                                 |
| a card   | how to cast or activate it: way, optional costs, modes, a number              | a box at the card; on a phone the bar                                             |
| a card   | every other kind                                                              | under the asking item in the Stack panel while the Stack tab shows, else the dock |

| Layout                | A card's question                                                        | The game's question |
| --------------------- | ------------------------------------------------------------------------ | ------------------- |
| L, XL, column open    | the panel; the Stack tab comes forward and gives the tab back afterwards | dock                |
| L, XL folded; M and S | dock, led by the asking card's chip; the lit Stack icon opens the panel  | dock                |
| XS (phone)            | the bar; a payment grows it into a sheet over the hand                   | bar                 |

- A viewer who turns to another tab mid-decision gets the question in the dock; nothing else moves a home.
- Panel block, top to bottom: a kicker ("Asking you", "Resolving now · asks you", "<cause> · trigger 2 of 3"), the asking card with the asked clause marked, the question, one reading line, the detail, the clock and the answers as a fixed 44 px foot; only the detail scrolls. Under it: "Below it on the stack".
- Dock form: the asking chip, a reading line, the question and the answers where the pass buttons stand, primary at the right. On a low window the clock's words have a line of their own under the chip. While the panel is the home the dock keeps the stops and one quiet line, "In the Stack panel" (A), which does not look like an answer; a payment's answers stand in the dock itself, Confirm where the pass button does, with its details in the panel.
- The bar keeps its height in every prompt; the payment sheet is at most 330 px and its handle folds it back.
- On touch a finger held on a card reads it large, wherever the card is and whatever a tap on it does; a picked card never rests large over the cards still to choose from.
- The opening hand keeps its centred panel; on a phone the hand dock shows the hand and the bar (on its side the controls dock) holds Keep and Mulligan.

#### Detail and windows

| Detail                                                                                            | Panel is the home                       | Dock or bar is the home                                                           |
| ------------------------------------------------------------------------------------------------- | --------------------------------------- | --------------------------------------------------------------------------------- |
| yes or no, a mana colour                                                                          | buttons                                 | buttons                                                                           |
| a number, up to four options                                                                      | buttons                                 | buttons; a phone's window, since its bar has no row for them                      |
| modes, optional costs, trigger order, divided amounts, damage, piles, replacements, a name        | a list under the question               | a window over the dock; a sheet on a phone                                        |
| a payment                                                                                         | circles, then sources by what they make | meter and answers in the dock, sources pressed on the board; the sheet on a phone |
| cards on the table, any number while all of them are in sight, up to twelve where a board scrolls | pressed on the table                    | pressed on the table                                                              |
| cards not on the table, or more than twelve that do not all stand in sight                        | a window                                | a window                                                                          |

- A window groups cards by owner, dims what cannot be chosen and carries the question in its foot (not on a phone, whose bar says it right below). On a table too low for it over the dock it stands beside the dock, without the question. No combat or target line runs across it.
- The answers stay in the home, so View table (V) hides the window without losing them. Pick on board (V) hands the choice to the table; copies of one card carry the same number in the window and on the table.
- A board that scrolls says how many cards of a question lie below its edge; a press on it scrolls to them.
- When a press answers and when Confirm does: [Flows of several steps](#flows-of-several-steps), rule 3.
- A payment opens laid out: its sources stand dashed with "pays U" and Confirm pays it; Clear empties it, and "Pay for me" lays it out again.
- A mark on a card never covers its numbers: the word of an asking card stands beside the box of power and toughness, above it on a narrow card. A question draws the symbols of what it asks for.
- A notice of the server goes with the next answer. What a hidden window leaves on the table ("Show the window") has a surface of its own.
- A bar with a boss's phase, a list of effects or house rules in it is crowded: in less than 72 rem it drops the words "Magic", "House rules" and the step's phase, then the end of a long name, before a button leaves the window.
- A run of triggers shows done entries ticked, the asking one expanded, the next numbered; "Always Yes", "Always No" and "Always use this order" stand under the answers.
- An answer never changes place between prompts of one kind; No keeps the right end and the focus.

#### The board

| Mark     | On                                                     | Look                                                                    |
| -------- | ------------------------------------------------------ | ----------------------------------------------------------------------- |
| legal    | what a press can choose                                | gold ring with a dark gap and a glow; a pod or tile a "Target" tag      |
| chosen   | what is chosen                                         | crimson ring and a check                                                |
| proposed | sources of a laid-out payment                          | dashed primary edge, turned, "pays U"                                   |
| asking   | the asking card, and the top item's source at priority | gold glow, "asking"                                                     |
| the rest | everything else during a board choice                  | opacity 0.4 (a picture at half light), less colour; names stay readable |

- A board choice is answered by pressing the table: targets, cards on the table, a payment, attackers, blockers, damage. Priority is not one; it dims only unplayable hand cards.
- In Focus mode a tile says how many legal targets its board holds; a press focuses the board.
- A question that harms what it chooses (`AskingView.harms`: the bots' aim, worked out by the server) puts the likely targets first: a window opens with the opponents' cards in sight, each group named after its owner.
- Marks and dimming are the viewer's own.

#### Forecast

A card or player an effect is about to change wears a forecast badge across its middle, clear of the name, in the fewest words.

| When                                        | On                                                   | Says                                                                                                                                        |
| ------------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| an item is on top of the stack (every seat) | each object and player it will change                | "+3/+3 → 7/7", "3 damage · will die", "will be destroyed" (never "destroyed": it reads as done), "−3 → 37"                                  |
| the viewer points at a legal target         | that target                                          | its tip: "Press to target · 3 damage, survives"                                                                                             |
| a payment is proposed                       | its sources                                          | "pays U"                                                                                                                                    |
| combat damage is ahead                      | attackers, blockers, attacked planeswalkers and pods | deals, takes, "Dies"; a pod the life after it ("→ 17", never a bare "-3": it reads as done); the dock totals ("Deal 6", "Take 12 · lethal") |

- The engine works a forecast out on a copy of the game from public objects only (`ObjectView.forecast`); an item whose result hangs on a choice, a hidden card or chance has none. The client never reads one off card words.
- The panel's top item repeats it as a line; it is the same for every seat and waits for nothing.

#### Hover and focus

- A stack item in the panel, a stack chip or the asking chip, on hover or focus, shows the large preview beside the panel, lights its source and targets and draws its arrows, during every decision; a press pins it on touch. It narrows before it covers a card the question offers.
- A player reads any card without playing or choosing it, by one rule on every device: hold the card. A right click does the same and brings its commands; R reads the card under the mouse or the focus. A place that shows a card follows the rule whatever a press there does.
- Reading is still: the question, the boards and the clock stay as they are, the panel stands clear of the question's words and answers, and the press that closes it does nothing else.
- The tip of a legal object says what a press does; a panel row that names a card lights that card.

#### Keys

| Key             | Does                                                                                                                                                                                                           |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Arrows          | with nothing focused, land on the first lit card (the hand's first at priority); then move along its row; during a board choice go to the nearest lit object that way, over unlit ones and from board to board |
| Home, End       | the first and the last card of the row; during a board choice the first and the last lit object of the board                                                                                                   |
| A               | moves the focus to the answer: the filled button, else the first mode, player or lit card, and what backs out last                                                                                             |
| Tab             | from the answers through the detail, then the lit objects of the table (opponents, own board, hand); unlit ones are skipped during a board choice                                                              |
| Enter, Space    | on a lit object chooses it; Enter with nothing focused, and Space on a card already chosen, press the primary answer                                                                                           |
| Escape          | closes a preview, then clears a search, then hides a window, then presses Cancel                                                                                                                               |
| R               | reads the card under the mouse or the focus, and closes it again                                                                                                                                               |
| M               | opens the commands of the card being read                                                                                                                                                                      |
| Backspace       | goes back one step of an announcement                                                                                                                                                                          |
| V               | shows the table through a window, and the window again                                                                                                                                                         |
| keys on buttons | press that answer; the players of a target question have 1, 2 and on; a discard numbers the cards of the hand, and Enter confirms                                                                              |

Focus starts on the answer the clock would give. A card keeps the focus only while the new question takes it (`useLetGo`), so Enter presses the main answer and an arrow lands on what is lit. Every motion of a decision is still under reduced motion.

### Flows of several steps

A flow is everything from the first press on a card to the last answer its cast, activation or resolution asks. Every flow follows the same eight rules, so a player who knows one card knows them all. The evidence is in [What the rules rest on](#what-the-rules-rest-on); _guess_ marks a choice no source settles.

| Rule                                                                            | Means                                                                                                                                                                                                                                                                                                                                                                                             | Because                                                                                                                                                                                           |
| ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. How is asked at the card                                                     | Which ability, which face, how to cast, optional costs, modes and X open beside the pressed card, one line for each, the plain way first, always in the same order, with the cost on the line                                                                                                                                                                                                     | A fixed order is learned by habit, and the far side of the screen is about 1,000 px from the hand; the place for modes and X is a guess                                                           |
| 2. What lies on the table is pressed on the table                               | Targets, cards to sacrifice, sources of mana; the question and its answers stand in the home                                                                                                                                                                                                                                                                                                      | Pointing is faster than dragging, and a list hides which card is meant                                                                                                                            |
| 3. A press is enough while it can be taken back; Confirm stands where it cannot | While a spell or ability is announced, the last pick of an exact or full number answers. A number the player may still leave open ("up to two" with one chosen), and every choice of several while something resolves, waits for Confirm. One permanent, or up to one, answers with its press in both cases, as one target does; a card out of a hand, a library or a graveyard waits for Confirm | Other clients ask for a Confirm after several targets because they cannot go back a step; that rule 4 replaces it is a guess                                                                      |
| 4. What is chosen stays in sight and is the way back                            | One line of chips over the question: "Kicker", "2 modes", "X = 3", "→ Serra Angel". A press on a chip asks that step again and keeps those before it; Backspace goes back one                                                                                                                                                                                                                     | Where the only way back is Cancel, one wrong target of several loses them all                                                                                                                     |
| 5. The payment is laid out                                                      | It opens as the game would pay it, on the board and in the home; Confirm pays, a press on a source changes it, a cost of nothing asks nothing                                                                                                                                                                                                                                                     | 94 % of 1,557 casts and activations end in a payment and 73 % ask nothing else, so a second press there costs the most; that a payment laid out at once is read before it is confirmed is a guess |
| 6. The card asks in its own words                                               | The asking card stands with its text and the asked clause marked; the question says what happens to what is chosen                                                                                                                                                                                                                                                                                | "Choose 2 cards in your hand" does not say that they go back on top                                                                                                                               |
| 7. What belongs together is one question                                        | Targets and their shares, the colours of several mana, the same question about each of several cards; a yes with the number it leads to, X with the targets it counts, the cards of a cost with their number, the targets of several kinds, a may with the cards it takes, the cards of a search with their places                                                                                | Four mana of one colour are one decision, not four; one Confirm for all is a guess                                                                                                                |
| 8. An answer names its outcome                                                  | Yes and No stand only where No does nothing; where both do something, both are named ("On top", "Under"; the cards of each pile; "Put it into your hand")                                                                                                                                                                                                                                         | Players do not know what a bare OK will do                                                                                                                                                        |

Confirm therefore comes once in a cast, at the payment, where it means the same each time: from here on the others see it.

#### Where a step stands

| Step                                                                       | L and XL, M and S                                                          | XS (phone)                                                    |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------- | ------------------------------------------------------------- |
| the ability, the face or the land to play                                  | the menu at the card                                                       | a sheet at the foot                                           |
| how to cast, optional costs, modes, X and other numbers of an announcement | a box at the card (`data-home="card"`)                                     | the bar and its window, under the thumb that pressed the card |
| targets, cards for a cost                                                  | the board; question, chips and Cancel in the panel or dock                 | the board; the bar                                            |
| the payment                                                                | the board; meter and Confirm in the panel or dock                          | the bar and its sheet                                         |
| everything asked while something resolves                                  | the panel or dock, windows as in [Detail and windows](#detail-and-windows) | the bar                                                       |

- The box at the card opens above a hand card and beside a permanent, never over the card it belongs to, over the pass buttons or outside the window; where a press on a card of the table answers too, it keeps off those cards first. It lies over the board and moves nothing. Once the announcement needs the table it is gone.
- A card that is not on screen (cast from a graveyard list) keeps its box in the panel or dock.
- While the box is open the panel shows the asking card with its words, so the lines are read against the card.

#### The line of steps

- A chip says what was chosen, never the name of the step: "Overload", "Destroy target artifact", "X = 3", "→ Bo", "Sacrifice Grizzly Bears". Two modes or more are "2 modes", with the words in the tip; more than two targets are counted.
- It holds only what the player answered. There is no counter of steps, since what comes depends on what is chosen, and no preview of the next question.
- A press on a chip gives the step back with nothing chosen; the steps after it are asked again. Cancel ends the whole announcement.
- It stands in the home of the question, over it, in one row that scrolls sideways; the row is there from the first answer on and the question keeps its place under it.
- Only the seat that announces sees it. The other seats see only that the seat decides.

#### The way back

- Going back to a step keeps the answers before it and asks the next question against the state of now; an answer that is no longer legal is where it stops ([engine.md](engine.md), The way back).
- **Sent** to the announcing seat alone. The other seats and the log get nothing, neither for a step nor for going back, since an announcement writes no event before its payment.
- **Nothing hidden is learnt.** Each question asks about what the player already saw. The clock of the seat runs on, so going back buys no time.
- Who separates cards into three or more piles has the same line: a chip for each pile made, and a press makes it again. The last pile closes the question, as it does for the others at the table.
- **After a random or hidden event there is no way back past it.** A roll or a card drawn by a mana ability while the cost was being paid, a mode or target the game chose at random and an answer another seat gave (assist, a target of an opponent's choice) close the way to the answers before them: the choice would be made knowing more. Those chips stay in sight and take no press; Cancel stands. A mana ability that only added mana closes nothing, and its mana stays. Once the payment is confirmed the steps are gone, and what a resolution asks has none: an answer there may already have shown a card to somebody.

#### When the game answers

- A question with one legal answer that every player can see is answered at once (`sole_answer`). One whose single answer a hidden card decides is always asked.
- A payment of nothing is made at once out of Full Control when it is the first thing asked or follows the press on one target, one way or one cost: that press was the decision, and nothing hidden shows by it. After cards given up for a cost, modes, a number or several targets it keeps its Confirm ("Cast Solitude"), the only one of the cast.
- A payment that gives nothing up, whatever was asked before it, is made at once out of Full Control: one that can be made in one way only, and one that leaves untapped whatever any other would leave (a basic before a land of two colours, a plain land before one with an ability). Where two payments each leave something the other does not, the player chooses. A land or artifact with another use is tapped only where nothing else pays. A payment that taps a creature is asked, also when nothing else pays. Undo stands until the next player answers or something is revealed. "Always show the payment" keeps the question.
- A payment that is asked says what it costs the player beyond the mana: the card or ability the payment as it stands leaves no mana for, else the one it keeps mana for. "Pay for me when nothing I hold needs the mana" (`AutoChoices.pay_settled`, off by default) makes the payments where nothing hangs on the choice, after the wait that hides an empty hand.
- What a card offers is always seen: a way, a face, an extra cost or an ability that cannot be chosen now stands at its usual place, greyed, with why in a few words ("Needs {2} more"), so a player learns what the card could do. One press on the only possible option is enough. The other seats see nothing of it.
- A single legal target of a spell is still asked for, as in Arena: the press says that the player saw it.

#### When the card's line is the button

The text of a card is a list of buttons where each choice is a line of it: activated abilities, modes, ways to cast. The line then reads as the card does, with its cost in front. Everything else keeps a control of its own: a number, a pile, an order. A line whose words the server lacks shows the printed line of the card, never its place ("Activated ability 1").

#### Each kind

| Kind                                            | In a flow                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Priority                                        | A press on a card with one play makes it; with several it opens the menu: cast or play first, then its other faces, then abilities as printed, then what cannot be used now with its reason                                                                                                                                                                                                                                                                                                                                                       |
| ChooseOption (a creature type, a card name)     | A filter and the list; the types of your own cards stand first, the most frequent of them with key 1                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ChooseOption (deeds, words of the card)         | Each option says what is done or given ("Khans: At the beginning of ..."), whole, on as many lines as it takes: cut at the edge two options could read the same. A vote for a word says what each vote does ("Taxes: each vote, each opponent discards a card")                                                                                                                                                                                                                                                                                   |
| ChooseOption (face, way to cast)                | Lines at the card with the cost on each; a press answers. "Pay 4 life", not "Cast for Pay 4 life". One that cannot be chosen stands with its reason, a condition in the card's words ("Only if you control a commander")                                                                                                                                                                                                                                                                                                                          |
| ChooseCosts                                     | One optional cost: two lines, "No extra cost" and "Kicker {5}", and a press answers. A gift: "No gift" and a line for each opponent by name. Several: toggles and Confirm, since any set is legal; costs that cannot be paid together say so while they are chosen and hold Confirm (`CostsTotal.unpaid`). A cost that cannot be paid stands with its reason                                                                                                                                                                                      |
| ChooseMode                                      | The modes as printed at the card. One mode, or up to one: a press answers, "No mode" stands beside "up to one". An exact number: the last pick answers, and no Confirm stands there. "One or more", pawprints: Confirm. A mode that cannot be chosen now stands with its reason                                                                                                                                                                                                                                                                   |
| ChooseNumber                                    | The first numbers stand as a row of up to twelve buttons and a press answers, each with its total cost in the tip; where there are more, the last button ("11+") or a digit opens the field with − and +, Home and End. Extra costs paid before an X say under each number what is left for it ("X up to 2", "X is 0"); an X held at 0 is shown with one button that goes on and the step back. The question for X names what X costs beside mana before what it does ("Choose X: pay X life; all creatures get -X/-X"), read in the modes chosen |
| ChooseTargets                                   | The question says what will happen to the target, from the asked mode or clause. An exact number answers with its last pick, "up to" with Confirm or when full. No bulk buttons where not all can be chosen. A Confirm that no press could reach is not drawn, and "Choose none" is quiet                                                                                                                                                                                                                                                         |
| DivideAmount                                    | With the targets: the first press takes a target, more presses give it more, the share stands on the target with "dies" where it is lethal; one button gives what is left, first what destroys. The last press answers a cast; a trigger waits for Confirm. Tokens alike that enter attacking: a row for each they may attack with its number, 0 allowed, and one button that sends all there                                                                                                                                                     |
| RemoveCounters                                  | A row for each kind of counter on each permanent with what it holds and keeps, from none up; nothing is chosen for the player, since each one is a loss. One more at the total moves one from the fullest row and says so. A press on the permanent is its plus. Confirm says the total                                                                                                                                                                                                                                                           |
| ChooseCards for a cost                          | Pressed where they lie; an exact number answers with the last pick                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| ChooseCards while resolving                     | One permanent: its press on the board answers, "Sacrifice none" (the verb of the question) stands beside "up to one". Else Confirm, whose button says what it does ("Put 2 on top", "Sacrifice Grizzly Bears"). Equal cards stand once with their count, in a search, a sacrifice and a discard; one that differs stands apart and says how ("tapped", "exiled Serra Angel"), and a card from a second zone names it ("graveyard"). A choice by total counts it in place of the cards ("Total power 6 of at least 8") and Confirm waits for it    |
| PayMana                                         | Laid out on the board before the press on Confirm; a press on another source takes it instead of one that pays the same. A source with another use (a creature, a Treasure, a land with an ability) says so and is taken last. Clear empties it for paying by hand                                                                                                                                                                                                                                                                                |
| Discard, BottomCards                            | Pressed in the hand, one Confirm                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Scry, surveil, piles, OrderCards                | One pair of trays with their names; a press sends a card to the other tray; one Confirm                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| YesNo                                           | "Draw a card" and "Don't", the verb of the clause, instead of Yes and No                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ChooseName                                      | The field with suggestions; a press on a suggestion answers; a name has to be given                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| OrderTriggers                                   | Equal triggers are one row with a count; the triggers that ask something then ask as a run ("2 of 3") with the outcome of the done ones                                                                                                                                                                                                                                                                                                                                                                                                           |
| ChooseReplacement                               | Each row with the result it leads to ("4 counters")                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| AssignDamage, DeclareAttackers, DeclareBlockers | On the board with one Confirm that says the total                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Loop, R706ChooseDice                            | A number as above; the dice as buttons with their faces                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Each player chooses                             | The strip names the seats that still owe an answer where all owe it; never at priority                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

#### What the server gives

The words, steps and shares of a question come from the server, never from card words the client reads: `AskingView` (`text`, `clause`, `question`, `yes`, `no`, `steps`, `as_one`) and `Answer::Back` ([protocol.md](protocol.md), Decisions), `TargetOptions.divide` ([engine.md](engine.md)). `ObjectView.exiled_with` keeps two permanents that hold different cards from being drawn as equal.

### The hand

- While the viewer holds priority a playable card (from `PriorityOptions`) is legal and wears the ring (dashed where its only play is an ability, such as cycling). Every other hand card is dimmed with a reason; without priority, for an opponent's card and for a spectator nothing is marked.

| Reason       | Label                                           | Line                                                       |
| ------------ | ----------------------------------------------- | ---------------------------------------------------------- |
| `Timing`     | Sorcery speed                                   | Sorcery speed: only in your main phase with an empty stack |
| `LandPlayed` | Land played                                     | Land already played this turn                              |
| `Mana`       | Needs mana                                      | Not enough mana                                            |
| `Targets`    | No targets                                      | No legal target                                            |
| `Cost`       | Can't pay                                       | A cost cannot be paid                                      |
| `Restricted` | the rule's name, Split second, else Not allowed | An effect forbids it now                                   |
| (unknown)    | Not now                                         | Not playable now                                           |

- The reason is the server's (`PriorityOptions.unplayable`, for the holder's hand, command zone and other zones it may play from; only the holder sees it). For a card it does not name the web reads `Timing`, `LandPlayed` and `Mana` off public state; anything else is "Not now".
- With the server's detail (`why`) the line is one plain sentence (`whyWords.ts`): the target needed and where, the cost against the mana at hand, a spell limit by its rule, a missing host, X out of reach, the permanent that forbids it, summoning sickness, a spent limit.
- A press on a card with a reason says its line at the card for 3.2 s (`BlockedTell`) and lights the object of a blocking rule; a press while another seat decides says whom the game waits for.
- Permanents and cards in other zones with abilities in `PriorityOptions.abilities` are legal as hand cards are; a card with several plays asks which at the card. A mana ability is no play unless it is announced (`ActivatedView.announced`). Those in `PriorityOptions.inactive` carry the same sentences.
- A refusal (`Error.refusal`) and a rewound play (`AnnouncementRewound.why`) say the same sentence.
- A graveyard or exile chip holding a playable card wears the legal ring and a play badge.

## Attachments

An Aura, Equipment or Fortification is read at its host, as Arena and MTGO draw it: tucked behind the host, the host marked with what it gives, and a move between hosts drawn as an arrow and said in the log.

| Part        | Shows                                                                                                                                                                                                                                  |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tuck        | every attachment lies behind its host, showing its name line above the one in front; it takes no box of its own                                                                                                                        |
| Fit         | a lane's line is `height + depth × tuck` tall, `depth` the most attachments at one host                                                                                                                                                |
| Order       | Auras, then Equipment, then Fortifications, each in id order                                                                                                                                                                           |
| Grant marks | one mark per attachment on the host's foot, from `ObjectView.gives`, in whole words where they fit, never a cut word; equal marks merge with "×2"; past the room one summed mark. Tone: `success` up, `destructive` down or restricted |
| Preview     | the host lists each attachment and what it gives; an attachment names its host                                                                                                                                                         |
| Foreign     | another seat's attachment carries a dashed `border-strong` edge and "Bo's"                                                                                                                                                             |
| On a player | an Aura or Curse on a player stays in its controller's other lane with "On Bo"; the player's pod shows a chip per name                                                                                                                 |
| Unattached  | an Equipment on no host has a dashed "Unattached" chip                                                                                                                                                                                 |
| Move        | `Attached` draws an arrow old host to new (450 ms in, standing 1 s); the log says "Bonesplitter moves from Hill Giant to Llanowar Elves"                                                                                               |

- `gives` is the engine's account of each attachment's effects on its host as the layers apply them now (`{ power, toughness, set, keywords, rules }`); the view cannot work it out from card words.

## States of a card

A state an ability leaves behind has a sign for as long as it holds, on the thing it is about.

| Rule     | Meaning                                                                                                                 |
| -------- | ----------------------------------------------------------------------------------------------------------------------- |
| Where    | on the card; at the name for a player; in the top bar for the whole table                                               |
| What     | the value itself in plain words ("Elf", "Serra Angel", "Can't block", "Bo's"), not that there is one                    |
| How many | two marks at most, what limits or ends first; "+N" counts the rest                                                      |
| Words    | whole words or the sign alone, never a word cut by the edge; clear of the name and of power and toughness               |
| Soon     | a clock: it ends or happens by itself                                                                                   |
| Full     | one hover or long press: the same words as a sentence, with the source, the player and the end, first under the picture |
| Piles    | equal permanents pile up; one that differs in a mark stands apart                                                       |
| Ordinary | a card with no such state looks as it does without this section                                                         |
| Secret   | a secret choice says only that there is one; nothing tells what a seat holds or can do                                  |

## Manual commands panel

The seat does by hand what the engine does not run, from one persistent panel laid out as Table Commander lays out its tools; the card menu stays as the shortcut for one card.

| Size  | Where                                                                                                                              |
| ----- | ---------------------------------------------------------------------------------------------------------------------------------- |
| L, XL | the first side tab, "Commands"; it comes forward when a card is waited for or a by-hand line comes due; the column keeps its width |
| M     | the rail's first icon, a 320 px panel over the boards                                                                              |
| S, XS | the first tab of the side sheet                                                                                                    |

| Group         | Commands                                                                                                                  |
| ------------- | ------------------------------------------------------------------------------------------------------------------------- |
| To do by hand | the seat's by-hand lines that came due (`ByHandDue`) with Done; only while one is due                                     |
| You           | Life, Poison and other counters, for the seat picked above                                                                |
| Library       | Draw; Look at the top; Search for a card; Mill; Exile from the top; Top to the bottom; Shuffle; Reveal the top card       |
| Make          | Tokens; Mana; Roll a die / Flip a coin                                                                                    |
| Card          | the picked card's commands as its card menu lists them, for any card in sight; a card out of sight offers only a note why |

- A row opens in place with an amount, a preview in the seat's words ("Draw 2: library 52 → 50, hand 4 → 6") and one Apply that names the change; nothing is sent before Apply. Commands that lose the library's order say so above Apply.
- After Apply the row says "Sending…", then "Done: …" or "Refused: <reason>." in its own status; a second Apply waits.
- A seat picker points Life, counters, Mill and Exile from the top at any seat; the log says "Ana makes Bo lose 3 life (by hand)".
- Life presses add to a pending change sent as one action after 600 ms of quiet; a taken change can be undone for 8 s.
- Look at the top and Search show the cards to the seat alone; a search shows the library sorted by name and shuffles after.
- Manual actions work at any time; the panel is inert with the reason once the seat lost or the game ended. A spectator has none.
- Keyboard: a `region` named "Commands"; Tab walks rows, Enter opens, the amount is a `spinbutton`, Escape closes. Targets 44 px on touch, 32 with a mouse.
- Reveal and Note show to every seat: an eye chip with the count beside hand and library, a "Revealed" mark and a note's first words on the card.

## What people come for

The twelve commonest wishes outside the table, each a flow of `web/bench` (`flows/screens.mjs`) measured at 1400x900, 1280x720 and 390x844. Presses, windows and new words are the mean over the sizes, time is the expert time of [ui-measure.md](ui-measure.md). Worst first by presses, then time. A change to these pages is held against these numbers.

| Wish                               | Flow               | Presses | Time (s) | Windows | New words |
| ---------------------------------- | ------------------ | ------- | -------- | ------- | --------- |
| Swap one card and save             | `swap-card`        | 5.3     | 9.9      | 0       | 157       |
| A game for four and its link       | `friends-game`     | 3       | 5.7      | 1       | 305       |
| Import a copied list and play it   | `import-play`      | 3       | 7.5      | 1.7     | 191       |
| Sign in                            | `sign-in`          | 2       | 12.9     | 0       | 105       |
| Play a ready-made deck             | `precon-play`      | 2       | 7.5      | 1       | 126       |
| Play one of your decks             | `deck-play`        | 2       | 4.5      | 1.7     | 142       |
| See how last night's game went     | `last-night`       | 2       | 3.3      | 0       | 175       |
| Choose a deck and be ready         | `lobby-deck-ready` | 2       | 2.9      | 0       | 78        |
| Join by a friend's link            | `join-link`        | 1       | 4.3      | 1       | 143       |
| Play the last deck again, two bots | `play-last`        | 1       | 2.2      | 0.7     | 105       |
| Back to the game you left          | `continue-game`    | 1       | 2.2      | 0       | 21        |
| The same game once more            | `rematch`          | 1       | 2.1      | 0.7     | 83        |

What spoils such a page, most harmful first; `e2e/pages-full.spec.ts` holds the first three:

- Content wider than the phone: a row that scrolls sideways must be a positioned box, or its hidden labels widen the page.
- The thing one came for cut off or under the fold: a game left open, the fourth seat, who the lobby waits for.
- Late content that pushes what stands there: a list, the games to continue and the cards to read arrive in room kept for them.
- A question whose answer has not changed since yesterday: deck, opponents and level are remembered and shown on the button ("Play Mono-Red Burn", "2 bots").
- Two filled buttons, or eight equal ones: one act is filled, and what the menu bar holds is not repeated under a result.
- A row that says what every row says ("Finished", one's own name): it says only what tells it from the others.
- Help that never goes: the lesson card is for newcomers, Learn stays in the menu.

Taken over from others, and why:

- MTG Online starts a deck from its own row and Quick Play takes the most recent one: so do Play and the front page.
- Lichess and chess.com put Rematch first and keep its settings; what players dislike there is a button that changes under the finger, so Play again stands still and its opponents have a button of their own.
- MTG Arena reopens Play where one left it; its nested menus cost more presses than the old ones, so a choice opens in place and never on a page of its own.
- SpellTable's one link brings a friend to the table; players complain of a join that does nothing and of stale counts, so the lobby names who it waits for.
- Moxfield and Archidekt keep search and deck side by side; on a phone players miss the count and the save, so both stand beside the search.

Prices paid on purpose:

- Card support is one press further on a computer, under More: nine entries in the menu hid the lessons from readers.
- Play on a ready-made deck opens a dialog that asks whom to play. The question comes anyway, later and in a lobby that waits for a second player.
- On a phone Delete stands in the menu of a deck's row, one press further, so that Play has the row: Delete is rare and asks first anyway.
- More decks on a screen are more rows that close up when one is deleted.

## Game browser and lobby

`/` is Play: the last deck again in one press (Quick game the first time), Create game, Join with a code and the open games; `/new` creates, `/join/$code` is the invite, My games lists one's games. Private lobbies are hidden and joined by code, as in Steamworks and Unity lobbies.

- A deck reaches the table in one press from wherever it is shown: Play starts against the opponents of the last game, and the narrow button beside it changes them. The first game asks in the dialog, which keeps the answers; a game against bots starts without a stop in the lobby.
- One filled button per screen for what most players came for; the same act has the same name everywhere (Quick game, Create game, Import deck, Play). The main act of a row or an empty list is a `row` button: brass line and words on a faint brass ground (5.7:1 or more in both themes), stronger than the outlined ones beside it; disabled it loses the brass.
- Each open game is a card: the seats' commanders as art crops in seat colours, host, format, "2 of 4" seats, age, and Join as its one primary button; a full game dims.
- States: skeleton after 300 ms; empty ("No open games. Play against bots now, create a game for friends, or join with a code."); an error with Retry, stale rows kept and dimmed. The list polls every 5 s while visible.
- Join: a guest gives a name, a signed-in user joins in one click; the deck is chosen in the lobby.
- Create: 2 to 256 seats, name, deck, Visibility with its consequence, Game mode (Free-for-all, Two-Headed Giant, Teams); a count the mode cannot play blocks Create with the reason.
- Lobby teams: each seat row carries its team's edge and label; a change takes every Ready back.
- Privacy ([server.md](server.md)): an invite game is never listed; an unknown id, a missing or wrong code give one 404; the list never carries a token or code.
- Accessibility: a list of articles named by host; the Join button reads "Join Bo's game, 2 of 4 seats"; polling never moves focus.

## Priority, stops and information leaks

The pace of a game must not tell a seat what another holds. As in Arena, when a seat is asked follows from the table (step, stack, stops, mode), never its hand; only the default windows read the hand (`can_act`), and the dwell hides that. Wire rules: [protocol.md](protocol.md) (Pace of play, Stops and Full Control); server: [server.md](server.md).

- Windows: a seat is asked at the default windows (its own main phases, declare attackers and blockers, another seat's object on the stack) and at its stops; elsewhere it is passed for at once. What counts as able to act, a draw that waits and the order of the rules: [server.md](server.md), Windows.
- Dwell: at a default window a seat that cannot act waits 250 to 700 ms (`MTG_DWELL_MS`, 0 = off) and passes as a batch of its own, so others see the same stream. Yields, Full Control and its own empty main phase are exempt. Only the wall clock changes.
- Full Control: the seat is asked at every window and never passed for. A stop is asked whether or not the seat can act.
- The client never paces steps.
- Payments: a seat out of Full Control that cannot pay from what is in sight is not asked and answers No; in Full Control it may only say No (`pay_leak.rs`).
- Single answers: a question with one legal answer, all in sight, is answered for a seat out of Full Control; one whose answer could come from a hidden zone is always asked. Trigger order by timestamp and lethal damage in order (`AutoChoices`, off by default) read only public objects.
- Smart stops (`AutoChoices.smart_stops`) and stack stops (`AutoChoices.stack_stops`, `All` by default) read the battlefield and the top object's controller and targets, never the hand; the level "My own only if I can respond" (`Answerable`) reads what the seat could do and waits behind the dwell.
- "Skip stops with nothing new to do" (`AutoChoices.skip_idle`, off by default) passes at once only for what every player sees, a second main phase with nothing since the first; a lasting stop elsewhere asks a seat that can act and waits behind the dwell for one that cannot. A stop for one turn and Full Control at the next window are the ways to be asked all the same.
- Timer bank (`PlayerView.bank`) and turn time (`PlayerView.turn_time_ms`) are public and follow from answering time only.
- `PriorityGranted` and `PriorityPassed` are public for every window, skipped or not.
- Visible by design: how long a seat that can act takes, a pass at the clock's deadline, and the choice of stops, Full Control and yields.
- Never add a hover or selection relay, a thinking cue or the kind of decision owed to the views. Clocks, previews, `Welcome` and the `Stops`, `FullControl` and `Yielding` notices reach only their seat.
- `pace_leak.rs` (`crates/mtg-server/tests/it/`) requires two seeded games differing by one hidden card to send the other seat the same messages in the same batches. `MTG_AUTO_PASS=0` turns auto-pass off.
- Keys follow Arena: Space passes once, Enter asks the end-of-turn yield, Ctrl is Full Control for the next window and Ctrl+Shift holds it. Arena's strict pass (Shift+Enter) is not built.

## Marks that can be seen

- One element has one `box-shadow` and one `outline`: a mark that sets either takes the place of the one before it. A ring is a Tailwind ring (its parts compose), a second line on the same element is the outline, and a raw `box-shadow` repeats the ring's parts (`OWN_RING`).
- Rings on a card: legal is a 2 px gold line with a dark gap, so a gold-framed card without it never looks legal; chosen is a wide crimson one with a check; the keyboard's focus (`FOCUS_RING`) is a line in the text's colour outside both, and wins over every other outline.
- Seats: one that may be attacked has a dashed gold edge, the one chosen a solid one; a player who can be a target has a "Target" tag, a chosen one "✓ Target" in crimson, in a place of its own: the row beside it ends before the tag. These lines are drawn inside the seat's box, since a column of pods cuts off what stands outside.
- A mark has words where they fit and its sign where they do not (`faceMarks.ts`), never a cut word. A text face makes room for its marks: the type goes first, then the cost of a card in play, then the keywords, last the name's second line. Over a picture the marks stand on the stat box when there is no room beside it.
- A counter is its kind in words and how many; what has no room is "3 more", since a plus and a number beside counters reads as a bonus.
- What the card is doing (attacking, blocking) comes before who checked its rules, which stands at the top edge beside a column that is full, and is left out where that edge, or the one line of a low card, has no room. A mark is drawn whole or not at all.
- A card another seat controls that is attached to yours has a dashed edge over a line of the ground, so the dash shows on a picture of any colour.
- A line that runs past its edge fades there, and the fade is read once the cards stand still: a card that slides in makes the line longer for a moment.
- The button with the number of cards past the edge of the hand lies over the art of the card under it, below its name and cost and above its power and toughness.
- The count of a tapped pile hangs under the face, since a lying face is as low as its name and one line of signs.
- What is new since your last turn ("New", "Grew", "Taken") is no state: a dark mark with a thin line, no ring and no colour, so it is never taken for chosen, attacking or a target; a card too small for the word has a sign of it. It goes with your first play.
- An arrow starts and ends at the card as it is drawn, so at a tapped card and not at the place it stood in.
- In a seat's corner the count of a pile takes the place of the top card's numbers, and a commander's tax stands above them.
- What each sign says stands in the help menu under "Signs and keys" (`CardSigns`), under the presses and keys; a new sign or key is a line in `cardSignList.ts`. The key of the arrows is drawn at the strength of the arrows.
- A card under another shows its name line alone, so tapped, counters, "By hand" and "×N" stand at the end of that line (`HeadMarks`).

## What the rules rest on

What other games, their players and studies show, and the rule it decides here. A complaint of players shows that a problem exists, never how many meet it, and one source carries no rule alone. No study of the interface of a card game such as Arena or Magic Online is found.

| Topic                    | Found                                                                                                                                                                                                                                                                                                                                                                        | Decides here                                                                                                                                                |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Abilities of a permanent | Magic Online opens a menu at the permanent, one line for each. Players take a refusal without a reason, and an ability guessed for them, as a bug. Newcomers search a menu, experts know its places ([study](https://researchr.org/publication/CockburnGG07))                                                                                                                | the menu at the card, a fixed order, lines that cannot be used stay with their reason                                                                       |
| Ways to cast             | Arena uses one chooser for every kind; where one card had another order, a player pressed the wrong line. Menus that rearrange themselves lose to fixed ones ([study](https://www.cs.ubc.ca/labs/edapt/papers/findlater2004.pdf))                                                                                                                                            | one place and one order for every "how"; a way that is the only legal one is still offered                                                                  |
| Payment                  | Arena shows on hover which lands it would tap. The worst automatic choices spend more than mana: a creature sacrificed though a land was free                                                                                                                                                                                                                                | laid out before it is spent, sources with another use last and marked; a payment that takes life or a sacrifice is made unasked only by a switch of its own |
| Targets                  | Pressing twice is faster than dragging with a mouse and makes fewer errors ([study](https://www.yorku.ca/mack/CHI91.html)); a drag always needs [a press beside it](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements). Cards that move while one aims, and stack cards over the target, cause wrong targets                                                    | targets are pressed; no decision moves a board; the stack stands beside the boards                                                                          |
| Buttons                  | Magic Online renamed OK to the next step because players [did not know what OK meant](https://www.mtgo.com/news/qol-nov2025)                                                                                                                                                                                                                                                 | the pass button names the next step or the spell; an answer names its outcome                                                                               |
| Dividing                 | Arena starts each target at 1, and a player asks for a button that spreads the rest                                                                                                                                                                                                                                                                                          | the split starts even and legal; one button gives what is left                                                                                              |
| Order of triggers        | Never asking and always asking both draw complaints; players cannot tell which source an equal trigger belongs to                                                                                                                                                                                                                                                            | asked only where the order can matter, a remembered order, numbers on the sources                                                                           |
| Scry and piles           | Arena's row runs from the bottom at the left, Forge's from the top: there is no common direction. Windows that block the board are a standing complaint                                                                                                                                                                                                                      | named trays, both ends labelled, View table                                                                                                                 |
| Several players choose   | Waiting tells: a player who waits for two others infers what they hold                                                                                                                                                                                                                                                                                                       | the strip names seats only where all owe an answer                                                                                                          |
| Going back               | Board Game Arena [ends undo](https://en.boardgamearena.com/doc/BGA_Undo_policy) at hidden information, a random event or another player's action. Repeated dialogs [go unnoticed](https://usenix.org/conference/soups2014/proceedings/presentation/bravo-lillo), rare ones [work](https://www.usenix.org/conference/usenixsecurity13/technical-sessions/presentation/akhawe) | the same line for the way back; only what is final is confirmed                                                                                             |
| What comes next          | Runeterra's preview closes when chance is involved. No card client counts the steps of a cast                                                                                                                                                                                                                                                                                | no forecast past chance or a hidden card; chips and no counter                                                                                              |
| Long card texts          | Keywords put new players off a card most                                                                                                                                                                                                                                                                                                                                     | the asked clause is lit, a keyword is explained beside the text                                                                                             |
| States of a card         | People miss even large changes [when the motion is masked](https://www.cs.ubc.ca/~rensink/flicker/abs.97.3a.html). Arena had to remove tags that stayed too long                                                                                                                                                                                                             | a standing sign for as long as the state holds, and no longer                                                                                               |
| Crowded boards           | Clients shrink all boards or show one large, and players of one client want both                                                                                                                                                                                                                                                                                             | the grid and Focus mode                                                                                                                                     |
| Stack                    | Arena's Resolve All stops at anything new; its stack covers the cards under it                                                                                                                                                                                                                                                                                               | "Resolve all" ends at any new object                                                                                                                        |
| Automatic passes         | An instant pass is a tell that [guides teach](https://mtgazone.com/arena-hot-keys-and-interface-guide-simplify-your-game-with-these-easy-tricks/) players to read. Automation costs awareness ([18 experiments](https://api.crossref.org/works/10.1177%2F0018720813501549))                                                                                                  | the dwell; the ticker names the viewer's skipped steps                                                                                                      |
| Icons                    | 88 % guess an icon right with a word, 60 % without ([35 people](https://www.usertesting.com/blog/user-friendly-ui-icons/))                                                                                                                                                                                                                                                   | words where they fit, a sign alone only where they do not                                                                                                   |
| Phones                   | A thumb needs [about 9 mm](https://doi.org/10.1145/1152215.1152260). Slay the Spire players play cards they mean to read                                                                                                                                                                                                                                                     | 44 px to a finger; a held card is read and never played                                                                                                     |
| Teaching                 | Tutorials helped only in the most complex of three games, and help in context beat help up front ([45,000 players](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/))                                                                                                                                                                                        | short played lessons ([tutorial.md](tutorial.md)), a real game right after them                                                                             |
| Search and import        | In a study of 471 searches [nobody typed an operator](https://www.nngroup.com/articles/search-and-you-may-find/)                                                                                                                                                                                                                                                             | filters in view; an import keeps what it understands and shows each line it does not                                                                        |
| Motion                   | It helps to [follow objects](https://idl.uw.edu/papers/animated-transitions) and little to explain. A result shown at once with a fading trace [beats waiting](https://www.microsoft.com/en-us/research/?p=315026)                                                                                                                                                           | results stand at once, moves are capped and hold up nothing                                                                                                 |
| Popular laws             | Hick, Miller and Doherty have weak evidence for screens: too many options overload [about nobody on average](https://econpapers.repec.org/RePEc:oup:jconrs:v:37:y:2010:i:3:p:409-425), and about four things are held in mind, which limits memory and not a list                                                                                                            | the numbers in [Feel](#feel) are habits, and a measurement beats them                                                                                       |

## Definition of done

- Fits: the table never scrolls the page at the six sizes (1920x1080, 1440x900, 1366x768, 1280x720, 1024x768, 390x844); other pages never scroll sideways; nothing is cut at 390 px; no text under 12 px; every primary action is in the window and uncovered.
- Contrast: token pairs pass in both themes; focus is visible and uncovered.
- Marks: every ring, badge and look of the table is painted (`web/e2e/paint-marks.spec.ts`): a ring stands out by 3:1 from what is there without it (a side another mark shares by design is named in the list), a badge is in view and readable, and two rings that can meet on one card differ by more than their colour. A new mark is a line in `web/e2e/paintMarks.ts`.
- Targets: 24 px floor, 32 px on desktop, 44 px under `pointer: coarse`.
- Keyboard: tab order follows reading order; every action works without a mouse; no trap.
- States: empty, loading, error and offline are designed.
- Motion: inside `no-preference`, a CSS test per file, nothing delays an answer.
- Evidence: screenshots at the six sizes in both themes, looked at, not committed (`scripts/ui-shot.mjs` over the dev routes: `/dev/table` with `seats`, `teams`, `boss`, `permanents`, `bare` and each `prompt`; the page routes); tests; [web.md](web.md) updated.
- Gate: `web/e2e/layout.spec.ts` holds every page that needs no account and the dev routes of the others to Fits at the six sizes in both themes, `web/e2e/accounts.spec.ts` the signed-in pages; `scripts/ui-audit.mjs` measures any URL of a running dev server ([web.md](web.md), End-to-end).
