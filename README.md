# The iOS host in Rust: the experiment's code

Throwaway code from Phase 0's ticket #10, kept on this branch so that Phase 1 can read it and port from it. It is
never merged into `main`. The verdict it led to is `docs/research/ios-host-in-rust.md` on `main`.

- `host/`: the iOS host in Rust with objc2, a port of the prototype's Swift host: a view that conforms to
  `UITextInput`, its positions, ranges and tokenizer, the view controller and scroll view, and the scenario hooks.
- `core/`: the prototype's own core, copied from `spike/rust-ios-prototype` in `maoniva/notebook-v0` with only its
  manifest changed. The new code does not use it.
- `scripts/`: the scenario scripts s1 to s7 and their drivers, which ran against `UITextView` and this host in the
  iOS simulator.

Left out: the scenario results (124 MB) and the patched copy of wgpu-hal 30.0.2, which the report says how to make.
The host is written against the prototype's core, not against the host contract in `docs/design/host-contract.md`,
so it is a source of working UIKit code and of traps already found, not something to build on as it stands.
