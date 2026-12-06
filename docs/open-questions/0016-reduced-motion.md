# Less motion when the platform asks for it

**Comes up again when:** the owner turns on the platform's setting for reduced motion and minds a sidebar's spring or
the toolbar's grow, a screen of Phase 4 animates something large, or the kit's animation is used by an app with
moving content of its own.

**The idea:** the kit's animated values read the host's `Preferences::reduce_motion` and, while it is on, move by a
short fade or jump to their goal in place of a spring, a coast or a long eased move. The host already reports the
setting, and a script can ask for it with `reduced motion`.

**For it:**

- The platforms ask apps to honour the setting, and both of the owner's platforms have it.
- It belongs in one place: every move goes through `Motion`, so the kit could map each to a shorter one.

**Against it:**

- Which moves to shorten is a choice per move, not per kit: a drag must still follow the finger, a coast that a fling
  starts must still carry its speed, and a meter's level is not decorative motion at all.
- No screen of Phase 3.2 animates more than the sidebars and the toolbar, which the old apps animated whatever the
  setting said.

**Decided for now** (#345): the setting is not read in Phase 3.2. A view's animated value moves by the motion its goal
names, and a screen that wants less motion can give a shorter one.
