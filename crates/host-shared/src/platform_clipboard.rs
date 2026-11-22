use std::fmt;

use host_contract::{ClipboardContent, Haptic, ServiceFailure, ServiceRequest, ServiceResult};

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

/// The answer to a host service request from `clipboard`.
///
/// It is what the clipboard wrote or read, whether it holds any of the formats a check asks about, or why not. Every
/// service but the clipboard, and the clipboard when there is none, is unavailable.
pub fn service_result(
    clipboard: Option<&mut (dyn PlatformClipboard + '_)>,
    service: ServiceRequest,
) -> ServiceResult {
    let unavailable = ServiceResult::Failed(ServiceFailure::Unavailable);
    let Some(clipboard) = clipboard else {
        return unavailable;
    };
    let answer = match service {
        ServiceRequest::PlayHaptic(_) => return unavailable,
        ServiceRequest::WriteClipboard(content) => clipboard
            .write(&content)
            .map(|()| ServiceResult::ClipboardWritten),
        ServiceRequest::ReadClipboard { formats } => {
            clipboard.read(&formats).map(ServiceResult::ClipboardRead)
        }
        ServiceRequest::CheckClipboard { formats } => clipboard
            .holds(&formats)
            .map(ServiceResult::ClipboardChecked),
    };
    answer.unwrap_or_else(ServiceResult::Failed)
}
