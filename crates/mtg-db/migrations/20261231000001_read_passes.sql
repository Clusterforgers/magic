-- The drafts an account looked at and left to another reader ("Not sure"): no verdict, so the draft waits on, but the
-- account's share does not bring it again. `user_id` has no foreign key, as in `card_reads`: deleting an account
-- deletes its passes as well.
CREATE TABLE read_passes (
    user_id   uuid        NOT NULL,
    oracle_id uuid        NOT NULL,
    read_hash text        NOT NULL,
    passed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, oracle_id, read_hash),
    FOREIGN KEY (oracle_id, read_hash) REFERENCES card_drafts (oracle_id, read_hash) ON DELETE CASCADE
);
COMMENT ON TABLE read_passes IS 'Drafts an account left to another reader without a verdict; `ReadRepo::pass` adds them.';

-- Who read what since a time, which the shares of the readers are counted from.
CREATE INDEX card_reads_time_idx ON card_reads (created_at);
