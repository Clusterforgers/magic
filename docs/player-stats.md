# Player statistics

What finished games say about the players, and how the page tells it.

## Facts

`GET /api/stats/*` answers in the types of `crates/mtg-protocol/src/rest/stats.rs`, each field documented there. `crates/mtg-protocol/tests/fixtures/stats.json` holds every answer for six invented players (40, 31, 22, 12, 5 and 2 games) as the first of them sees the circle: `circle`, `players.<user>`, `empty` (a kind without games), `between.<user>/<other>`, `game` and `sharing`.

| Endpoint | Answer |
| --- | --- |
| `GET /api/stats/players` | `StatsCircle`: the asker, the accounts it finished a game with, the records among them |
| `GET /api/stats/players/{user}?games=people\|bots\|delves` | `PlayerStats` |
| `GET /api/stats/between/{user}/{other}` | `StatsBetween` |
| `GET /api/stats/games/{id}` | `GameStats`, for a game the asker held a seat in |
| `GET`, `PUT /api/stats/sharing` | `StatsSharing`: "Show my stats to people I have played with" |

An account the asker may not see answers 404 like one that does not exist.

### Who sees what

- An account sees itself and the accounts it finished a game with. "Show my stats to people I have played with" (on until changed) hides an account from everybody else: from the circle, its page, head-to-head numbers, rivals, averages, records and its seat in a shared game.
- A seat of a hidden account, of a guest or of an account since removed keeps its name, place and commanders in `GameStats` and tells nothing it did or bore.
- `GameStats` is for the accounts that held a seat. A game that is over and not counted yet is `404 not_counted` with `Retry-After`.
- Only finished games count. A deck's name is told to its own player, or to all when its list is public. A card that was face down as it was cast or dealt damage has no name. Nothing says what a hand or library held.
- Games between people (two or more seats without a bot), of one person against bots, and Delves are counted apart. Head-to-head numbers, rivals and the circle's records are of games between people.

### The fold

`crates/mtg-stats` does no IO. `Table::from_setup` lays the table out under the engine's object ids, `fold` goes over the log once and gives `GameFacts`, and `fold_stored` does the same from stored JSON, skipping and counting an event it cannot read. `sums.rs` makes every answer from the facts of many games and the set of accounts the reader may see.

What the wire docs leave open:

| Count | Rule |
| --- | --- |
| Damage | As dealt to opponents, infect included; damage to a teammate or oneself counts for nobody |
| Knock-out | The opponent whose damage, or whose resolving spell or ability, was the last to cost the seat life, poison or its last draw; nobody for a concession |
| Place | By the order of going out; seats that go out at one moment share the better place, a team has the place of its last member |
| Creature killed | By an opponent's damage, -1/-1 or resolving spell; combat damage is the attacker's or blocker's controller |
| Removal | A permanent an opponent's spell or ability moved off the battlefield, or an opponent's spell countered |
| Attack left | A creature that could have attacked in the first combat of the turn and stayed home: power above 0, untapped, no defender, there since before the turn |
| Land missed | An own turn without a land played, among the first own turns (`LAND_TURNS`) |
| Land idle | A land untapped as the next own turn begins |
| Extra card | Any card drawn but the first of the own draw step |
| Even split | The creatures an attacker sent, divided by its opponents then in the game: what each would have met by chance |

`FACTS_VERSION` stands for these rules and the fold. Raise it with every change of either: stored facts of another version count for nothing and are counted again.

### Styles

An axis reads one game as a place between two marks (`style.rs`) with a weight, 1 for a game that gave plenty of chances. A value is the weighted mean over the games, mixed with four games' worth of the middle, so few games stay near it; `sure` falls with the spread between games. An axis shows from five games that say something. The middle is where bots of the usual level play at tables of four.

An axis stands only while bots prove it: two seats of a bot with a habit against two of one without play the same deals. `cargo run --release -p mtg-stats --example style_axes -- 48` prints the table; the test `axes::` plays eight games of each pair.

| Axis | Reading | Bots compared | Apart, in standard errors | Halves of 20 games on one side |
| --- | --- | --- | --- | --- |
| `attack` | Creatures sent, of those that could attack | Half stays home, everything goes | 28.7 | 8 of 8 |
| `pace` | The own turn the average point of damage falls on | Creatures for 5 to 7 mana, for 1 to 3 | 7.1 | 8 of 8 |
| `focus` | Attacks beyond an even split, of the most there could be | Knob `spread` at 30, at -30 | 6.9 | 6 of 6 |
| `answers` | Counterspells and removal, of these and creature and planeswalker spells | Creature deck, control decks | 36.1 | 8 of 8 |
| `size` | Combat damage per hit, as a logarithm | Small creatures, big ones of the same cost | 38.4 | 8 of 8 |

`pace`, `answers` and `size` follow the deck as much as its player, and `focus` rises with many small attackers. Whether a player spends or saves mana is no axis: bots that skip every other round land on the same side in only 5 of 8 halves of 20 games, by idle lands as by mana spent per land.

### Cost

A Commander game of four bots (9,000 to 16,000 events) takes 5 to 7 ms to lay out and 1 to 2 ms to fold, 6 to 13 ms with its JSON decoded, and leaves 5 to 7 KB of facts (`--example fold_cost`). With 1,000 games of three circle members an unoptimised server answers `/players` in about 75 ms, `/players/{name}` in 70 to 120 ms and `/between` in about 35 ms, with 0.6, 2.1 and 0.8 KB zipped (`cargo test -p mtg-server --test it pg_stats::bench -- --ignored --nocapture`).
