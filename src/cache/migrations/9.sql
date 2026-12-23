-- What `at_uid` holds under, as its `COPYUID` said:
-- docs/adr/0012-delete-and-undo.md.
ALTER TABLE moved ADD COLUMN at_uid_validity INTEGER;
UPDATE moved SET at_uid_validity = (
    SELECT uid_validity FROM mailbox b
    WHERE b.account = moved.account
        AND b.name = CASE WHEN at_away THEN away ELSE mailbox END
);
