-- An Edition brought in from Audible says so in `source`, where it used to be a
-- manual one with an ASIN. The release before this reads `audible`.
--
-- A manual audio Edition that an import only matched looks the same in the
-- data. The maintainer chose to call all of them `audible` (2027-01-02): none
-- was shown as typed by hand before, so nothing changes on screen.
UPDATE editions SET source = 'audible' WHERE source = 'manual' AND asin IS NOT NULL;
