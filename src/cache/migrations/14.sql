-- Labels put on and taken off that the server has yet to take, by the
-- Message's `X-GM-MSGID`:
-- docs/adr/0049-gmail-labels-by-x-gm-labels-through-all-mail.md.
CREATE TABLE label_change (
    account TEXT NOT NULL,
    key INTEGER NOT NULL,
    -- The Label's Folder, as the server names it.
    mailbox TEXT NOT NULL,
    added INTEGER NOT NULL,
    PRIMARY KEY (account, key, mailbox)
) WITHOUT ROWID;
-- Whether the row left its Folder with the Folder's Label: its
-- `label_change` tells the server, and no move does.
ALTER TABLE moved ADD COLUMN by_label INTEGER NOT NULL DEFAULT 0;
