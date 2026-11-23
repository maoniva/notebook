CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 2),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);

CREATE TABLE unsynced_change_numbers (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    next_change_number INTEGER NOT NULL DEFAULT 1
) STRICT;

INSERT INTO unsynced_change_numbers (only_row) VALUES (1);

CREATE TRIGGER notebook_change_queued_on_insert AFTER INSERT ON notebooks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (0, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER notebook_change_queued_on_update AFTER UPDATE OF name, created ON notebooks
    WHEN OLD.name IS NOT NEW.name OR OLD.created IS NOT NEW.created BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (0, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER notebook_change_queued_on_delete AFTER DELETE ON notebooks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (0, OLD.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER note_change_queued_on_insert AFTER INSERT ON notes BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (1, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER note_change_queued_on_update AFTER UPDATE OF notebook_row, created, modified, written, deleted ON notes
    WHEN OLD.notebook_row IS NOT NEW.notebook_row OR OLD.created IS NOT NEW.created OR OLD.modified IS NOT NEW.modified OR OLD.written IS NOT NEW.written OR OLD.deleted IS NOT NEW.deleted BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (1, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER note_change_queued_on_delete AFTER DELETE ON notes BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (1, OLD.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER block_change_queued_on_insert AFTER INSERT ON blocks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER block_change_queued_on_update AFTER UPDATE OF note_row, order_key, kind, checkbox_checked, indent, text, spans ON blocks
    WHEN OLD.note_row IS NOT NEW.note_row OR OLD.order_key IS NOT NEW.order_key OR OLD.kind IS NOT NEW.kind OR OLD.checkbox_checked IS NOT NEW.checkbox_checked OR OLD.indent IS NOT NEW.indent OR OLD.text IS NOT NEW.text OR OLD.spans IS NOT NEW.spans BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER block_change_queued_on_delete AFTER DELETE ON blocks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, OLD.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TABLE file_parts (
    name TEXT PRIMARY KEY,
    version INTEGER NOT NULL
) STRICT;
