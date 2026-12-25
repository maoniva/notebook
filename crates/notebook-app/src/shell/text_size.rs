use notebook_drawing::caret_rect_in_viewport;
use notebook_view::ViewportAnchor;

use super::NotebookShell;

impl NotebookShell {
    /// Every font the app draws text with, for a host to draw a glyph run of each in a frame it draws before the
    /// first, so that the graphics card's pipelines for text are ready by then. EB Garamond is among them
    /// only once a paragraph was laid out in it.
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
        let caret_block = self.model.text_selection().and_then(|selection| {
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
