use host_apple::{ScrollerHost, ShownByPlatformToFollow};
use host_contract::App;

/// Takes from `host` what is left to do about the menus, the alerts and the day pickers, of which a
/// Mac app asks for none ([`crate::MACOS_ABILITIES`]).
///
/// The caller took the requests of text input first. A sheet the app asked for is dropped, since the Mac shows none, so
/// that no alert waits for it.
pub fn take_shown_by_platform_dropping_the_sheet<A: App>(
    host: &mut ScrollerHost<A>,
) -> ShownByPlatformToFollow {
    let _not_shown_on_the_mac = host.take_sheet_change();
    host.take_shown_by_platform_to_follow()
}
