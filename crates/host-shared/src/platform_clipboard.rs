use std::fmt;

use geometry::Size;
use host_contract::{ClipboardContent, Haptic, ServiceFailure, ServiceRequest, ServiceResult};

use crate::{PlatformKeyStore, SecretWrite};

/// A clipboard a host answers the app's clipboard requests from, as the contract's host services say.
pub trait PlatformClipboard: fmt::Debug {
    /// Puts every representation of `content` on the clipboard.
    ///
    /// # Errors
    ///
    /// Returns why the clipboard took nothing.
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure>;

    /// The representations the clipboard holds of `formats`, in that order, and no others.
    ///
    /// # Errors
    ///
    /// Returns why the clipboard could not be read.
    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure>;

    /// Whether the clipboard holds any of `formats`, which a clipboard that may read without the person's leave
    /// tells by reading it.
    ///
    /// # Errors
    ///
    /// Returns why the clipboard could not tell.
    fn holds(&mut self, formats: &[String]) -> Result<bool, ServiceFailure> {
        self.read(formats)
            .map(|content| !content.representations.is_empty())
    }
}

/// The haptics a host plays the app's haptic requests on, as the contract's host services say.
pub trait PlatformHaptics: fmt::Debug {
    /// Plays `haptic` at once, as the platform plays that moment of a gesture.
    fn play(&mut self, haptic: Haptic);
}

/// The platform's own segmented controls, which a host lays where the app's frame has their slots.
pub trait PlatformSegmentedControls: fmt::Debug {
    /// How large the platform's segmented control is by itself with the words `segments`.
    fn natural_size(&mut self, segments: &[&'static str]) -> Size;
}

/// The platform's services a host answers the app's service requests from, each `None` where the host has none.
#[derive(Debug, Default)]
pub struct PlatformServices<'services> {
    /// The clipboard.
    pub clipboard: Option<&'services mut (dyn PlatformClipboard + 'static)>,
    /// The key store.
    pub key_store: Option<&'services mut (dyn PlatformKeyStore + 'static)>,
    /// The segmented controls.
    pub segmented_controls: Option<&'services mut (dyn PlatformSegmentedControls + 'static)>,
}

/// The answer to a host service request from `services`.
///
/// It is what the clipboard wrote or read, whether it holds any of the formats a check asks about, what the key store
/// read, wrote or removed, how large a segmented control is, or why not. A haptic, and a service whose part of `services` is `None`, is unavailable.
pub fn service_result(services: PlatformServices<'_>, service: ServiceRequest) -> ServiceResult {
    let answer = match service {
        ServiceRequest::PlayHaptic(_)
        | ServiceRequest::FindMisspelledWords { .. }
        | ServiceRequest::SuggestSpellings { .. }
        | ServiceRequest::ReplaceTyped { .. }
        | ServiceRequest::LearnSpelling { .. }
        | ServiceRequest::ShowMenu(_)
        | ServiceRequest::ShowAlert(_)
        | ServiceRequest::ShowDayPicker(_) => Err(ServiceFailure::Unavailable),
        ServiceRequest::MeasureSegmentedControl { segments } => services
            .segmented_controls
            .map(|controls| {
                ServiceResult::SegmentedControlMeasured(controls.natural_size(&segments))
            })
            .ok_or(ServiceFailure::Unavailable),
        ServiceRequest::WriteClipboard(_)
        | ServiceRequest::ReadClipboard { .. }
        | ServiceRequest::CheckClipboard { .. } => services
            .clipboard
            .ok_or(ServiceFailure::Unavailable)
            .and_then(|clipboard| clipboard_result(clipboard, service)),
        ServiceRequest::ReadSecrets { .. }
        | ServiceRequest::WriteSecret { .. }
        | ServiceRequest::DeleteSecret { .. } => services
            .key_store
            .ok_or(ServiceFailure::Unavailable)
            .and_then(|key_store| key_store_result(key_store, service)),
    };
    answer.unwrap_or_else(ServiceResult::Failed)
}

fn clipboard_result(
    clipboard: &mut dyn PlatformClipboard,
    service: ServiceRequest,
) -> Result<ServiceResult, ServiceFailure> {
    match service {
        ServiceRequest::WriteClipboard(content) => clipboard
            .write(&content)
            .map(|()| ServiceResult::ClipboardWritten),
        ServiceRequest::ReadClipboard { formats } => {
            clipboard.read(&formats).map(ServiceResult::ClipboardRead)
        }
        ServiceRequest::CheckClipboard { formats } => clipboard
            .holds(&formats)
            .map(ServiceResult::ClipboardChecked),
        _ => Err(ServiceFailure::Unavailable),
    }
}

fn key_store_result(
    key_store: &mut dyn PlatformKeyStore,
    service: ServiceRequest,
) -> Result<ServiceResult, ServiceFailure> {
    match service {
        ServiceRequest::ReadSecrets { store } => {
            key_store.read_all(&store).map(ServiceResult::SecretsRead)
        }
        ServiceRequest::WriteSecret {
            store,
            account,
            bytes,
        } => key_store
            .write_new(&store, &account, &bytes)
            .map(|write| match write {
                SecretWrite::Written => ServiceResult::SecretWritten,
                SecretWrite::AlreadyThere(held) => ServiceResult::SecretAlreadyThere(held),
            }),
        ServiceRequest::DeleteSecret { store, account } => key_store
            .delete(&store, &account)
            .map(|()| ServiceResult::SecretDeleted),
        _ => Err(ServiceFailure::Unavailable),
    }
}
