-- The Labels of a Gmail Message, once for every copy of it:
-- docs/adr/0049-gmail-labels-by-x-gm-labels-through-all-mail.md.
CREATE TABLE label (
    account TEXT NOT NULL,
    -- The Message's `X-GM-MSGID`, as its body key is.
    key INTEGER NOT NULL,
    -- Decoded from modified UTF-7; nested ones in full.
    name TEXT NOT NULL,
    PRIMARY KEY (account, key, name)
) WITHOUT ROWID;
