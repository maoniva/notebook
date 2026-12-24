use host_contract::Haptic;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer,
};

use host_shared::PlatformHaptics;

/// The Force Touch trackpad's feedback as the host's haptics, as the host contract's table of haptics says.
///
/// `PlaceChanged` and `Caught` are the alignment pattern, played now, and the others are nothing, since `AppKit` has no
/// pattern for them. The trackpad plays only while a finger is on it, so a mouse feels nothing.
pub struct TrackpadHaptics {
    performer: Retained<ProtocolObject<dyn NSHapticFeedbackPerformer>>,
}

impl TrackpadHaptics {
    /// The haptics of the default performer, which plays on the trackpad the person is using.
    #[must_use]
    pub fn of_default_performer() -> Self {
        Self {
            performer: NSHapticFeedbackManager::defaultPerformer(),
        }
    }
}

impl std::fmt::Debug for TrackpadHaptics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackpadHaptics").finish_non_exhaustive()
    }
}

impl PlatformHaptics for TrackpadHaptics {
    fn play(&mut self, haptic: Haptic) {
        match haptic {
            Haptic::PlaceChanged | Haptic::Caught => {
                self.performer.performFeedbackPattern_performanceTime(
                    NSHapticFeedbackPattern::Alignment,
                    NSHapticFeedbackPerformanceTime::Now,
                );
            }
            Haptic::Armed | Haptic::Disarmed | Haptic::Lifted => {}
        }
    }
}
