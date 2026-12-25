-- The film of a finished game (`docs/replays.md`): every step as each seat saw it, so a replay needs neither the cards nor
-- the rules of the day. A row can be dropped at any time; the server then makes the film again from the game's log.
--
-- `format`: the number of the format its pages and head are written in (`films::format`).
-- `source`: `recorded` when it was made under the cards the game was played with, `rebuilt` under those of a later day.
-- `steps`: how many steps it has; 0 when nothing of the log folds, and the game then has no replay.
-- `head`: where its turns begin, each seat's life and its moments.
-- `detail`: where and why the log stopped folding, for the operator.
CREATE TABLE game_films (
    game_id uuid        PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    format  int4        NOT NULL CHECK (format > 0),
    source  text        NOT NULL CHECK (source IN ('recorded', 'rebuilt')),
    steps   int4        NOT NULL CHECK (steps >= 0),
    head    jsonb,
    detail  text,
    made_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((head IS NULL) = (steps = 0))
);

-- The steps of one page as one viewer saw them: a JSON array, compressed. `viewer` is a seat, or the number of seats for
-- the table without hands.
CREATE TABLE game_film_pages (
    game_id uuid  NOT NULL REFERENCES game_films (game_id) ON DELETE CASCADE,
    viewer  int4  NOT NULL CHECK (viewer >= 0),
    page    int4  NOT NULL CHECK (page >= 0),
    steps   bytea NOT NULL,
    PRIMARY KEY (game_id, viewer, page)
);

-- The pages are compressed already.
ALTER TABLE game_film_pages ALTER COLUMN steps SET STORAGE EXTERNAL;
