-- Outside Gmail a body key left out the Folder, so two Folders under one
-- UIDVALIDITY shared a body: docs/adr/0005-body-cache-key.md. Each Message
-- of a shared key gets one of its own, and its body is fetched again.
CREATE TEMP TABLE keyed AS
    SELECT account, mailbox, body_key FROM message WHERE thread IS NULL
    UNION
    SELECT account, mailbox, body_key FROM moved WHERE thread IS NULL;
CREATE TEMP TABLE rekeyed AS
    SELECT account, mailbox, body_key, random() AS fresh FROM keyed
    WHERE (account, body_key) IN
        (SELECT account, body_key FROM keyed GROUP BY account, body_key HAVING count(*) > 1);
CREATE INDEX temp.rekeyed_by_key ON rekeyed (account, body_key, mailbox);
DELETE FROM body WHERE (account, key) IN (SELECT account, body_key FROM rekeyed);
UPDATE message SET body_key = r.fresh FROM rekeyed r
    WHERE r.account = message.account AND r.mailbox = message.mailbox
        AND r.body_key = message.body_key AND message.thread IS NULL;
UPDATE moved SET body_key = r.fresh FROM rekeyed r
    WHERE r.account = moved.account AND r.mailbox = moved.mailbox
        AND r.body_key = moved.body_key AND moved.thread IS NULL;
DROP TABLE temp.rekeyed;
DROP TABLE temp.keyed;
