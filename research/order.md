The order of the open work, for the owner: what comes next and why, what goes, and what is yours to decide.

## Where the lists stand

Both lists held 396 open lines. Checked one by one against the code, the tests and the branches at work, 120 are done, 107 open, 89 half done, 48 overtaken, 23 said twice and 9 too vague to finish. After `node scripts/order-lists.mjs`, run once `cl-engine9`, `cl-judge3` and `ui77-whole` are merged, 110 lines stay (nine of them new), and every other line goes with its reason in `research/order.tsv`.

The largest finding: the card lists were mostly about proof, not play. All Commander cards play by themselves. 1,318 cards still rest on a draft; readers judged all but 57 of them and mended most faults. 120 lines asked for wordings that would change a card's label and nothing at the table, and most of the 104 done ones were of that kind. What still goes wrong there is found by judged games (0.7 faults a game, 0.5 that a player notices) and by blind samples (5 of 100 cards with long texts, none of the 100 most played). So the order now starts with those faults.

## The next five rounds

A pack is about four hours of one agent; the packs of a round touch no file of each other. `docs/ROADMAP.md` names the lines.

| Round | Cards and rules | Interface | Bots, speed, tools |
|---|---|---|---|
| 1 | Turns, triggers and searches as judged games found them; targets and modes; what is paid; the 57 unread drafts | What the strip, the stack and the pass button say | Shorter builds; the judge's record; five small things on the live server |
| 2 | A fourth round of judged games; nine wrong cards that are played; steps that do nothing | The last questions without words; teams on a phone | Checks no longer than their change |
| 3 | What round four found; the fourth dungeon; boss decks as printed; loops nobody can end | Every kind of question played in a real game | |
| 4 | A fresh blind sample; seven wrong cards that are hardly played; four leftovers | One dev table instead of two | The bots' view of a board; answers that wait too long |
| 5 | | The measure watches and fights for real | Bots attack, burn and use their graveyard better; fights among tokens; the writers in stages |

After that: a legal ring of its own color and two more ideas of the interface research, smaller bot plays, big boards, the Delves measured again at the windows of a live table, then the rest.

## Why the first twenty stand where they stand

1. **ts1s, us60c** (shorter builds): every later card build saves minutes, and the measurement needs a quiet machine, so it runs before the others start.
2. **clj3a** (who draws first in a duel): four of eight judged duels began wrongly.
3. **clj3d** (you order all your triggers): comes up in ordinary games.
4. **clj3c, clj3g, clj3h** (a search, a taken card, an order of questions): one or two cards each and an hour each, in the files clj3a and clj3d open.
5. **clj3f, g2e** (targets and modes that end the cast): about 13 cards; you lose a spell you were offered.
6. **clj3b, fe1oa, dk27a** (what is paid): 19 cards take the counters for you, one ward does nothing at all (played here: a spell at The Unagi of Kyoshi Island goes through unpaid), one mana ability chooses for you.
7. **us77a, us77b, us77d, us77c** (what an ability does, what a pass skips, why it passed): 32 of 240 test readings failed on the first two alone.
8. **clj3i, clchecks7** (the judge's record): half of what the judge reported was a gap in the record. Round four needs it.
9. **rf1a** (57 unread drafts): played lands such as Shatterskull Smashing are among them, and no reader's verdict is on file.
10. **lv2b** (the live server restarts when it hangs): no agent can do it; an hour by hand.

Judged round four waits for these only so that it does not find the same faults again.

## A second reader

A second reader ordered the first forty lines from the same facts without seeing my order. Of the first 24 lines 19 were the same. Where we differed by much:

- **Theirs was better:** targets and the judge's record in round 1, so that judged games come in round 2 and not 3; the builds first; the seven wrong cards nobody plays (popularity below 16,000) from round 2 to 4; the boss simulator, the Attraction test and `bt-lp2` (no player gains) out of the rounds.
- **Mine stayed:** fe1oa and dk27a in round 1 (they put them in 3): both cards are among the 3,300 most played, and they share files with clj3b. The question words stay in round 2, because they share files with the strip. Loops nobody can end stay in the rounds (they put them last): a stuck table stops a whole evening.

## What goes

- 104 lines are done: their cards have proven rules, or a test holds them.
- 137 are taken into another line, most into one line on the 90 drafts among the 3,000 most played cards. Teaching the compiler words that one card alone prints proves nothing new; your friends' reading does it for free.
- The rest: the Forge translator and paid runs (neither runs any more); Alchemy cards (none legal in Commander); large rebuildings of the card language that no card waits for; speed below the noise of two builds; bot ideas tried without a gain; wishes without a goal (a line comes back when it names one).

## What you decide

| Question | My recommendation |
|---|---|
| May judged round four use the decks your friends have saved? An export of the names is enough; without it round 2 waits. | Yes. It looks for faults where you play. |
| Who reads drafts? 1,318 cards say "Unverified" or "From Forge" until a player reads them. | Ask each friend for ten of the 90 most played; leave the rest. |
| How far apart should bot levels be? Hard wins 62 of 100 duels against Normal; Very Hard plays even with Hard. | Accept 60, and offer Very Hard as "thinks longer". |
| Import by a deck's web address (pg2): the server would call Moxfield and Archidekt. | Later; pasting a list works. |
| Films of boss fights from before v0.2.114 (rp1a, 4 hours). | Drop it unless somebody misses one. |
| A fifth Delves theme (dl13, 12 hours) and stickers at the campfire (dl5, 6 hours). | Not before the four themes are measured again. |
| The GIF key for the chat (ch2). | Give it when convenient; one hour of work. |
| Releases from GitHub (d1b), with registry and cluster keys kept there. | No; the script works. |

## Proposed changes to CLAUDE.md

- First paragraph: say that each long note opens with a table "looking for, section", so an agent reads the head and one section.
- Commands: add `node scripts/order-lists.mjs` (rebuilds both lists from `research/order.tsv`) and `node scripts/doc-links.mjs` (names dead pointers into `docs/`).
- Workflow, "Finish a roadmap item": while `research/order.tsv` is in use, close the line there as well, or the script brings it back.
- Workflow: name the section "Cloud packs" of `docs/agents.md` for sessions in the cloud, so that briefs need not repeat it.
