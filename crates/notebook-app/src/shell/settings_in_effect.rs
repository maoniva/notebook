use host_contract::{HostRequest, HostState, HostTime};
use notebook_drawing::DEFAULT_TEXT_SIZE;
use notebook_model::{NotebookId, SettingValue};
use notebook_settings::{
    Setting, SettingChange, SettingsDeviceFacts, SettingsInEffect, SettingsPlatform,
};
use notebook_view::ViewportAnchor;

use super::NotebookShell;

#[derive(Clone, Debug, Default)]
pub(super) struct ShellSettings {
    in_effect: Option<SettingsInEffect>,
    chosen_body_text_size: Option<u16>,
}

impl NotebookShell {
    /// The text size blocks are laid out in, in whole pixels: the one in effect in the current notebook.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub fn text_size(&self) -> u16 {
        self.settings
            .in_effect
            .as_ref()
            .map_or(DEFAULT_TEXT_SIZE, |in_effect| in_effect.text_size)
    }

    pub(crate) const fn settings_in_effect(&self) -> Option<&SettingsInEffect> {
        self.settings.in_effect.as_ref()
    }

    pub(crate) fn library_setting(&self, setting: &Setting) -> Option<SettingValue> {
        self.library.settings()?.library_value(setting)
    }

    /// Reads `body_text_size` as the platform's size of body text, which a library or notebook with no text size of
    /// its own lays out at and the key for the default text size goes back to, in place of the one the host reports
    /// (`Preferences::body_text_size`).
    ///
    /// A script is written at the text size its literals were worked out at, so this is how it keeps them whatever
    /// the platform's size.
    pub const fn with_default_text_size(&mut self, body_text_size: u16) {
        self.settings.chosen_body_text_size = Some(body_text_size);
    }

    pub(super) fn hold_settings_at_start(&mut self, state: &HostState) {
        self.library.wait_for_replies();
        self.library.hold_settings(SettingsDeviceFacts {
            settings_platform: SETTINGS_PLATFORM_OF_EVERY_HOST,
            body_text_size: self
                .settings
                .chosen_body_text_size
                .unwrap_or(state.preferences.body_text_size),
        });
        self.hold_settings_in_effect(self.settings_in_effect_in(None));
    }

    pub(super) fn settings_in_effect_in(
        &self,
        notebook: Option<NotebookId>,
    ) -> Option<SettingsInEffect> {
        let settings = self.library.settings()?;
        Some(settings.in_effect_in(notebook))
    }

    pub(super) fn hold_settings_in_effect(&mut self, in_effect: Option<SettingsInEffect>) {
        self.settings.in_effect = in_effect;
    }

    pub(super) fn follow_changed_settings(&mut self, kept: Option<ViewportAnchor>) {
        let text_size_before = self.text_size();
        self.hold_settings_in_effect(self.settings_in_effect_in(self.model.current_notebook()));
        if self.text_size() != text_size_before {
            self.lay_out_anew(kept);
            self.report_own_change(false);
        }
    }

    pub(super) fn change_settings(
        &mut self,
        changes: Vec<SettingChange>,
        kept: Option<ViewportAnchor>,
        time: HostTime,
    ) {
        if changes.is_empty() {
            return;
        }
        for change in changes {
            self.library.change_setting(change, self.wall_time(time));
        }
        self.ask_for_the_save_wake();
        self.requests.push(HostRequest::Frame);
        self.follow_changed_settings(kept);
    }

    pub(super) fn take_settings_of_notebook_shown(&mut self) {
        let shown = self
            .model
            .current_notebook()
            .or_else(|| self.library.notebook().map(|notebook| notebook.id));
        self.hold_settings_in_effect(self.settings_in_effect_in(shown));
    }
}

/// The settings platform every host's settings are read and stored under.
pub const SETTINGS_PLATFORM_OF_EVERY_HOST: SettingsPlatform = SettingsPlatform::new("any");
