CREATE TABLE saved_sidebars (
    sidebar INTEGER PRIMARY KEY CHECK (sidebar IN (0, 1)),
    width INTEGER NOT NULL CHECK (width > 0),
    open INTEGER NOT NULL CHECK (open IN (0, 1))
) STRICT;
