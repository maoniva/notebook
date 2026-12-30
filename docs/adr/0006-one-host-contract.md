# One contract for every host; shared code asks what a host provides

All platform code lives in one host crate with a folder per platform, behind a single contract. Shared code never
asks which platform it is running on. It asks the host what it provides: "do you draw the caret yourself?", "is the
pointer a finger?", "do you scroll with your own momentum?". We chose this so that adding a platform touches only its
folder, and so that the test host can pretend to be any mix of abilities.

## Considered options

- **Platform checks in shared code,** such as "if this is iOS". Each one is easy to write, but they spread, and
  behaviour that depends on them can only be tested on that platform.
- **A crate per platform with its own interface.** Each host could fit its platform more closely, but shared code
  would need a second layer to hide the differences.

## Consequences

- When shared code needs to behave differently somewhere, the first move is to name the difference and add it to
  the contract as something a host provides.
- A case that truly cannot be put that way is allowed as a listed exception with its reason, like an exception to
  any other check. The owner expects a few of these.
- The contract's types live in their own small crate, so that shared code depends on the contract without
  compiling any platform's libraries.

## Changes

- **December 2026: a frame is one display list, and the platform's views are slots in it** (issue #341, from Phase
  3.2's spec, #308). A frame used to carry the platform's paste control and what goes over the selection as fields of
  its own beside the display list (`Frame::paste_control`, `Frame::over_selection`), each written for the one host that
  lays such views. It now holds a size, a scale and one display list, and a platform view slot in the list says where a
  view of the host's own goes and at what depth; a host draws the stretches between the slots. The record stands:
  whether a host has such a view is still something it provides (`HostAbilities::draws_selection`, `paste_control`),
  and the app emits a slot only for a host that says so. `docs/design/host-contract.md`, "Frames", has the contract.
- **29 December 2026: one listed exception** (#1074, ADR 0026). The host names its platform, for the kit's one function
  that picks between a platform's version of a component and ours. The check `host-platform-readers` (rule 32 of
  `docs/architecture.md`) keeps every other reader out.
- **30 December 2026: a host draws by surfaces, not by stretches** (#1164). A host that lays the platform's views draws
  a frame onto a main surface under them, and onto upper surfaces only what lies over one, as `SurfaceSplitter` in
  `drawing-skia` splits the list. The slots and what the app emits stay as they were. `docs/design/native-views.md`,
  "Surfaces", has the rules.
