-- Whether an account's seats skip the stops with nothing new to do.
ALTER TABLE user_prefs
    ADD COLUMN skip_idle boolean NOT NULL DEFAULT false;
