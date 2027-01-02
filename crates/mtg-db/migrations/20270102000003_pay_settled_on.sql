-- A payment nothing else needs the mana of is made for every account unless it turns that off.
ALTER TABLE user_prefs
    ALTER COLUMN pay_settled SET DEFAULT true;
UPDATE user_prefs
SET pay_settled = true;
