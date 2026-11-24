//! Tests of `host-ios` through its public interface, driving small apps.

mod caret_tap;
mod edge_scrolling;
mod floating_caret;
mod layout_pass_work;
#[cfg(feature = "measuring")]
mod measuring;
mod one_present_per_commit;
mod refresh_rates;
mod scroller_host;
mod scroller_host_keyboard;
mod scroller_host_text_input;
mod typing_turn;
