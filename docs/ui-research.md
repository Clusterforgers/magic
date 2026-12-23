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
