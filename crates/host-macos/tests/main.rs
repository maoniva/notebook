//! Tests of `host-macos` through its public interface, driving small apps.

mod macos_alert_buttons;
mod macos_control_click;
mod macos_field_editing;
mod macos_host;
mod macos_key_routes;
mod macos_keys;
mod macos_menu_pictures;
mod macos_menu_placing;
#[cfg(target_os = "macos")]
mod macos_pasteboard;
mod macos_scroll_passing;
#[cfg(target_os = "macos")]
mod macos_spell_checker;
mod macos_window_chrome;
mod macos_window_growing;
mod macos_window_moving;
mod scroller_host_alerts;
mod scroller_host_menus;
mod scroller_host_requests;
mod scroller_warm_up;
mod support;
