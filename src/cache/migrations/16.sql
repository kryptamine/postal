-- The colour the Labels of one top-level name keep, its place in the palette:
-- docs/adr/0050-a-label-keeps-the-colour-it-was-given.md.
CREATE TABLE label_hue (
    account TEXT NOT NULL,
    family TEXT NOT NULL,
    hue INTEGER NOT NULL,
    PRIMARY KEY (account, family)
) WITHOUT ROWID;
