-- The lounge's chat, kept (0.14.5): an update of the server restarts it,
-- and the chat no longer starts empty after one. A row per line, as the
-- lounge last had it; ids come from the server's clock, so the lines of
-- two servers at once (the old one draining, the new one starting) never
-- share one.
CREATE TABLE lounge_chat (
    id        BIGINT  PRIMARY KEY,
    -- The line as players get it (JSON, `snook_legend_proto::ChatLine`).
    line      TEXT    NOT NULL,
    -- Who wrote it (hidden from who blocked them); NULL: the game's own.
    author_id BIGINT  REFERENCES users (id) ON DELETE SET NULL,
    -- 'author' or 'admin': deleted, shown as such (the text kept for
    -- reports).
    deleted   TEXT,
    -- Taken away without a trace (or the chat cleared).
    removed   BOOLEAN NOT NULL DEFAULT FALSE,
    -- A poll's votes (JSON: [[account, option], ...]).
    votes     TEXT,
    -- Pinned at the top of the chat.
    pinned    BOOLEAN NOT NULL DEFAULT FALSE,
    at        BIGINT  NOT NULL
);
CREATE INDEX lounge_chat_at ON lounge_chat (at);
