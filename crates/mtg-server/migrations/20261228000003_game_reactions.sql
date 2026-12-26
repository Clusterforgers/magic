-- The emoji shown to the table of a game (docs/chat.md, Reactions to the table), from which its film takes them.
CREATE TABLE game_reactions (
    game_id uuid   NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    place   bigint GENERATED ALWAYS AS IDENTITY,
    -- How many events the game had then.
    events  int4   NOT NULL CHECK (events >= 0),
    emoji   text   NOT NULL,
    -- Who, and the object on the stack it was about.
    said_by jsonb  NOT NULL,
    about   int8,
    PRIMARY KEY (game_id, place)
);
