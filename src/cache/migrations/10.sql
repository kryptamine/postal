-- `\Flagged`. CONDSTORE tells only of flags changed since, so each Folder
-- forgets where it was, and its next resync reads the stars set before.
ALTER TABLE message ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
ALTER TABLE thread_message ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
ALTER TABLE moved ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
UPDATE mailbox SET highest_modseq = NULL;
