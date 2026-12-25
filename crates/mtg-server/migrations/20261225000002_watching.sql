-- Who sees whose hand while a game is watched (docs/watching.md).

-- "Spectators see my hand": what a new game starts with for the account.
ALTER TABLE users ADD COLUMN show_hand bool NOT NULL DEFAULT true;

-- Whether the seat keeps its hand from spectators in this game; none until its player or its account has said so.
ALTER TABLE seats ADD COLUMN hides_hand bool;

-- The accounts that took a seat of a game or opened its link, whether or not they still hold it: they watch that game
-- from the table's side only.
CREATE TABLE game_holders (
    game_id uuid NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (game_id, user_id)
);

INSERT INTO game_holders (game_id, user_id)
SELECT s.game_id, s.user_id
FROM seats s JOIN games g ON g.id = s.game_id
WHERE s.user_id IS NOT NULL AND g.status IN ('lobby', 'running');
