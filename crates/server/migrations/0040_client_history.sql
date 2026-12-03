-- 0.14.4: every game an account has signed in with, not only the last one
-- (0039's `users.last_*`, which stay as they are): a line per platform
-- (windows, macos, linux, android) and way of installing it
-- (microsoft_store, msi, archive, flatpak, google_play, apk, development),
-- with when it first and last signed in, how many times, and the version
-- and processor it had the last time. The staff's portal lists who plays
-- where and who plays in more than one place; players never see it. A game
-- that doesn't say its platform (before 0.14.0) has no line.
CREATE TABLE client_history (
    user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    platform   TEXT   NOT NULL,
    channel    TEXT   NOT NULL,
    first_seen BIGINT NOT NULL,
    last_seen  BIGINT NOT NULL,
    sign_ins   BIGINT NOT NULL DEFAULT 1,
    version    TEXT   NOT NULL DEFAULT '',
    arch       TEXT   NOT NULL DEFAULT '',
    PRIMARY KEY (user_id, platform, channel)
);
-- The list, most recently seen first.
CREATE INDEX client_history_last_seen ON client_history (last_seen);

-- What is known until now: each account's last game, once.
INSERT INTO client_history
    (user_id, platform, channel, first_seen, last_seen, sign_ins, version, arch)
SELECT id, last_platform, last_channel, last_client_at, last_client_at, 1,
       last_client_version, last_client_arch
FROM users
WHERE deleted_at IS NULL AND last_client_at > 0
  AND last_platform NOT IN ('', 'unknown');
