CREATE VIRTUAL TABLE block_search USING fts5 (
    text,
    content = 'blocks',
    content_rowid = 'block_row',
    tokenize = 'unicode61 remove_diacritics 2'
);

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

INSERT INTO block_search (block_search) VALUES ('rebuild');
