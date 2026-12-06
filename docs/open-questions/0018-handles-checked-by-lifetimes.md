# Handles checked by the compiler through lifetimes

**Comes up again when:** a dead read is found by a person rather than a script, or the language gains a way to tie a
value to a scope without lifetimes on every signature.

**The idea:** a handle borrows from its scope, `&'s Reactive<T>`, so that the compiler refuses a handle kept past its
scope, and a dead read cannot be written at all, where today it panics when it runs (ADR 0021).

**For it:**

- The second prototype's shape B (#309, `docs/research/prototype-function-components-sidebar.md` on the branch
  `prototype/function-components-sidebar`) refused every planted mistake at compile time: a row's handle kept in its
  parent's value, a handle sent to a thread or put in an action, and a value made in a press handler.
- It is a proof, where the arena's rules make the mistake hard to write in screen code and leave the kit and the app
  shell to the loud failure.

**Against it:**

- Every component's signature carries two lifetimes and a set-up parameter, and a view type carries one.
- The kit needed three `unsafe` blocks and a leaked root scope, so that the tree is `'static` as the host contract's
  `App` needs.
- The graph, worker values and Taffy's context need `'static` values, and holding a scope's values in them needs
  another erasure of lifetimes, which is where Sycamore 0.8 kept most of its `unsafe` before it moved to `Copy`
  handles in 0.9. A scope that drops its values in order lets a value's own `Drop` read freed memory unless bounds
  forbid it.
- Its errors are the hardest to read: invariance, higher-ranked lifetimes and "lifetime may not live long enough" for
  what is a plain mistake.

**Decided for now** (#308, decisions 4 and 55): handles into an arena, `Copy` and not `Send`, with a loud failure on a
dead read, values that hold only `Send` data, components set up by plain functions given `Copy` props, values made only
during a set-up, and `cargo xtask check handle-escapes` on screen code.
