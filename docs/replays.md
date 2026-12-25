# Replays

How a finished game is kept so that it can always be watched again, and what a replay offers.

## A film, not a re-enactment

- A replay built from the recipe and the log needs the cards and the rules of the day the game was played: one corrected card in a deck changes its fingerprint and the game is refused. A film needs neither: it holds the steps as the seats saw them.
- When a recorded game ends, the server that played it projects every step for each seat and for the table without hands (`replay::cut`, `StepProjector`) and stores the pages compressed with the game. A replay is read from there; the engine, the cards and the drafts are not asked.
- The work runs behind the end of the game on the threads of replays, never on those of games. A server that stops before a film is whole makes it after the next start.

| Part | Holds |
| --- | --- |
| `game_films` | one row per game: format, source, number of steps, the head |
| `game_film_pages` | one row per game, viewer and page: the steps of that page, compressed |

## Formats

- A film carries the number of its format. The wire types of a step (`EventBatch` and all it reaches) change with the game, so a stored page is brought up one format at a time by a pure function over its JSON before it is served.
- One small film of every format is a fixture. A test serves each through today's types and folds it to its end; another fails when the types of a step change without a new format or an entry that says why old pages still read.
- An event a client does not know is shown as its words and changes nothing else.

## Games without a film

- A finished game without a film is folded once under the cards of today: events are facts, so the deck's fingerprint is not asked. Its film is stored with the source `Rebuilt` and says so on the page.
- Where a log no longer folds, the film ends at the last step that does and says why. A game of which nothing folds has no replay and its row in My games offers none.

## The head

`GET /api/games/{id}/replay/head` answers a `ReplayHead`: the names, the result, the number of steps, where each turn begins, each seat's life where it changed, the moments and the source. Steps have the same numbers for every viewer.

## Moments

- A moment is a stretch of steps worth seeing again: what it was (`MomentKind`), whose, against whom, how much and by which card. The words are the client's.
- Moments are found in the log by the same reading that fills the stats (`mtg-stats`), weighed, and at most twelve are kept; the end of the game is always one.
- A moment teases a way to play, never a person ([player-stats.md](player-stats.md)).

## Watching

- The slider shows turns, life and moments. A press on a turn or a moment goes there; "Highlights" plays the moments alone.
- The address holds the step and the seat, so a link opens at that point for anyone who may see the replay.
