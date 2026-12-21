use host_contract::{HostRequest, HostState, HostTime};
use notebook_drawing::{DEFAULT_TEXT_SIZE, caret_rect_in_viewport};
use notebook_model::NotebookId;
use notebook_settings::{SettingChange, SettingsDeviceFacts, SettingsInEffect, SettingsPlatform};
use notebook_view::ViewportAnchor;

use super::NotebookShell;

#[derive(Clone, Debug, Default)]
pub(super) struct ShellSettings {
    in_effect: Option<SettingsInEffect>,
    chosen_body_text_size: Option<u16>,
}

impl NotebookShell {
    /// Every font the app draws text with, for a host to draw a glyph run of each in a frame it draws before the
    /// first, so that the graphics card's pipelines for text are ready by then.
    #[must_use]
    pub fn font_data(&self) -> Vec<::drawing::FontData> {
        self.fonts.font_data()
    }

    /// Draws emoji, and text the bundled fonts cannot draw, in `emoji_font`: the platform's colour
    /// emoji font, which a program finds through its host, sized as the platform's text system sizes it. The bundled
    /// fonts alone draw a box for each code point of an emoji.
    ///
    /// The font is part of the layout fingerprint, so the app takes it before the host starts it.
    pub fn with_emoji_font(&mut self, emoji_font: &host_contract::EmojiFont) {
        let sizing = match emoji_font.sizing {
            host_contract::EmojiFontSizing::TextSize => text_layout::EmojiSizing::TextSize,
            host_contract::EmojiFontSizing::CoreText => text_layout::EmojiSizing::CoreText,
        };
        self.fonts.add_emoji_font(&emoji_font.file, sizing);
        self.layout_fingerprint = self.fonts.layout_fingerprint();
    }

    /// The text size blocks are laid out in, in whole pixels: the one in effect in the current notebook.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub fn text_size(&self) -> u16 {
        self.settings
            .in_effect
            .as_ref()
            .map_or(DEFAULT_TEXT_SIZE, |settings| settings.text_size)
    }

    pub(crate) const fn settings_in_effect(&self) -> Option<&SettingsInEffect> {
        self.settings.in_effect.as_ref()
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
        self.take_settings_in_effect(None);
    }

    pub(super) fn text_size_in(&self, notebook: NotebookId) -> u16 {
        self.library.settings().map_or_else(
            || self.text_size(),
            |settings| settings.in_effect(notebook).text_size,
        )
    }

    pub(super) fn take_settings_in_effect(&mut self, notebook: Option<NotebookId>) -> bool {
        let text_size_before = self.text_size();
        if let Some(settings) = self.library.settings() {
            self.settings.in_effect = Some(settings.in_effect_in(notebook));
        }
        self.text_size() != text_size_before
    }

    pub(super) fn follow_changed_settings(&mut self, kept: Option<ViewportAnchor>) {
        if self.take_settings_in_effect(self.model.current_notebook()) {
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

    pub(super) fn take_settings_of_notebook_shown(&mut self) -> bool {
        let shown = self
            .model
            .current_notebook()
            .or_else(|| self.library.notebook().map(|notebook| notebook.id));
        self.take_settings_in_effect(shown)
    }

    pub(super) fn lay_out_anew(&mut self, kept: Option<ViewportAnchor>) {
        self.view = None;
        self.layouts.clear();
        self.bring_view_up_to_date();
        if let (Some(view), Some(kept)) = (self.view.as_mut(), kept) {
            view.set_viewport_anchor(kept);
        }
    }

    pub(super) fn place_to_keep(&self) -> Option<ViewportAnchor> {
        let view = self.view.as_ref()?;
        let caret_block = self.model.selection().and_then(|selection| {
            caret_rect_in_viewport(
                view,
                &self.layouts,
                selection.head,
                self.picture(self.host_state.as_ref()?),
            )?;
            Some(selection.head.block)
        });
        let caret_block_place = caret_block.and_then(|block| view.viewport_anchor_on(block));
        caret_block_place.or_else(|| view.viewport_anchor())
    }
}

const SETTINGS_PLATFORM_OF_EVERY_HOST: SettingsPlatform = SettingsPlatform::new("any");
