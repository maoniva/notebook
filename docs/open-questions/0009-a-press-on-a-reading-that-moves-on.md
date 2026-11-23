# A press on a reading that moves on to the next stop

**Comes up again when:** the owner reviews a generation run on the iPhone and finds two taps for each alt slow, or
asks for one tap that accepts a reading and moves on.

**The idea:** in the alt popover, a press on a reading chooses it and goes to the next stop, as Return does, where
today it chooses it and stays on the alt, as Space does (`docs/design/alts-mode.md`, "The alt popover").

**For it:**

- On an iPhone there are no keys, so each alt costs two taps today, the reading and the next arrow. A long
  generation run has several hundred alts.
- The Swift app's bar ended in a tick or an arrow that did both.

**Against it:**

- Previous skips resolved alts (#191), so a tap on the wrong reading cannot be walked back to: the person has to
  find the word and press it. Staying lets them see the text change under the popover and press again.
- The same press would then differ from what a person expects of a button under a mouse, where the keys already
  give both: Space to stay and Return to move on.
- A setting for it would be the first setting of alts mode, which the spec keeps out of the settings.

**Weighed on** 23 November 2026, in the design note for alts mode, before anything was built to try it on.
