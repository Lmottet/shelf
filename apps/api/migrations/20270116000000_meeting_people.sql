-- Who a Meeting is put to, with their Answer: everyone who answered, and every User of its Book
-- club who has not and is not Disabled. `going` is NULL for those who have not answered.
-- Lists, counts and notifications all read it. Nothing stored changes.
CREATE VIEW meeting_people AS
SELECT m.id AS meeting_id, u.id AS user_id, a.going, a.set_by_admin
FROM meetings m
CROSS JOIN users u
LEFT JOIN meeting_answers a ON a.meeting_id = m.id AND a.user_id = u.id
WHERE a.user_id IS NOT NULL
   OR (u.disabled_at IS NULL
       AND EXISTS (SELECT 1 FROM book_club_people p
                   WHERE p.club_id = m.club_id AND p.user_id = u.id));
