-- What a host hands out to bring friends in, in clear, so the host finds it again in any tab and on any device while the
-- game is in its lobby. It stands apart from `games` and `seats`, whose rows are read for lists, replays and the admin
-- pages, so no such read can carry it along.
--
-- `code`: the join code. `seats` and `tokens`: the seats whose link was made with the game, each with its token.
-- Games in their lobby already have no row: only their digests are known.
CREATE TABLE game_invites (
    game_id uuid   PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    code    text   NOT NULL,
    seats   int4[] NOT NULL,
    tokens  text[] NOT NULL,
    CHECK (cardinality(seats) = cardinality(tokens))
);

-- Nobody can be invited once the lobby is over, however it ended, so nothing is kept in clear beyond it.
CREATE FUNCTION forget_game_invites() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM game_invites WHERE game_id = NEW.id;
    RETURN NULL;
END;
$$;

CREATE TRIGGER games_forget_invites AFTER UPDATE OF status ON games
    FOR EACH ROW WHEN (NEW.status <> 'lobby') EXECUTE FUNCTION forget_game_invites();
