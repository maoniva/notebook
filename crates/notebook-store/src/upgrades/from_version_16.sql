CREATE TABLE blocks_before AS SELECT * FROM blocks;
DROP TABLE blocks;
CREATE TABLE blocks (
    block_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00'),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 6),
    checkbox_checked INTEGER NOT NULL DEFAULT 0 CHECK (checkbox_checked IN (0, 1) AND (checkbox_checked = 0 OR kind = 5)),
    indent INTEGER NOT NULL CHECK (indent BETWEEN 0 AND 8),
    text TEXT NOT NULL CHECK (instr(text, char(0)) = 0),
    spans BLOB NOT NULL DEFAULT x'' CHECK (length(spans) % 9 = 0),
    sources BLOB NOT NULL DEFAULT x'' CHECK (length(sources) % 28 = 0),
    annotations BLOB NOT NULL DEFAULT x''
) STRICT;
INSERT INTO blocks (block_row, id, note_row, order_key, kind, checkbox_checked, indent, text, spans)
    SELECT block_row, id, note_row, order_key, kind, checkbox_checked, indent, text, spans FROM blocks_before;
DROP TABLE blocks_before;

CREATE UNIQUE INDEX blocks_in_order ON blocks (note_row, order_key);

CREATE TRIGGER block_added AFTER INSERT ON blocks BEGIN
    UPDATE notes SET block_count = block_count + 1, text_bytes = text_bytes + length(CAST(NEW.text AS BLOB)),
        large_heading_count = large_heading_count + (NEW.kind = 1),
        small_heading_count = small_heading_count + (NEW.kind = 2)
        WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER block_removed AFTER DELETE ON blocks BEGIN
    UPDATE notes SET block_count = block_count - 1, text_bytes = text_bytes - length(CAST(OLD.text AS BLOB)),
        large_heading_count = large_heading_count - (OLD.kind = 1),
        small_heading_count = small_heading_count - (OLD.kind = 2)
        WHERE note_row = OLD.note_row;
END;

CREATE TRIGGER block_changed AFTER UPDATE ON blocks BEGIN
    UPDATE notes SET block_count = block_count - 1, text_bytes = text_bytes - length(CAST(OLD.text AS BLOB)),
        large_heading_count = large_heading_count - (OLD.kind = 1),
        small_heading_count = small_heading_count - (OLD.kind = 2)
        WHERE note_row = OLD.note_row;
    UPDATE notes SET block_count = block_count + 1, text_bytes = text_bytes + length(CAST(NEW.text AS BLOB)),
        large_heading_count = large_heading_count + (NEW.kind = 1),
        small_heading_count = small_heading_count + (NEW.kind = 2)
        WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_added AFTER INSERT ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = NEW.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_removed AFTER DELETE ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = OLD.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = OLD.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_changed AFTER UPDATE ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = OLD.note_row)
        OR EXISTS (SELECT 1 FROM note_heights WHERE note_row = NEW.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = OLD.note_row;
    DELETE FROM note_heights WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_added AFTER INSERT ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_removed AFTER DELETE ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_changed AFTER UPDATE ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER note_preview_after_block_added AFTER INSERT ON blocks BEGIN
    UPDATE notes SET preview = (
        SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60)
        FROM blocks WHERE blocks.note_row = notes.note_row
            AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
        ORDER BY order_key LIMIT 1)
    WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER note_preview_after_block_removed AFTER DELETE ON blocks BEGIN
    UPDATE notes SET preview = (
        SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60)
        FROM blocks WHERE blocks.note_row = notes.note_row
            AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
        ORDER BY order_key LIMIT 1)
    WHERE note_row = OLD.note_row;
END;

CREATE TRIGGER note_preview_after_block_changed AFTER UPDATE OF text, order_key, note_row ON blocks
    WHEN OLD.text <> NEW.text OR OLD.order_key <> NEW.order_key OR OLD.note_row <> NEW.note_row BEGIN
    UPDATE notes SET preview = (
        SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60)
        FROM blocks WHERE blocks.note_row = notes.note_row
            AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
        ORDER BY order_key LIMIT 1)
    WHERE note_row = OLD.note_row;
    UPDATE notes SET preview = (
        SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60)
        FROM blocks WHERE blocks.note_row = notes.note_row
            AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
        ORDER BY order_key LIMIT 1)
    WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER block_search_after_block_added AFTER INSERT ON blocks BEGIN
    INSERT INTO block_search (rowid, text) VALUES (NEW.block_row, NEW.text);
END;

CREATE TRIGGER block_search_after_block_removed AFTER DELETE ON blocks BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', OLD.block_row, OLD.text);
END;

CREATE TRIGGER block_search_after_block_changed AFTER UPDATE OF text ON blocks WHEN OLD.text <> NEW.text BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', OLD.block_row, OLD.text);
    INSERT INTO block_search (rowid, text) VALUES (NEW.block_row, NEW.text);
END;

CREATE TRIGGER block_change_queued_on_insert AFTER INSERT ON blocks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER block_change_queued_on_update AFTER UPDATE OF note_row, order_key, kind, checkbox_checked, indent, text, spans, sources, annotations ON blocks
    WHEN OLD.note_row IS NOT NEW.note_row OR OLD.order_key IS NOT NEW.order_key OR OLD.kind IS NOT NEW.kind OR OLD.checkbox_checked IS NOT NEW.checkbox_checked OR OLD.indent IS NOT NEW.indent OR OLD.text IS NOT NEW.text OR OLD.spans IS NOT NEW.spans OR OLD.sources IS NOT NEW.sources OR OLD.annotations IS NOT NEW.annotations BEGIN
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
