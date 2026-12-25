-- What the rules of a card (a compiled row or a draft) read back as against its printed text, by the version of the
-- code that read it and a digest of the rules and the printed card: the clauses worded otherwise, as JSON. `seq` lets a
-- server read only what was added since it last looked.
CREATE TABLE read_backs (
    version TEXT NOT NULL,
    key TEXT NOT NULL,
    differs TEXT NOT NULL,
    seq BIGINT GENERATED ALWAYS AS IDENTITY,
    made_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (version, key)
);
