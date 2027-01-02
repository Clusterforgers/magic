How many of the cards people play are wrong although they are proven, in a second sample, which causes the faults had, and what a program now looks for on every card.

## Order
Each card is read from its text and rulings by a reader who has not seen its rules file, who writes down three situations, one with something in the way (a stolen permanent, an owner who leaves the game, a second combat or turn, a copy, a token, a teammate, a player with hexproof, a cost that changed), and then plays them. `writers-20-blind.tsv` holds the verdicts. The 200 cards are drawn at random (seed 20270103) from the 2,009 proven cards among the 5,000 most played that no blind reader had read. The plays are in `cl20_proven_0.play` to `cl20_proven_3.play`, those of the causes with a near miss in `cl20_rulings.play`.

## Rates
Wilson intervals at 95 %, before any mend. The sample of `writers-19.md` stands beside it.

| reading | cards | wrong | in plain play | only with something in the way |
|---|---|---|---|---|
| `writers-20` | 200 | 16, 8.0 % (5.0 to 12.6) | 2, 1.0 % (0.3 to 3.6) | 14, 7.0 % (4.2 to 11.4) |
| `writers-19` | 150 | 16, 10.7 % (6.7 to 16.6) | 1, 0.7 % (0.1 to 3.7) | 15, 10.0 % (6.2 to 15.8) |
| both | 350 | 32, 9.1 % (6.6 to 12.6) | 3, 0.9 % (0.3 to 2.5) | 29, 8.3 % |

The intervals overlap: the two samples do not tell whether the share fell. One more card of the 200 is unsure (Restoration Seminar, a copied spell with paradigm) and counts as not wrong. In 11 of the 16 the rules file is right and the engine was wrong.

## What the readers found
| cause | cards | state |
|---|---|---|
| a condition on the event read as a condition on the resolution: "when this land enters untapped" | Mystic Sanctuary and 7 more lands | mended: the event asks `Untapped`; the checker asks for it |
| "that player" of an event read as who controls its object as the ability resolves | Charismatic Conqueror and 33 more | mended: `TriggeringPlayer`; the words tell the two apart when a card is read and when it is written |
| "those creatures" of an attack read as whatever attacks as the ability resolves | Champions from Beyond, Angelic Guardian | mended; the checker asks for `Triggering` |
| an Aura that changes its own enchant ability keeps the old one | Animate Dead, Dance of the Dead | mended: the rules say what it loses and gains; the checker asks for it |
| two players of a team who attack together counted as one | Cunning Rhetoric and 9 more cards about a player who attacks | mended in the engine; 12 cards about creatures that attack say `as_one`, which the words tell apart |
| an X spell judged from the top of the library with X = 0 | Glarb and every permission that asks a mana value | mended in the engine |
| a permanent tapped for a mana ability that asks a question is not "tapped for mana" | Treasure Nabber beside Springleaf Drum, Holdout Settlement, Jaspera Sentinel and 3 more | mended in the engine |
| "that card" follows an object through a second change of zones | Halvar and every `SameCard` | mended in the engine |
| a limit on untapping shared by a team | Winter Orb and 9 more | mended in the engine |
| a static ability that works from a graveyard has no time of its own | Wonder, Anger, Brawn, Filth, Valor, Riftstone Portal | mended in the engine |
| a permanent spell taken over and resolved leaves the game with the player who took it | Commandeer, Aethersnatch, Invert Polarity | mended in the engine (CR 110.2b) |
| an ability reads what its source chose from the object that source has become | Sower of Discord, Stuffy Doll and every ability about a choice as its source entered | mended in the engine |
| mana a triggered mana ability adds is booked on the tapped permanent | Coin of Mastery and 4 more, beside Kinnan or Gauntlet of Power | mended in the engine |
| a source sacrificed for its own damage judged as the card in the graveyard | Chandra's Incinerator and every "a source you control deals damage" | mended in the engine |
| a land that would add no mana now counts as one that could | Fellwar Stone and 9 more | mended in the engine (CR 106.7) |
| the least mana of a cost counts a Phyrexian symbol paid with life | Training Grounds, Trinisphere | open, `clphyr` |
| a copied spell with paradigm sets up nothing (unsure) | Restoration Seminar and 4 more | open, `clparad` |

## The kinds of situation
Where the 32 wrong cards of both samples went wrong:

| what stood in the way | of 16 in `writers-19` | of 16 in `writers-20` |
|---|---|---|
| a permanent, spell or hand under another's control, or a player who leaves | 4 | 3 |
| a teammate | 0 | 2 |
| a source or object that left, came back or was taken out of combat before the ability resolved | 0 | 3 |
| another card that changes what this one reads (a layer, a cost, added mana, a second copy of a permission) | 7 | 6 |
| a second combat, or several players asked in turn | 2 | 0 |
| none: plain play, a copy or the card's own numbers | 3 | 2 |

The walk `around` (`docs/testing.md`, Card walks) puts five of them round every card beside the same game without, and `happened` plays every card as the property of a third player who leaves in the middle. `mates`, `leaves` and `alone` hold the teammate and the source that left. 

| situation of `around` | parts played of 48 | findings |
|---|---|---|
| stolen: another player's permanent taken over | 48 | 0 |
| hexproof: an opponent with hexproof | 48 | 2, both "partner with", whose target stands in its reminder text only: left out by word |
| costlier: a spell that costs one more | 36 | 13 on 12 cards, each a card that watches a land tapped for mana or counts the mana paid: left out by word |
| after_combat: a combat without attackers before | 31 | only cards that speak of blockers or of activating: left out by word |
| departed: a third player who has left | 24 | only cards that speak of players who left or lost, or of turns of the game: left out by word |

No finding is a fault of a card. The last four rows are the run that found those words; the walk was not run whole again after them. What the walk holds is that none of these situations changes a card whose text does not speak of it; whom a text means by "that player" is held by the readers and writers, not by this walk.


## What holds each cause
| cause | held by |
|---|---|
| a condition of the event, those who were declared, whoever was dealt the damage, an Aura that loses its enchant ability | the checker (`causes/words.txt`), over every card and draft |
| "that player" and "its controller" | the readers, the writers and the walk toward a clause refuse the other one (`cl20_that_player.rs`), over every card and draft |
| "~ deals damage equal to its power" for the power of what the event names | the readers and writers refuse it; no card was wrong |
| creatures that attack and a player who attacks | the writers refuse the other one (`rf1a_twins.rs`) |
| another's permanent, hexproof, a cost that changed, a combat before, a player who left | the walk `around` |
| a card whose owner leaves in the middle | the walk `happened` |
| every other cause mended in the engine | plays (`cl20_rulings.play`), each with a near miss |

`cl20_proven_0.play` to `cl20_proven_3.play` hold the 1,129 plays the readers wrote.

## The sixteen drafts that lacked one sentence
Ten are cards of the library now (and Pathway Arrows, whose "dealt damage this way" the same words read), each of their rules in a form that a second card has, or said in parts that two cards print:

| card | the second card |
|---|---|
| Extraordinary Journey | Zero, Incorporeal Sensate; Aerial Extortionist |
| Finale of Revelation | Spirit Water Revival |
| Isengard Unleashed | Twinflame Tyrant, City on Fire |
| Improvisation Capstone | Dream Harvest, Glorious Purpose |
| Bandit's Talent | Commander's Insight, ED-E, Lonesome Eyebot |
| Jade Orb of Dragonkind | Lapis Orb of Dragonkind, Scaled Nurturer |
| Grave Betrayal | Dread Slaver, Neoform |
| Gnostro, Voice of the Crags | Volcanic Torrent |
| Elspeth Resplendent | Aragorn, Company Leader |
| Back for Seconds | Celestial Reunion |

Six say something no second card says, in these words or others:

| draft | the words |
|---|---|
| Blood on the Snow | "Then" after the modes, for whichever mode was chosen |
| Cache Grab | "If you control a Squirrel or returned a Squirrel card to your hand this way" |
| Deep Gnome Terramancer | "without being played" |
| Flood of Tears | "If you return four or more nontoken permanents you control this way" |
| Flow State | "If there is an instant card and a sorcery card in your graveyard, instead" |
| Hit the Mother Lode | "the discovered card's mana value" |

## What is left
- `clphyr`, `clparad`, `clhexv3` (`docs/cards-backlog.md`).
- The six drafts above.
- The walk `around` whole for a dearer spell, a combat before and a player who left, and the walk `happened` since it plays owners who leave.
