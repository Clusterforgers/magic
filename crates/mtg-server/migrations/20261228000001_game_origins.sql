-- Where a game played on from a replay comes from (docs/replays.md, Play on). A game with a row here counts nowhere.
CREATE TABLE game_origins (
    game_id   uuid PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    -- The game whose replay it was; the row stays when that game goes.
    from_game uuid NOT NULL,
    -- The step of the replay and the turn of the table it begins at, and how many events of the old log lead there.
    step      int  NOT NULL CHECK (step >= 0),
    turn      int  NOT NULL CHECK (turn >= 0),
    events    int  NOT NULL CHECK (events > 0),
    -- The seat that opened it, which hosts the table.
    host      int  NOT NULL CHECK (host >= 0)
);
