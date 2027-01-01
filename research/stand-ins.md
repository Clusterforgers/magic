What the faults of proven cards have in common, the checks that look for it, and what each finds and misses (`docs/testing.md`, Cards with something in the way).

## The common cause
Six of 40 proven cards were at fault in the blind reading of the pack before (`research/writers-14-blind.tsv`), with every test green. All six read a stand-in: a value that equals the right one on a clean table, and differs once something is in the way.

| in the way | the stand-in | the right value |
|---|---|---|
| an event is replaced, prevented or impossible | what the step meant to do | what happened (CR 614.6, 701.19a) |
| owner and controller differ | the base controller, or who controls it now | who controlled it then (CR 608.2h) |
| another permanent acts at the same time | the state after the first of several deeds | the state before all of them (CR 608.2f) |
| the same event under another name | one form of the event | every form ("whenever you attack" is an attack too) |

## Checks over the rules files
Known faulty cards are played with the file they had when they were judged, 171 of them; known right cards come from `research/verdicts-*.tsv` and the samples. Wilson intervals at 95 %.

| check | faulty named | right named |
|---|---|---|
| a text that asks what happened "this way" has rules that read it | 2 of 171, 1.2 % (0.3 to 4.2) | 9 of 3,830, 0.2 % (0.1 to 0.4) |
| "you may cast" hands over the choice | 2 of 171, 1.2 % (0.3 to 4.2) | 13 of 3,828, 0.3 % (0.2 to 0.6) |
| a condition on "this way" reads the chosen object | 1 of 171, 0.6 % (0.1 to 3.2) | 5 of 3,865, 0.1 % (0.1 to 0.3) |

No check of the files alone finds most of the faults: in four of the six the file is right and the engine reads it wrongly. The first check is kept as `clp_own_words.rs`, for what it finds by itself: over all proven cards it names 24, and plays show at least 9 of them at fault. Three of those nine stood among the known right cards, and a reader of text and rules had called all nine right.

## Plays with something in the way
Cards are drawn by class, from those whose text makes the thing matter, and played with it on the table. What must happen is written down before any rules file is opened.

| class | on the table | proven cards | at fault |
|---|---|---|---|
| event | regeneration, Notion Thief, Solemnity, Rest in Peace | 94 | 20, 21.3 % (14.2 to 30.6) |
| owner | a stolen, exchanged or given permanent | 130 | 10, 7.7 % (4.2 to 13.6) |
| bystander | a second copy, a lifelinker, a look-alike | 64 | 4, 6.2 % (2.5 to 15.0) |
| all | | 288 | 34, 11.8 % (8.6 to 16.0) |
| forms | the same event as a batch, a token, a manifested card | 42 | 5, 11.9 % (5.2 to 25.0) |
| popular | what fits the card, for the most played ones not yet played | 110 | 3, 2.7 % (0.9 to 7.7) |
| copies and X | a spell with X, a copy, a card cast without paying, a face-down card | 60 | 1, 1.7 % (0.3 to 8.9) |
| seats | three or four players, one of whom may have left | 60 | 2, 3.3 % (0.9 to 11.4) |
| layers | an effect that takes abilities or types away, a copy, a phased-out source | 55 | 1, 1.8 % (0.3 to 9.6) |
| time | a second combat, an extra or ended turn, an object that came back | 60 | 1, 1.7 % (0.3 to 8.9) |
| random | what fits the card, for cards drawn at random among the 10,000 most played | 100 | 1, 1.0 % (0.2 to 5.4) |

The classes but the last are chosen where faults are likely or cards are popular; only the last tells a share of the proven cards in play, in situations chosen to break them.

The cards that share a mended cause are played next, 67 more proven cards: on the engine before the mends 82 of their 136 plays fail, after the mends 7 plays of 7 cards (six where creatures chosen as targets deal damage together, one with umbra armor), and these are mended as well.

## What was at fault, and what is mended
| cause | found by | shape | mended in |
|---|---|---|---|
| a permanent that regenerates counts as destroyed | Noxious Gearhulk, Cosmic Horror, Rain of Daggers, Descent of the Dragons | 24 cards that ask "destroyed this way" | `replace/really_done.rs` |
| an Aura destroyed by umbra armor does not | Shredder's Technique | the same | `replace/really_done.rs` |
| a draw another player takes counts as drawn | Truce, Kwain, Mr. Foxglove, Transcendent Archaic | every step that names what it drew | `replace/drawn_names.rs` |
| counters put in place of damage ignore Solemnity | Vigor, Phyrexian Hydra, Panther Habit | 17 cards | `replace.rs` |
| what happened this turn is credited to the base controller | Fatal Push, Season of Loss, Dargo | about 60 cards | `turn_summary.rs`, `fold/zones.rs`, `r111_history.rs`, `r6100_history.rs` |
| "entered under your control" reads who controls it now | Goddric, Spider-UK, Gyome | 43 cards | the same |
| creatures that deal damage together read their power in turn | Wave of Reckoning, Solar Blaze, Kamahl's Will | 23 cards | `at_once.rs`, `cle2_passes.rs` |
| a trigger on attacking is doubled in one form only, and the Ring's with it | Wulfgar | Isshin, Windcrag Siege, beside some 350 cards with another form | `triggers/detect.rs` |
| the types of a sacrificed token are read where it no longer is | Braids, Arisen Nightmare | Descendants' Fury | `Departed` in the card |
| a creature that died after the event is fetched from the graveyard | Kaldra Compleat, Grazilaxx, Cunning Evasion, Pit Spawn | every ability on damage, blocks or tapping that moves "that creature" | `R111CauseEvent::ClpStayed` |
| mana of a Treasure made before the cast forgets its source | Alchemist's Talent, Mastermind Plum, Smaug, Rain of Riches | every card that asks what the mana came from | `spend.rs` |
| a doubled batch trigger comes once when a whole graveyard leaves | Splinter, Delney, Fractured Realm | every doubler with a batch ability that looks back | `triggers/w15b_join.rs` |
| an ability that triggered on a batch is not seen triggering | Strict Proctor | Aboleth Spawn, Firebender Ascension | `detect/r111_on_trigger.rs` |
| what may not enter is judged as the card it is | Containment Priest | Hallowed Moonlight, Mistcaller | `replace/clread7_barred.rs` |
| mana that asks for a mana value forgets X | Gilanra | Ashling, Rekindled (draft) | `Spend::clp_at_x` |
| "that player" in the target of a "when you do" is nobody | Kitt Kanto, The Rise of Sozin | no other | `prim/reflexive.rs` |
| damage dealt to a player who left since does not count | Blitzball | Lost Monarch of Ifnir, Indulge // Excess | `Scope::clp_dealt_to` |
| a spell that exiled itself forgets how it was cast | Emergency Powers | no other | `Scope::clp_as_cast` |
| a permission outlives the phasing out of its source | Intet | The Day of the Doctor, Suncleanser, Stromgald Spy | `RuleEffect::clp_sees_its_source` |
| what came back from a blink is taken for the old object | Haze Frog | every effect on "other" creatures that outlasts its source | `Pred::Other` |
| "when you do, if" looks at the condition only | Earthbender Ascension | no other | `Reflexive` with `if` |

## The next 330, the most played first
The next proven cards of each class, drawn by how much they are played and told before any rules file is opened (`research/stand-ins-2.tsv`; plays in `clw_event.play`, `clw_owner.play`, `clw_bystander.play`, `clw_forms.play`). Of 16,676 ranked proven cards 2,709 belong to event, 2,313 to owner, 1,532 to bystander and 4,570 to forms; 247, 212, 120 and 295 of them had a play of their class before.

| class | proven cards | at fault | the draw before |
|---|---|---|---|
| event | 110 | 4, 3.6 % (1.4 to 9.0) | 21.3 % (14.2 to 30.6) |
| owner | 55 | 2, 3.6 % (1.0 to 12.3) | 7.7 % (4.2 to 13.6) |
| bystander | 55 | 1, 1.8 % (0.3 to 9.6) | 6.2 % (2.5 to 15.0) |
| forms | 110 | 2, 1.8 % (0.5 to 6.4) | 11.9 % (5.2 to 25.0) |
| all | 330 | 9, 2.7 % (1.4 to 5.1) | 11.8 % (8.6 to 16.0) |

The mends of the first draw hold for the cards that share its causes, so the second draw finds causes of few cards each.

| cause | found by | shape | mended in |
|---|---|---|---|
| counters that cannot be put are taken away all the same | Forgotten Ancient | 14 cards that move counters | `prim/move_counters.rs`, `ce8_move_among.rs` |
| fabricate offers counters that cannot be put | Marionette Master, Marionette Apprentice | 16 cards with fabricate | `prim/fabricate.rs` |
| a cost modifier sees the card behind a face-down spell | Bontu's Monument, Goreclaw | every modifier that asks for a color, type, power or supertype | `announce/modifiers.rs` |
| "one of them" offers a card that left since | Colossal Grave-Reaver | Rinoa, Angel Wing | `prim/clw_still_there.rs` |
| a spell that moved itself is its owner's | Approach of the Second Sun | Hanabi Blast, Time Spiral, Ill-Gotten Gains, Rousing Refrain | `Resolving::controlled_by` |
| a token put into the graveyard misses its own arrival | Ulamog, the Infinite Gyre | 9 cards "put into a graveyard from anywhere" | `triggers/detect.rs` |
| who sacrificed a permanent is read from the card in the graveyard | Rise of the Witch-king | Deadly Brew, Desolation | `Scope::clw_controlled_it` |
| what a rule keeps from moving is named as moved | every game's invariants, at Gilgamesh beside Grafdigger's Cage | every step that names what it moved | `replace.rs`: `clw_allowed` |

## What the standing checks find without a script
The rules of `clw_happened.rs` hold in every game the invariants watch; the walks `happened` and `turned_over` bring every card to a table where they matter. Both are run on the engine as it was before the mends, over the cards known to be at fault.

| cause | found by a standing check | cards named |
|---|---|---|
| a permanent that regenerates counts as destroyed | a name stands for an object that came to be | Descent of the Dragons, Rain of Daggers, Shredder's Technique |
| counters put in place of damage ignore Solemnity | what a rule forbids does not happen | Vigor |
| what happened this turn is credited to the base controller | a death or sacrifice counts for who controlled the permanent | Dargo, Season of Loss, Mistcaller, Saffi Eriksdotter |
| creatures that deal damage together read their power in turn | the same table in the opposite order ends alike | Wave of Reckoning, Solar Blaze |

- 4 of the 21 causes of the first table are named without a script, and they are the ones most cards share.
- In the first 4 of 48 parts, 1,628 cards and drafts in no chosen order, `happened` names 29 on that engine, 1.8 % (1.2 to 2.5): 28 for a death or sacrifice credited to the wrong player, Zero Point Ballad for a creature that regenerated.
- On the engine after the mends both walks name no card in any of the 48 parts.
- What they found by themselves: Gilgamesh beside Grafdigger's Cage.
- What they cannot see is a fault of which the log says nothing: an ability that should have triggered and did not, a permission that outlives its source, a form of an event the rules file does not name, or a draw another player took, as a step keeps whose effect it is and not who drew. These keep needing a play.
