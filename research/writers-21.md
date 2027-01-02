What goes wrong where one card stands beside another that changes what it reads, by pairs of mechanisms, and what a reading of sixty more drafts found.

## Order
- `writers-21-mechanisms.tsv` lists 31 mechanisms two cards can meet in (a cost that is raised, lowered, fixed or has a floor, a free cast, added or changed mana, replaced counters, tokens, damage, life and draws, types, colors and abilities given or taken away, copies, permissions, prohibitions, triggers doubled or silenced) and each of their 496 pairs: the three most played cards of both, the rule that decides, and how many plays hold a card of each.
- For a pair without a play the two most played cards that stand for it are taken together. The result is written down from the rules and rulings first and played then: `writers-21-pairs.tsv`, 340 pairs of cards over 140 pairs of mechanisms. The plays are `cl21_pairs_A.play` to `cl21_pairs_D.play`.
- The sixty most played drafts no blind reader had read are read as in `writers-20.md`: `writers-21-blind.tsv`, plays `cl21_readings_0.play` to `cl21_readings_2.play`.
- `cl21_pairs_mended.play` and `cl21_readings_mended.play` hold what was wrong, each cause with another card that shares it and a near miss; `cl21_rulings.play` the floor of a cost beside life for a symbol, and paradigm.

## Rates
Wilson intervals at 95 %, before any mend.

| what was played | cases | wrong |
|---|---|---|
| pairs of proven cards | 340 | 22, 6.5 % (4.3 to 9.6) |
| drafts | 60 | 13, 21.7 % (13.1 to 33.6) |

Two more pairs are unsure and count as not wrong. Of the 22 pairs one is a fault of a rules file; the others are the engine's or, for Elesh Norn, a word of the file read too widely.

## The pairs, by cause
| cause | pairs | beside | state |
|---|---|---|---|
| a counter on a card in exile is changed as one on a permanent | 6 | Doubling Season, Vorinclex and Pir beside Dauthi Voidwalker, Jhoira and Mairsil | mended in the engine for every replacement of counters |
| what a land could produce does not know how much it adds | 3 | Damping Sphere beside Exotic Orchard, Reflecting Pool, Incubation Druid | mended in the engine (CR 106.7) |
| the parts of one static ability in a layer are ordered one by one | 3 | Song of the Dryads and Kenrith's Transformation beside Blood Moon, Dryad of the Ilysian Grove, Maskwood Nexus | mended in the engine (CR 613.6) |
| a counter on a card that goes to exile is forbidden as on a permanent | 2 | Solemnity beside Dauthi Voidwalker, Draugr Necromancer | mended in the engine |
| the draw of several cards is replaced after the draw of one | 2 | Alms Collector beside Teferi's Ageless Insight, Underrealm Lich | mended in the engine (CR 121.2) |
| what a sacrificed land could have produced is read without the replacements in force | 2 | Squandered Resources beside Damping Sphere, Contamination | mended in the engine |
| "permanents" read as whatever an opponent controls | 2 | Elesh Norn, Mother of Machines beside Bloodghast and an emblem | mended in the file |
| a counter put on the object that died | 1 | Ravenloft Adventurer | mended in the file |
| two rules about the unspent mana of a step | 1 | Kruphix beside Omnath, Locus of All | open, `clunsp` |

The plays also showed a question the rules answer (Bloodletter of Aclazotz beside Torbran: damage is changed before the life it costs, CR 120.4); nobody is asked it now. Unsure are two Opposition Agents (`clagen`) and the time of an ability Mirage Mirror copies (CR 613.7a).

Near to the pairs, the floor of a cost counts only what is left to pay with mana where life pays a symbol (Training Grounds, Trinisphere, also beside K'rrik and the Defilers), and a copy of a spell with paradigm sets up its trigger.

## The drafts
| cause | drafts | state |
|---|---|---|
| cards put somewhere together are moved one after another | Lotuslight Dancers, Convert to Slime, Tithe | mended, with 16 cards of the library and 7 drafts of the same shape; `clbeside_together.rs` reads every file for it |
| counters a token enters with are not changed | Printlifter Ooze | mended in the engine, also for Littjara Mirrorlake and planeswalker tokens |
| a rule about "the next spell" does not see how the spell is cast | Panoptic Projektor | mended in the engine |
| what a source that has left exiles is not remembered as its own | Wizard's Spellbook, Urianger Augurelt | mended in the engine, also for Arcane Bombardment and Wildfire Devils |
| an effect's foretelling is read as a player's | Ethereal Valkyrie beside Dream Devourer | mended in the engine |
| "Choose X" asks the modes before X | Doomsday Confluence | mended in the engine (CR 601.2b) |
| the draft's own rules | Gollum, Scheming Guide; Scion of Halaster; Tombstone Stairwell | mended |
| a static permission about the card's own abilities | Grell Philosopher | open, `clgrell` |

The other 47 are right. Each has a sentence no second card of the library or the drafts prints, so none is promoted: `writers-21-blind.tsv` says so for each.

## The walks
`around` played whole, all 240 parts, after every change here. No card was wrong: each of the six findings is a situation the walk makes for both games and the text rightly tells apart, or a slip of the walk.

| situation | cards | findings |
|---|---|---|
| a permanent another player owns (`stolen`) | 19,521 | 0 |
| an opponent with hexproof (`hexproof`) | 19,521 | 0 |
| a spell that costs one more (`costlier`) | 19,521 | 2: Limited Resources, It's Clobberin' Time! |
| a combat that came before (`after_combat`) | 19,521 | 3: Glyph of Reincarnation, Master Warcraft, Concussive Bolt |
| a player who left the game (`departed`) | 19,521 | 1: Veiled Crocodile |

The walk leaves those texts out by their words now ("before attackers are declared", "after combat", "no cards in hand", "five lands", "rebound"), and a seat nobody has reads the same in both games (Concussive Bolt: "that planeswalker's controller", said of a player).

`beside` (`docs/testing.md`, Card walks) is new. It puts beside every card two rules that undo each other and plays the same game without them, since most pairs that went wrong are a card and a change of what it reads:

| relation | what stands beside the card | parts played of 48 | findings |
|---|---|---|---|
| `evened` | one rule that makes its spells cost {1} more and {1} less | 3 | 0 |
| `sized` | one that gives its creatures +1/+1 and -1/-1 | 2 | 0 |
| `same_amount` | one that makes each amount what it was | 2 | 0 |
| `twice` | a permission given twice | 2 | 0 |

## What holds each cause
| cause | held by |
|---|---|
| cards put somewhere together | `clbeside_together.rs`, over every card and draft; the checker writes one move of several groups as the card does and has no words for one move after another |
| a counter on what would have died | the reader and the writer of that sentence |
| what an entering permanent does not cause | the checker: "abilities of permanents your opponents control" are those on the battlefield |
| a cost raised and lowered, a size raised and lowered, a replacement that changes nothing, a permission given twice | the walk `beside` |
| what a land could produce, the floor of a cost beside life | unit tests over tables of costs and amounts |
| every other cause mended in the engine | plays (`cl21_pairs_mended.play`, `cl21_readings_mended.play`), each with a near miss |

## What is left
- `clbesd` (`docs/cards-backlog.md`): most parts of the walk `beside` are unplayed.
- `clunsp`, `clagen`, `clgrell` and `clcells` (`docs/cards-backlog.md`): 137 pairs of mechanisms have no play. Most are pairs that seldom meet (an attack tax beside a changed land type).
- Unsure: the time of an ability Mirage Mirror copies (CR 613.7a) and when Volatile Stormdrake's hexproof from activated and triggered abilities ends.
