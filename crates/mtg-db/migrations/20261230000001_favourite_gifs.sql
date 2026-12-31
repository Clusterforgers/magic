-- GIFs an account marked as favourites: one row per account and name at the service. A row holds the name, the title,
-- the addresses and the size of the picture, never the picture, which the service forbids to copy (docs/chat.md, GIFs).
-- The server's `users` table is its own, so `user_id` has no foreign key: deleting an account deletes its favourites.
CREATE TABLE favourite_gifs (
    user_id    uuid        NOT NULL,
    gif_id     text        NOT NULL CHECK (char_length(gif_id) BETWEEN 1 AND 300),
    title      text        NOT NULL CHECK (char_length(title) <= 300),
    url        text        NOT NULL CHECK (char_length(url) BETWEEN 1 AND 300),
    small_url  text        CHECK (char_length(small_url) BETWEEN 1 AND 300),
    width      integer     NOT NULL CHECK (width BETWEEN 1 AND 4096),
    height     integer     NOT NULL CHECK (height BETWEEN 1 AND 4096),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, gif_id)
);

COMMENT ON TABLE favourite_gifs IS 'GIFs an account keeps for the chat: where each picture lies, never the picture itself.';
COMMENT ON COLUMN favourite_gifs.user_id IS 'Id of the account in the server''s users table; every query names it.';
COMMENT ON COLUMN favourite_gifs.small_url IS 'Address of the small picture for a grid; NULL when the GIF was taken from a line of the chat.';
