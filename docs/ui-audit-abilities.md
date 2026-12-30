# Audit: how abilities are answered

What the table asks of a player for one cast, activation or resolution, where that is convoluted, and why. The answer to it is the flow pattern in [ui-design.md](ui-design.md#flows-of-several-steps).

## How it is measured

- **Counted:** seeded bot games over 1,345 of the 1,500 most played cards of the corpus (EDHREC rank in the fixtures), four games a card: `cargo run -p mtg-testkit --example flow_count <file of card names> 4`. A question with one legal answer in sight is not counted, since the table answers it. Bots reach the common questions of a card, not every one.
- **Played:** the named flows of the dev table (`docs/testing.md`, Dev table) by script at 1400x900 and at 390x844 with touch, with pictures of every state read by eye. Presses include the first one on the card. *Fewest* is one press for the card, one for each real choice and one Confirm where nothing after it can be taken back. *Travel* is the pointer's way in px at 1400x900, a straight line between presses. Where a script stopped at the last question, its presses are added from the buttons on screen; a dash marks a travel not measured to that point.
- **Not measured:** real players. "Confusing" is the judgement of a first look. The dev table has no card pictures and no printed text, so a card shows the writer's words only. Arena's behaviour is taken from `docs/ui-research.md` and general knowledge of the client, not from playing it here.

## What a play asks

| Of 1,557 casts and activations | Share |
|---|---|
| end in a payment that waits for the player | 94 % |
| ask nothing but the payment | 73 % |
| ask three questions or more at least once | 3 % |

So the payment is the one step nearly every play has, and it takes two presses (Pay for me, Confirm) where one is enough. Long flows are rare by count, but they are where players get lost. Chains that ask one thing after another that belong together:

| Card | Asks in one go |
|---|---|
| Culling Ritual | the colour of each mana on its own, seven times |
| Hullbreaker Horror | order, then mode and target for each of two triggers |
| Mystic Confluence, Decimate | a target question for each mode or kind |
| Bitter Triumph, March of Swirling Mist, Gix | a cost, cards for it, a number, targets, the payment |
| Sylvan Library | yes, cards, then yes or no for each card |
| Fire Covenant, Fury, Verdurous Gearhulk | targets, then the division over the same targets |

## Causes

| | Cause | Where |
|---|---|---|
| A | The client dropped `asking` from every decision, so a live game never showed the asking card's words, the asked clause, "Resolving now" or "trigger 2 of 3"; only the fixtures did | `web/src/net/parse.ts` (mended, with a test) |
| B | Every payment is laid out only on request, then confirmed | `prompt/kinds/PayMana.tsx` |
| C | A choice of an exact number waits for Confirm although the whole announcement can still be cancelled | `ChooseMode`, `ChooseCosts`, `ChooseCards`, `ChooseTargets` |
| D | No way back but Cancel, which throws every answer away; nothing says what was chosen before | engine `Answer::Undo`, the panel |
| E | How to cast is asked at the far side of the screen (about 1,000 px from the hand), while the abilities of the same card are asked at the card | `home.ts`; `AbilityChooser` |
| F | A cost of nothing still asks for a payment | `running.rs`, `PayMana` |
| G | The words of an ability or mode are missing: "Activated ability 1", "Mode 2" | `mtg-protocol/src/wording.rs` where the writer has no words (mended: the printed line stands, [Words of the questions](#words-of-the-questions)) |
| H | The question says less than the card: "Choose 2 cards in your hand", "Choose up to 4 targets", "Choose target permanent" for a spell | `CardsOptions.text`, `TargetOptions.wording` (mended: `AskingView.question`) |
| I | X and the times a cost is paid start at 0 and move by one | `CountedChoice.tsx` |
| J | Targets, then their shares, are two questions with two Confirms | engine phases Targets and Division (mended: `TargetOptions.divide`, `TargetChoice::Shares`) |
| K | A search lists every copy: 25 Forests for Cultivate; the bulk buttons are all disabled | `CardChoices.tsx`, `QuickSelect.tsx` (mended: `equalCards.ts`) |
| L | An adventure in hand is offered as "Cast prepared", which the server refuses, so Stomp has no working line of its own; a split card names both halves and then asks for the face | `activations.ts` |
| M | The ability menu has no edges or numbers and covers the pass button and the card's neighbours | `AbilityChooser.tsx` |
| N | On a phone the same sentence stands in the window and in the bar; the row for X is cut by the answers; the spotlight covers the search | `PromptLayout.tsx`, `CastSpotlight` |
| O | A target window opens for more than twelve permanents and covers the table they lie on | `ChooseTargets`, `WINDOW_FROM` |

## Words of the questions

`cargo run -p mtg-protocol --example question_words -- lines` words every line and target question of the corpus cards and drafts; `-- games 6 330` plays seeded games and counts, by kind, the questions that say no more than that something is chosen, and those without `text` or `clause`. `-- triggers` counts the triggers a player orders without a word of what they do, `-- options` the options offered by their place and the "you may" without a question. A card's own "Choose target creature." counts as such a question.

| What | Asked | Generic without the card's words | Generic |
|---|---|---|---|
| Ability lines, corpus and drafts | 5,756 | 1,889 | 38 |
| Mode lines | 1,209 | 243 | 9 |
| Rules texts | 16,263 | 4,561 | 348 |
| Target questions of every specification | 8,824 | all | 132 |
| Target questions in games | 1,878 | 1,878 | 31 |
| Yes or no in games | 182 | 77 | 7 |
| Cards in games | 264 | 46 | 14 |
| Modes in games | 83 | 34 | 0 |
| Triggers to order in games | 51 | 24 | 21 |
| Target questions without `text`, without `clause` | 1,878 | 707, 841 | 2, 3 |

## Flows, worst first

*Often* is 5 for the 200 most played cards, 4 to rank 700, 3 to 1,600, 2 to 4,000, else 1; a kind of flow counts by its most played card. *Bad* is 1 to 5: presses over the fewest, travel, and what confused. Ranked by the product. The numbers are before any change of this audit.

| # | Flow | Often | Bad | Presses / fewest | Travel | What goes wrong | Cause |
|---|---|---|---|---|---|---|---|
| 1 | Any question while something resolves: Brainstorm, Ponder, Dig Through Time, Consider | 5 | 5 | 6 / 6 | 1,080 | Never says which part of the card asks; "Choose 2 cards in your hand" does not say they go back on top | A, H |
| 2 | A plain spell or ability: Lightning Bolt, any creature | 5 | 4 | 4 / 3 | 1,375 | Two presses to pay, 1,000 px from the hand | B |
| 3 | A mode, then its target: Boros Charm, Kolaghan's Command | 5 | 4 | 8 / 6 | 2,210 | Confirm after exactly two modes; the target question does not say which mode it is for; no way back to the modes | A, B, C, D |
| 4 | How to cast: Cyclonic Rift | 5 | 4 | 4 / 3 | 1,240 | Hand, far right, and back; what was chosen is not shown while paying | B, D, E |
| 5 | A channel land: Boseiju | 5 | 4 | 5 / 4 | – | The line reads "Activated ability 1", without its cost | B, G |
| 6 | A creature as a cost: Deadly Dispute, Village Rites | 5 | 4 | 5 / 3 | 1,230 | Pick, Confirm, Pay for me, Confirm | B, C |
| 7 | A search for two lands: Cultivate | 5 | 4 | 8 / 7 | 2,040 | A wall of equal Forests; cards in the middle, Confirm at the far right; then "Choose a card" without saying that it goes to the battlefield | H, K |
| 8 | Cards for a free cost: Solitude, Force of Will's kind | 4 | 5 | 4 / 2 | 1,700 | Pick, Confirm, then "costs nothing. Confirm" beside a dead payment list; no word on evoke | B, C, F |
| 9 | Life instead of mana: Snuff Out | 4 | 4 | 4 / 3 | 1,370 | "Cast for Pay 4 life"; then a payment of nothing | E, F |
| 10 | Several times a cost: Everflowing Chalice | 4 | 4 | 5 / 3 | 1,250 | Starts at 0; the total is not shown | B, I |
| 11 | A permanent with two or more abilities: Walking Ballista, Sensei's Divining Top, Jace | 4 | 4 | 3–5 / 3–4 | 1,000 | Lines without edges; the menu covers Next; the Top's look is "Activated ability 1" | G, M |
| 12 | Four triggers at once: Panharmonicon | 4 | 4 | 4 / 4 | 1,010 | Equal triggers stand twice; after the order "asks you" without the trigger's words, since the server sends none before the trigger is on the stack | A, H |
| 13 | A copy on entering: Clone, Spark Double | 4 | 3 | 5 / 4 | 1,020 | "Choose a permanent to copy", "any number of 1" | H |
| 14 | X at a spell: Whir of Invention, Hydroid Krasis, Genesis Wave | 3 | 4 | 5 + X / 4 | 1,770 | One press a point; End does nothing | B, I |
| 15 | X targets: Curse of the Swine | 3 | 5 | 9 / 5 | 3,040 | X = 2 by two presses, a Confirm, two targets, a Confirm, two to pay | B, C, I |
| 16 | A kicker: Rite of Replication | 3 | 5 | 6 / 4 | 2,190 | Toggle and Confirm for one yes or no; the card does not say what kicking does here | B, C, E |
| 17 | Each colour of many mana: Culling Ritual | 4 | 4 | N + 2 / 3 | – | The same question N times | – |
| 18 | Three modes, one twice: Mystic Confluence | 3 | 4 | 8 / 6 | 2,230 | A mode without a target now is missing without a word | B, C, D |
| 19 | Damage or counters divided: Fury, Forked Bolt, Verdurous Gearhulk | 2 | 5 | 7 / 5 | 2,830 | Targets are asked without the word damage; Confirm; then the shares; Confirm | C, J |
| 20 | Several modes, each with a target: Casualties of War | 2 | 5 | 10 / 9 | – | A row of equal questions; one wrong target loses them all | B, D |
| 21 | An entwine and two searches: Tooth and Nail | 2 | 4 | 11 / 9 | 1,450 | As the kicker, then the search | B, C, K |
| 22 | Which replacement first: Doubling Season with Hardened Scales | 5 | 3 | 1 / 1 | 1,270 | "counter(s)"; no word on the result of each order | H |
| 23 | A sacrifice on entering: Korvold, Plaguecrafter | 4 | 3 | 5 / 4 | 1,230 | "Sacrifice an other permanent"; the creature that came in is offered without a mark | B |
| 24 | New targets: Deflecting Swat, Reverberate | 5 | 3 | 5 / 4 | 2,350 | "Choose target permanent" for a spell or ability | B, H |
| 25 | A land as a cost: Harrow | 4 | 3 | 5 / 3 | – | Four equal Forests to tell apart, then Confirm | B, C |
| 26 | Two cards of a graveyard, then a sacrifice: Victimize | 5 | 3 | 6 / 5 | 870 | Bulk buttons that never work; "in You's graveyard" | B, C, K |
| 27 | An ability with its modes: Umezawa's Jitte | 2 | 4 | 4 / 3 | 240 | The menu prints the modes in one paragraph, then asks for them on the far side; "Enchanted creature" | E, G |
| 28 | Steal a permanent: Agent of Treachery | 2 | 4 | 4 / 3 | 1,000 | Sixteen permanents open a window over the table they lie on | O |
| 29 | The adventure of a creature: Bonecrusher Giant | 1 | 5 | 6 / 4 | – | The line made for it ends in "That answer is not allowed"; the way is the line named after the creature, then the face at the far side | L |
| 30 | A split card: Fire // Ice | 1 | 5 | 8 / 5 | 1,150 | Chosen at the card and again at the far right | L |
| 31 | Pawprints: Season of Gathering | 2 | 4 | 6 / 5 | 1,330 | "{P} — Mode 1": the modes have no words | B, G |
| 32 | Damage and more: Magma Opus | 1 | 5 | 10 / 8 | – | "Choose up to 4 targets" without damage, then two more targets | C, H, J |
| 33 | A pile split by the opponent: Fact or Fiction | 4 | 2 | 4 / 3 | 1,020 | Good for the one who takes; the splitter gets rows of numbers | B |
| 34 | A search for four, an opponent chooses: Gifts Ungiven | 3 | 3 | 9 / 8 | 1,240 | As the search | B, K |
| 35 | Delve: Treasure Cruise | 4 | 2 | 3 / 2 | 930 | The proposal exiles by itself what it can; what it took stands in one long sentence | B |
| 36 | Convoke: Stoke the Flames | 1 | 3 | 4 / 3 | 1,600 | The proposal taps creatures without a mark apart from lands | B |
| 37 | Scry, surveil: Preordain, Consider | 5 | 2 | 5 / 4 | 990 | Three cards wrap into two rows of the column | B |
| 38 | An offer to each player: Tempt with Discovery | 3 | 3 | 5 / 4 | 1,010 | As the search; who still decides is on the strip | B, K |
| 39 | A creature type: Morophon | 2 | 3 | 5 / 4 | 1,010 | A cloud of 300 buttons; the filter is right | B |
| 40 | A vote: Council's Judgment | 2 | 3 | 5 / 4 | 1,010 | Cards of two opponents look equal in the list | B |
| 41 | A name: Pithing Needle, Meddling Mage | 1 | 3 | 5 / 4 | 1,000 | Good; suggestions need the card database | B |
| 42 | An exchange: Gilded Drake | 2 | 2 | 4 / 3 | 1,000 | Clear | B |
| 43 | A discard down to seven | 5 | 1 | 3 / 3 | – | Clear | – |
| 44 | Discard and draw for each player: Windfall, Syphon Mind | 5 | 1 | 3 / 2 | 1,130 | Nothing asked | B |
| 45 | Equip: Lightning Greaves | 4 | 2 | 3 / 2 | 400 | A payment of nothing | F |

Not played to the end by hand: escaping from a graveyard (Uro), flashback (Sevinne's Reclamation), dice (Ancient Copper Dragon, Wyll), a loop (Walking Ballista with Heliod), Bo's side of Fact or Fiction. The dev table deals each of them.

On a phone the presses are the same. It adds cause N; its ability sheet at the foot and its bar of answers are better than the wide screen's menu, since the answers stand under the thumb that pressed the card.

## What is good and stays

Cancel through the whole announcement; the asked clause marked on the card once it arrives; one press for one target; View table; an even first split; reasons on lines that cannot be used; the numbers on ordered triggers; the clock and the focus on the safe answer.
