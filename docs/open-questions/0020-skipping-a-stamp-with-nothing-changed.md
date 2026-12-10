# Skipping a stamp with nothing changed

**Comes up again when:** after #539 stops building values only to compare, the rest of a stamp grows past 0.3 ms a
key, a tenth of the keystroke's 3 ms budget, or the speed report counts more than two stamps a key.

**The question:** whether the component kit should skip a stamp when nothing changed since the last one, so that a
typed key's second stamp, which follows the first with little in between, costs nothing.

**Why it was put off** (#544): what a skip would save is at most the rest of a stamp, about 0.05 to 0.07 ms at the
median of a typed key's 4.0 to 4.3 ms, against a kit that would have to know that nothing changed since the last
stamp. The figures and how they were taken are in `docs/speed-measurements.md`, "The values a stamp builds only to
compare", and #545's "A typed key on the phase branch beside its base" counts stamping among what grew in Phase 3.2.

**Checked at #539's end:** the rest of a key's two stamps is about 0.055 ms, so it did not come up
(`docs/speed-measurements.md`, "A typed key's stamps once they write only facts").
