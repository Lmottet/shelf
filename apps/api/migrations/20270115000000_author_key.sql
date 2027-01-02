-- What two Author names have in common when they are one: the match key without
-- spaces and full stops, as "J.K." and "J. K." differ by. Matching a name and
-- listing duplicates both read it here. Stores nothing.
CREATE FUNCTION author_key(match_key text) RETURNS text
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    RETURN regexp_replace(match_key, '[ .]', '', 'g');
