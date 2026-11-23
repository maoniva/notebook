DROP INDEX notes_in_order;

CREATE INDEX notes_in_written_order ON notes (notebook_row, written_or_created_day, created, id)
    WHERE deleted IS NULL;
CREATE INDEX notes_in_created_order ON notes (notebook_row, created, id) WHERE deleted IS NULL;
CREATE INDEX notes_in_modified_order ON notes (notebook_row, modified, id) WHERE deleted IS NULL;
