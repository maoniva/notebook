CREATE TABLE unsynced_changes_before AS SELECT * FROM unsynced_changes;
DROP TABLE unsynced_changes;
CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 4),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;
INSERT INTO unsynced_changes (content_kind, id, change_number)
    SELECT content_kind, id, change_number FROM unsynced_changes_before;
DROP TABLE unsynced_changes_before;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);

CREATE TABLE ignored_words (
    word TEXT PRIMARY KEY CHECK (word <> '')
) STRICT, WITHOUT ROWID;

CREATE TRIGGER ignored_word_change_queued_on_insert AFTER INSERT ON ignored_words BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (4, zeroblob(16), (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
