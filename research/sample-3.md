How right the cards called Verified are: a blind sample of 300, its fault rates, its faults by kind and the check that would have found each.

## Draw
`research/sample-3.tsv` holds the draw (seed 20261227, Python `random.sample` over the sorted slugs of each frame, in the order of the table) and the verdict of each card. The pool is every corpus card that is legal in Commander, has rules text outside reminder text, is no basic land and is no card of `research/sample-2.tsv`: 17,778 cards, cut into three frames that do not overlap; 100 cards come from each.

| group | frame | cards in the frame |
|---|---|---|
| played | `edhrec_rank` 1 to 2,500, no card of `research/rulings-*.tsv` | 617 |
| long | of the others, the fifth of the pool with the most clauses (sentences and lines; ties by length of the text) | 3,555 |
| rest | the others | 13,606 |

A card is judged by its Oracle text, its rulings and the CR, written down before its rules are opened, then played: every ability as intended and where it is easily wrong (`checked`). `faulty` is a difference a player sees in a game, `edge` one that needs an unlikely table.

## Rates
Wilson intervals at 95 %. The rates are those of the draw, before any mend.

| group | faulty | rate | edge | faulty or edge |
|---|---|---|---|---|
| played | 0 of 100 | 0.0 % (0.0 to 3.7) | 2 | 2.0 % (0.6 to 7.0) |
| long | 5 of 100 | 5.0 % (2.2 to 11.2) | 3 | 8.0 % (4.1 to 15.0) |
| rest | 5 of 100 | 5.0 % (2.2 to 11.2) | 0 | 5.0 % (2.2 to 11.2) |
| all | 10 of 300 | 3.3 % (1.8 to 6.0) | 5 | 5.0 % (3.1 to 8.1) |
| sample 2 | 7 of 240 | 2.9 % (1.4 to 5.9) | 5 | 5.0 % (2.9 to 8.5) |

The two samples do not differ measurably. Their frames differ, so the pooled rows compare the method and not the corpus. The three frames here cut the whole pool, so weighting each group by its frame estimates it: 4.8 % faulty (about 1.4 to 8.2) and 5.5 % faulty or edge, some 860 of the 17,778 cards. The most played cards outside the rulings lists show no fault that a usual table meets.

## The two readers
The second reader had the card, its rulings and the play of 35 cards in mixed order, the 15 findings and 20 right ones drawn by lot (seed 3003), and no verdict. The readers agree on right against not right for 35 of 35 (90.1 to 100.0 %) and on the exact word for 32 of 35, 91.4 % (77.6 to 97.0). The three splits are between `faulty` and `edge`: Snap and Inspirit are settled as `edge`, Rose as `faulty`. `second` holds the other reader's word; for Snap the first reader wrote `faulty`, for Rose `edge`.

One part of one card, the revealed top cards of Lantern of Insight, is judged by reading and not by play.

## Faults by kind, and the check that could have found each
| kind | card | what a player sees | check |
|---|---|---|---|
| engine | Fabrication Foundry | two Mind Stones do not return a Juggernaut: the ability is offered only when a card is worth no more than the number of artifacts | offer against announcement |
| engine | K'rrik, Son of Yawgmoth | {B} in the cost of an ability cannot be paid with 2 life | offer against announcement |
| engine | Evolved Sleeper | killed in response to its third ability it gives no card | leaves in response |
| engine | Intermediate Chirography | a modified token that died was not modified | leaves in response |
| engine | Exchange of Words | one creature leaves and the other has its printed text again | leaves in response |
| engine | Rose, Cutthroat Raider | an opponent who lost in the combat was not attacked | leaves in response |
| engine | Morophon, the Boundless | a hybrid symbol is not reduced | a table of cost changes over every kind of symbol |
| engine | Torment of Venom | the target is sacrificed as "another" permanent | a name a cost cannot read is refused |
| engine | Bone Shaman | a creature damaged after the ability resolved regenerates | a granted ability is fixed as it resolves |
| rules | Catch // Release | an artifact creature named as the artifact saves another artifact | none but a play of the ruling |
| writer, edge | Snap | only lands of the caster are offered | words the text does not say |
| writer, edge | Inspirit, Flagship Vessel | "your choice of" is asked as a mode, before players respond | words the text does not say |
| engine, edge | The Dominion Bracelet | a player who took the creature is not offered the ability | offer against announcement |
| engine, edge | Tablet of Discovery | of two cards a doubled mill takes only the first may be played | a replacement makes the thing named many |
| engine, edge | Dionus, Elvish Archdruid | blinked, it gives an elf no new trigger the same turn | what a thing that left is remembered by |

Nine of the fifteen share three missing checks: "leaves in response" (4), "offer against announcement" (3) and "words the text does not say" (2). Twelve are the engine's: reading the rules of a card again finds three of the fifteen.

## Checks proposed
Each is a line of `docs/cards-backlog.md` with its cost.
- `cls3b` leaves in response: 4 of 15. The first half stands: `resolve/value/cls3_left.rs` asks 36 facts about a permanent in play and again from what is remembered of it after it left. Intermediate Chirography has a second cause this check does not see: the log of the turn holds an object once for each of its events, and `fold/zone_tally.rs` tests that each event is judged by its own.
- `cls3a` offer against announcement: 3 of 15. A walk announces with an open purse what the offer leaves out.
- `cls3c` words the text does not say: 2 of 15. The half that tells a choice on resolution from a mode is a rule of the checker (`cls3_choice_or_mode.rs`); of the 448 corpus cards with modes it refuses Inspirit and five others.

## State
The `state` column says what became of each finding: mended, or the line of the backlog that holds it. Every mended cause is played with its shape-mates in `cls3_findings.play`.

| cause | mended in | cards that share it |
|---|---|---|
| a total to reach is offered by single cards and paid by a count | `priority.rs`, `parts/mod.rs` | none in the corpus |
| 2 life for a color is known to the cast alone, and not for half a hybrid symbol | `priority.rs`, `cast.rs`, the payments of `resolve/prim`, `mana.rs` | none in the corpus; every ability of a table with K'rrik |
| a quality of "this" is not read from what is remembered | `resolve/value.rs` | Figure of Destiny, Ascendant Spirit, Warden of the First Tree, Kellan, Planar Trailblazer and some forty cards that ask "if this is ..." |
| "modified" reads the live object alone, and an event of the turn is judged by the first snapshot of its object, not its own | `w21a_atoms.rs`, `resolve/value.rs`, `turn_log.rs` | Churning Reservoir, every count of creatures that died by what they were |
| an exchange of text boxes ends with one of its creatures | `layers.rs`, `state.rs` | Deadpool, Trading Card |
| a player who left was not attacked | `r5523_attacked.rs`, the mend of `cl-rul4` word for word | every card with melee |
| a hybrid or Phyrexian symbol is not reduced | `announce/modifiers.rs` | Edgewalker, Ragemonger, Bard Class |
| "not named by the target" in a cost is dropped | `parts/mod.rs` | none in the corpus |
| "dealt damage by this" is fixed as the ability resolves | `later_arrivals.rs` | Incinerate, Flamebreak, Jaya Ballard, Task Mage |
| a writer drops "you control" | `untap_lands.rs` is gone | Cloud of Faeries |
| a choice on resolution is written as modes | `cls3_choice_or_mode.rs` | Shaper Parasite, Pemmin's Aura, Shifting Ceratops, The Third Doctor, Tireless Provisioner |
| only the controller of an object exiles it for a cost that names it | `parts/bounce.rs` | none in the corpus |
| a doubled mill names the first cards only | `replace/e19_mill.rs` | every card that names what it mills, beside Bruvac the Grandiloquent |
| a new object is taken for the giver it was | `state.rs`, `memory.rs` | every permanent that gives a "once each turn" trigger |
| Release asks for one permanent of each type in turn | open, `cls3d` | none in the corpus |
