-- When the Guild's next random Song is due; the timer picks it, and claims it
-- by swapping it for the one after. Nullable: the previous release, which never
-- writes it, keeps working.
ALTER TABLE guilds ADD COLUMN next_song_at TIMESTAMPTZ;
