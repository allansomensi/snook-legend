-- Three stars in a drill only for a perfect session: the seven
-- drills that gave them for less (bank, thin, combo, carom and long_draw
-- at 4 of 5; cross and double_bank at 3 of 5) now ask for 5. The best
-- scores stay; a challenge rating kept from them loses the star (and its
-- hundred points) each of those drills no longer brings.
UPDATE challenge_ratings c
SET rating = GREATEST(c.rating - 100 * d.lost, 0),
    stars  = GREATEST(c.stars - d.lost, 0)
FROM (
    SELECT user_id, COUNT(*)::INT AS lost
    FROM drill_scores
    WHERE (code IN ('bank', 'thin', 'combo', 'carom', 'long_draw') AND best = 4)
       OR (code IN ('cross', 'double_bank') AND best IN (3, 4))
    GROUP BY user_id
) d
WHERE c.user_id = d.user_id;
