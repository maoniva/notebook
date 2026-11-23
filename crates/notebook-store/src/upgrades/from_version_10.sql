CREATE INDEX deleted_notes ON notes (notebook_row, deleted, id) WHERE deleted IS NOT NULL;
