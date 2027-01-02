# The kinds of play

The kinds of play a Commander table meets, each played with its most played card at three sizes: what they ask of a player and what is wrong now.

- A cell is presses · new words to read, from the press on the card to the goal, as a player who sees the card for the first time takes them; a payment is confirmed as it lies. "Fewest" is the least number of presses the choices of the card allow.
- "MTG Arena" is what Arena asks for a card of the same kind. The column is a _guess_: no source backs it, so it carries no rule alone ([ui-design.md](ui-design.md), Flows of several steps).
- "Wrong now" names a cost that stands. An empty cell has no finding.
- The questions of these kinds are measured by the flows of `web/bench/flows/abilities.mjs` and `asks.mjs` ([ui-measure.md](ui-measure.md)). The tables played hold no rules texts of cards from the card data, so the word counts leave those out.
- One play is one question wherever no answer bears on the next: targets of several kinds, the cards of a cost paid any number of times, a may with the card it takes, X with the targets it counts, a mode or a way to cast with its target, the card a cost takes with a target no such card can be, and the mana or the small choice of each of several cards. What is asked one after the other, and why, stands in [once.md](../research/once.md).

| Kind of play                            | Card                         | Fewest | 1400x900 | 1280x720 | 390x844 | MTG Arena                                     | Wrong now                                                                   |
| --------------------------------------- | ---------------------------- | ------ | -------- | -------- | ------- | --------------------------------------------- | --------------------------------------------------------------------------- |
| Spree: modes that cost, a target each   | Requisition Raid             | 6      | 7 · 209  | 7 · 210  | 7 · 119 | the same steps, the total beside the modes    |                                                                             |
| Spree that copies a spell               | Return the Favor             | 5      | 6 · 243  | 6 · 244  | 6 · 151 | the same                                      |                                                                             |
| Escalate: modes for a cost each         | Collective Resistance        | 6      | 7 · 212  | 7 · 213  | 7 · 120 | the same                                      |                                                                             |
| Choose one or more, a target each       | Casualties of War            | 8      | 9 · 234  | 9 · 215  | 9 · 130 | the same                                      |                                                                             |
| Choose two, a target each               | Prismari Command             | 6      | 6 · 242  | 6 · 240  | 6 · 123 | the same                                      |                                                                             |
| A mode more than once                   | Mystic Confluence            | 6      | 7 · 206  | 7 · 207  | 7 · 104 | the same                                      |                                                                             |
| X that counts targets                   | Curse of the Swine           | 4      | 5 · 220  | 5 · 221  | 5 · 115 | targets first, X follows from them            |                                                                             |
| X with three of each mana               | Crackle with Power           | 4      | 5 · 204  | 5 · 196  | 5 · 108 | a slider for X                                |                                                                             |
| Kicker with convoke                     | Kavu Primarch                | 3      | 3 · 174  | 3 · 166  | 3 · 120 | kicker as a second way to cast                |                                                                             |
| Convoke                                 | City on Fire                 | 2      | 2 · 118  | 2 · 126  | 2 · 96  | creatures tap in the payment                  |                                                                             |
| Delve, then two of the top seven        | Dig Through Time             | 5      | 6 · 262  | 6 · 256  | 6 · 232 | the same                                      |                                                                             |
| Improvise                               | Kappa Cannoneer              | 2      | 2 · 140  | 2 · 114  | 2 · 84  | artifacts tap in the payment                  |                                                                             |
| Multikicker                             | Everflowing Chalice          | 3      | 3 · 108  | 3 · 104  | 3 · 78  | a number                                      |                                                                             |
| Buyback                                 | Capsize                      | 4      | 4 · 147  | 4 · 134  | 4 · 89  | two ways to cast                              |                                                                             |
| Damage divided as you choose            | Fury                         | 6      | 6 · 205  | 6 · 210  | 6 · 126 | a target gains one a press                    |                                                                             |
| Counters divided as you choose          | Verdurous Gearhulk           | 5      | 6 · 198  | 6 · 192  | 6 · 117 | the same                                      |                                                                             |
| A target for each opponent              | Sepulchral Primordial        | 5      | 7 · 376  | 7 · 354  | 7 · 213 | one question for each opponent                | Each card is pressed and the may is asked after them                        |
| Up to two targets                       | Force of Vigor               | 5      | 5 · 189  | 5 · 187  | 5 · 90  | the same, with a button that counts           |                                                                             |
| Copy a spell, choose new targets        | Narset's Reversal            | 3      | 4 · 176  | 4 · 169  | 4 · 99  | asks once, the old target stays picked        |                                                                             |
| A search with two destinations          | Cultivate                    | 5      | 5 · 191  | 5 · 189  | 5 · 106 | cards dragged to two rows                     |                                                                             |
| Two triggers with a target each         | Panharmonicon                | 5      | 5 · 237  | 5 · 210  | 5 · 167 | ordered by itself, targets one by one         |                                                                             |
| Pay, or an opponent draws               | Rhystic Study                | 3      | 3 · 126  | 3 · 126  | 3 · 85  | Pay and Decline                               |                                                                             |
| A vote for a permanent                  | Council's Judgment           | 3      | 3 · 152  | 3 · 138  | 3 · 109 | not on Arena                                  |                                                                             |
| Piles: take one of two                  | Fact or Fiction              | 3      | 3 · 195  | 3 · 191  | 3 · 109 | two rows and a button under each              |                                                                             |
| Piles: split five cards                 | Fact or Fiction (Bo splits)  | 3      | 2 · 74   | 2 · 70   | 2 · 24  | cards dragged to two rows                     |                                                                             |
| For each creature, you may pay          | Mentor of the Meek           | 4      | 4 · 260  | 4 · 268  | 4 · 145 | Pay and Decline for each                      | A payment with a choice of lands is confirmed on its own                    |
| Cascade into a spell                    | Bloodbraid Elf               | 4      | 4 · 191  | 4 · 182  | 4 · 132 | Cast and Decline                              |                                                                             |
| Discover: cast it or take it            | Trumpeting Carnosaur         | 3      | 4 · 181  | 4 · 179  | 4 · 129 | Cast and To hand                              |                                                                             |
| Casts of several free spells            | Etali, Primal Storm          | 5      | 6 · 268  | 6 · 261  | 6 · 142 | the cards side by side                        |                                                                             |
| Morph, and turning up                   | Willbender                   | 4      | 4 · 124  | 4 · 124  | 4 · 76  | a menu at the card                            |                                                                             |
| Adventure, then the creature from exile | Murderous Rider              | 5      | 6 · 238  | 6 · 227  | 6 · 164 | a menu at the card, the exile beside the hand |                                                                             |
| Aftermath from the graveyard            | Dusk // Dawn                 | 2      | 2 · 91   | 2 · 85   | 2 · 68  | the card stands beside the hand               | On a phone with a full hand the card stays behind the chip of the graveyard |
| Split card with divided damage          | Fire // Ice                  | 4      | 5 · 182  | 5 · 171  | 5 · 122 | a menu at the card                            |                                                                             |
| A land on the back                      | Sink into Stupor             | 3      | 3 · 152  | 3 · 162  | 3 · 84  | a menu at the card                            |                                                                             |
| A mana ability with a choice            | Birds of Paradise            | 3      | 3 · 78   | 3 · 78   | 3 · 58  | a wheel of colors at the card                 |                                                                             |
| An ability in the graveyard             | Cityscape Leveler            | 2      | 2 · 99   | 2 · 93   | 2 · 64  | the card stands beside the hand               | On a phone with a full hand the card stays behind the chip of the graveyard |
| Foretell                                | Delayed Blast Fireball       | 3      | 3 · 89   | 3 · 84   | 3 · 65  | a menu at the card                            |                                                                             |
| Suspend                                 | Search for Tomorrow          | 3      | 3 · 76   | 3 · 77   | 3 · 58  | a menu at the card                            |                                                                             |
| Crew                                    | Hedge Shredder               | 3      | 4 · 124  | 4 · 121  | 4 · 66  | the same, the power counted                   |                                                                             |
| Equip                                   | Swiftfoot Boots              | 3      | 3 · 111  | 3 · 113  | 3 · 44  | the same                                      |                                                                             |
| Station                                 | Adagia, Windswept Bastion    | 3      | 3 · 103  | 3 · 81   | 4 · 51  | a press and the creature                      |                                                                             |
| Ninjutsu in combat                      | Ninja of the Deep Hours      | 6      | 6 · 141  | 6 · 126  | 6 · 101 | the card lights up in hand                    |                                                                             |
| Mutate, on top or under                 | Gemrazer                     | 6      | 6 · 191  | 6 · 194  | 6 · 117 | the two creatures side by side                |                                                                             |
| Assist: another player pays             | Game Plan                    | 3      | 3 · 154  | 3 · 129  | 3 · 91  | not on Arena                                  |                                                                             |
| Join forces: each player pays X         | Minds Aglow                  | 5      | 5 · 167  | 5 · 163  | 5 · 122 | not on Arena                                  |                                                                             |
| Evoke by exiling a card                 | Solitude                     | 4      | 5 · 221  | 5 · 196  | 5 · 162 | two ways to cast                              |                                                                             |
| Phyrexian mana                          | Gitaxian Probe               | 3      | 3 · 104  | 3 · 102  | 3 · 64  | a choice in the payment                       |                                                                             |
| Enter as a copy                         | Phyrexian Metamorph          | 3      | 3 · 168  | 3 · 173  | 3 · 92  | the permanents light up                       |                                                                             |
| A sacrifice as a cost                   | Deadly Dispute               | 3      | 3 · 112  | 3 · 99   | 3 · 61  | the same                                      |                                                                             |
| A discard as a cost                     | Thrill of Possibility        | 3      | 3 · 108  | 3 · 106  | 3 · 77  | the same                                      |                                                                             |
| Overload                                | Cyclonic Rift                | 3      | 3 · 128  | 3 · 128  | 3 · 92  | two ways to cast                              |                                                                             |
| Escape: exile five cards                | Uro, Titan of Nature's Wrath | 8      | 8 · 317  | 8 · 317  | 8 · 213 | the cards picked in a window                  | An escaped Uro asks for the order of a sacrifice that does nothing          |
| Flashback that copies itself            | Sevinne's Reclamation        | 5      | 6 · 266  | 6 · 276  | 6 · 138 | the card stands beside the hand               |                                                                             |
| Gift: promise an opponent a card        | Dawn's Truce                 | 3      | 3 · 142  | 3 · 140  | 3 · 84  | with and without the gift                     |                                                                             |
| A creature type                         | Roaming Throne               | 3      | 3 · 151  | 3 · 136  | 3 · 106 | a list with your types first                  |                                                                             |
| Proliferate                             | Karn's Bastion               | 5      | 6 · 222  | 6 · 223  | 7 · 111 | the same                                      |                                                                             |
| Two of the top five to hand             | Stock Up                     | 5      | 6 · 273  | 6 · 263  | 6 · 194 | the same                                      |                                                                             |
| Two cards back for a sacrifice          | Victimize                    | 5      | 6 · 284  | 6 · 275  | 6 · 138 | the same                                      |                                                                             |
| A room and its other door               | Dazzling Theater             | 4      | 4 · 146  | 4 · 137  | 4 · 94  | a menu at the card                            |                                                                             |
| Modes paid with counters                | Umezawa's Jitte              | 4      | 4 · 149  | 4 · 148  | 4 · 83  | a menu at the card                            |                                                                             |
| Mana for devotion                       | Nykthos, Shrine to Nyx       | 3      | 4 · 99   | 4 · 105  | 5 · 80  | the best color proposed                       |                                                                             |
| Up to one mode, then its target         | Hullbreaker Horror           | 4      | 4 · 182  | 4 · 182  | 4 · 100 | the same                                      |                                                                             |
| X paid in life                          | Toxic Deluge                 | 2      | 2 · 90   | 2 · 88   | 2 · 73  | a slider for X                                |                                                                             |
| Crew by several creatures               | Shorikai, Genesis Engine     | 5      | 6 · 213  | 6 · 202  | 6 · 95  | the same, the power counted                   |                                                                             |
| A vote for a word                       | Capital Punishment           | 2      | 2 · 116  | 2 · 116  | 2 · 49  | not on Arena                                  |                                                                             |
| Keep creatures within a power           | Slaughter the Strong         | 4      | 5 · 208  | 5 · 205  | 5 · 140 | the same                                      |                                                                             |

## How often, and how hard

The 2,000 most played cards by the kind of play they ask for, each played on the real table at 1400x900 and 390x844 by the flow named. 648 of the cards ask nothing but their payment.

- "Cards" counts by the words of the card, and by the questions a played card asks for the cards chosen among permanents and the cards put in an order. A card of two kinds counts for both, and a pattern over words is right for most cards, not for each.
- Questions and presses run from the press on the card to the goal, with the payment. They are the same at both sizes. Windows are those that open over the boards, wide and on a phone.
- "Seen before" is what shows the outcome while the choice is open.
- "The way back": _step_ is an announcement, where the chips of the steps and Cancel go back until it is paid; _confirm_ is a choice while something resolves, where a pick can be taken back until the answer is given and not after.

| Kind                              | Cards | Flow                     | Questions | Presses | Windows, wide | Windows, phone | Seen before                            | The way back |
| --------------------------------- | ----- | ------------------------ | --------- | ------- | ------------- | -------------- | -------------------------------------- | ------------ |
| One target                        | 615   | `way-with-its-target`    | 2         | 2       | 0             | 1              | the legal ones light up                | step         |
| Cards chosen among permanents     | 543   | `keep-within-power`      | 2         | 4       | 0             | 0              | the chosen ones are marked             | confirm      |
| A may                             | 414   | `may-with-its-card`      | 2         | 2       | 0             | 0              | the question names what it takes       | confirm      |
| Cast from a graveyard or exile    | 193   | `exile-cast`             | 4         | 4       | 0             | 1              | the card stands beside the hand        | step         |
| A search of the library           | 113   | `search-a-large-library` | 3         | 4       | 0             | 2              | the whole library, what fits first     | confirm      |
| Mana of any color                 | 95    | `mana-of-many-colors`    | 2         | 3       | 0             | 0              | the payment as it will be made         | step         |
| An additional or other cost       | 90    | `cards-for-a-cost`       | 3         | 5       | 0             | 1              | the ways side by side with their costs | step         |
| X                                 | 60    | `x-of-targets`           | 2         | 4       | 0             | 0              | the total cost beside X                | step         |
| Each player chooses               | 60    | `vote-permanent`         | 2         | 2       | 0             | 1              | who is asked now, not what they hold   | confirm      |
| Several targets of one kind       | 55    | `targets-of-one-kind`    | 2         | 3       | 0             | 1              | the chosen ones are marked and counted | step         |
| Enter as a copy                   | 54    | `enter-as-a-copy`        | 2         | 2       | 0             | 0              | the permanents light up                | confirm      |
| A sacrifice as a cost             | 54    | `sacrifice-and-return`   | 4         | 5       | 0             | 1              | the chosen one is marked               | step         |
| Cards of the top to the hand      | 49    | `two-of-five`            | 2         | 4       | 0             | 1              | where the rest goes is named           | confirm      |
| Proliferate and counters moved    | 46    | `a-counter-more-of-each` | 2         | 4       | 0             | 0              | the chosen ones are marked             | confirm      |
| A word: a type, a color, a name   | 45    | `creature-type`          | 2         | 2       | 0             | 1              | your own types first                   | confirm      |
| One mode                          | 38    | `mode-with-its-target`   | 2         | 2       | 0             | 1              | each mode with its clause              | step         |
| A copied spell with new targets   | 36    | `copy-new-target`        | 3         | 3       | 0             | 1              | the old target stays chosen            | confirm      |
| A sacrifice as the spell resolves | 34    | `land-for-lands`         | 3         | 5       | 0             | 1              | the question names the card            | confirm      |
| Creatures tapped to pay or crew   | 34    | `crew-by-power`          | 3         | 6       | 1             | 1              | the power so far is counted            | step         |
| A search for several cards        | 28    | `search-two-places`      | 2         | 4       | 0             | 1              | each card's place is named             | confirm      |
| A discard as a cost               | 18    | `discard-two-to-cast`    | 2         | 3       | 0             | 0              | the chosen ones are marked in the hand | step         |
| Several modes, a target each      | 16    | `modes-with-targets`     | 3         | 8       | 0             | 1              | each mode with its clause              | step         |
| Cards put in an order             | 13    | `put-back-in-order`      | 2         | 4       | 0             | 0              | each card says when it is drawn        | confirm      |
| Damage or counters divided        | 6     | `divided-by-a-trigger`   | 3         | 6       | 0             | 1              | each target shows its share            | step         |
| Several kinds of target           | 5     | `four-kinds-of-target`   | 2         | 5       | 0             | 0              | each kind counts on its own            | step         |
| Piles                             | 1     | `piles`                  | 2         | 2       | 0             | 0              | both piles side by side                | confirm      |

What stands above the fewest presses:

- A creature sacrificed for a target that may itself be a creature (Goblin Bombardment) is asked in two steps, because one press cannot tell the cost from the target.
- A crew asks for each creature; "Select all" stands beside them.
- A target in each opponent's graveyard (Sepulchral Primordial) is chosen once to name it and once more as the may is answered.
- On a phone a target that lies in a closed drawer opens the targets in a window over the boards.
