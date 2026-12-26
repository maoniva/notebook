use host_apple::{ScrollerHost, SyncedKeychain};
use host_contract::App;

use crate::pasteboard::Pasteboard;
use crate::system_spell_checker::SystemSpellChecker;
use crate::trackpad_haptics::TrackpadHaptics;

pub(super) fn use_platform_services(host: &mut ScrollerHost<Box<dyn App>>, keeps_secrets: bool) {
    host.use_clipboard(Box::new(Pasteboard::general()));
    if keeps_secrets {
        host.use_key_store(Box::new(SyncedKeychain));
    }
    host.use_haptics(Box::new(TrackpadHaptics::of_default_performer()));
    host.use_spell_checker(Box::new(SystemSpellChecker::default()));
}
