# A derive of our own that writes the stamping

**Comes up again when:** there are several models stamped into reactive values, such as a model per window or per
sidebar, or the hand-written stamping of the interface model is wrong in a way the compiler did not catch.

**The idea:** a derive macro on a model, say `#[derive(Stamped)]`, writes the struct of one reactive value per field,
the function that makes them in the root's scope, and the function that stamps the model into them, in place of
`notebook-app`'s `interface_values.rs` (`docs/design/interface-model.md`, "The model's reactive values").

**For it:**

- A field added to the model needs no other change, where today it is added to `InterfaceFields`, to the struct of
  values and to both functions.
- Each further model would cost a few lines rather than another file of the same shape.

**Against it:**

- A procedural macro is a crate of its own, built before every crate that uses it, with `syn` and `quote` behind it,
  which adds to every clean build and to the layers' rules.
- With one model, the hand-written file is about 150 lines that change only when a field does, and the compiler
  already refuses a field left out, since both functions destructure the fields without `..`; a test shows it.
- A macro's errors point into code nobody wrote, and its output is read with `cargo expand`.

**Decided for now** (#331): the stamping is written by hand, in a form the compiler refuses if a field is left out.
