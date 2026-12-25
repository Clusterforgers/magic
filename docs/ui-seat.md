# A player's pod

What the part of the table that shows a player says, in which order it says it, and what gives way when room is short.

## What it has to say

"Glance" is read without looking for it, from across the table; "look" is found in one look at the pod; "ask" is one press or hover away. Every case is a scene of `/dev/table?pod=<case>` (`dev/podScene.ts`; `pod=quiet.a.b` joins cases on an otherwise empty pod, `pod=worst` is the worst mix).

| Case | What a player does with it | How often | How fast | Where |
| --- | --- | --- | --- | --- |
| Name (long, wide letters, emoji) | address, aim, read the log | always | look | name line; a column writes a long one on two lines |
| Whose turn, who may act | know when to act | always | glance | filled plate and frame; a dot beside the name |
| Seat is a target, attacked, chosen | aim, block | most turns | glance | tag, dashed or solid edge, attack badge |
| Life (three digits, negative, thousands), its change | every decision about a race | always | glance | the largest figure; from a million on "1M", the exact number on hover |
| Hand, library | guess what may come; see who runs out | every turn | look, a library of six or fewer glance | quiet figures beside the life; a nearly empty library is toned as a warning |
| Floating mana, up to six kinds | spend it before it goes | most turns | look | pool, on the line under the sources |
| Untapped sources by colour | guess what may be cast | every turn | look | mana line, never folded one by one; one disc with the number where the colours have no room (a tile, a low pod) |
| Clocks | know who is waited for | timed games | look | beside the life |
| Poison, energy, experience, rad, tickets, others | poison: race; others: plan | some decks | look, poison near the end at the head | marks, "3 energy"; poison with the number that ends the game, "4/10 poison", in the tones of commander damage |
| Commander damage from up to five | know which commander kills | Commander | look, near lethal at the head | marks, "Mirri 3/21"; a press names the commander in full |
| Own commanders: zone, tax, partner, companion | plan the turn | Commander | look | commander line; a count beside the piles when low |
| Effects on the player, emblems | why a play fails | some games | look | marks in words ("No life gain"), as signs in a full pod of two lines; a press names the source |
| Monarch, initiative, dungeon room, blessing, speed, Ring | who gets what each turn | some games | look | marks in words; signs in a pod of two lines |
| Day and night | stands for the table, not a player | rare | look | top bar |
| Graveyard of 0, 1, 80 cards | what can come back | every game | look | count, and the cards that matter by name |
| Graveyard card that can be used | play it | some decks | glance for yours, look for others | first in the list, lit, with its reason; a press plays it |
| Threshold, delirium | how far it is | rare | ask | the count; the list says the card types and how far each number is that a card of the player asks for ("3 of 4 card types for Patchwork Beastie", `PlayerView.graveyard_goals`); a card in hand counts for its owner alone |
| Exile: may be played, suspended, returns, imprinted, hidden | play it in time | some decks | look | under "In exile", each with its reason ("2 turns left") |
| Two-Headed team | who shares the life | that mode | glance | team badge, shared life |
| Out, disconnected, waiting, mulligan | whether to wait | rare | glance | "Out" for the life with the reason, a mark at the name |
| Boss: health, phase, spirit | how far the fight is | Delves | glance | the boss plaque and its pod |

An opponent's card is marked by the words every seat can read on it ("Flashback"), never by whether that opponent can pay or act: a pod tells nothing hidden.

## What other tables do

| Game | Idea | Why it works | Here |
| --- | --- | --- | --- |
| MTG Arena | the top card of the graveyard is a picture; cards that can be cast from a pile come up to the hand, lit | the usable card is where you look for plays | taken as a lit line in the pod, which a press plays; not the picture, which says one card of eighty |
| Magic Online | every zone is a count that opens a window | exact and steady | the count that opens the list is kept |
| Forge | a panel per player with a figure for every zone, a press opens it | exact | the count that opens the list |
| XMage | a player panel with counters as sign and number | small | not taken: signs are riddles to a new player |
| Cockatrice | free counters around a portrait, piles as card stacks | flexible | not taken: takes room and says little |
| Hearthstone | life at the portrait, effects as small signs above it | life is always in one place | life in one place; the signs are words |
| Legends of Runeterra | life and mana as large medallions, detail on hover | hierarchy by size | size before colour |
| Slay the Spire | a row of states with a figure, the words on hover | one form for every state | one mark form, one press or hover for its words |
| Gwent | the discard pile opens as a browser when a card uses it | the pile matters when a card says so | cards with a use come first |

## The layout

A pod in a column takes the column's height, top to bottom in one order: name, life with hand and library, mana, commanders (another seat's), counts of graveyard and exile, the cards in them that matter, marks. A line pod has the same order from left to right on three lines, a phone on two, a tile on one.

- **Cards that matter** (`pileRows.ts`): what the viewer may play now, then what has a use or waits, each with its reason; then the newest cards. The graveyard's stand first, the exile's under "In exile". The last line counts the rest that matter ("+3"). A line pod names only the usable cards, as chips.
- **A usable card has one place to press.** Beside the hand it stands as a play; the column's line is the pile's record and says the reason. Where a full hand leaves no room beside it (a phone), the first chip of the row is that press and stays.
- **Marks**, the first the last to fold: commander damage near lethal, poison and rad, effects and emblems, crowns, usable cards of a line pod, other commander damage, blessing, enchantments, other counters, tax, then what is only for the record.
- **What gives way**, in this order: plain cards of the piles, the second mana line (the untapped sources stay, the lands' button goes last among the marks), the commanders' line (a count stays), the reasons under usable cards, marks from the end ("+N" lists them; damage or poison one hit from the end and the first card to use now are the last to go, `data-give`), then in a slim pod every zone in one row that opens them all. Name, life, turn and target never do.
- **A tile** (`SeatTile`) answers "how close is this player to losing, and what can they do to me" in one row: what may kill the seat, a low library, the hand, harmful counters, the effect that hinders it most by name (`tileEffects`), the open mana, then the piles. The tile of the seat shown below says so instead of repeating its pod, and a tile over a board with zone chips leaves those zones to them.
- **Several attackers on a low pod** are one badge with their number, so the name keeps its letters.
- **Nothing is half**: a text is whole, a word shortened on purpose, cut with "…" where its title has the whole, or a count that opens the rest. A figure is never cut.
- **Nothing moves**: the parts follow from the column's height and the number of cards, never from a figure (`cornerFit.ts`, `planPod`; `rowFit.ts`).
- **While the player can be picked** (a target, an attack), a press on the counts or a card line picks the player, so the middle of a pod always does. A card that can be picked itself, the graveyard's word and "+N" keep their own press.
- One scale: 8 px at the edge, 4 px between parts, 28 px lines (36 px under a finger), 20 px for a card in the list (44 px). Marks are drawn 32 px high to a finger with a press area of 44 px, moved up or down where the next row or the hand lies close (`--hit-shift`); in a phone's window under 640 px the graveyard's chip stands in the row of figures, so the name row holds no button. The pod is the only frame; the lists have none.

## Why this layout

Four layouts were built over the same scene and shown to readers who saw one picture each and answered the same six questions about what the pod tells (piles, effects, damage), each with a confidence from 1 to 10.

| Layout | Confidence, questions 1 to 6 | What went wrong |
| --- | --- | --- |
| A: the cards as cascades of pictures | 3 5 3 6 2 2 | names cut, no telling what can be used |
| B: two lists side by side in weight, each under its heading | 6 6 5 8 – 6 | the reasons were cut |
| C: one list, exile told by a sign | 3 1 3 4 2 2 | graveyard and exile were mixed up |
| D: counts, then graveyard cards, then "In exile" | 7 8 3 9 3 5 | the reason of the playable card was missing |

D is built, with the reason added. No reader found what stops the life gain without a press, or read a damage chip as damage taken: a press on either says it in a sentence. One reader for each picture is weak evidence for the size of a difference.

## Wrong now

Most harmful first.

| Where | What | Why it stands |
| --- | --- | --- |
| The focused seat's low pod (four seats in focus mode, 1280x720) | the cards of its graveyard that can be used are a count, not names | the pod is 146 px high; the count opens the list |
| The same pod | commander damage near lethal hides poison near the end behind "+N" | one line of marks beside the mana; the tile shows both while another seat is focused |
| A phone's tile with three ways to lose at once | the hand is behind "+N" | 190 px hold three figures |
| Your own pod on a phone with full rows | effects are signs without words, each 26 px wide to a finger | a press says one, "+N" lists them all in rows |

## Checks

- `e2e/seat-cases.spec.ts` with `e2e/seatAudit.ts`: every case at five sizes in six tables: text cut without a sign, parts that overlap or leave the pod, unused height, press areas, a name cut to a letter; every chip of a phone's pod 44 px to a finger, also in a low window; and the middle of a pod that can be picked.
- `e2e/pod-stable.spec.ts`: nothing moves. `e2e/paint-marks.spec.ts`: contrast.
- The flows `flashback`, `why-no-life`, `commander-damage`, `graveyard-watch`, `graveyard-full-hand`, `graveyard-goals` and `quick-targets` of the measure ([ui-measure.md](ui-measure.md)).
