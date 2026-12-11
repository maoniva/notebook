//! Tests of `reactive-values` through its public interface. Each test runs on a thread of its own, whose graph starts
//! at revision 1.

mod checks;
mod dead_read;
mod derived;
mod gathered_reads;
mod scopes;
mod set_up;
mod set_up_later;
mod stamps;
mod time_limit;
mod unwinding;
mod workers;

use std::panic::{AssertUnwindSafe, catch_unwind};

fn panic_message(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("the run panics");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
        })
        .expect("a panic carries its message as text")
}

trait NotSendWitness<Ambiguous> {
    const NOT_SEND: () = ();
}

impl<T: ?Sized> NotSendWitness<()> for T {}

struct WhenSend;

impl<T: ?Sized + Send> NotSendWitness<WhenSend> for T {}

#[test]
fn a_handle_and_a_scope_s_owner_are_not_send_which_the_compiler_checks() {
    let () = <reactive_values::Reactive<u32> as NotSendWitness<_>>::NOT_SEND;
    let () = <reactive_values::Derived<u32> as NotSendWitness<_>>::NOT_SEND;
    let () = <reactive_values::ScopeOwner as NotSendWitness<_>>::NOT_SEND;
}
