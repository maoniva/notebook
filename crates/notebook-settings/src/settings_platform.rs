const LONGEST_NAME: usize = 16;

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
    /// When the name is empty, is longer than 16 bytes or holds anything but `a` to `z` and `0` to `9`, which another
    /// device would refuse to read.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        assert!(!name.is_empty(), "a settings platform has a name");
        assert!(
            is_read_by_every_device(name.as_bytes()),
            "a settings platform is at most 16 of a to z and 0 to 9"
        );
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

const fn is_read_by_every_device(name: &[u8]) -> bool {
    let mut place = 0;
    while place < name.len() {
        if !(name[place].is_ascii_lowercase() || name[place].is_ascii_digit()) {
            return false;
        }
        place += 1;
    }
    name.len() <= LONGEST_NAME
}

/// What the host says of the device: the settings platform and the defaults that differ by platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettingsDeviceFacts {
    /// The platform its values of the reach each platform travel under.
    pub settings_platform: SettingsPlatform,
    /// The text size's default, in whole pixels.
    pub body_text_size: u16,
}
