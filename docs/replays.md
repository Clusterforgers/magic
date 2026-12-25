# Replays

How a finished game is kept so that it can always be watched again, and what a replay offers.

## A film, not a re-enactment

- A replay built from the recipe and the log needs the cards and the rules of the day the game was played: one corrected card in a deck changes its fingerprint and the game is refused. A film needs neither: it holds the steps as the seats saw them.
- When a recorded game ends, the server that played it projects every step for each seat and for the table without hands (`replay::cut`, `StepProjector`) and stores the pages compressed with the game. A replay is read from there; the engine, the cards and the drafts are not asked.
- The work runs behind the end of the game (`Films::ended`, told by the `Recorder`) on a thread of its own, never on those of games, one film at a time. The film of a median game takes 0.1 s, nine of ten take under 1 s and the longest known (35,000 events, four seats) half a minute. While films are made without a pause on the four cores four tables play on as fast as they can, a median move takes 6 ms instead of 4 ms. The two halves are `films/reading.rs` (how far the log folds, the turns, each life) and `films/shoot.rs` (the pages). A server that stops before a film is whole makes it after the next start.
- Whoever asks for a film that is still being made waits for the page alone, not for the film, and however many ask, it is made once (`Making`).

| Part | Holds |
| --- | --- |
| `game_films` | one row per game: format, source, number of steps, the head |
| `game_film_pages` | one row per game, viewer and page: the JSON of `PAGE_STEPS` (50) steps, compressed (zlib); viewer n of an n-seat game is the table without hands |

## Formats

- A film carries the number of its format. The wire types of a step (`EventBatch` and all it reaches) change with the game, so a stored page is brought up one format at a time by a pure function over its JSON before it is served.
- One small film of every format is a fixture. A test serves each through today's types and folds it to its end; another fails when the types of a step change without a new format or an entry that says why old pages still read.
- An event a client does not know is shown as its words and changes nothing else.

How to change a type a step is made of:

1. Run `MTG_UPDATE_FILM_TYPES=1 cargo test -p mtg-protocol film_types::`. It adds the change to `crates/mtg-protocol/tests/fixtures/films/types.txt`. An optional field, a new variant and a new type get their reason by themselves, and that is all there is to do.
2. A line that ends in `# ?` (a field gone, renamed, required or of another type) needs one of two things: the reason why a page stored before still reads, in place of the `?`, or a new format.
3. A new format: raise `FILM_FORMAT`, add the `Upgrade` from the format before (`crates/mtg-protocol/src/film.rs`), then run step 1 and `MTG_UPDATE_FILM=1 cargo test -p mtg-server --lib films::`, which writes `format-<n>.json.gz` once. The films of older formats are never written again: they stand for what servers stored.

## Games without a film

- A finished game without a film is folded once, when somebody first asks or by the job that runs after a start (newest first, one at a time, only while nobody plays: `Registry::spawn_filmer`). Events are facts, so the deck's fingerprint is not asked. The drafts the recipe pins are used while they are stored, today's cards else.
- The film's source is `Recorded` when the cards are the very ones of the game and every event folds, else `Rebuilt`; a `Rebuilt` replay says so on the page.
- Under other cards a log may name an ability a card no longer has. An event that only explains how the table got there (priority, what waits on the stack, what is resolved, which effects hold: `reading::explains`) is left out when it does not fold; the cards, lives and counters it moved are events of their own.
- Where any other event no longer folds, the film ends at the last whole step before it and `cut_short` says so. A game of which nothing folds is kept with 0 steps: it has no replay, and its row in My games offers none (`MyGame.replay`).

## The head

`GET /api/games/{id}/replay/head` answers a `ReplayHead`: the names, the result, the number of steps, where each turn begins, each seat's life where it changed, the moments and the source. Steps have the same numbers for every viewer. `GET /api/games/{id}/replay?seat=table` reads the pages without hands.

## Moments

- A moment is a stretch of steps worth seeing again: what it was (`MomentKind`), whose, against whom, how much, by which card and which card it happened to. The words are the client's.
- Moments are found in the log by the same reading that fills the stats (`mtg_stats::facts_and_moments`; `moments` alone for a game whose stats are known), weighed, and at most eight are kept, no kind crowding out the others; the end of the game is always one. `films/moments.rs` is the one place a film asks for them.
- State-based actions fall into the step after the damage, so a player knocked out and a board swept are told with the blow or the spell of the step before.
- `cargo run -p mtg-stats --example moments` prints the moments of bot games of every kind of table, to weigh the kinds by.
- A moment teases a way to play, never a person ([player-stats.md](player-stats.md)).

## Watching

- Under the table stands the time line: the turns as bands in their players' colours, every life as a thin line, the moments as marks, one slider over all of it. A phone has it on top of its controls.
- Beside the "Highlights" button stand the moments as sentences ("Bo's Craterhoof hits for 47", "Cy lives at 1") in the order they happened. A press plays one from a step before it began and stops on what happened.
- "Highlights" plays the moments alone, one after the other: 1.6 s to find one's way after a jump, 1.1 s a step, 3.2 s on what happened; moments that touch play as one, and the last one ends it. The speed (½ to 4) divides these as it does the 0.9 s of a plain step.
- A pinned card's preview goes to the next step in which the card does something: the next line of the log that names it, taps and mana left out.
- The keys of all of it are in the help of the table.
- The end screen offers the three strongest moments of the game, without the end itself where there are others; a record of the stats opens the moment that made it.
- The replay stays the real table. Without a head (an older server) the time line reads turns and lives from the steps and there are no moments.

### Links

`/replay/<game>` takes `step` (from 1), `seat`, `play` (`moment`: the moment that ends at the step plays; `highlights`) and, for who knows no step, `moment` (a `MomentKind`) with `by` (a name). The address follows the viewer once they stand still. A link opened without a session leads through signing in and back.

### What others do well

| Seen at                  | Taken over                                                                                                                  |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------- |
| chess.com's review       | names a few key moments in words, so nobody has to search: the row of sentences                                             |
| lichess' analysis        | one graph of who stands how, a press on it goes there, arrow keys walk: the life lines and the keys                         |
| HSReplay                 | turns as the unit, coloured by player, and a link that opens at a turn: the bands and the address                           |
| Rocket League, Overwatch | goals marked on the bar; a jump lands before the event, not on it; highlights are short and stop: the marks and the lead-in |
| YouTube                  | chapters on the bar, "copy link at this time", J/K/L beside the mouse: the link beside each moment, the speeds              |
