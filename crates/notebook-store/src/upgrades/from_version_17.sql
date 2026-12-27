CREATE TABLE saved_last_in_use (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    last_in_use INTEGER NOT NULL
) STRICT;
