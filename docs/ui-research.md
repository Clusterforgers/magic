# UI research

How the best digital card games and the literature solve what the table must solve, and what that means for [ui-design.md](ui-design.md) and [web.md](web.md).

## How to read this

Each question gives the best known answer, the evidence with its strength, and what it means for our table.

| Tag | Strength |
|---|---|
| [M] | measured: an experiment, a meta-analysis or telemetry |
| [D] | stated by the maker: help pages, release notes, pull requests, interviews |
| [T] | third party: guides, press, expert advice |
| [P] | players' opinion; the number of posts is given, and one post is one voice |
| [G] | our guess or our conclusion |

- **Limit of the whole document:** the sources are read through search excerpts, not as opened pages. A quoted phrase is quoted from an excerpt. Open the link before a decision hangs on one source.
- About 25 of the 190 sources, those the conclusions lean on most, are checked by a second search; the rest is seen once.
- Many Arena complaints come from its feedback forum. They show that a problem exists, never how many players have it.
- "Our table" describes `/dev/table` at 1400x900, 1280x720 and 390 px in the light theme (targets and abilities also in the dark one), without card art, and the two design notes. Pictures of the states named as gaps are in `ui-shots/ui56-research/` on the branch `ui56-research`.

## 1. A permanent with many activated abilities

**Best known answer:** a press on the permanent opens a short list at the card, one line per ability; what cannot be used now stays visible and says why.

- Magic Online opens a menu at the permanent, one line per ability: ["click the line with the mana ability you want to use"](https://mtgo.com/en/mtgo/basic). [D]
- Arena greys the loyalty box of a planeswalker already used this turn, and a "can't activate" effect shows a tag that names its source ([patch 0.14, 2019](https://devtrackers.gg/magic-arena/p/657c7027-apr-25-0-14-00-00-patch-notes)). [D]
- A refusal that gives no reason is the complaint: a [red outline and a sound with no ability starting](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/49778639-ui-bug-activated-abilities-game-losing) cost a player a game. [P, one post]
- Baldur's Gate 3 players say the same of [greyed actions without a reason](https://steamcommunity.com/app/1086940/discussions/3/4333104322149231485). [P, thread address uncertain]
- Expert advice: [disable what exists but is unavailable, hide what is irrelevant](https://smashingmagazine.com/2024/05/hidden-vs-disabled-ux/), and [say why](https://www.nngroup.com/videos/why-disabled-buttons-hurt-ux-and-how-to-fix-them/). [T]
- Skipping the list by guessing the ability is taken for a bug: XMage once let lands [use their first ability without asking](https://www.slightlymagic.net/forum/viewtopic.php?f=70&t=29223&start=90). [P, several old reports]
- A creature tapped for mana by mistake is the common misclick; a player wants [a confirm step](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50320866-accidentally-tapping-a-creature-for-mana-when-i-m), and the answer they get is undo. [P, one post]
- Menus: for people who know a menu, choosing is fast and pointing dominates; for newcomers it is visual search ([Cockburn 2007](https://researchr.org/publication/CockburnGG07)). A stable order therefore pays off. [M]

Not found: an official description of Arena's own picker.

**Our table:** `AbilityChooser` already is this answer: at the card, with cost and effect, unusable lines with their reason. Three gaps show on screen:

- its lines have no edge and no gap, so they read as text, not as buttons;
- it has no number keys, while the lists in the Stack panel do;
- it covers the neighbouring cards. A place beside the card where there is room would keep them in view. [G]

## 2. Several ways to cast

**Best known answer:** one chooser for every kind of "how", with the plain way first, a fixed order, and the cost on each line.

- Magic Online: alternative and optional costs open [a menu on the click, each option on its own line](https://www.mtgo.com/getting-started/getting-started-gameplay). [D]
- Arena reuses one chooser: foretell [follows the adventure and kicker interface](https://mtgazone.com/mtg-arena-state-of-the-game-january-2021/). [D]
- The order is learnt by habit: on foretell lands the second place held "foretell" where "play as land" usually stands, and [a player foretold by mistake](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/46886677-foretell-dfc-modal-lands-uxe-issue). [P, one post]
- Cards playable from another zone stand [next to the hand](https://magic.wizards.com/en/news/mtg-arena/mtg-arena-digital-release-notes-adventures-forgotten-realms-2021-07). [D]
- A choice that does not appear hurts more than one too many: [channel not offered beside casting](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/44853967-mtga-neo-channel-effects-not-always-offering-a-c). [P, one post; similar posts on kicker]
- Menus that rearrange themselves lose to fixed ones ([Findlater and McGrenere 2004](https://www.cs.ubc.ca/labs/edapt/papers/findlater2004.pdf)); later designs that [copy an entry and leave the original in place](https://kgajos.seas.harvard.edu/papers/kgajos-avi06.pdf) do better. [M, two lab studies, partly contested]

Not found: a comparison of card pictures against a text menu.

**Our table:** the choice of faces and hand abilities stands at the card, while "Choose how to cast it" (overload) stands in the Stack panel on the other side of the screen. Two places for one question. Ask every "how" that is known before the cast at the card, in one order: normal cost, other faces, other costs, abilities. [G] An option that is legal only one way, such as a kicked spell whose plain form has no target, must still be offered.

## 3. Modes, X, extra costs and paying

**Best known answer:** the machine proposes a payment and shows it before anything is spent; the player changes it by pressing sources; taking mana back is free.

- Arena shows which sources it will tap [when the pointer rests on the card](https://mtgarena-support.wizards.com/hc/en-us/articles/43247211334292-Patch-Notes-2025-53-0). [D] A phone has no such rest.
- With auto-tap off Arena still [proposes, and adjusts the proposal to what you tap](https://sites.google.com/view/asap-bg-to-mtga/playing-a-match). [T]
- The automatic choice cannot know the plan; [players expect it to guess wrong at times](https://steamcommunity.com/app/2141910/discussions/0/686367559407216959/). [P, one thread, address uncertain]
- The worst choices spend more than mana: [Phyrexian Tower sacrificed a creature](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/42767108-change-phyrexian-tower-s-auto-tap-behavior) though a land was free. [P, one post] Arena keeps tuning its rule [card by card](https://mtgarena-support.wizards.com/hc/en-us/articles/43247211334292-Patch-Notes-2025-53-0). [D]
- Choosing which floating mana to spend needs full control in Arena, [a developer answers a complaint](https://devtrackers.gg/magic-arena/p/c8ab7de2-they-need-to-let-you-have-full-control-of-floating-mana-again). [D, 2019]
- Forge has an [Auto button that uses the pool first](https://slightlymagic.net/forum/viewtopic.php?f=52&t=12730). [D, about 2014] Magic Online let a multicolour source [keep the chosen colour](https://www.mtgo.com/news/combo-play-improvements). [D]
- Several modes: [one list, tick all, one confirm](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/47456528-interface-for-casting-cards-with-kicker-through-et), not one question per option. [P, one post]
- One step or many: GOV.UK finds [one question per page](https://userresearch.blog.gov.uk/2015/08/13/no-more-accordions-how-to-choose-a-form-structure/) best "as a starting point". [M, qualitative, one-off public forms] A small industry test finds [one growing form faster than a wizard](https://medium.com/patternfly/comparing-web-forms-a-progressive-form-vs-a-wizard-110eefc584e7). [M, weak] Neither covers a task done twenty times an evening.

Not found: how often an auto-tapper is wrong; any description of Arena's X control.

**Our table:** the payment is shown before it is spent, floating mana is separate, "Pay for me" proposes and Confirm pays. The usual spell therefore costs one press more than in Arena: the card, Pay for me, Confirm. "Always pay for me" removes it, but nothing then shows what will be tapped. Change: open the payment with the proposal already laid out, so Confirm is the only press, and show the same proposal on the board while a hand card has the pointer or the focus. The automatic payment already leaves out life and sacrifices unless a second switch allows them; a proposal that taps a creature should say so too. The payment home names the mana owed twice (small circles above large ones); one row is enough.

## 4. Targets of several kinds

**Best known answer:** light only what is legal, draw a line from the spell to each target, take a single target on the press, and let several be corrected until one Confirm that says what it does.

- Magic Online renamed OK to the next step because players ["were having trouble grokking what the OK button actually meant"](https://www.mtgo.com/news/qol-nov2025). [D, 2025]
- Magic Online stopped its OK key from choosing no target; combo players [complained about the extra trip](https://forums.mtgo.com/index.php?threads/ok-key-binding-no-longer-selects-zero-targets-for-up-to-one-target-activated-abilities.1385/), and the key works again [when the button reads Done](https://www.mtgo.com/news/mtgo121625). [D and P]
- On phones a player loses fights because [the second tap already commits](https://feedback.wizards.com/forums/918667-mtg-arena-bugs14?category_id=394795&filter=hot&page=183); the PC client has a submit button. [P, one post on a listing page]
- Arena [no longer picks a lone legal target by itself](https://mtgarena-support.wizards.com/hc/en-us/articles/9927983161876-Patch-Notes-2022-20-0). [D, 2022, page uncertain]
- Arena asks "are you sure" from a good or bad tag per effect, and gets it wrong both ways: [it asks when the player means it](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50122602-tag-creativity-as-a-positive-effect) and [stays silent when it should ask](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50903966-aang-s-iceberg-doesn-t-prompt-for-confirmation-whe). [P, two posts]
- [Cards that move while one aims](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/43143471-creatures-moving-on-triggered-abilities-and-target) and [stack cards that cover the target](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/40528594-stack-cards-blocking-view-of-cards-beneath-them-on) cause wrong targets. [P, two posts]
- Runeterra shows the result [before the confirm](https://redlib.ssps.io/r/LegendsOfRuneterra/comments/12y0aau/rlor_questions_and_answers_3/jianb34/?context=3), target order included. [P, one answer]
- Pressing twice beats dragging with a mouse: [faster and fewer errors](https://www.yorku.ca/mack/CHI91.html). [M, strong for speed] On touch the [error gap is not found](https://hal-supelec.archives-ouvertes.fr/hal-01090431). [M, one study] Dragging always needs [a press alternative](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements). [standard]

Not found: how any client draws arrows for three or more players.

**Our table:** single targets on the press, Confirm for several, no board movement, a forecast on the pointed target. Keep. Gaps:

- The legal ring takes the colour of the main button, bronze in the light theme and gold in the dark one, so it looks like the frame of a gold card, and the dimmed cards beside it keep their coloured frames. Legal cards are hard to pick out among sixty permanents. This is the first thing to fix.
- The table shows "Select all", "Select all owned" and "Unselect all" for "up to two targets"; none of them helps there.
- A trigger's single target has no way back after the press, and a phone has no pointer to show the forecast first (test, below).

## 5. Dividing

**Best known answer:** choose targets, start from a legal split, adjust by steps, show the rest and what is lethal, and confirm once. The evidence is thin.

- Arena starts each target at 1; a player asks for [a button that spreads the rest](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/45661711-monstrous-onslaught-should-have-a-distribute-rest). [P, one post]
- XMage's number fields [slid out of reach with a large font](https://github.com/magefree/mage/issues/13569), so only one split was possible. [D and P]
- The rules fix [targets and division on casting, at least 1 each](https://magic.wizards.com/en/news/feature/foundations-release-notes). [D]
- Newer Forge clients plan [a pre-filled automatic split](https://github.com/Gautatyr/forge/issues/31) with steppers. [D, plans only]

Not found: any test of steppers against pressing the target once per point.

**Our table:** it starts from an even split, shows "All 6 given out" and steps beside each target. Keep. The amount stands only in the side panel; put it on the target as well, with "dies" where it is lethal, as combat damage does. [G] With three targets the list fills the panel; one line per target is enough.

## 6. Ordering triggers and replacement effects

**Best known answer:** ask only when the order can matter, start from the last order used, take one press to accept, and name both ends.

- Arena orders by itself by default; [a setting or full control hands it over](https://draftsim.com/mtg-arena-settings/). [T]
- Both extremes draw complaints: [the default comes back each time](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51424348-trigger-ordering-suggestion), and [a prompt that never comes is reported as a rules bug](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51777189-bug-bag-of-holding-and-currency-converter-playe). [P, several posts]
- XMage orders by itself [only when the triggers have the same text](https://www.slightlymagic.net/forum/viewtopic.php?f=70&t=17663) and [remembers answers for replacement effects](https://www.slightlymagic.net/forum/viewtopic.php?p=257829&t=30625). [D]
- Magic Online stacks [twins with one click](https://www.mtgo.com/getting-started/getting-started-tips-tricks). [D]
- Players [cannot tell which source an equal-looking trigger belongs to](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51422581-when-deciding-the-order-of-firebender-ascension-s). [P, two posts]
- Master Duel hides the choice in a setting, and [players believe they have none](https://gamefaqs.gamespot.com/boards/326292-yu-gi-oh-master-duel/79865592). [P, several posts]

Not found: Wizards' reason for ordering by itself.

**Our table:** a numbered list, "top resolves first", numbers repeated on the sources, "Always use this order", an automatic order as an option. As good as or better than any source found. Triggers that cannot differ are not asked about at all. One change: equal triggers inside a mixed run share one row with a count. The replacement list shows a source without its effect where the engine has no words; each row needs its result ("4 tokens, then ..."). [G]

## 7. Searching, ordering, scry and piles

**Best known answer:** pictures of the cards looked at, two trays with written names, one press to move a card, both ends labelled, and a way to see the table.

- There is no common direction. Arena's scry line runs [bottom at the left, top at the right](https://draftsim.com/mtg-scry/). [T] Forge puts the top at the left, and a pull request [writes "Closest to top → Closest to bottom" under the row](https://github.com/Card-Forge/forge/pull/13237). [D] So labels carry the meaning, not the side.
- Arena made other top-or-bottom effects [look like scry "for improved clarity"](https://magic.wizards.com/en/news/mtg-arena/mtg-arena-state-game-the-brothers-war). [D, 2022]
- Forge replaced text lists by [a picture grid with number keys, bulk buttons and dragging](https://github.com/Card-Forge/forge/pull/10719), for up to nine cards; lists stay above that. [D]
- A fork's scry took [about 80 presses](https://github.com/Gautatyr/forge/issues/69) and became [two trays, one press each](https://github.com/Gautatyr/forge/pull/74). [D, small project]
- Windows that block the board are a standing complaint: XMage's users asked for [a button that hides them, as Arena has](https://github.com/magefree/mage/issues/12670). [P and D] Coming back must work: Arena players report [prompts that do not return](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51615770-bug). [P, three posts, address uncertain]
- Failing to find [must be offered where the rules allow it](https://www.mtgo.com/news/mtgo012026). [D]

Not found: how Arena or Magic Online lay out piles.

**Our table:** two named trays, a sentence that states the result, View table (V) with the answers kept in place. Keep. Changes: one press on a card should move it to the other tray (now it takes a small arrow button, a key or a drag); Forge's rule "ask no order for fewer than two cards" ([pull request](https://github.com/Card-Forge/forge/pull/13277)); and the piles window, a text table of "1 2 3" buttons, should use the same card trays as scry. On the desktop three scry cards already wrap into a second row of the side panel, which breaks the left-to-right order: a row that fits, or a window, is better. [G]

## 8. Choices of several players at once

**Best known answer:** let everyone who must choose do it at once, reveal together, and name who is awaited only where the wait tells nothing.

- Marvel Snap plays both turns at once to [remove the waiting](https://gamesbeat.com/ben-brode-bets-super-speed-will-make-marvel-snap-stand-out/). [D]
- Board Game Arena has [a separate state for several active players](https://be.doc.boardgamearena.com/images/9/98/4-gamestates.pdf). [D]
- Waiting leaks: a Board Game Arena player [had to wait for two others to pass](https://forum.boardgamearena.com/viewtopic.php?t=52471) and could infer their options. [P, one thread]
- Forge lists [missing "waiting for" lines as a known flaw](https://github.com/Card-Forge/forge/wiki/Network-Play), and found that [who holds priority is not who is awaited](https://github.com/Card-Forge/forge/pull/12203). [D]
- Magic Online highlights the board of [the player with priority, not of the turn](https://www.mtgo.com/getting-started/getting-started-multiplayer). [D]
- Waiting for an opening hand with no end in sight is [a repeated Arena complaint](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/43539627-stuck-in-game-because-opponent-won-t-accept-starti). [P, several posts]

Not found: how Arena or Magic Online run mulligans and votes.

**Our table:** the strip says "Waiting for Cy", and the dwell keeps automatic passes from telling. Keep both. For choices every seat owes (opening hand, everyone discards, votes) the strip can name the seats still choosing, since owing is public; for priority it must not say more than now. [G]

## 9. Going back and undo

**Best known answer:** undo freely until something new is known or another player has acted; beyond that ask the table; confirm only what is rare and final.

- Board Game Arena states the line: [no undo after hidden information, a random event or another player's action](https://en.boardgamearena.com/doc/BGA_Undo_policy). [D]
- The same site's design guide warns [not to paper over misclicks with undo](https://en.doc.boardgamearena.com/BGA_Studio_Guidelines) but to make targets larger and highlights clearer. [D]
- Magic Online takes back mana abilities [until one would reverse something on the stack or a card left a hidden zone](https://www.mtgo.com/getting-started/getting-started-tips-tricks). [D]
- XMage returns to an earlier turn [only if all players agree](https://www.slightlymagic.net/forum/viewtopic.php?f=70&t=17294). [D] Opponents [often refuse, fearing that the game breaks](https://www.slightlymagic.net/forum/viewtopic.php?p=225416). [P, few posts]
- Undo can leak: a player could [undo and learn that an opponent had a choice](https://en.boardgamearena.com/bug?id=30194); the fix asks for a confirm before the others react. [D]
- Repeated dialogs stop being read: [three times fewer people noticed a change](https://usenix.org/conference/soups2014/proceedings/presentation/bravo-lillo) after repetition, [replicated](https://www.ndss-symposium.org/wp-content/uploads/2019/02/usec2019_02-1_Busse_paper.pdf). [M, strong, security warnings]
- Yet rare, clear warnings work: [most people stopped at browser malware warnings](https://www.usenix.org/conference/usenixsecurity13/technical-sessions/presentation/akhawe). [M, 25 million warnings]
- "Undo beats confirmation" is good advice with [little direct measurement](https://arxiv.org/pdf/2403.11756): people feel better, performance stays the same. [M, one study in virtual reality]

Not found: a controlled count of errors under undo against confirmation.

**Our table:** free mana undo, Cancel through the whole announcement, take-back and going back by consent, Concede confirmed. This reaches as far as any game found and draws the line where the sources draw it. Keep. Three words for near things ("Undo", "Take back", "Back to Precombat main") need one family of labels that says what returns. [G]

## 10. What is chosen and what comes next

**Best known answer:** the question names the decision and the card, the button names what happens next, chosen things stay marked, and the result shows before the confirm wherever it can be known.

- Magic Online's button names the next step; its makers cite [a player who skipped the main phase by accident](https://www.mtgo.com/news/qol-nov2025). [D, 2025]
- A Runeterra player pressed "OK" after blocks and [missed the last chance to cast](https://outof.games/devtracker/legends-of-runeterra/reddit/r-legendsofruneterra/4425). [P, one thread]
- Runeterra's eye shows [the board after everything waiting has resolved](https://support.riotgames.com/en-us/legends-of-runeterra/gameplay/oracle-s-eye); it [closes when chance is involved](https://devtrackers.gg/legends-of-runeterra/p/448c42e7-oracle-s-eye-need-to-be-improved-in-regards-to-random-effects), because effects stack until everything would be marked random. [D, 2020]
- Slay the Spire replaced text about the next turn by [an icon over each enemy](https://nintygamer.com/slay-the-spire-war-stories/) after long play tests. [T, on a developer interview] Into the Breach ["would sacrifice cool ideas for the sake of clarity every time"](https://gamedeveloper.com/design/-i-into-the-breach-i-dev-on-ui-design-sacrifice-cool-ideas-for-the-sake-of-clarity-every-time-). [D]
- Against it: Balatro shows no score preview, since [everyone would switch it on and lose the suspense](https://gmtk.substack.com/p/balatros-cursed-design-problem). [D, quoted by a third party]
- Marks of an earlier step need another look: in a Forge fork [targets looked like sacrifice picks](https://github.com/Gautatyr/forge/pull/72). [D, small project]
- Changing one of many targets means [backing out of the whole spell](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/filters/new?category_id=352597) in Arena. [P, one post on a listing page]

Not found: any card client with a step counter for a cast.

**Our table:** the pass button names the next step or the spell, forecasts stand on the cards and close on chance and hidden cards. Keep; this is the state of the art. Missing: during a cast of several steps nothing says what was chosen before. One line in the home, "Kicked · X = 3 · → Hill Giant", filled as the steps are answered, is enough; a step counter is not, because the number of steps is not known ahead. [G]

## 11. Long card texts

**Best known answer:** read the whole card in one large place, line by line, with the line that matters marked; explain a keyword beside it, not inside it.

- Hearthstone's tests with new and returning players find that [keywords put people off card text most](https://us.forums.blizzard.com/en/hearthstone/t/rise-of-shadows-q-a-april-22-2019/4056?page=12). [D, numbers not shown]
- Wizards speaks of understanding that falls sharply [from about twelve words](https://magic.wizards.com/en/news/making-magic/nuts-bolts-troubleshooting-2016-02-15). [D, internal, page uncertain]
- Master Duel is blamed for walls of text and answers by [lighting the clause that activates](https://tvtropes.org/pmwiki/pmwiki.php/VideoGame/YuGiOhMasterDuel) and by [numbering effects](https://ygorganization.com/maythe7thbewithyou/). [T]
- Arena shows decorated cards in a standard frame on demand; a player asks for it [as the default](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50705306-simplified-version-default), others for [larger text](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/47762843-barriers-to-play). [P, single posts]
- Microsoft's guideline asks for text of [18 px on a PC at 1080p, scalable to 200 %](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101). [expert consensus]

Not found: reading times or font sizes measured in any card game.

**Our table:** the preview sets the text line by line, marks what can be activated now and gives each keyword once; the asking card shows the asked clause. Keep. The 12 px floor for card text is far below the guideline: a text size setting for preview, panel and log is the gap.

## 12. States cards leave behind

**Best known answer:** the card wears a short sign, its large view says the whole, the source is named, and the sign goes the moment the effect ends.

- Arena shows chosen values as "Chosen by" tags and had to [remove tags that stayed too long](https://mtgarena-support.wizards.com/hc/en-us/articles/35189384915476-Patch-Notes-2025-45-00). [D]
- Arena tucks a card exiled by a permanent under it, and later [added whose it is](https://mtgarena-support.wizards.com/hc/en-us/articles/43247211334292-Patch-Notes-2025-53-0). [D]
- Players cannot tell [which exiled cards may come back](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50294361-can-t-decipher-which-card-in-exile-was-there-off-w). [P, one post]
- Arena uses blue for text a card gained and gold for a rule that applies to it from elsewhere, because ["the Ring-bearer never actually gains those abilities"](https://magic.wizards.com/en/news/mtg-arena/the-ring-tempts-you-on-mtg-arena). [D]
- Master Duel has [one list of the restrictions of this turn](https://ygorganization.com/master-duel-new-version-and-the-next-selection-pack/). [T, page inferred]
- Hearthstone lists [each enchantment by name and text under the enlarged minion](https://hearthstone.wiki.gg/wiki/Enchantment). [T]
- Large changes go unseen [when their motion is masked](https://www.cs.ubc.ca/~rensink/flicker/abs.97.3a.html). [M, very strong] So a state needs a standing sign, not only the moment.

Not found: an "until end of turn" sign in any Magic client.

**Our table:** "Modified by" with source and duration is already as good as Hearthstone's list. The gap is large: `ObjectView` and `PermanentView` have no field for a chosen name, colour, type or number, nor for the permanent a card is exiled with, so the client cannot show either. The log line is the only trace. This needs the view first, then a chip on the card ("Red", "Goblin", "2 under it") and a line in the preview; an exile list groups cards by the permanent that holds them and by "may be cast".

## 13. Crowded boards of four players

**Best known answer:** there is none everyone accepts. Clients either shrink all boards or show one large at a time, and the good ones let the player switch.

- Magic Online [shrinks opponents' cards and tells players to hover](https://www.mtgo.com/getting-started/getting-started-multiplayer); one opponent can be hidden. [D] Its makers call multiplayer [in need of improvement](https://www.sportskeeda.com/esports/magic-the-gathering-online-s-development-team-reveals-plans-future-commander-update-battlefield-automation). [D, through the press]
- Forge opens [a tab per opponent, or splits](https://github.com/Card-Forge/forge/wiki/User-Guide); an interface on Forge keeps the split [off, because cards get too small](https://github.com/AdrianLopez98/NeoForge). [D]
- XMage Nexus answered [a complaint about unreadable boards](https://github.com/Adamychen/xmage-nexus/issues/23) with bands for lands, hands as a badge and a focus button per opponent; [another user wants the old layout back](https://github.com/Adamychen/xmage-nexus/issues/145). [D and P]
- Arena has no four-player table; its designers say that [adapting a two-player interface takes time](https://draftsim.com/mtg-designer-confirms-multiplayer-incoming/). [D, through the press]
- Paging hides threats: [a 31-power attacker stood on page three](https://feedback.wizards.com/forums/918667-mtg-arena-bugsCurrently?category_id=352597&filter=hot&page=87). [P, one post on a listing page]
- Identical creatures in one stack [take away the choice which one attacks](https://feedback.wizards.com/forums/918667-mtg-arena-bugsHere?category_id=352597&filter=hot&page=57). [P, one post, page uncertain]

Not found: a measured smallest readable card; how XMage and Cockatrice group cards.

**Our table:** it already joins both answers (grid, Focus, folded lands, stacks that open for a prompt). Seen at 1400x900 with four seats and forty permanents each: opponents' names are cut to three or four letters ("Win...", "Sel..."), and at 1280x720 with sixty permanents only one or two rows of each board show with "+36". Change: at that size a card shows its art or its key number rather than a name that cannot be read [G], and the "+N" count names what matters in it, such as attackers or legal targets. Every attacker and every legal target stays in view, never behind "+N".

## 14. The stack and when to answer

**Best known answer:** show the stack beside the board, never over it; offer "resolve all" that stops when something new arrives; let the player choose how often to be asked.

- Arena's Resolve All [holds again when something new is added](https://mtgazone.com/1-01-00-patch-notes/). [D, 2022]
- Magic Online's "Yield to All" [covers only what is on the stack now](https://www.mtgo.com/news/mtgo091625). [D, 2025]
- Arena's stack [covers the cards beneath it](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/40528594-stack-cards-blocking-view-of-cards-beneath-them-on). [P, several posts]
- Long trigger chains play one by one and [use up the other player's clock](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/40572571-opponents-triggers-counting-down-my-timer-after-i?page=2). [P, many posts]
- Runeterra cuts windows by [three speeds](https://support.riotgames.com/en-us/legends-of-runeterra/gameplay/types-of-spell-cards-and-how-they-work); Hearthstone's Secrets [replace answers altogether](https://gamedeveloper.com/design/-iterate-fast-and-other-design-lessons-learned-from-i-hearthstone-i-). [D] Neither is open to Magic.
- Master Duel has [Auto, On and Off](https://outof.games/realms/yugioh/guides/225-activation-confirmation-toggle-function-how-to-make-the-most-of-master-duels-prompts/); Auto asks too often, Off misses the moment. [T and P]

**Our table:** the strip and the panel cover nothing, equal items fold, "Resolve all" stands beside Resolve, stack stops are a setting. "Resolve all" ends at any new object, as in Arena. Keep. To check: a long run of equal triggers plays as one motion with a count and does not run down another seat's clock.

## 15. Stops and passing

**Best known answer:** pass by itself where nothing usually happens, say what a pass skips, break the pass when something concerns the player, stop all of it with one key, and never let the pace tell the hand.

- Arena gives [no priority in one's own upkeep and end step](https://magic.wizards.com/en/news/mtg-arena/announcements-october-27-2025) but for a list of cards; Wizards itself calls the rule confusing. [D, 2025]
- Players complain both ways: [skipped phases](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/47254964-full-control-skipping-phases) and too many questions. [P, several posts]
- An instant automatic pass is a tell that [guides teach players to read](https://mtgazone.com/arena-hot-keys-and-interface-guide-simplify-your-game-with-these-easy-tricks/) in Arena. [T] A small card client answers with [a random wait of 0.8 to 1.4 s](https://github.com/MarioGini/tichu/pull/68), though its strongest setting [passes at once again](https://github.com/MarioGini/tichu/pull/88). [D] No large maker says what it does about it.
- Magic Online's key 5 now [clears every yield and every "always" answer at once](https://www.mtgo.com/news/mtgo081126). [D, 2026]
- Forge lets the player choose [what breaks a pass](https://github.com/Card-Forge/forge/wiki/Advanced-Yield-Options): being attacked and an opponent's spell by default, being targeted and mass removal on request. [D]
- Automation costs awareness once it decides or acts: [a meta-analysis of 18 experiments](https://api.crossref.org/works/10.1177%2F0018720813501549). [M, moderate; [critics](https://ife.brage.unit.no/ife-xmlui/bitstream/handle/11250/2498893/Jamieson+%26+Skraaning_Response+to+Kaber_postprint.pdf?sequence=2) doubt the transfer beyond the laboratory] In a digital Pandemic automation [helped and also hurt awareness and enjoyment](https://uwaterloo.ca/touchlab/references/exploring-automation-digital-tabletop-board-game). [M, small]
- Clocks: Arena's runs [during animations](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51222031-product-suggestion). [P, address uncertain]

**Our table:** named steps, "Skipped Upkeep, Draw", stops, Full Control and a dwell with a leak test. This goes further than any source found. The dwell of 250 to 700 ms is shorter than the one example above; whether players can read it is unknown (test). Two gaps: one control that shows and clears all automation ("2 triggers passed for you, stops off: Clear"), since yields, "always" answers and trigger passes sit in three places; and the choice what breaks a pass, as in Forge. An opponent's new object on the stack already breaks "End turn"; an attack on the player does not, although the blocks are still asked for.

## 16. Combat with many creatures

**Best known answer:** press a creature to send it, one button for all, defender first when there are several, groups by number, and the outcome before the confirm.

- Since Foundations the attacker [divides damage freely at damage time, with no order of blockers](https://magic.wizards.com/en/news/announcements/foundations-update-bulletin). [D, 2024]
- Magic Online attacks with everything [by a right click on the empty board](https://www.mtgo.com/getting-started/getting-started-gameplay) and asks for the planeswalker in a menu. [D]
- A Forge fork chooses [the defender first; "Attack all" goes there](https://github.com/Gautatyr/forge/pull/73). [D, small project] Forge sends [a number out of a group](https://github.com/Card-Forge/forge/wiki/User-Guide). [D]
- Forge plans to say [why an attack is illegal and show a legal one](https://github.com/Card-Forge/forge/pull/12053). [D]
- Runeterra's eye [shows the combat before one commits](https://support.riotgames.com/legends-of-runeterra/gameplay/oracle-s-eye). [D] A preview that is wrong once effects pile up [draws complaints](https://forums.kleientertainment.com/forums/topic/123285-combat-preview-improvements/). [P, one post]
- A phone player [ran out of time setting blocks](https://feedback.wizards.com/forums/918667-mtg-arena-bugsCurrently?category_id=352597&filter=hot&page=87) against a large token board. [P, one post, page uncertain]

Not found: how Magic Online or XMage choose attackers across several opponents.

**Our table:** the forecast with totals ("Take 15 · lethal"), "Must attack" and "Needs 2+ blockers" are ahead of the sources. Keep. Seen on screen: the attack order is creature, then defender, with a default defender in a list, and the tools "attack with all" and "clear" are icons without words at 1400x900 and on a phone. On a phone the sentence loses its first line. Icons alone are weak signs for newcomers: [88 % guess right with a label, 60 % without](https://www.usertesting.com/blog/user-friendly-ui-icons/). [M, industry test, 35 people] Give both a word; let a press on a defender before any creature set the defender for all that follow; let a stack of tokens ask "how many".

## 17. Phones

**Best known answer:** a layout of its own, the hand small until wanted, press and hold to read, no commit by a slip, large targets in the middle and at the foot.

- Arena [tucks the hand away and brings it back by itself](https://magic.wizards.com/en/news/mtg-arena/mtg-arena-state-game-january-2021-01-21), and [press and hold replaces the pointer](https://magic.wizards.com/en/news/mtg-arena/mtg-arena-state-game-strixhaven-school-mages-2021-04-07). [D, 2021]
- Hearthstone made a phone layout [instead of a port](https://www.trustedreviews.com/news/hearthstone-now-available-on-iphone-and-android-smartphones-2928657); the raised hand [covers the board](https://www.gameskinny.com/news/hearthstone-now-available-on-smartphones-ios-and-android/). [D and T, 2015, addresses uncertain]
- Slay the Spire on a phone is the warning: ["extremely easy to accidentally play cards when trying to inspect them"](https://www.148apps.com/slay-the-spire/review/). [T]
- Marvel Snap and Pokémon TCG Pocket read well because [the game itself is smaller](https://nerdist.com/article/pokemon-trading-card-game-pocket-hands-on-impressions/). [D] This does not carry over to Magic.
- A thumb needs [about 9 mm](https://doi.org/10.1145/1152215.1152260). [M, old devices] The standards ask for [24 px at least and 44 px for important controls](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum). [standard]
- The "thumb zone" is weak: its author now finds people [most accurate in the centre](https://www.uxmatters.com/mt/archives/2017/07/design-for-fingers-touch-and-people-part-3.php), at 7 mm there and 12 mm in the corners. [M, industry data]

Not found: anything on Master Duel's phone layout.

**Our table:** two boards, hand and answers at once, 44 px targets, an ability sheet at the foot. The hand and the decision bar take about 35 % of the height at 844 px while the viewer has nothing to do, and boards show about ten of twenty-nine cards. Change: when the viewer is not asked, the bar shrinks to the status line and the hand tucks to its names; both return with the question, in a place kept for them so that no board card moves under a finger. That conflicts with "nothing jumps", so it needs a test. A sheet hides the lower part of the board during a payment: the sources there stay reachable in the sheet, which is right.

## 18. Teaching new players

**Best known answer:** short, played rather than read, in context, skippable, and followed by an easy next step.

- Eight tutorials in three games with over 45,000 players: up to [29 % more play time in the most complex game, nothing in the two simpler ones](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/); help in context beat help up front. [M, strong sample, one complex game]
- George Fan: [learn by doing, at most eight words on screen](https://gamedeveloper.com/design/gdc-2012-10-tutorial-tips-from-i-plants-vs-zombies-i-creator-george-fan), hints only for those who need them. [D]
- Wizards' own first game is [two decks in a fixed order with a booklet turn by turn](https://magic.wizards.com/en/news/making-magic/starting-with-a-good-foundations-part-2). [D, 2024]
- Arena players call the tutorial [too dense](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50819231-the-new-tutorial-is-too-dense) and miss [a path after it](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/51606299-add-a-post-tutorial-roadmap-new-players-get-zero). [P, single posts]
- What overloads beginners is the board, not strategy: Wizards [keeps board complexity low on common cards](https://magic.wizards.com/en/news/making-magic/new-world-order-2011-12-05). [D]
- Tutorials that block what is not needed helped beginners recover less often from errors ([Carroll and Carrithers 1984](https://pure.psu.edu/en/publications/blocking-learner-error-states-in-a-training-wheels-system/)). [M, twelve people]

Not found: how many players finish the tutorial of any card game.

**Our table:** seven lessons of two to three minutes on a scripted table that holds back everything else follow this evidence closely. Keep. The gap is after the course: a first real game with a simple prebuilt deck against a bot, one press away, and one-time hints in real games (first trigger order, first stop) instead of more lessons.

## 19. Deck building, import and search

**Best known answer:** take any list, keep what is understood, show each line that is not with a way to fix it; filters in view, typed syntax for those who want it.

- Arena [imports despite missing cards and marks them](https://mtgarena-support.wizards.com/hc/en-us/articles/360049857771-Importing-a-Deck), yet fails on [small differences such as a wrong collector number](https://draftsim.com/mtg-arena-invalid-deck/). [D and T]
- Archidekt's collection import separates [unclear printings from cards not found, and lets the user skip, copy or mark them](https://archidekt.com/news/5891613). [D]
- Hearthstone finds a deck code [on the clipboard and offers it](https://hearthstone.wiki.gg/wiki/Deck_Importing); where the offer does not show, [people think codes are broken](https://blizzardwatch.com/2026/02/09/use-deck-codes-hearthstone/). [T]
- In a study of 471 searches [nobody typed an operator](https://www.nngroup.com/articles/search-and-you-may-find/). [M, old, general web, not card players] Scryfall offers [both a form and a syntax](https://edhrec.com/guides/guide-to-scryfall-syntax), and searches by purpose ("ramp", "removal"). [T]
- Suggestions divide players: [useful to some, "homogenizes deckbuilding" to others](https://ui.lemm.ee/post/3452659/1972049). [P, several threads]
- More choices do not overload by themselves: the average effect over 50 experiments is [about zero](https://econpapers.repec.org/RePEc:oup:jconrs:v:37:y:2010:i:3:p:409-425), and real [when choices are complex and wishes unclear](https://www.kellogg.northwestern.edu/faculty/research/detail/2015/when-product-assortment-leads-to-choice-overload-a-conceptual). [M, two meta-analyses, which disagree]

Not found: Scryfall's or Moxfield's reasons for their designs.

**Our table:** the builder has visible filters, issues in place and a two-step import that lists what was not found. Keep. Worth adding: Scryfall's words in the one search field (`t:goblin mv<=2`), since Magic players bring them along, shown back as filter chips; and a press on the name in "Did you mean ...", which the import shows as plain text now. [G] On a phone nine rows of controls stand above the first card; fold them.

## 20. Lobbies and invites

**Best known answer:** the host sets the rules once, sends one link, guests play without an account, everyone presses ready, and the group returns to the lobby for the next game.

- Arena replaced challenges, where both sides had to enter the same options, by [one lobby with a host, ready and rematch](https://magic.wizards.com/en/news/mtg-arena/announcements-february-16-2026). [D, 2026] The old way gave players [mismatch errors](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/43890570-direct-challenge-7-31-2021). [P, several posts]
- Jackbox needs [a web page, a code and a name](https://support.jackboxgames.com/hc/en-us/articles/15794759479959-How-do-I-join-a-game), later [a QR code and a way back for the host](https://www.jackboxgames.com/blog/how-to-play-party-pack-nine-remotely). [D]
- Board Game Arena lets [friends without an account](https://en.boardgamearena.com/news?id=424) in by link. [D, about 2019]
- SpellTable's reports are about [links that do nothing and a login that loops](https://feedback.wizards.com/forums/938094-spelltable-bugs-product-suggestions/category/411891-lobby-bug). [P, several posts]
- Reconnecting is a sore point in Arena: a short drop [counts as a loss](https://feedback.wizards.com/forums/918667-mtg-arena-bugs-product-suggestions/suggestions/50988460-client-returns-to-event-screen-instead-of-reconnec). [P, several posts]

Not found: Untap.in's invites; a comparison of link and code.

**Our table:** link and code, guests, one host, ready with a reason when it cannot start. Keep. Seen at 1400x900: "Invite players" stands below the seats at the lower edge of the window, though sending the link is the host's first job, and an empty seat could carry it. The result page offers "Create another game", not the same group again: "Play again" with the same seats and decks is the larger gap. A QR code helps a friend in the same room.

## 21. Sound and motion that inform

**Best known answer:** short motion that shows where a thing went, input never locked, repeats played as one, sound that repeats what the eye can also see, and switches for each.

- Runeterra sped up [draw, summon and pass first and shortened locked input](https://invenglobal.com/articles/10550/patch-091-speeds-up-animations-introduces-jinx-and-garen-themed-boards-to-legends-of-runeterra) after complaints. [D, 2020]
- Arena [bundles repeated mana sacrifices](https://mtgarena-support.wizards.com/hc/en-us/articles/28955866497940-Patch-Notes-2024-39-00). [D, page uncertain] Hearthstone's Battlegrounds shows the cost: [animations that eat the turn](https://us.forums.blizzard.com/en/hearthstone/t/bg-deathrattle-animations-taking-up-entire-turn/136534). [P, many threads]
- Balatro, praised for its feel, had to add [Reduced Motion](https://pcgamer.com/games/card-games/balatros-first-big-balance-patch-fiddles-with-fibonacci-and-makes-a-mod-to-odd-todd). [D, 2024]
- Motion helps to [follow objects](https://idl.uw.edu/papers/animated-transitions). [M, good] It helps little [to explain](https://hci.stanford.edu/courses/cs448b/papers/Tversky_AnimationFacilitate_IJHCS02.pdf). [M, review; later pooled gains are small] Playing moves one after another [does not help people follow them](https://hal.archives-ouvertes.fr/hal-01054408v1). [M, one paper]
- Showing the result at once and [leaving a fading trace](https://www.microsoft.com/en-us/research/?p=315026) beats waiting for the motion. [M, two studies]
- A pre-registered study with 1,699 players argues that [stronger feedback can hide what caused what](https://publikationen.bibliothek.kit.edu/1000171104/152952099). [M, effect size not seen]
- Interface motion takes [100 to 500 ms](https://www.nngroup.com/articles/animation-duration/). [T]

Not found: a source on a sound for one's own turn or priority.

**Our table:** input stays live, results stand at once, moves are capped, sound tells only public events, reduced motion is complete. Keep. The stagger of 120 ms between moves is not backed for tracking: moves of one cause (five tokens, a board wipe) can go together. [G] A trace on every card changed since the viewer last held priority is the cheap answer to "what happened?" (question 12).

## Literature

What the studies carry, and where a popular "law" says less than people think.

| Said | What the sources show | Strength for us |
|---|---|---|
| Hick: fewer options are faster | Time grows with the logarithm of the choices, so one larger set beats several small ones; [the critics](https://archivesic.ccsd.cnrs.fr/INFRES/hal-02867301v1) say it argues "against, not for" fewer options and rarely fits interfaces. Menus depend on [search for newcomers and on known places for experts](https://researchr.org/publication/CockburnGG07). | weak as a limit on buttons |
| Too many choices overload | The average over 50 experiments is [about zero](https://econpapers.repec.org/RePEc:oup:jconrs:v:37:y:2010:i:3:p:409-425); it appears [when choices are complex and wishes unclear](https://www.kellogg.northwestern.edu/faculty/research/detail/2015/when-product-assortment-leads-to-choice-overload-a-conceptual). | weak, shopping |
| Miller: seven items | "A rhetorical device"; [about four chunks](https://pubmed.ncbi.nlm.nih.gov/11515286/) are held in mind. It is no limit for what stands on the screen. | good for memory, none for lists |
| Broad menus beat deep ones | [Depth harms; a middle way beats the broadest](https://www.microsoft.com/en-us/research/publication/web-page-design-implications-memory-structure-scent-information-retrieval/). | moderate |
| Progressive disclosure | Support is [twelve office workers](https://pure.psu.edu/en/publications/blocking-learner-error-states-in-a-training-wheels-system/) and expert practice; against it, [hidden menus are found less](https://www.nngroup.com/articles/hamburger-menus/) (179 people). Hide only the rare, and leave a visible trace. | weak to moderate |
| One question per page | [Qualitative, public one-off forms](https://userresearch.blog.gov.uk/2015/08/13/no-more-accordions-how-to-choose-a-form-structure/). | none for repeated tasks |
| Direct manipulation means dragging | The definition is [visible, quick, reversible steps](https://www.cl.cam.ac.uk/~pr10/iui/shneiderman83.pdf). Pointing is [faster than dragging](https://www.yorku.ca/mack/CHI91.html) with a mouse. | strong for speed |
| Undo beats confirmation | Repeated dialogs [stop being read](https://usenix.org/conference/soups2014/proceedings/presentation/bravo-lillo), rare ones [work](https://www.usenix.org/conference/usenixsecurity13/technical-sessions/presentation/akhawe); no direct comparison is found. | habituation strong, the rule itself practice |
| Recognition beats recall | [Solid in the laboratory](https://ocf.berkeley.edu/~jfkihlstrom/MemoryWeb/retrieval/retrieval_supp.htm); icons without words are [poor signs for newcomers](https://www.usertesting.com/blog/user-friendly-ui-icons/). | strong; icons moderate |
| People see what changes | They miss [even large changes when the motion is masked](https://www.cs.ubc.ca/~rensink/flicker/abs.97.3a.html); motion is [a better alert than colour or shape](https://www.interruptions.net/literature/Bartram-IJHCS03.pdf). | very strong |
| Animation explains | It helps to [follow objects](https://idl.uw.edu/papers/animated-transitions); for understanding the pooled gain is [small](https://link.springer.com/article/10.1007/s11251-021-09541-w). | good for following |
| Doherty: answer within 400 ms | [Office terminals in 1982](https://archive.computerhistory.org/resources/access/text/2024/03/102751398-05-01-acc.pdf); a later test finds [a smaller, straight-line effect in data entry only](https://www.bohrium.com/paper-details/system-response-time-effects-on-user-productivity/811988601763004420-10074). | the number is weak, "faster is better" is not |
| 0.1, 1 and 10 seconds | [Rules of thumb](https://www.nngroup.com/articles/website-response-times/) from older work, [partly judgement](https://calendar.perfplanet.com/2018/magic-numbers/). | useful convention |
| 44 px targets | About [9 mm for a thumb](https://doi.org/10.1145/1152215.1152260), more in corners; 24 px is [a legal floor, not a comfort size](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum). | good |
| The game should do the chores | More automation helps routine and [costs awareness](https://api.crossref.org/works/10.1177%2F0018720813501549); at a real table [chores keep people together](https://dl.digra.org/index.php/dl/article/view/591). A timeline of automatic steps [goes with better awareness](https://uwaterloo.ca/touchlab/publications/supporting-situation-awareness-collaborative-tabletop). | moderate; thin for games |
| Magic is the most complex game | [Proven for contrived positions](https://arxiv.org/abs/1904.09828v1); it says nothing on how hard it is for people. | no design meaning |

Accessibility guidelines are expert agreement; no test is found that following them improves results. They ask for [no information by colour alone and a readable default size](https://gameaccessibilityguidelines.com/basic/), [text that scales to 200 %](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101), and [time limits that can be extended](https://learn.microsoft.com/nl-nl/xbox/accessibility/xbox-accessibility-guidelines/116). Red and green are hard to tell apart for [about 8 % of men of European descent](https://pubmed.ncbi.nlm.nih.gov/22472762/). [M, strong]

No peer-reviewed study of the interface of Arena, Magic Online, Hearthstone or a like game is found.

For [ui-design.md](ui-design.md): its rows "Hick", "Miller" and "Doherty" state good habits with weak reasons. Six choices or seven chips are no measured limits: a list of nine abilities in view is better than six and a "more" button.

## What to change, in order

Ranked by how often a player meets it, how strong the evidence is, and how small the change is. The order is our judgement.

1. **Legal things stand out at once** (4). The legal ring has a colour of its own, apart from every card frame, a second sign beside colour, and stronger dimming of the rest, in both themes. ui-design.md calls it green; the table draws it in the colour of the main button.
2. **The usual spell is paid with one press** (3). The payment opens with the proposal laid out on the board; Confirm pays, a press on a source changes it, and a hand card under the pointer or focus shows it before the cast.
3. **Cards show what they remember** (12). The view carries the chosen name, colour, type and number and the link "exiled with"; the card wears a chip, the preview a line, the exile list its groups.
4. **One place and one order for every "how"** (1, 2). Ability and cast choices known before the cast stand at the card, in a fixed order, as real buttons with number keys, beside the card where there is room.
5. **What is chosen so far** (10). One line in the decision's home gathers mode, X, extra costs and targets as they are answered.
6. **One control for all automation** (15). It says what passes for the player now and clears it with one press; the player chooses what breaks a pass.
7. **What changed since I last looked** (12, 21). Cards changed since the viewer last held priority keep a quiet mark until the viewer acts.
8. **Four seats stay readable** (13). A small card shows art or numbers instead of a cut name; no attacker or legal target hides behind "+N".
9. **Combat tools carry words, and the defender can come first** (16); a stack of tokens asks how many.
10. **A phone gives room back while the viewer waits** (17), if test 2 below holds.
11. **Scry and piles share one set of trays** (7); a press moves a card, and the row does not wrap.
12. **Text size** for preview, panel and log (11).
13. **Play again with the same group; Invite first in the lobby** (20).
14. **After the course a first real game against a bot**, and one-time hints there (18).
15. **Builder**: typed search terms, a press on "Did you mean", folded controls on a phone (19).

## What to keep

As good as the best found, or better:

- the pass button that names the next step or the spell (10);
- reasons on every card and ability that cannot be used now (1);
- forecasts on cards and combat totals, closed on chance and hidden cards (10, 16);
- free mana undo, Cancel through the whole announcement, going back by consent (9);
- View table with the answers kept in place, and pick on board (7);
- the stack beside the board, folded repeats, "Resolve all" that stops at anything new (14);
- the dwell and the leak test: no source describes anything as thorough (15);
- trigger order with numbers on the sources and a remembered order (6);
- "Modified by" with source and duration (12);
- an even first split when dividing (5);
- lobby, link, code and guests (20);
- live input during motion, capped moves and complete reduced motion (21);
- the played, scripted course (18).

## What to test

The evidence is split or missing. Each test names what would decide it.

1. **A question beside its card, in the side panel, or in the dock.** Today a card's question moves to the panel at the right edge while the game's own questions stay in the dock. No source compares the two. Decide by time to the first right press and by missed questions.
2. **Tucked hand on a phone.** Arena does it; it goes against "nothing jumps". Decide by wrong presses in the second after a question opens.
3. **A single target on the press, or a second press on a phone.** One Arena player asks for the second, combo players want fewer presses. Decide by wrong targets, for triggers above all, since they cannot be cancelled.
4. **Payment laid out at once.** Watch how often the proposal is changed, and how often the wrong land is regretted (undo after paying).
5. **Automatic trigger order as the default.** Arena has it on, we have it off. Decide by how often players change the first order.
6. **All boards or one large board at four seats.** Makers disagree and players of one client want both. Keep both; measure which one players stay with.
7. **Length of the dwell.** 250 to 700 ms here, 0.8 to 1.4 s in the one example. Decide by whether test players guess better than chance that a seat could not act.
8. **Moves together or one after another** for one cause (a board wipe, five tokens). Ask afterwards what happened.
9. **Stepper, or a press on the target for each point** when dividing.
10. **Twelve lines of oracle text**: marked clause in the full text, or the clause alone with the text below.

Six to eight players at each of two levels (new to Magic, used to Arena) show the large differences in 1 to 4, 8 and 9; they do not settle small ones. [G]
