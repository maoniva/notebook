use std::sync::Arc;

use host_contract::{Appearance, AppearanceAsked, HostRequest, HostState, HostTime, PointerKind};
use interface_kit::{SHEET_VERSIONS, Version, VersionOnEachPlatform, sheet_version_on};
use notebook_drawing::{
    DEFAULT_SIDE_MARGIN, DEFAULT_TEXT_SIZE, DEFAULT_TEXT_WIDTH, NOTE_VIEW_MARGINS,
    NoteDateTypeSettings, NoteSeparatorLook, TextColumnSides, TypeSettings, Typography,
};
use notebook_editor::Action;
use notebook_model::{NotebookId, SettingValue};
use notebook_settings::{
    AppearanceMode, CapitalsInEffect, Font, NoteDateShown, Setting, SettingChange, Settings,
    SettingsDeviceFacts, SettingsInEffect, SettingsPlatform, SpellingInEffect,
};
use notebook_settings_pane::{SettingsPaneAction, ShownSettings};
use notebook_view::{NoteSpacing, NoteViewMargins, ViewportAnchor};
use text_layout::FontFamily;

use super::NotebookShell;

#[derive(Clone, Debug, Default)]
pub(super) struct ShellSettings {
    in_effect: Option<SettingsInEffect>,
    spelling_in_effect: Option<SpellingInEffect>,
    capitals_in_effect: Option<CapitalsInEffect>,
    typography_in_effect: Option<Typography>,
    in_settings_pane: Option<Arc<ShownSettings>>,
    followed_with_the_next_frame: bool,
    chosen_body_text_size: Option<u16>,
    platform_appearance: Option<Appearance>,
    appearance_asked: Option<AppearanceAsked>,
    pane_lies_in_our_panel_on_ios: bool,
}

impl ShellSettings {
    pub(super) const fn in_effect(&self) -> Option<&SettingsInEffect> {
        self.in_effect.as_ref()
    }

    pub(super) const fn spelling_in_effect(&self) -> Option<SpellingInEffect> {
        self.spelling_in_effect
    }

    pub(super) const fn capitals_in_effect(&self) -> Option<CapitalsInEffect> {
        self.capitals_in_effect
    }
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

    pub(super) fn type_settings(&self) -> TypeSettings {
        self.settings.in_effect().map_or(
            TypeSettings::at_text_size(DEFAULT_TEXT_SIZE),
            type_settings_in,
        )
    }

    pub(super) fn typography(&self) -> Typography {
        self.settings
            .typography_in_effect
            .unwrap_or_else(|| Typography::of(self.type_settings()))
    }

    pub(super) fn body_line_height(&self) -> u16 {
        self.typography().body.paragraph.line_height
    }

    pub(super) fn note_view_margins(&self) -> NoteViewMargins {
        NoteViewMargins {
            spacing: self.note_spacing(),
            ..NOTE_VIEW_MARGINS
        }
    }

    fn note_spacing(&self) -> NoteSpacing {
        self.settings
            .in_effect
            .as_ref()
            .map_or(NoteSpacing::WIDEST, note_spacing_in)
    }

    pub(super) fn note_separator_look(&self) -> NoteSeparatorLook {
        self.settings
            .in_effect
            .as_ref()
            .map_or(NoteSeparatorLook::DEFAULT, note_separator_look_in)
    }

    pub(super) fn widest_text(&self, state: &HostState) -> u16 {
        self.settings
            .in_effect
            .as_ref()
            .filter(|_| state.abilities.primary_pointer != PointerKind::Finger)
            .and_then(|in_effect| u16::try_from(in_effect.text_width).ok())
            .unwrap_or(DEFAULT_TEXT_WIDTH)
    }

    pub(super) fn text_column_sides(&self, state: &HostState) -> TextColumnSides {
        if state.abilities.primary_pointer != PointerKind::Finger {
            return TextColumnSides::DEFAULT;
        }
        let side_margin = self
            .settings
            .in_effect
            .as_ref()
            .map_or(DEFAULT_SIDE_MARGIN, |in_effect| in_effect.side_margin);
        TextColumnSides::clear_of(state.area.covered, side_margin)
    }

    pub(crate) const fn settings_in_effect(&self) -> Option<&SettingsInEffect> {
        self.settings.in_effect.as_ref()
    }

    pub(crate) const fn settings_in_settings_pane(&self) -> Option<&Arc<ShownSettings>> {
        self.settings.in_settings_pane.as_ref()
    }

    pub(super) fn settings_pane_lies_in_the_platforms_sheet(&self) -> bool {
        let versions = self.versions_of_settings_pane_sheet();
        self.model.settings_pane_open()
            && self.host_state_is(|host| {
                sheet_version_on(versions, &host.abilities) == Version::Platform
            })
    }

    pub(crate) const fn versions_of_settings_pane_sheet(&self) -> VersionOnEachPlatform {
        if self.settings.pane_lies_in_our_panel_on_ios {
            SHEET_VERSIONS.with_ours_on_ios()
        } else {
            SHEET_VERSIONS
        }
    }

    /// Shows the settings pane in the kit's panel on an iPhone too, where the platform's sheet shows otherwise.
    pub const fn with_settings_in_our_panel_on_ios(&mut self) {
        self.settings.pane_lies_in_our_panel_on_ios = true;
    }

    /// Does what a control of the settings pane asks for.
    pub fn take_settings_pane_action(&mut self, action: SettingsPaneAction) {
        let applied = match action {
            SettingsPaneAction::ResetAppearance => Some(Action::ResetAppearance),
            SettingsPaneAction::Close => Some(Action::CloseSettingsPane),
            SettingsPaneAction::Set {
                setting,
                value,
                settled,
            } => Some(Action::SetSetting {
                setting,
                value,
                settled,
            }),
            SettingsPaneAction::ChooseCustomNoteDateFormat => {
                self.choose_custom_note_date_format();
                None
            }
            SettingsPaneAction::TypeCustomNoteDateFormat(typed) => {
                self.type_custom_note_date_format(typed);
                None
            }
            SettingsPaneAction::FinishCustomNoteDateFormat(end) => {
                self.finish_custom_note_date_format(end);
                None
            }
        };
        if let Some(action) = applied {
            let _ = self.apply_action(action, self.last_event_time);
        }
        self.requests.push(HostRequest::Frame);
    }

    pub(crate) fn setting_in_effect(&self, setting: &Setting) -> Option<SettingValue> {
        let in_effect = self.settings.in_effect.as_ref()?;
        in_effect
            .value(setting)
            .or_else(|| Some(self.library.settings()?.value_in_effect(None, setting)))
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

    /// Puts the appearance of the mode in effect in place of the platform's own in `state`, which the host sends as it
    /// starts the app and as the platform changes, so that every view reads the appearance the app draws in. The
    /// settings are held first as the app starts, since the first frame is drawn in the mode they give.
    pub fn draw_in_mode_in_effect(&mut self, state: &mut HostState) {
        if self.host_state.is_none() {
            self.hold_settings_at_start(state);
        }
        self.settings.platform_appearance = Some(state.preferences.appearance);
        state.preferences.appearance = self.appearance_in_effect(state.preferences.appearance);
    }

    /// The host's state with the appearance of the mode in effect, once that is no longer the one the app draws in.
    #[must_use]
    pub fn state_in_changed_mode(&self) -> Option<HostState> {
        let state = self.host_state()?;
        let appearance = self.appearance_in_effect(self.settings.platform_appearance?);
        if appearance == state.preferences.appearance {
            return None;
        }
        let mut state = state.clone();
        state.preferences.appearance = appearance;
        Some(state)
    }

    fn appearance_in_effect(&self, platform: Appearance) -> Appearance {
        self.appearance_chosen().on_platform(platform)
    }

    fn appearance_chosen(&self) -> AppearanceAsked {
        let mode = self
            .settings
            .in_effect
            .as_ref()
            .map_or(AppearanceMode::System, |in_effect| {
                in_effect.appearance_mode
            });
        match mode {
            AppearanceMode::System => AppearanceAsked::PlatformsOwn,
            AppearanceMode::Light => AppearanceAsked::Always(Appearance::Light),
            AppearanceMode::Dark => AppearanceAsked::Always(Appearance::Dark),
        }
    }

    fn ask_host_for_the_appearance_chosen(&mut self) {
        let chosen = self.appearance_chosen();
        if self.settings.appearance_asked != Some(chosen) {
            self.settings.appearance_asked = Some(chosen);
            self.requests.push(HostRequest::SetAppearance(chosen));
        }
    }

    fn hold_settings_at_start(&mut self, state: &HostState) {
        self.library.wait_for_replies();
        self.library.hold_settings(SettingsDeviceFacts {
            settings_platform: SettingsPlatform::new(state.abilities.settings_platform),
            body_text_size: self
                .settings
                .chosen_body_text_size
                .unwrap_or(state.preferences.body_text_size),
            replaces_misspelled_words: state.preferences.replaces_misspelled_words,
            capitalizes_sentences: state.preferences.capitalizes_sentences,
        });
        self.follow_typing_settings();
        self.follow_settings_in_settings_pane();
        self.hold_settings_in_effect(self.settings_in_effect_in(None));
    }

    pub(super) fn follow_platforms_typing_switches(&mut self, state: &HostState) {
        self.library.follow_platform_replacing_misspelled_words(
            state.preferences.replaces_misspelled_words,
        );
        self.library
            .follow_platform_capitalizing_sentences(state.preferences.capitalizes_sentences);
        self.follow_typing_settings();
    }

    fn follow_typing_settings(&mut self) {
        self.follow_spelling_settings();
        self.follow_capitals_setting();
    }

    fn follow_spelling_settings(&mut self) {
        let now = self.library.settings().map(Settings::spelling_in_effect);
        let before = std::mem::replace(&mut self.settings.spelling_in_effect, now);
        let (Some(before), Some(now)) = (before, now) else {
            return;
        };
        if before.check_spelling != now.check_spelling {
            self.forget_pressed_switch_label();
        }
        if before.check_spelling && !now.check_spelling {
            self.forget_misspelled_words();
        }
        if before.correct_spelling && !now.correct_spelling {
            self.ask_again_by_the_switches_now();
        }
    }

    fn follow_capitals_setting(&mut self) {
        let now = self.library.settings().map(Settings::capitals_in_effect);
        let before = std::mem::replace(&mut self.settings.capitals_in_effect, now);
        let (Some(before), Some(now)) = (before, now) else {
            return;
        };
        if before == now {
            return;
        }
        let capitals_turned = before.are_on() != now.are_on();
        if capitals_turned {
            self.forget_pressed_switch_label();
        }
        if !self.asks_about_typed_text() {
            self.forget_typed_text();
        } else if capitals_turned {
            self.ask_again_by_the_switches_now();
        }
        self.tell_text_input_of_the_capitals_chosen();
    }

    fn follow_settings_in_settings_pane(&mut self) {
        let pattern_before = self.note_date_pattern_in_settings_pane();
        self.settings.in_settings_pane = self.library.settings().map(|settings| {
            Arc::new(ShownSettings {
                library: settings.in_effect_in(None),
                defaults: settings.defaults(),
            })
        });
        self.end_custom_note_date_format_as_another_pattern_is_stored(pattern_before.as_deref());
    }

    pub(super) fn settings_in_effect_in(
        &self,
        notebook: Option<NotebookId>,
    ) -> Option<SettingsInEffect> {
        let settings = self.library.settings()?;
        Some(settings.in_effect_in(notebook))
    }

    pub(super) fn hold_settings_in_effect(&mut self, in_effect: Option<SettingsInEffect>) {
        self.settings.typography_in_effect = in_effect
            .as_ref()
            .map(|in_effect| Typography::of(type_settings_in(in_effect)));
        self.settings.in_effect = in_effect;
        self.take_layout_fingerprint_of(self.type_settings().family);
        self.let_side_panels_follow_the_text_width();
        self.ask_host_for_the_appearance_chosen();
    }

    pub(super) fn follow_changed_settings(&mut self, kept: Option<ViewportAnchor>) {
        self.settings.followed_with_the_next_frame = false;
        self.follow_settings_in_settings_pane();
        let environment_before = self.text_layout_environment_now();
        let spacing_before = self.note_spacing();
        self.hold_settings_in_effect(self.settings_in_effect_in(self.model.current_notebook()));
        if self.text_layout_environment_now() != environment_before {
            self.note_text_column_laid_out_now();
            self.lay_out_anew(kept);
            self.report_own_change(false);
        } else if self.note_spacing() != spacing_before {
            self.place_note_views_anew(kept);
            self.report_own_change(false);
        }
    }

    fn place_note_views_anew(&mut self, kept: Option<ViewportAnchor>) {
        let spacing = self.note_spacing();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        view.set_note_spacing(spacing);
        if let Some(kept) = kept {
            view.set_viewport_anchor(kept);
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
        let settled = changes
            .iter()
            .any(|change| !matches!(change, SettingChange::Set { settled: false, .. }));
        for change in changes {
            self.library.change_setting(change, self.wall_time(time));
        }
        self.follow_typing_settings();
        self.ask_for_the_save_wake();
        self.requests.push(HostRequest::Frame);
        if settled {
            self.follow_changed_settings(kept);
        } else {
            self.follow_settings_in_settings_pane();
            self.settings.followed_with_the_next_frame = true;
        }
    }

    pub(super) fn follow_settings_changed_since_the_last_frame(&mut self) {
        if self.settings.followed_with_the_next_frame {
            self.follow_changed_settings(self.place_to_keep());
        }
    }

    pub(super) fn take_settings_of_notebook_shown(&mut self) {
        let shown = self
            .model
            .current_notebook()
            .or_else(|| self.library.notebook().map(|notebook| notebook.id));
        self.hold_settings_in_effect(self.settings_in_effect_in(shown));
    }
}

/// The settings in effect that the type and spacing of the blocks and note dates are made from. A font without every
/// weight is laid out at its lightest.
pub const fn type_settings_in(in_effect: &SettingsInEffect) -> TypeSettings {
    let family = family_of(in_effect.font);
    TypeSettings {
        family,
        text_size: in_effect.text_size,
        line_height: in_effect.line_height,
        weight: if in_effect.font.has_every_weight() {
            in_effect.font_weight
        } else {
            *family.weights().start()
        },
        block_spacing: in_effect.block_spacing,
        list_item_spacing: in_effect.list_item_spacing,
        first_line_indent: in_effect.first_line_indent,
        note_date: match in_effect.note_date_shown {
            NoteDateShown::None => None,
            NoteDateShown::Written | NoteDateShown::Modified => Some(NoteDateTypeSettings {
                size: in_effect.note_date_size,
                space_below: in_effect.note_date_space_below,
            }),
        },
    }
}

fn note_spacing_in(in_effect: &SettingsInEffect) -> NoteSpacing {
    NoteSpacing {
        line_height: type_settings_in(in_effect).line_in_ten_thousandths(),
        share: in_effect.note_spacing,
    }
}

const fn note_separator_look_in(in_effect: &SettingsInEffect) -> NoteSeparatorLook {
    NoteSeparatorLook {
        opacity_share: in_effect.note_separator_opacity,
        width_share: in_effect.note_separator_width,
    }
}

const fn family_of(font: Font) -> FontFamily {
    match font {
        Font::System => FontFamily::System,
        Font::EbGaramond => FontFamily::EbGaramond,
    }
}
