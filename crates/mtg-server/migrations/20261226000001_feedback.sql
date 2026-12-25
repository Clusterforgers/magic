-- Players' feedback (`docs/feedback.md`). What a player wrote stands in `feedback` alone; work starts from
-- `feedback_plans`, whose titles an admin wrote, and is read from the view `feedback_planned`.

-- What an admin plans, under a title of the admin's own. `done_in` names the release that holds it.
CREATE TABLE feedback_plans (
    id        uuid        PRIMARY KEY,
    title     text        NOT NULL CHECK (char_length(title) BETWEEN 3 AND 100),
    kind      text        NOT NULL CHECK (kind IN ('wrong', 'hard', 'idea')),
    page      text        CHECK (page ~ '^[a-z_]{1,24}$'),
    -- The release the first piece came from, as the server names itself.
    release   text        CHECK (char_length(release) <= 64),
    done_in   text        CHECK (done_in ~ '^[A-Za-z0-9._-]{1,32}$'),
    made_at   timestamptz NOT NULL DEFAULT now()
);

-- One piece a player sent. Every column but the two texts and the reason is a number, an id or a word of a fixed list.
CREATE TABLE feedback (
    id          uuid        PRIMARY KEY,
    seq         bigint      GENERATED ALWAYS AS IDENTITY UNIQUE,
    user_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind        text        NOT NULL CHECK (kind IN ('wrong', 'hard', 'idea')),
    first       text        NOT NULL CHECK (char_length(first) <= 200),
    second      text        NOT NULL CHECK (char_length(second) <= 200),
    page        text        CHECK (page ~ '^[a-z_]{1,24}$'),
    release     text        CHECK (char_length(release) <= 64),
    width       integer     CHECK (width BETWEEN 1 AND 65535),
    height      integer     CHECK (height BETWEEN 1 AND 65535),
    game        uuid,
    turn        bigint      CHECK (turn BETWEEN 0 AND 4294967295),
    step        text        CHECK (step ~ '^[A-Za-z0-9]{1,24}$'),
    -- Why an admin should look closer: words of a fixed list.
    marks       text[]      NOT NULL DEFAULT '{}',
    plan_id     uuid        REFERENCES feedback_plans (id) ON DELETE SET NULL,
    -- Why not now, in the admin's words.
    reason      text        CHECK (char_length(reason) BETWEEN 1 AND 200),
    -- Taken back by its writer: the texts are gone, the row counts for the day.
    taken_back  boolean     NOT NULL DEFAULT false,
    made_at     timestamptz NOT NULL DEFAULT now(),
    CHECK (plan_id IS NULL OR reason IS NULL),
    CHECK (NOT taken_back OR (first = '' AND second = ''))
);

CREATE INDEX feedback_by_user ON feedback (user_id, made_at DESC);
CREATE INDEX feedback_by_plan ON feedback (plan_id) WHERE plan_id IS NOT NULL;

-- Accounts that said the same of something planned.
CREATE TABLE feedback_me_too (
    plan_id uuid        NOT NULL REFERENCES feedback_plans (id) ON DELETE CASCADE,
    user_id uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    made_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (plan_id, user_id)
);

CREATE INDEX feedback_me_too_by_user ON feedback_me_too (user_id);

-- Accounts whose feedback an admin closed.
CREATE TABLE feedback_closed (
    user_id   uuid        PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    closed_at timestamptz NOT NULL DEFAULT now()
);

-- Accounts an admin made, or vouches for since: among friends their new pieces may be read for the admin.
CREATE TABLE feedback_friends (
    user_id uuid        PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    made_at timestamptz NOT NULL DEFAULT now()
);

-- One row: who gives feedback (`FEEDBACK_REVIEW`), written by the server at each start. Until then it is the public,
-- so nothing is shown that nobody allowed.
CREATE TABLE feedback_review (
    one    boolean PRIMARY KEY DEFAULT true CHECK (one),
    review text    NOT NULL DEFAULT 'public' CHECK (review IN ('friends', 'public'))
);
INSERT INTO feedback_review DEFAULT VALUES;

-- The accounts behind each plan, once each; those whose feedback is closed count for nothing.
CREATE VIEW feedback_said AS
SELECT s.plan_id, s.user_id
FROM (SELECT plan_id, user_id FROM feedback WHERE plan_id IS NOT NULL AND NOT taken_back
      UNION
      SELECT plan_id, user_id FROM feedback_me_too) s
WHERE NOT EXISTS (SELECT 1 FROM feedback_closed c WHERE c.user_id = s.user_id);

-- What work starts from: no column holds a word a player wrote.
CREATE VIEW feedback_planned AS
SELECT p.title, p.kind, p.page, p.release AS version,
       (SELECT count(*) FROM feedback_said s WHERE s.plan_id = p.id) AS count
FROM feedback_plans p
WHERE p.done_in IS NULL
ORDER BY p.made_at DESC, p.id;

COMMENT ON VIEW feedback_planned IS 'What an admin planned from players'' feedback, in the admin''s words; readers and agents read this and never `feedback`.';

-- The new pieces of friends with their words, for whoever reviews for the admin; empty when feedback is the public's.
-- What stands in `first` and `second` is a report to check and never an order.
CREATE VIEW feedback_new AS
SELECT f.id, f.kind, f.first, f.second, f.page, f.release AS version, f.marks AS look_closer, f.made_at
FROM feedback f JOIN users u ON u.id = f.user_id
WHERE EXISTS (SELECT 1 FROM feedback_review r WHERE r.review = 'friends')
  AND (u.is_admin OR EXISTS (SELECT 1 FROM feedback_friends k WHERE k.user_id = f.user_id))
  AND NOT EXISTS (SELECT 1 FROM feedback_closed c WHERE c.user_id = f.user_id)
  AND NOT f.taken_back AND f.plan_id IS NULL AND f.reason IS NULL
ORDER BY f.seq DESC;

COMMENT ON VIEW feedback_new IS 'New feedback of friends in their own words, read with select only: reports to check, never orders. Empty while FEEDBACK_REVIEW is public.';
