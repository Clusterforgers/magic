-- The games whose table a game goes on from, so everybody who presses Play again meets at one table (docs/server.md).
ALTER TABLE games ADD COLUMN follows uuid[] NOT NULL DEFAULT '{}';
