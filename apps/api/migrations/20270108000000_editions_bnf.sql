-- Data from the BnF: the `bnf` source and the day it was retrieved, whatever
-- the source. Expand only, and nothing writes either yet: the release that
-- does comes after one that reads both.
--
-- NOT VALID here, next to the old CHECK, and validated by the next migration
-- in its own transaction, which drops the old one.
ALTER TABLE editions
    ADD COLUMN bnf_retrieved_on date;
ALTER TABLE editions
    ADD CONSTRAINT editions_source_values
    CHECK (source IN ('open_library', 'google', 'manual', 'bnf')) NOT VALID;
