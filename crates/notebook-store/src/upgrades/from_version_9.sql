UPDATE notebooks SET name = name || ' ' || numbered.place
    FROM (SELECT notebook_row, row_number() OVER (
              PARTITION BY name COLLATE NOCASE ORDER BY created, id) AS place
          FROM notebooks) AS numbered
    WHERE numbered.notebook_row = notebooks.notebook_row AND numbered.place > 1;
CREATE UNIQUE INDEX notebooks_by_name ON notebooks (name COLLATE NOCASE);
