-- Apart from the expand step, so that validating holds no lock that blocks writes.
ALTER TABLE meetings VALIDATE CONSTRAINT meetings_club_id_fkey;
ALTER TABLE guilds VALIDATE CONSTRAINT guilds_book_club_id_fkey;
