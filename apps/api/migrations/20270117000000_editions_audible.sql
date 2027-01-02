-- The `audible` source, for an Edition brought in from an Audible export.
-- Expand only, and nothing writes it yet: the release that does comes after
-- one that reads it.
--
-- NOT VALID here, next to the old CHECK, and validated by the next migration
-- in its own transaction, which drops the old one.
ALTER TABLE editions
    ADD CONSTRAINT editions_source_values
    CHECK (source IN ('open_library', 'google', 'manual', 'bnf', 'audible')) NOT VALID;
