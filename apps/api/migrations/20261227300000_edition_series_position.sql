-- The Editions at one Series position: the same tome.
CREATE INDEX edition_series_position_idx ON edition_series (series_id, position_hundredths)
    WHERE position_hundredths IS NOT NULL;
