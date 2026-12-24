-- How long choices take, as sums only: no row names a player, a game or a card, or holds a time finer than its day.
CREATE TABLE choice_times (
    release text     NOT NULL CHECK (release ~ '^[A-Za-z0-9._+-]{1,32}$'),
    day     date     NOT NULL,
    kind    text     NOT NULL CHECK (kind ~ '^[a-z0-9-]{1,40}$'),
    device  text     NOT NULL CHECK (device IN ('phone', 'larger', 'unknown')),
    bucket  smallint NOT NULL CHECK (bucket BETWEEN 0 AND 11),
    count   bigint   NOT NULL CHECK (count > 0),
    PRIMARY KEY (release, day, kind, device, bucket)
);
COMMENT ON TABLE choice_times IS 'Answers of people per release, day, kind of choice, device class and time bucket.';

CREATE TABLE flow_times (
    release   text     NOT NULL CHECK (release ~ '^[A-Za-z0-9._+-]{1,32}$'),
    day       date     NOT NULL,
    questions smallint NOT NULL CHECK (questions BETWEEN 0 AND 10),
    bucket    smallint NOT NULL CHECK (bucket BETWEEN 0 AND 11),
    outcome   text     NOT NULL CHECK (outcome IN ('finished', 'cancelled', 'taken-back')),
    count     bigint   NOT NULL CHECK (count > 0),
    PRIMARY KEY (release, day, questions, bucket, outcome)
);
COMMENT ON TABLE flow_times IS 'Spells and abilities people announced, per release, day, number of questions (10 for more), time bucket and outcome.';
