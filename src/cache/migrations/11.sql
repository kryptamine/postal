-- `size` is stored after `raw`: read from the row, it costs every page of
-- the body, and an eviction reads the size of each body cached.
DROP INDEX body_by_use;
CREATE INDEX body_by_use ON body (used, size);
