CREATE TABLE saved_sidebars (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    notes_open INTEGER NOT NULL CHECK (notes_open IN (0, 1)),
    notes_width INTEGER NOT NULL CHECK (notes_width > 0),
    info_open INTEGER NOT NULL CHECK (info_open IN (0, 1)),
    info_width INTEGER NOT NULL CHECK (info_width > 0)
) STRICT;
