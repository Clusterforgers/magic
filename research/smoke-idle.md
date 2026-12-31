What the report of idle steps finds of the known faulty cards, how many right cards it names in vain, and the faults it found by itself (`docs/testing.md`, Steps that do nothing).

## Measure
Known verdicts are those of `research/verdicts-*.tsv` and the samples. A faulty card is played with the rules file it had when it was judged; 213 of 272 have one, the other 59 were mended in the engine alone, so their fault can't be played again. Right cards are 700 drawn at random of 3,238. Four seeds, two and four seats, Wilson intervals at 95 %.

| cards | named | share |
|---|---|---|
| faulty | 20 of 213 | 9.4 % (6.2 to 14.1) |
| faulty, the fault says that something never happens | 9 of 41 | 22.0 % (12.0 to 36.7) |
| faulty, any other fault | 11 of 172 | 6.4 % (3.6 to 11.1) |
| right | 20 of 700 | 2.9 % (1.9 to 4.4) |

For 12 of the 20 faulty cards the step named is the fault itself: cryptic_pursuit, diabolic_servitude, kefka_dancing_mad, lodestone_bauble, mystic_barrier, necromancy, next_of_kin, petrified_hamlet, phyrexian_furnace, reap, sewers_of_estark, twinning_glass. The others are named for another step.

Right cards are named for what the tables or the bots lack: a condition on this turn asked too early (second_sunrise, reverse_polarity, steel_hellkite), cards from outside, poison, the cheapest mode taken every time (smugglers_surprise).

The same measure with commanders, poison, conjured cards and dearer modes at the tables, the outside of the game left out, and the rows told apart as `nothing` and `seldom` (208 of the faulty files still read):

| cards | tables before | tables now | of those, `nothing` alone |
|---|---|---|---|
| faulty | 21 of 208, 10.1 % (6.7 to 14.9) | 20 of 208, 9.6 % (6.3 to 14.4) | 19 of 208, 9.1 % (5.9 to 13.8) |
| right | 22 of 700, 3.1 % (2.1 to 4.7) | 21 of 700, 3.0 % (2.0 to 4.5) | 16 of 700, 2.3 % (1.4 to 3.7) |

The fuller tables change one name in 700, which is no measurable gain: few cards ask for what they hold. Setting apart what reads "this turn" spares a reader a quarter of the right cards and puts off one faulty one (twinning_glass). The words of `seldom` are chosen on these same cards, so its share on others can be worse.

## Measured and left out
| sign | faulty | right |
|---|---|---|
| a trigger that never triggers | 5.6 % | 4.0 % |
| a branch never taken | 4.7 % | 3.0 % |

## Read
The names over all 1,317 drafts (58 cards) and over 5,999 corpus cards drawn at random without a verdict (two seeds, 168 cards, 2.8 %), read against rules and, where the reading left a doubt, played. Four rules were wrong, each mended in the engine with a play that failed first (`cl_smoke_names.play`):

| rule | found by | cards that share it |
|---|---|---|
| "exile it, then return that card" finds the card in exile (CR 400.7j) | soulherder | 1 of the corpus |
| a total of named cards "wherever they are" counts them after a step moved them to a hand | yunas_whistle | 3: search_for_blex (its life was never lost), yunas_whistle, choco_seeker_of_paradise |
| the targets of a "when you do" trigger read the names of the steps before it | espers_to_magicite | 1 draft |
| a choice among what the cost took looks where the cost put it | coin_of_fate | 1 draft |

One of the 168 corpus cards named and three of the 58 drafts named are faulty.

The other 15,150 corpus cards, two seeds, give 377 rows for 371 cards (2.4 %), read the same way. Four cards are faulty, by four rules, each mended in the engine with a play that failed first (`cl_idle_names.play`):

| rule | found by | cards that share it |
|---|---|---|
| the number and the division of the targets of a "when this dies" trigger read the creature as it last was (CR 603.10a, 608.2h) | quirion_beastcaller, which asked for no target | 2: with orca_siege_demon |
| the price "sacrifice it" of a trigger finds the creature that dealt the damage | ogre_head_helm, whose price nobody could pay | 1 |
| the price "exile it" of a "when this dies" trigger finds the card in the graveyard, and what follows finds it in exile (CR 400.7e, 400.7j) | lamplight_phoenix, whose price nobody could pay | 1 |
| a "when you do" trigger after a roll knows the result as it chooses targets (CR 603.12) | slight_malfunction, which asked for no target | 2: ancient_brass_dragon took the combat damage for its result |

Two of the four are prices, which the bots refuse often too: a row that says a price was never paid is worth a play. Most other rows are right cards on a poor board: untapping what is untapped, a combat trick outside of combat, storm for the first spell, no deck of Attractions, no creature of the chosen type. A four-seat game of beacon_of_immortality, seed 1, stops at the limit of 50,000 answers.

## Dear cards
A card of nine to sixteen mana begins with all but two of its lands in play. All 156 of them (138 of the corpus, 18 drafts) are cast in the games, sway_of_the_stars among them; the report names skull_storm alone, whose storm counts a commander the tables lack, and no dear card is faulty. One game of darksteel_angel, whose players can't lose, never ends.

The games also offered a payment the engine refuses: a bot paid `{S}` with mana from any land (20 card files ask for `{S}`). It pays with snow mana now.
