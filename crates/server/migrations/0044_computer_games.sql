-- Games against the computer the server counted (experience, coins and
-- missions): each rack once, and a few a day.
CREATE TABLE computer_games (
    user_id   BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    seed      BIGINT NOT NULL,
    day       BIGINT NOT NULL,
    played_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, seed)
);
CREATE INDEX computer_games_day ON computer_games (user_id, day);
