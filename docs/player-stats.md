# Player stats

What the stats page says about the players of a small circle, where the ideas come from, and which words it uses. The server's side: [server.md](server.md), Player statistics.

| Looking for | Section |
| --- | --- |
| Why there is no ranking, badge or percentage | [What makes stats fun between friends](#what-makes-stats-fun-between-friends) |
| Why the page looks as it does | [Three directions](#three-directions) |
| What stands on which page, and in which words | [The pages](#the-pages), [Words](#words) |
| Add, strike or tune a title or an award | [Titles](#titles), [Awards](#awards) |
| Endpoints, and who may see whose numbers | [Facts](#facts), [Who sees what](#who-sees-what) |
| How something is counted; when to raise `FACTS_VERSION` | [The fold](#the-fold) |
| What a style reads, and the proof an axis needs | [Styles](#styles), [Axes](#axes) |

## What makes stats fun between friends

Most sources were read as summaries, so a row carries the idea and not a measured effect.

| Idea | Why it works | What we do with it | Source |
| --- | --- | --- | --- |
| Say who somebody is, not how good they are | People pass Spotify Wrapped on because it says something about them and starts a talk; they like to hear where they differ from others | A player opens with a title and a way to play; wins come later and small | [NPR](https://www.npr.org/transcripts/1218100638), [UVA](https://news.virginia.edu/node/385601) |
| Show what the title rests on | A vague description fits everybody and so says nothing (the Barnum effect) | Each title stands beside the number that gave it | [The Decision Lab](https://thedecisionlab.com/biases/barnum-effect) |
| No table from first to last | A board that shows every place can put off the people at its lower end; comparing near neighbours may do so less. Findings are mixed | No ranking anywhere. A record names who holds it, never who is last | [HKU study](https://hub.hku.hk/bitstream/10722/368255/1/content.pdf), [Jia et al.](https://scholarworks.iupui.edu/bitstream/1805/17645/1/Jia_2018_designing.pdf) |
| A small circle feels every comparison | The fewer the competitors, the more people compare themselves (the N-effect) | Words are weighed for ten friends, not for a crowd; a comparison is always about a way to play | [Garcia and Tor](https://public.websites.umich.edu/~smgarcia/pubs/n-effect.pdf) |
| Rivalry grows from shared history | Repeated and even meetings make a rival, and rivals try harder | Every pair of players has a page: who beat whom, who attacks whom, their last games | [Kilduff, Elfenbein and Staw](https://web-docs.stern.nyu.edu/management/Kilduff/KilduffEtAl%20AMJ%202010.pdf) |
| Something to say to each other | Fantasy leagues between friends are kept for the talk; teasing between rivals spurs them on, and can turn sour | A fact is worded as a sentence one could say at the table; it teases a habit, never a person | [Journal of Sport Behavior](https://www.ebsco.com/articles/sports-and-leisure/57b4d1cb-0995-52c4-9ab1-6f0714a9ecdc/a-qualitative-examination-of-the-social-manifestations-of-participating-in-fantasy-sports), [Yip et al.](https://marketing.wharton.upenn.edu/wp-content/uploads/2019/11/Yip-et-al-2018.pdf) |
| Honour showing up as well as winning | Strava's Local Legend goes to who rides a segment most often, whatever the speed | Records nobody needs to win a game for: most games, the longest game, the widest board | [Strava](https://support.strava.com/en-us/articles/15401751-local-legends) |
| Prizes for different ways to play | Mario Party's bonus stars reward different things, so they do not all go to one player; that they change the winner is what people dislike | Two or three awards after a game, spread over the table; the result stays the result | [Mario Wiki](https://www.mariowiki.com/Bonus_Star), [Massively OP](https://massivelyop.com/2021/11/05/massively-on-the-go-first-impressions-of-the-multiplayer-mario-party-superstars/) |
| Praise has to be there at once | Overwatch's cards came after people had left | The awards stand on the end screen itself, with no step before them and nothing waiting for them | [Dexerto](https://dexerto.com/overwatch/overwatch-devs-want-post-game-match-cards-to-be-more-meaningful-in-ow2-2088661) |
| Say what is normal at the table | Playgroup.gg holds win rates against the 25 % of a table of four and wants ten games before it shows a pairing | Wins stand beside the wins the table sizes would give; a style waits for enough games | [Playgroup.gg](https://playgroup.gg/commanders/tier-list) |
| Counts, not percentages | Counts are understood better than shares by many readers; a percentage of three games misleads | "2 of 3 games" everywhere; no percentage | [Gigerenzer](https://pure.mpg.de/pubman/item/item_2099208_1/component/file_2099207/GG_What_2011.pdf) |
| Few games lean to the middle | A hard cut-off throws away what lies under it and trusts too much what lies over it; pulling small samples to the average does neither | A style's mark starts in the middle and moves out as games add up; how sure it is stands in words | [Powers](https://saberpowers.github.io/teaching/smgt430/lecture/regression_to_the_mean.pdf) |
| One game is not a hundred | Players of Board Game Arena complain that a game played once looks as weighty as one played for years | The number of games stands beside each claim | [Board Game Arena](https://boardgamearena.com/bug?id=142980) |
| Statistics for the people at this table | BG Stats sells the numbers of a given set of players, and pictures to share | Head-to-head between any two; the page of a player has an address to send | [BG Stats](https://apps.apple.com/us/app/id892542000) |
| Nothing to collect | Some players feel achievements as a chore, and an outside reward does not last | No badges to unlock, no daily streaks, nothing to lose by not playing | [Trophy study](https://arxiv.org/pdf/2205.15163) |

## Three directions

`/dev/stats?look=a|b|c` draws three pages over the same made-up circle. Three fresh readers saw each ([ui-measure.md](ui-measure.md), Readers); three show what confuses, not how often.

| Direction | What readers took from it | What confused them |
| --- | --- | --- |
| A, every player as a Magic card | how each friend plays; all three wanted to show their card to the others | the bare numbers in the corner; nobody could say who beats whom |
| B, two rivals and who hits whom | who goes for whom and who beats the viewer, all three | how anybody plays; the highlighted cells; the games neither of the two won; one would not show a page that leads with their losses |
| C, the story of the circle | how each friend plays, the last game, records to brag about | "the usual here"; wins beside each name, which two of three would keep to themselves |

The page is A's cards inside C's order, with B's pair and table under them. It has no bare numbers on a card and no wins beside a name; it says "the others average", puts the reading above each table and counts the games neither of two won in the sentence.

## The pages

- `/stats` (`features/stats/CirclePage`), from top to bottom:
  - the last game with its awards;
  - a card for each player: name, deck colors, commander, title with the number behind it, a line from a real game, whom they hit hardest;
  - "You against…" with who beats the viewer the most, and a way to put any two side by side;
  - who hits whom as a table;
  - the records, six and then all. One a moment tells of (biggest hit, closest call, most knock-outs, fastest win) opens the replay at that moment (`momentOf`).
- `/stats/<player>` (`PlayerPage`): the card laid wide; five styles, each a mark between two poles with how sure it is; a usual game beside what the others average and the most ever; decks; the best moments, each a press away in the replay (`BestMoments`; [replays.md](replays.md), Moments); everybody they met. People, bots and Delves are three pages of numbers (`?games=bots|delves`), never one.
- `/stats/<player>/vs/<player>` (`VersusPage`): any two of the circle, either of whom can be changed in place; a sentence, a table of five numbers with bars, and their last games. A pair with an uneven share of attacks says so with the even share beside it.
- The end screen: up to three awards (`EndAwards`, loaded after the result) in room that is kept from the start, and a Stats button. Under them stand the best two or three moments of the game (`features/replay/EndMoments`).
  - A game not counted yet, or whose replay is not made yet, is asked for again after 1, 2, 4 and 8 seconds; then the room says where the awards will be.
- Settings: "Show my stats to people I have played with".

### Words

- Wins stand on the viewer's own page and on a pair's page. The list of rivals tells the score of the one who beats the viewer the most and of nobody else, so that no page opens on a list of losses. A friend's page says how many games they finished.
- The even share of wins stands beside the viewer's own only where they passed it.
- Any two players are compared behind one button, since the list shows one score.

What decided this: all of eight fresh readers (four at 1400 px, four at 390 px) said that a friend with 2 wins in 22 games would be hurt by a score in the list, and none found how to compare two others. With one score and the button, two more readers named the button and found no sentence that shames. All eight named who hits the viewer hardest, how a friend plays and who beats the viewer the most. Five of eight ask what "Legendary Player" means: it is the type line of a Magic card, and the number under it says what the title rests on.

### Empty and failed states

| State | What stands there |
| --- | --- |
| no finished game | what the page will tell, "Create a game", "Find an open game" |
| only games against bots | the same, and a link to the viewer's numbers against bots |
| fewer than five games | "New at the Table" with how many games are missing, and no style |
| fewer than three games of a pair | no "beats you the most", no "hits the hardest"; the pair's page says how few they are |
| a friend who hides their stats | left out everywhere; their address reads like that of somebody the viewer never met |
| a failed read | what failed, and Retry; a failed reload keeps the numbers on show |

## Titles

A title says how somebody plays, never how well. To strike one, delete its entry in `web/src/features/stats/titles.ts`; the player gets their next one.

- A counted title goes to a player who does at least 1.15 times what the others average, after five games at the others' average are mixed into their own, and at least four times in all.
- A title needs five games between people.
- The strongest difference in the circle takes its title first, and no title is given twice.

| Title | For the most, a game, of |
| --- | --- |
| Restless Raider | creatures sent to attack (`attacks`) |
| Heavy Hitter | the biggest hit of a game (`biggest_hit`) |
| Patient Planner | creatures that could attack and stayed home (`attacks_left`) |
| Gatekeeper | blocks (`blocks`) |
| Beast Keeper | creature spells cast (`creature_spells`) |
| Token Hoarder | tokens made (`tokens`) |
| Quick on the Draw | instants cast (`instant_spells`) |
| Spell Slinger | sorceries cast (`sorcery_spells`) |
| Gadget Collector | artifacts cast (`artifact_spells`) |
| Head Enchanter | enchantments cast (`enchantment_spells`) |
| Always Says No | spells countered (`counterspells`) |
| Tidy-Up Crew | cards of others removed (`removal`) |
| Full Grip | cards drawn beyond the one a turn (`extra_cards`) |
| Nine Lives | life gained (`life_gained`) |
| Commander’s Friend | commander casts (`commander_casts`) |
| Picky Opener | mulligans (`mulligans`) |

| Title | For a style (at least 30 of 100 from the middle, at least 50 sure) |
| --- | --- |
| Never Forgets | attacks stay on one player |
| Something for Everybody | attacks are shared out evenly |
| Early Bird | hits early |
| Late Bloomer | hits late |

| Title | Else |
| --- | --- |
| New at the Table | fewer than five games |
| Bit of Everything | nothing stands out |

## Awards

An award goes to the one seat with the most of it, never to two that tie, and not under the least number. The clearest lead comes first, each player gets at most one, a game gives at most three. Bots are compared and get none (`awards.ts`).

| Award | For |
| --- | --- |
| Biggest hit | one hit of 8 or more, with its card |
| Biggest crowd | 6 creatures or more at once |
| Token factory | 5 tokens or more |
| Said no the most | 2 spells countered or more |
| Best tidy-up | 3 cards of others removed or more |
| Most cards | 6 extra cards or more |
| Most life gained | 8 life or more |
| Busiest hands | 8 spells or more |
| Best wall | 4 blocks or more |
| Most attacks | 8 attackers or more |
| First blood | the first damage to a player |
| Closest call | won after being down to 5 life or less |
| Untouched | the last player an opponent hurt, not before each seat had three turns |
| Had a favourite | 5 attackers or more, and 60 % of all, sent at one of several opponents |

## Styles

| Style | One end | The other |
| --- | --- | --- |
| `attack` | Keeps creatures home | Attacks |
| `pace` | Takes their time | Hits early |
| `focus` | Attacks everybody | Stays on one player |
| `answers` | Builds their own plan | Breaks up other plans |
| `size` | Many small creatures | One big creature |

Under 15 of 100 from the middle a style names no side and says "In the middle". "A first guess" is less than 40 sure, "Fairly sure" less than 65, "Sure" from there on.

## Facts

`GET /api/stats/*` answers in the types of `crates/mtg-protocol/src/rest/stats.rs`, each field documented there. `crates/mtg-protocol/tests/fixtures/stats.json` holds one answer of every kind for six invented players.

| Endpoint | Answer |
| --- | --- |
| `GET /api/stats/players` | `StatsCircle`: the asker, the accounts it finished a game with, the records among them |
| `GET /api/stats/circle` | `CircleStats`: that circle with the `PlayerStats` of each account in games between people, which is all `/stats` asks |
| `GET /api/stats/players/{user}?games=people\|bots\|delves` | `PlayerStats` |
| `GET /api/stats/players/{user}/moments?games=people\|bots\|delves` | `BestMoments`: the player's best moments, for whoever may see their numbers |
| `GET /api/stats/between/{user}/{other}` | `StatsBetween` |
| `GET /api/stats/games/{id}` | `GameStats`, for a game the asker held a seat in; a guest asks with the token of their seat (`Authorization: Bearer`) and is told their own seat, the bots and the accounts that show their numbers |
| `GET`, `PUT /api/stats/sharing` | `StatsSharing`: "Show my stats to people I have played with" |

An account the asker may not see answers 404 like one that does not exist.

### Who sees what

- An account sees itself and the accounts it finished a game with. "Show my stats to people I have played with" (on until changed) hides an account from everybody else, in every list, number, average and record and in its seat of a shared game.
- A seat of a hidden account, of a guest or of an account since removed keeps its name, place and commanders in `GameStats` and tells nothing it did or bore.
- `GameStats` is for the accounts that held a seat. A game that is over and not counted yet is `404 not_counted` with `Retry-After`.
- Only finished games count. A deck's name is told to its own player, or to all when its list is public. A card that was face down as it was cast or dealt damage has no name. Nothing says what a hand or library held.
- Games between people (two or more seats without a bot), of one person against bots, and Delves are counted apart. Head-to-head numbers, rivals and the circle's records are of games between people.

### The fold

`crates/mtg-stats` does no IO: `fold` goes over the log once and gives `GameFacts`, `fold_stored` does the same from stored JSON and skips and counts an event it cannot read. `sums.rs` makes every answer from the facts of many games and the set of accounts the reader may see.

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

### Axes

An axis reads one game as a place between two marks (`style.rs`) with a weight, 1 for a game that gave plenty of chances. A value is the weighted mean over the games, mixed with four games' worth of the middle, so few games stay near it; `sure` falls with the spread between games. An axis shows from five games that say something. The middle is where bots of the usual level play at tables of four.

An axis stands only while bots prove it: two seats of a bot with a habit against two of one without play the same deals. `cargo run --release -p mtg-stats --example style_axes -- 48` prints the table; the test `axes::` plays eighty for `focus` and eight games of each pair.

| Axis | Reading | Bots compared | Apart, in standard errors | Halves of 20 games on one side |
| --- | --- | --- | --- | --- |
| `attack` | Creatures sent, of those that could attack | Half stays home, everything goes | 28.7 | 8 of 8 |
| `pace` | The own turn the average point of damage falls on | Creatures for 5 to 7 mana, for 1 to 3 | 7.1 | 8 of 8 |
| `focus` | Attacks beyond an even split, of the most there could be | Knob `spread` at 30, at -30 | 3.3 to 4.7 over four sets of deals, 8.5 and 10.3 over 250 games | 22 of 27 |
| `answers` | Counterspells and removal, of these and creature and planeswalker spells | Creature deck, control decks | 36.1 | 8 of 8 |
| `size` | Combat damage per hit, as a logarithm | Small creatures, big ones of the same cost | 38.4 | 8 of 8 |

`pace`, `answers` and `size` follow the deck as much as its player, and `focus` rises with many small attackers. Whether a player spends or saves mana is no axis: bots that skip every other round land on the same side in only 5 of 8 halves of 20 games, by idle lands as by mana spent per land.

### Cost

A Commander game of four bots (9,000 to 16,000 events) takes 5 to 7 ms to lay out and 1 to 2 ms to fold, 6 to 13 ms with its JSON decoded, and leaves 5 to 7 KB of facts (`--example fold_cost`). With 1,000 games of three circle members an unoptimised server answers `/players` in about 75 ms, `/players/{name}` in 70 to 120 ms and `/between` in about 35 ms, with 0.6, 2.1 and 0.8 KB zipped (`cargo test -p mtg-server --test it pg_stats::bench -- --ignored --nocapture`).

