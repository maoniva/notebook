use notebook_drawing::caret_rect_in_viewport;
use notebook_view::ViewportAnchor;

use text_layout::{FontFamily, Fonts};

use super::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct FamilyFingerprint {
    family: FontFamily,
    pub(super) bytes: [u8; 8],
}

impl FamilyFingerprint {
    pub(super) fn of_inter(fonts: &Fonts) -> Self {
        Self {
            family: FontFamily::Inter,
            bytes: fonts.layout_fingerprint(),
        }
    }
}

impl NotebookShell {
    /// Every font the app draws text with, for a host to draw a glyph run of each in a frame it draws before the
    /// first, so that the graphics card's pipelines for text are ready by then. EB Garamond and the
    /// system's own font are among them only once a paragraph was laid out in them.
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
        self.layout_fingerprint = FamilyFingerprint::of_inter(&self.fonts);
    }

    /// Sets the notes and the labels in the system's own font from `files`, which a program finds through its host.
    pub fn with_system_font_files(&mut self, files: &host_contract::SystemFontFiles) {
        self.fonts
            .name_system_font_files(&files.upright, &files.italic);
        interface_kit::draw_labels_in_system_font(files);
    }

    pub(super) fn take_layout_fingerprint_of(&mut self, family: FontFamily) {
        if self.layout_fingerprint.family != family {
            self.layout_fingerprint = FamilyFingerprint {
                family,
                bytes: self.fonts.layout_fingerprint_in(family),
            };
        }
    }

    pub(super) fn drop_notebook_view(&mut self) {
        self.view = None;
        self.easing_text.leave_nothing_to_ease();
        self.layouts.clear();
    }

    pub(super) fn lay_out_anew(&mut self, kept: Option<ViewportAnchor>) {
        self.drop_notebook_view();
        self.bring_view_up_to_date();
        if let (Some(view), Some(kept)) = (self.view.as_mut(), kept) {
            view.set_viewport_anchor(kept);
        }
    }

    pub(super) fn place_to_keep(&self) -> Option<ViewportAnchor> {
        let view = self.view.as_ref()?;
        let caret_block = self.model.text_selection().and_then(|selection| {
            let state = self.host_state.as_ref()?;
            let caret =
                caret_rect_in_viewport(view, &self.layouts, selection.head, self.picture(state))?;
            let sheet_height = state.sheet.map_or(0.0, |sheet| sheet.size.height);
            let shows_above_the_sheet = caret.origin.y < state.area.size.height - sheet_height;
            shows_above_the_sheet.then_some(selection.head.block)
        });
        let caret_block_place = caret_block.and_then(|block| view.viewport_anchor_on(block));
        caret_block_place.or_else(|| view.viewport_anchor())
    }
}
