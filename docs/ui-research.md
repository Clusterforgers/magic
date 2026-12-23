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
- Many Arena complaints come from its feedback forum. They show that a problem exists, never how many players have it.
- "Our table" describes `/dev/table` at 1400x900, 1280x720 and 390 px in the light theme, without card art, and the two design notes.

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

**Our table:** the choice of faces and hand abilities stands at the card, while "Choose how to cast it" (overload) stands in the Stack panel on the other side of the screen, after the card has left the hand. Two places for one question. Ask every "how" that is known before the cast at the card, in one order: normal cost, other faces, other costs, abilities. [G] An option that is legal only one way, such as a kicked spell whose plain form has no target, must still be offered.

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

**Our table:** the payment is shown before it is spent, floating mana is separate, "Pay for me" proposes and Confirm pays. The usual spell therefore costs one press more than in Arena: the card, Pay for me, Confirm. "Always pay for me" removes it, but nothing then shows what will be tapped. Change: open the payment with the proposal already laid out, so Confirm is the only press, and show the same proposal on the board while a hand card has the pointer or the focus. A proposal never takes a source that sacrifices, costs life or draws on a creature without saying so. The payment home names the mana owed twice (small circles above large ones); one row is enough.
