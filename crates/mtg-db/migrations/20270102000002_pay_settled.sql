-- Whether an account's payments are made for it where nothing its seat holds needs the mana.
ALTER TABLE user_prefs
    ADD COLUMN pay_settled boolean NOT NULL DEFAULT false;
