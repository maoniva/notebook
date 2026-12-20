CREATE TABLE unsynced_changes_before AS SELECT * FROM unsynced_changes;
DROP TABLE unsynced_changes;
CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 3),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;
INSERT INTO unsynced_changes (content_kind, id, change_number)
    SELECT content_kind, id, change_number FROM unsynced_changes_before;
DROP TABLE unsynced_changes_before;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);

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

INSERT INTO device_settings (notebook_row, setting, value) SELECT NULL, 'text_size', text_size FROM saved_text_size;
DROP TABLE saved_text_size;
