# Saved note heights when notebooks have their own look

A library file keeps the saved note heights of at most four text layout environments, and drops the one used longest
ago (`docs/design/storage.md`, `layout_environments`). Four was chosen for a phone held both ways and a desktop at two
widths. Since Phase 4.1 the font, the weight, the line height, the spacings, the first line indent and the note date's
height are part of the environment too (`docs/design/settings.md`, "What a saved note height is keyed by"), and a
notebook can hold values of its own for them.

## The question

Should the number kept grow, or be counted for each notebook, once notebooks can look different from one another?

A person with three notebooks, each with a font or a spacing of its own, on a desktop they use at two widths, moves
between six environments. With four kept, switching notebooks would keep dropping heights that the next switch wants
back, and each notebook would open with estimated note heights more often.

## What was weighed

- **Keep four.** In 4.1 no interface sets a notebook's value, so every notebook of a library shares one look, and the
  only new source of environments is a person trying settings, who loses saved heights of looks they left. Chosen for
  now.
- **A larger number.** Each environment holds a height for every note of every notebook, so the table grows with the
  number times the library's notes, most of them for notebooks the environment was never used in.
- **Count environments for each notebook.** A height is only ever wanted for a note in the environment its own
  notebook is shown in, so the rows kept would all be useful. It changes the key of `layout_environments` and the rule
  that drops one.

## Comes up again when

The interface for a notebook's own settings is built, or a library is seen opening with estimated note heights after a
switch of notebooks.
