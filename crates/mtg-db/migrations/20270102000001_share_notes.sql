-- The week whose invitation to check cards an account put away: its name as the share says it, the Monday it began. One
-- row per account, so a later week takes its place. `user_id` has no foreign key, as in `read_passes`: deleting an
-- account deletes its row as well.
CREATE TABLE share_away (
    user_id uuid NOT NULL PRIMARY KEY,
    week    date NOT NULL
);
COMMENT ON TABLE share_away IS 'The last week whose invitation to check cards an account put away, on every device.';

-- What puzzled a reader who left a draft to another one, for that reader.
ALTER TABLE read_passes
    ADD COLUMN note text CHECK (char_length(note) BETWEEN 1 AND 280);
COMMENT ON COLUMN read_passes.note IS 'What the reader could not decide, shown without a name to who reads the draft next; NULL when not said.';
