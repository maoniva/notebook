DROP TRIGGER block_added;
DROP TRIGGER block_removed;
DROP TRIGGER block_changed;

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
