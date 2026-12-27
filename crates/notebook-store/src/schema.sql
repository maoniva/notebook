CREATE TABLE notebooks (
    notebook_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    name TEXT NOT NULL,
    created INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX notebooks_by_name ON notebooks (name COLLATE NOCASE);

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

CREATE INDEX notes_in_written_order ON notes (notebook_row, written_or_created_day, created, id)
    WHERE deleted IS NULL;
CREATE INDEX notes_in_created_order ON notes (notebook_row, created, id) WHERE deleted IS NULL;
CREATE INDEX notes_in_modified_order ON notes (notebook_row, modified, id) WHERE deleted IS NULL;
CREATE INDEX deleted_notes ON notes (notebook_row, deleted, id) WHERE deleted IS NOT NULL;

CREATE TABLE blocks (
    block_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00'),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 6),
    checkbox_checked INTEGER NOT NULL DEFAULT 0 CHECK (checkbox_checked IN (0, 1) AND (checkbox_checked = 0 OR kind = 5)),
    indent INTEGER NOT NULL CHECK (indent BETWEEN 0 AND 8),
    text TEXT NOT NULL CHECK (instr(text, char(0)) = 0),
    spans BLOB NOT NULL DEFAULT x'' CHECK (length(spans) % 9 = 0)
) STRICT;

CREATE UNIQUE INDEX blocks_in_order ON blocks (note_row, order_key);

CREATE TABLE layout_environments (
    environment_row INTEGER PRIMARY KEY,
    text_width INTEGER NOT NULL,
    text_size INTEGER NOT NULL,
    layout_fingerprint BLOB NOT NULL CHECK (length(layout_fingerprint) = 8),
    last_used INTEGER NOT NULL,
    UNIQUE (text_width, text_size, layout_fingerprint)
) STRICT;

CREATE TABLE note_heights (
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    environment_row INTEGER NOT NULL REFERENCES layout_environments (environment_row) ON DELETE CASCADE,
    height INTEGER NOT NULL CHECK (height >= 0),
    PRIMARY KEY (note_row, environment_row)
) STRICT, WITHOUT ROWID;

CREATE TABLE saved_viewport_anchors (
    notebook_row INTEGER PRIMARY KEY REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    block_row INTEGER REFERENCES blocks (block_row) ON DELETE SET NULL,
    distance_below_viewport_top INTEGER NOT NULL,
    height_above_in_note INTEGER CHECK (height_above_in_note >= 0),
    environment_row INTEGER REFERENCES layout_environments (environment_row),
    CHECK ((height_above_in_note IS NULL) = (environment_row IS NULL))
) STRICT;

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

CREATE TABLE saved_window_places (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    width INTEGER NOT NULL CHECK (width > 0),
    height INTEGER NOT NULL CHECK (height > 0),
    x INTEGER,
    y INTEGER,
    maximised INTEGER NOT NULL CHECK (maximised IN (0, 1)),
    CHECK ((x IS NULL) = (y IS NULL))
) STRICT;

CREATE TABLE saved_sidebars (
    sidebar INTEGER PRIMARY KEY CHECK (sidebar IN (0, 1)),
    width INTEGER NOT NULL CHECK (width > 0),
    open INTEGER NOT NULL CHECK (open IN (0, 1))
) STRICT;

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

CREATE TABLE saved_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    note_order INTEGER NOT NULL CHECK (note_order BETWEEN 0 AND 2),
    current_notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE SET NULL,
    dates_read_as_relative INTEGER NOT NULL CHECK (dates_read_as_relative IN (0, 1))
) STRICT;

CREATE VIRTUAL TABLE block_search USING fts5 (
    text,
    content = 'blocks',
    content_rowid = 'block_row',
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO block_search (block_search, rank) VALUES ('automerge', 0);
INSERT INTO block_search (block_search, rank) VALUES ('usermerge', 8);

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

CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 4),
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

CREATE TABLE synced_settings (
    notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    setting TEXT NOT NULL CHECK (length(setting) BETWEEN 1 AND 64),
    platform TEXT NOT NULL CHECK (length(platform) <= 16),
    value ANY CHECK (typeof(value) IN ('null', 'integer', 'text')),
    changed INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX synced_settings_by_holder ON synced_settings (ifnull(notebook_row, 0), setting, platform);

CREATE TABLE device_settings (
    notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    setting TEXT NOT NULL CHECK (length(setting) BETWEEN 1 AND 64),
    value ANY NOT NULL CHECK (typeof(value) IN ('integer', 'text'))
) STRICT;

CREATE UNIQUE INDEX device_settings_by_holder ON device_settings (ifnull(notebook_row, 0), setting);

CREATE TABLE settings_kept_on_device (
    setting TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;

CREATE TRIGGER synced_setting_change_queued_on_insert AFTER INSERT ON synced_settings BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (iif(NEW.notebook_row IS NULL, 3, 0),
            ifnull((SELECT id FROM notebooks WHERE notebook_row = NEW.notebook_row), zeroblob(16)),
            (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TRIGGER synced_setting_change_queued_on_update AFTER UPDATE OF value, changed ON synced_settings
    WHEN OLD.value IS NOT NEW.value OR OLD.changed IS NOT NEW.changed BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (iif(NEW.notebook_row IS NULL, 3, 0),
            ifnull((SELECT id FROM notebooks WHERE notebook_row = NEW.notebook_row), zeroblob(16)),
            (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TABLE ignored_words (
    word TEXT PRIMARY KEY CHECK (word <> '')
) STRICT, WITHOUT ROWID;

CREATE TRIGGER ignored_word_change_queued_on_insert AFTER INSERT ON ignored_words BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (4, zeroblob(16), (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;

CREATE TABLE saved_last_in_use (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    last_in_use INTEGER NOT NULL
) STRICT;
