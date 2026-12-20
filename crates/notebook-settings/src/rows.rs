/// The name a host gives for the platform its values of the reach each platform travel under, such as `macos`.
///
/// No shared code compares it with a literal: a stored row's platform stays text, any platform's, and is compared
/// with this device's through `is_named`, or found by this platform's stored name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettingsPlatform(&'static str);

impl SettingsPlatform {
    /// The settings platform of a host, by the name it gives, which is never empty: empty is the stored platform of a
    /// value that goes to every device.
    ///
    /// # Panics
    ///
    /// When the name is empty.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        assert!(!name.is_empty(), "a settings platform has a name");
        Self(name)
    }

    /// Whether a stored row's platform is this one.
    #[must_use]
    pub fn is_named(&self, stored_platform: &str) -> bool {
        self.0 == stored_platform
    }

    pub(crate) const fn stored_name(self) -> &'static str {
        self.0
    }
}

/// What the host says of the device: the settings platform and the defaults that differ by platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettingsDeviceFacts {
    /// The platform its values of the reach each platform travel under.
    pub settings_platform: SettingsPlatform,
    /// The text size's default, in whole pixels.
    pub body_text_size: u16,
}
