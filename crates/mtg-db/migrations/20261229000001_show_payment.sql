-- Whether an account's seats are asked a payment that can be made in one way only.
ALTER TABLE user_prefs
    ADD COLUMN show_payment boolean NOT NULL DEFAULT false;
