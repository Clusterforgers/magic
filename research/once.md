How many questions one play asks of one player in a row, by cause, which of them are asked as one, and why the others stand apart.

## How it is counted

- A question counts when it follows another of the same player in the same cast, activation, trigger or resolution and nothing between the two could tell the player something: no card drawn, looked at, revealed or moved out of a library, no die, coin or other player's choice (`mtg_testkit::once`).
- **Cards**: every card of the corpus and every draft that plays automatically, 19,521 in all, cast, activated and resolving on the boards of the card walks (`WALK_REPORT=<path> cargo test -p mtg-testkit --test walks once::`). 6,253 of them ask at least two questions in a row; for most the second is the payment.
- **Games**: 120 games of bots through the server's own windows, 24 each of Commander precons, built decks, duels, Two-Headed Giant and boss fights, 3,261 turns of any seat and 36,981 questions (`STOPS_ONCE=1 STOPS_OUT=<file> STOPS_GAMES=24 cargo test -p mtg-server --lib interruptions::count -- --ignored`). The bots answer one question after another, so the same games are counted before and after.
- "Apart" is what a player is still asked one after the other.

## What follows what

| Cause                                       | Cards | Cards, apart now | In 100 turns | In 100 turns, apart now |
| ------------------------------------------- | ----- | ---------------- | ------------ | ----------------------- |
| The payment of a play                       | 5,402 | 5,402            | 21.7         | 21.7                    |
| Something else (below)                      | 251   | 251              | 5.4          | 5.4                     |
| The next trigger, another ability           | 252   | 252              | 4.9          | 4.9                     |
| A yes and the cards it takes                | 331   | 66               | 4.8          | 2.3                     |
| The cards of a cost and then targets        | 148   | 34               | 3.1          | not counted             |
| Modes and then targets                      | 216   | 100              | 1.5          | 0.5                     |
| The same question again in a resolution     | 42    | 42               | 1.8          | 1.8                     |
| Targets of several kinds                    | 346   | 0                | 1.7          | 0                       |
| A yes and something other than cards        | 33    | 33               | 1.6          | 1.6                     |
| A face, a way or an option and then more    | 178   | 122              | 1.4          | 0.7                     |
| Equal triggers                              | 23    | 23               | 1.2          | 1.2                     |
| A kicker and then targets                   | 144   | 144              | 1.0          | 1.0                     |
| X and then targets X does not count         | 201   | 201              | 0.6          | 0.6                     |
| X and as many targets                       | 24    | 0                | 0.5          | 0                       |
| The same small choice for each card or mana | 39    | 0                | 0.4          | 0                       |
| Targets that hang on the first              | 44    | 44               | under 0.1    | under 0.1               |
| A cost any number of times and its cards    | 37    | 7                | under 0.1    | under 0.1               |

The rows "The cards of a cost and then targets", "Modes and then targets" and "A face, a way or an option and then more" are from a count of 120 games with 3,273 turns and 37,822 questions, the others from the games above. A card can stand in several rows. The rows "X and as many targets" and "The same small choice" were joined before this count.

## What is one question

- **The cards of a cost paid several times** (uk5): the cards are asked for and their number is the number. Explosive Singularity with six creatures to tap asks once, not seven times. What cannot be paid stays in sight with its reason.
- **Targets of several kinds**: "Destroy target artifact, target creature, target enchantment and target land" marks the targets of every kind at once. A press fills the first kind still open that takes it; each can be taken back before the last.
- **A may with the cards it takes**: "You may sacrifice a creature" asks for the creature with a button for the no beside it.

- **A mode or a way to cast with its target**: the targets of every mode are marked beside the modes. A press on a creature is Rip Apart's damage, a press on an artifact its destruction; a target that two modes take is held until one of them is pressed. Every choice has to lead to one target or to none.
- **The card that pays and the target**: "Sacrifice an artifact: target creature can't block this turn" marks the artifacts and the creatures at once, and the two are pressed in either order. It is asked so where the cost takes one card, and the target is the same whichever card pays. Where a card can be both ("Sacrifice a creature: 1 damage to any target") the first press pays and the next one aims, and the sentence says so: "Press the card that pays, then the target". What can pay has "pays" at its foot, and a card never pays for an ability aimed at itself.

One answer carries the single answers in the order of the rules (CR 601.2b, 601.2c, 608.2c). The engine checks and logs each as it does alone, and a refused one takes all of them back. Bots, replays and a page that does not know the joint form answer one by one.

## What stays apart

- **The payment**: what a spell costs is fixed after everything else is announced (CR 601.2f to 601.2h). It is one press, and the price stands on it.
- **The next trigger**: each is an ability of its own with its own text; two abilities in one question would hide which is which.
- **A yes that opens a library**: what lies there is seen only after the yes (CR 701.23a). Together with cards in a hidden zone this is all that is left of "a yes and the cards it takes".
- **The cards of a cost and then targets**: costs that take several cards, and targets that hang on the card paid, stand apart.
- **A kicker and then targets**: the same targets are there with it and without it, so a press on one says nothing of the cost. Asked together it spares a question and no press, and all three readers who saw it feared that the press on the target leaves the kicker unpaid.
- **Modes, faces and ways that lead to more than one target**, or to another question before it: the press on a target could not say all of it.
- **X and then targets**: where X is the damage or the size, the targets do not say what X is, and some are legal only for some X.
- **Equal triggers**: the page already offers one answer for all of them (`asking.same`), which the bots do not use.
- **The same question again**: nearly all depend on the answer before (a spell cast for free, a creature that explores before the next is chosen) or open a library again.
- **Targets that hang on the first**: "target land that player controls", "a card from that player's graveyard". The list stands in `tests/walks/once.rs` (`ON_THE_FIRST`); the walk fails on a card that asks for a second target alone and is not on it.
- **Something else**: a third of it is the rules' own (the order of triggers after a choice), a quarter one card that explores with every creature, the rest single cards.

## Measured

Flows of `web/bench/flows/once.mjs` at 1400x900, 390x844 and 844x390, one question after another against one question. Six readers, language models who saw one picture of each play, a goal and no word about versions; three saw each form.

| Play (`once.mjs`)                                  | Questions in a row | Presses | Seconds, mean of three sizes | New words |
| -------------------------------------------------- | ------------------ | ------- | ---------------------------- | --------- |
| Two kinds of target, Plague Spores                 | 3 → 2              | 3 → 3   | 5.9 → 4.6                    | 69 → 73   |
| A target and another, Consume Strength             | 4 → 3              | 4 → 4   | 8.2 → 6.8                    | 96 → 111  |
| Four kinds of target, Decimate                     | 5 → 2              | 5 → 5   | 10.2 → 6.1                   | 79 → 91   |
| Three cards for a cost, Explosive Singularity      | 6 → 3              | 6 → 6   | 11.9 → 7.9                   | 99 → 130  |
| A may with its card, Faerie Impostor               | 3 → 2              | 3 → 2   | 6.2 → 3.9                    | 96 → 93   |
| A mode and its target, Rip Apart                   | 3 → 2              | 3 → 2   | 6.0 → 4.0                    | 85 → 79   |
| A way to cast and its target, Cyclonic Rift        | 3 → 2              | 3 → 2   | 6.0 → 4.0                    | 87 → 75   |
| A card that pays and a target, Krark-Clan Ogre     | 3 → 2              | 3 → 3   | 5.8 → 4.5                    | 58 → 68   |
| A discard and a target, Bola Warrior               | 3 → 2              | 3 → 3   | 5.9 → 4.5                    | 70 → 62   |
| A creature that pays, a player, Brion Stoutarm     | 3 → 2              | 3 → 3   | 5.9 → 4.6                    | 83 → 88   |
| A creature that pays or is hit, Goblin Bombardment | 4 → 3              | 4 → 4   | 8.4 → 7.0                    | 101 → 111 |
| The same, aimed at an own creature                 | 4 → 3              | 4 → 4   | 8.2 → 6.8                    | 96 → 106  |
| A kicker and its target, left apart                | 3 → 2              | 3 → 3   | 6.0 → 4.9                    | 88 → 81   |

- **Judged by the rule** of [ui-measure.md](../docs/ui-measure.md): questions and time are better, presses and windows no worse, no fault more. The words are the price: 12 more a play on the mean, most on the wide screen. Seconds are the modelled time of an expert, who does not read them.

- **Readers**: with one question after another all three took Plague Spores for a spell that cannot destroy the land, since the question named the creature alone; asked as one, all three named both targets, each kind then in a sentence of its own. For Faerie Impostor the single question needed two presses and was answered with a certainty of 2 to 3 of 5; the joint one was answered with the press on the card at once. Nobody misread a joint question. Three readers a form show what a screen says, not a share.
- **Readers of a mode and a way**: six looks at each form. One after another, all pressed the mode or the cost first and wrote that the target comes next. Together, five of six pressed the target at once and said rightly which mode or cost it picks, with a certainty of 4 of 5 in place of 5: "Or press its target." left open what the press settles. The sentence says it now: "Or press a target, which picks the mode."
- **Readers of a card that pays and a target**: nine looks at the question one after another, all right, with a certainty of 4 to 5 of 5; the sentence names the target while only the cost is asked, and for a discard the window covers the creature meant. Together under the card's sentence and "Choose target creature." all nine looks took it for a question about the target alone. The sentence now opens "Choose both, in either order:"; three more readers then named both parts in all nine looks, with a certainty of 5. A badge over the name of every card that can pay hides it on a phone, so the sign stands at the foot.
- **Readers of a card that pays or is aimed at**: four looks at each form, all with the right two presses. One after another they read the order from the rules, for "Press one on the table" names no second press (certainty 3 of 5). Together under "Choose both, the card that pays first" two of four found the order hard to parse (2 to 4). Four looks at "Press the card that pays, then the target" all named both presses in that order (2 to 4). All eight looks at the joint form took the payers from "pays"; what can be aimed at has only its frame, which most of them miss a word for.
- **Words**: a joint question says more at its first look, since it names all it asks for. Where one target fits several kinds the sentence says which comes first: "First: target creature gets +2/+2. Then: another target creature gets -2/-2."
