-- How far the Labels of an Account's All Mail are known. None for a Cache
-- from before, so the sync reads the Labels of every Message first:
-- docs/adr/0049-gmail-labels-by-x-gm-labels-through-all-mail.md.
CREATE TABLE label_sync (
    account TEXT PRIMARY KEY,
    mailbox TEXT NOT NULL,
    uid_validity INTEGER NOT NULL,
    -- Changes are asked for since this mod-sequence.
    modseq INTEGER NOT NULL,
    -- Labels below this UID are still to read; NULL once none are.
    below INTEGER
) WITHOUT ROWID;
