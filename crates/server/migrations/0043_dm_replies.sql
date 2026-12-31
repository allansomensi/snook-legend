-- A private message may answer another of its conversation: which one, who
-- wrote it and its first words, kept with the answer (the oldest messages
-- of a conversation go as new ones come, the words quoted stay).
ALTER TABLE direct_messages
    ADD COLUMN reply_to BIGINT,
    ADD COLUMN reply_from BIGINT,
    ADD COLUMN reply_text TEXT;
