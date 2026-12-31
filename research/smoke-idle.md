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

One of the 168 corpus cards named and three of the 58 drafts named are faulty: the whole corpus gives about 450 names, which a reader goes through in a few hours.

## Dear cards
A card of nine to sixteen mana begins with all but two of its lands in play. All 156 of them (138 of the corpus, 18 drafts) are cast in the games, sway_of_the_stars among them; the report names skull_storm alone, whose storm counts a commander the tables lack, and no dear card is faulty. One game of darksteel_angel, whose players can't lose, never ends.

The games also offered a payment the engine refuses: a bot paid `{S}` with mana from any land (20 card files ask for `{S}`). It pays with snow mana now.
