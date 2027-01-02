How many of the cards people play are wrong although they are proven, how many of the next drafts are, and which causes a program now looks for on every card.

## Order
Each card is read from its text and rulings by a reader who has not seen its rules file, who writes down three situations, one with something in the way, and then plays them. `writers-19-blind.tsv` holds the verdicts. The 150 proven cards are drawn at random (seed 20270102) from the proven cards among the 5,000 most played that no blind reader had read; the 100 drafts are the most played ones that no blind reader had read. The plays are in `cl19_proven.play` and `cl19_readings.play`, those of the shared causes with a near miss in `cl19_rulings.play`.

## Rates
Wilson intervals at 95 %, before any mend.

| reading | cards | wrong |
|---|---|---|
| proven cards among the 5,000 most played | 150 | 16 of 150, 10.7 % (6.7 to 16.6) |
| drafts before promotion | 100 | 23 of 100, 23.0 % (15.8 to 32.2) |

One of the 16 proven cards is wrong in plain play (Mob Rule beside an Anthem). The other 15 need another card or a third player in the way: a stolen permanent, an owner who leaves the game, a second combat, a printed `1+*` whose ability is gone.

## What the readers found
| cause | cards | state |
|---|---|---|
| who activates an ability taken for who controls its source | Zirda, Tithe Taker, Kopala, Professor Hojo | mended: `CostModifier` with `by`; the checker asks for it |
| a permanent that leaves the game with its owner is not seen to leave | Aang, Dour Port-Mage, Three Tree Scribe and 3 more | mended: a move to `Outside`; the checker and the walk `gone` ask for it |
| a spell cast from another player's hand counts as cast from its caster's | Drannith Magistrate and 3 more | mended: `WasCast` with `by`; the checker asks for it |
| "up to that many" divided as the whole amount | Lathiel | mended: `DividedUpTo`, also on the web; the checker asks for it |
| "this combat" held for the whole turn | Legion Warboss | mended; the checker asks for it |
| the same creatures asked for by power a second time, after the first step changed them | Mob Rule, Thundermaw Hellkite | mended; the checker asks for it |
| a number counted before the counters are removed read as the number removed | Lily Bowen | mended; the checker asks for it |
| the distance to a number read as what is left up to it | Truce, Temporary Truce, the four Clockwork creatures | mended; the checker asks for it |
| an empty pile can't be chosen | Jace, Architect of Thought | mended: `SeparatePiles`; the checker asks for it |
| a card replaced into the command zone counts as put into the hand | Demonlord Belzenlok | mended; the checker asks for it |
| one yes or no for a choice for each opponent | Sepulchral Primordial | mended; the checker asks for it |
| a permanent that names itself is asked for its type as it dies | Rivaz of the Claw | mended; the checker asks for it |
| losing hexproof leaves "hexproof from" | Arcane Lighthouse and every effect that takes hexproof away | mended in the engine |
| a printed `1+*` is 0 once its ability is gone | Tarmogoyf, Lhurgoyf and every card printed so | mended in the engine |
| a turn's events are forgotten when their player leaves the game | Lagomos and every tally of the turn | mended in the engine |
| of two permissions the engine takes the one that is used up | As Foretold | mended in the engine |
| an effect turns up what can't be turned face up | Unable to Scream | mended in the engine |
| investigating several times made as one creation | Ethereal Investigator | mended in the engine |
| a copy's new targets judged one by one, so two can't change places | Peter Parker's Camera | mended in the engine |
| each player's offer carried out before the next player decides | Disorienting Choice, Whirlwind Denial | mended in the engine |
| one player's whole turn with a card told as one round of all | Protection Racket, Rootweaver Druid | mended |
| a cost read before its targets are known | Wayta and every cost that asks for a target | mended in the engine |
| a reflexive trigger forgets what its parent knew | Ezio, Ravenous Rotbelly | mended in the engine |
| a spell that left the stack has no mana value | Breeches, the Blastmaker | mended in the engine |
| a countered ability is not counted | Glen Elendra's Answer | mended in the engine |
| a card followed after it became a new object | Havengul Lich, Kaito, Zurgo and Ojutai | mended |
| damage counted at the targets and not where it was dealt | Aurelia's Fury | mended in the draft |
| a Room with two doors has one name | Central Elevator | mended in the engine |
| a keyword given to what is not yet on the battlefield | Twins of Discord | mended in the engine |
| a choice the card leaves to the player made for them | Fiery Gambit, Finale of Promise | mended in the drafts |
| a ban on "you" holds for everyone | Call for Aid | mended in the draft |
| results above six left out of a count | Celebr-8000 | mended in the draft |
| the order among one player's targets is not asked | Soulfire Eruption | open, `clorder` |

## What holds each cause
The checker reads every card of the corpus and every draft; a walk plays them (`docs/testing.md`, Card walks). "Plays" means that no program can tell the fault from a right card, or that one place of the engine serves every card and is held by plays of several.

| cause | held by |
|---|---|
| **writers-17** | |
| "targets only" read as "has a single target" | checker |
| "if you cast this spell during your main phase" held for a spell taken over | checker |
| "the next turn's upkeep" came in the same turn | checker |
| a target player who became illegal still put the card onto the battlefield | engine, plays |
| the permanent that gave an ability counted itself once its bearer had left | engine, plays |
| two players named together acted one after the other | walk `rounds` |
| one search for several cards told as several | engine, plays |
| manifest dread in another order than its rule | plays |
| a face-down card keeps what it was made when it is turned up | engine, plays |
| a source that is a spell taken for a card of that type | plays |
| a creature put onto the battlefield blocking counts as declared | checker |
| "the next end step" counted from the damage | plays |
| a modal double-faced card an effect plays offers no land on its back | engine, plays; walk `zones` for a permission to play |
| **writers-18** | |
| damage "to the player or planeswalker it's attacking" dealt to a battle | engine, plays |
| the player an equipped creature attacks taken for the one the Equipment attacks | plays |
| "none or two" modes played as ready pairs | plays |
| a permanent that can't be sacrificed may be chosen for it | checker, walk `spared` |
| phases made by a trigger that can be countered | checker |
| "that player's turn" where a team shares the turn | checker, walk `mates` |
| a choice of two offers the one that is impossible | walk `means` for "you may", plays for the rest |
| a card that went elsewhere counts as put onto the battlefield | walk `happened` |
| "all others attack too" past the limits on attackers | engine, plays |
| a keyword counted without its variants | checker |
| two kinds of counters of one sentence one after the other | engine, plays |
| a search of two zones finds fewer | engine, plays |
| a player bound by a choice is no one to a rule that lasts | engine, plays |
| one search told as one for each creature | plays |
| a limit on untapping held for another's turn | engine, plays |
| an attacking player read as whoever controls the attackers now | engine, plays |
| an added attacking token is not aimed | engine, plays |
| a yes or no asked without words | `every_offer_has_words` (`mtg-protocol`), over every card and draft |
| **writers-19** | |
| the 12 causes the checker asks for above | checker |
| a permanent that leaves with its owner is not seen to leave | checker, walk `gone` |
| each player's offer carried out before the next player decides | `at_once.rs` reads it from the rules of every card; plays |
| every other cause mended in the engine | engine, plays |
| a choice made for the player, a ban on everyone, results above six | plays |

## What is left
Soulfire Eruption asks no order among the targets of one player. The question for a copy's new targets does not say which target has which share. The two piles of Hostile Negotiations carry one label. Maralen was not judged while stolen. Kathril puts no counter for "hexproof from [color]", because the checker reads the colors as unsaid. Nine proven cards ask the target whether it was dealt damage this way, also when the damage was redirected.

The 217 drafts a reader has read and found right were compared by sentence with every proven card and every other draft, names, numbers, colours, types, subtypes and keywords left aside. None has all its open sentences on a second card, so none is opened by words two cards share. Sixteen lack one sentence only: Back for Seconds, Bandit's Talent, Blood on the Snow, Cache Grab, Deep Gnome Terramancer, Elspeth Resplendent, Extraordinary Journey, Finale of Revelation, Flood of Tears, Flow State, Gnostro, Grave Betrayal, Hit the Mother Lode, Improvisation Capstone, Isengard Unleashed, Jade Orb of Dragonkind. For 57 drafts the corpus holds the card with a clause left to the players.
