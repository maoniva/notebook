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
