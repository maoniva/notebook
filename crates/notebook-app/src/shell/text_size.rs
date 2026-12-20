use host_contract::{HostRequest, HostState, HostTime};
use notebook_drawing::{DEFAULT_TEXT_SIZE, TEXT_SIZES, caret_rect_in_viewport};
use notebook_editor::InterfaceModel;
use notebook_model::SettingValue;
use notebook_settings::{
    SettingChange, SettingsDeviceFacts, SettingsHolder, SettingsPlatform, TEXT_SIZE,
};
use notebook_view::ViewportAnchor;

use super::NotebookShell;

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

    /// The text size blocks are laid out in, in whole pixels.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub const fn text_size(&self) -> u16 {
        self.model.text_size()
    }

    /// Opens at the text size of the steps nearest `default_text_size` when the library holds none
    /// and going back to it with the key for the default text size, in place of the size the platform sets body
    /// text at (`Preferences::body_text_size`).
    ///
    /// A script is written at the text size its literals were worked out at, so this is how it keeps them whatever
    /// the platform's size.
    pub fn with_default_text_size(&mut self, default_text_size: u16) {
        let nearest = nearest_text_size(u32::from(default_text_size));
        self.chosen_default_text_size = Some(nearest);
        self.model = InterfaceModel::new(nearest, text_size_steps(nearest));
    }

    pub(super) fn default_text_size_on(&self, state: HostState) -> u16 {
        self.chosen_default_text_size
            .unwrap_or_else(|| nearest_text_size(u32::from(state.preferences.body_text_size)))
    }

    pub(super) fn text_size_at_start(&mut self, default_text_size: u16) -> u16 {
        self.library.wait_for_replies();
        self.library.hold_settings(SettingsDeviceFacts {
            settings_platform: SETTINGS_PLATFORM_UNTIL_THE_HOST_NAMES_ONE,
            body_text_size: default_text_size,
        });
        let library_text_size = self
            .library
            .settings()
            .and_then(|settings| settings.library_value(&TEXT_SIZE));
        match library_text_size {
            Some(SettingValue::Number(text_size)) => u32::try_from(text_size)
                .ok()
                .filter(|text_size| *text_size > 0)
                .map_or(default_text_size, nearest_text_size),
            _ => default_text_size,
        }
    }

    pub(super) fn follow_text_size(&mut self, kept: Option<ViewportAnchor>, time: HostTime) {
        let text_size = self.model.text_size();
        let change = SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &TEXT_SIZE,
            value: SettingValue::Number(i64::from(text_size)),
            settled: true,
        };
        self.library.change_setting(change, self.wall_time(time));
        self.ask_for_the_save_wake();
        self.lay_out_anew(kept);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(false);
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
                self.picture(self.host_state?),
            )?;
            Some(selection.head.block)
        });
        let caret_block_place = caret_block.and_then(|block| view.viewport_anchor_on(block));
        caret_block_place.or_else(|| view.viewport_anchor())
    }
}

const SETTINGS_PLATFORM_UNTIL_THE_HOST_NAMES_ONE: SettingsPlatform = SettingsPlatform::new("any");

fn nearest_text_size(saved: u32) -> u16 {
    TEXT_SIZES
        .into_iter()
        .min_by_key(|text_size| u32::from(*text_size).abs_diff(saved))
        .unwrap_or(DEFAULT_TEXT_SIZE)
}

pub(super) const fn text_size_steps(default: u16) -> notebook_editor::TextSizeSteps {
    notebook_editor::TextSizeSteps {
        sizes: &TEXT_SIZES,
        default,
    }
}
