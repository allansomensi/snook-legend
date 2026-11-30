-- What each account last played on (the hello's client): the platform
-- (windows, macos, linux, android), how the game was installed
-- (microsoft_store, msi, archive, flatpak, google_play, apk, development),
-- its version and processor, and when. The staff's portal counts the
-- players of each; players never see it. Empty and 0: not known yet (the
-- account has only played with games older than this migration).
ALTER TABLE users ADD COLUMN last_platform TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN last_channel TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN last_client_version TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN last_client_arch TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN last_client_at BIGINT NOT NULL DEFAULT 0;
CREATE INDEX users_last_client_at ON users (last_client_at);
