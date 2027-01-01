-- `label:` finds the Messages of a Label by its name:
-- docs/adr/0031-the-query-takes-operators.md.
CREATE INDEX label_by_name ON label (name, account, key);
