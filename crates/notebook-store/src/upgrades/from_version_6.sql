CREATE TABLE saved_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    note_order INTEGER NOT NULL CHECK (note_order BETWEEN 0 AND 2),
    current_notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE SET NULL,
    dates_read_as_relative INTEGER NOT NULL CHECK (dates_read_as_relative IN (0, 1))
) STRICT;
