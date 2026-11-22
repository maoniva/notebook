CREATE TABLE saved_window_places (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    width INTEGER NOT NULL CHECK (width > 0),
    height INTEGER NOT NULL CHECK (height > 0),
    x INTEGER,
    y INTEGER,
    maximised INTEGER NOT NULL CHECK (maximised IN (0, 1)),
    CHECK ((x IS NULL) = (y IS NULL))
) STRICT;
