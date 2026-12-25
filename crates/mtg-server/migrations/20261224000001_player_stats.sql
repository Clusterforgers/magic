-- What a finished game says about its players (`mtg-stats`), derived from its log. Nothing here is a source: a row can be
-- dropped at any time and is counted again.
--
-- `version`: the definitions it was counted with (`FACTS_VERSION`); a row of any other version is counted again.
-- `failure`: why the game could not be counted, for the operator; it has no other facts then and is tried again by the
-- next start of the server.
CREATE TABLE game_facts (
    game_id uuid   PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    version int4   NOT NULL,
    kind    text   CHECK (kind IN ('people', 'bots', 'delves')),
    turns   int4   NOT NULL DEFAULT 0,
    skipped int4   NOT NULL DEFAULT 0,
    teams   int4[],
    failure text,
    CHECK ((kind IS NULL) = (failure IS NOT NULL))
);

-- One seat's facts. `deck` is the name of its deck, `deck_public` whether anybody may read that name.
CREATE TABLE seat_facts (
    game_id     uuid  NOT NULL REFERENCES game_facts (game_id) ON DELETE CASCADE,
    seat        int4  NOT NULL,
    bot         bool  NOT NULL,
    deck        text,
    deck_public bool  NOT NULL,
    facts       jsonb NOT NULL,
    PRIMARY KEY (game_id, seat)
);

-- "Show my stats to people I have played with".
ALTER TABLE users ADD COLUMN show_stats bool NOT NULL DEFAULT true;
