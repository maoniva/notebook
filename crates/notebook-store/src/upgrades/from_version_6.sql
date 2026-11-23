CREATE TABLE notes_before AS SELECT * FROM notes;
DROP TABLE notes;
CREATE TABLE notes (
    note_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    notebook_row INTEGER NOT NULL REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    created INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    block_count INTEGER NOT NULL DEFAULT 0,
    text_bytes INTEGER NOT NULL DEFAULT 0,
    large_heading_count INTEGER NOT NULL DEFAULT 0,
    small_heading_count INTEGER NOT NULL DEFAULT 0,
    written INTEGER CHECK (written BETWEEN -2147483648 AND 2147483647),
    deleted INTEGER,
    preview TEXT,
    written_or_created_day INTEGER GENERATED ALWAYS AS (coalesce(written, created / 86400000)) VIRTUAL
) STRICT;
INSERT INTO notes (note_row, id, notebook_row, created, modified, block_count, text_bytes,
        large_heading_count, small_heading_count)
    SELECT note_row, id, notebook_row, created, modified, block_count, text_bytes,
        large_heading_count, small_heading_count FROM notes_before;
DROP TABLE notes_before;

CREATE INDEX notes_in_order ON notes (notebook_row, created, id);

UPDATE notes SET preview = (SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
        8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60) FROM blocks
    WHERE blocks.note_row = notes.note_row AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
        8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
    ORDER BY order_key LIMIT 1);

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
