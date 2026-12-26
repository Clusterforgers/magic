-- The moments of the finished games by the account they belong to (docs/replays.md, Moments): the best ones stand on a
-- player's page. Derived from the head of the game's film and gone with it.
CREATE TABLE game_moments (
    game_id uuid  NOT NULL REFERENCES game_films (game_id) ON DELETE CASCADE,
    -- Its place in the film's head.
    place   int4  NOT NULL CHECK (place >= 0),
    user_id uuid  NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- How much it is worth beside the moments of other games.
    weight  int4  NOT NULL,
    moment  jsonb NOT NULL,
    PRIMARY KEY (game_id, place)
);
CREATE INDEX game_moments_best ON game_moments (user_id, weight DESC, game_id);

-- Whether the moments of a film stand in the table above; a server lists the ones that do not after it starts.
ALTER TABLE game_films ADD COLUMN listed boolean NOT NULL DEFAULT false;
CREATE INDEX game_films_unlisted ON game_films (game_id) WHERE NOT listed;
