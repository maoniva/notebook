use std::cell::Cell;
use std::panic::Location;

thread_local! {
    static SETTING_UP: Cell<bool> = const { Cell::new(false) };
}

/// Runs `set_up` as a set-up, the only time values may be made.
pub fn as_set_up<R>(set_up: impl FnOnce() -> R) -> R {
    let outer = SETTING_UP.replace(true);
    let made = set_up();
    SETTING_UP.set(outer);
    made
}

/// Runs `run` where values may not be made, such as a derived value's run inside a set-up.
pub fn outside_set_up<R>(run: impl FnOnce() -> R) -> R {
    let outer = SETTING_UP.replace(false);
    let value = run();
    SETTING_UP.set(outer);
    value
}

/// Panics, naming the value and the line, unless a set-up is running.
pub fn refuse_outside_set_up(name: &str, made_at: &Location<'static>) {
    assert!(
        SETTING_UP.get(),
        "the value `{name}` was made at {} outside a set-up, such as in an event handler or while a derived value runs",
        file_and_line(made_at)
    );
}

/// A place in the source as `file:line`.
pub fn file_and_line(location: &Location<'static>) -> String {
    format!("{}:{}", location.file(), location.line())
}
