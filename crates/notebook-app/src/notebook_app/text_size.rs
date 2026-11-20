use host_contract::{EventOutcome, HostRequest, HostState, HostTime};
use notebook_drawing::caret_rect_in_viewport;
use notebook_editor::TextSizeChange;
use notebook_view::ViewportAnchor;

use super::{NotebookApp, scrolling_for};
use crate::environment::picture;
use crate::settings::{DEFAULT_TEXT_SIZE, TEXT_SIZES};

impl NotebookApp {
    /// The text size blocks are laid out in, in whole pixels.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub const fn text_size(&self) -> u16 {
        self.text_size
    }

    /// The same app, opening at the text size of the steps nearest `default_text_size` when the library holds none
    /// and going back to it with the key for the default text size, in place of the size the platform sets body
    /// text at (`Preferences::body_text_size`).
    ///
    /// A script is written at the text size its literals were worked out at, so this is how it keeps them whatever
    /// the platform's size.
    #[must_use]
    pub fn with_default_text_size(mut self, default_text_size: u16) -> Self {
        let nearest = nearest_text_size(u32::from(default_text_size));
        self.chosen_default_text_size = Some(nearest);
        self.default_text_size = nearest;
        self.text_size = nearest;
        self
    }

    pub(super) fn default_text_size_on(&self, state: HostState) -> u16 {
        self.chosen_default_text_size
            .unwrap_or_else(|| nearest_text_size(u32::from(state.preferences.body_text_size)))
    }

    pub(super) fn text_size_at_start(&mut self) -> u16 {
        self.library.wait_for_replies();
        self.library
            .text_size()
            .map_or(self.default_text_size, nearest_text_size)
    }

    pub(super) fn change_text_size(
        &mut self,
        change: TextSizeChange,
        time: HostTime,
    ) -> EventOutcome {
        let text_size = stepped_text_size(self.text_size, change, self.default_text_size);
        if text_size == self.text_size {
            return EventOutcome::Handled;
        }
        let kept = self.place_to_keep();
        self.text_size = text_size;
        self.library
            .change_text_size(u32::from(text_size), self.wall_time(time));
        self.ask_for_the_save_wake();
        if let Some(state) = self.host_state {
            self.scrolling = scrolling_for(state, text_size);
        }
        self.caret_goal = None;
        self.lay_out_anew(kept);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(false);
        EventOutcome::Handled
    }

    pub(super) fn lay_out_anew(&mut self, kept: Option<ViewportAnchor>) {
        self.view = None;
        self.layouts.clear();
        self.bring_view_up_to_date();
        if let (Some(view), Some(kept)) = (self.view.as_mut(), kept) {
            view.set_viewport_anchor(kept);
        }
    }

    fn place_to_keep(&self) -> Option<ViewportAnchor> {
        let view = self.view.as_ref()?;
        let caret_block = self.selection.and_then(|selection| {
            caret_rect_in_viewport(
                view,
                &self.layouts,
                selection.head,
                picture(self.host_state?),
            )?;
            Some(selection.head.block)
        });
        let caret_block_place = caret_block.and_then(|block| {
            let placed = view
                .laid_out_blocks()
                .iter()
                .find(|placed| placed.block == block)?;
            let block_top = i64::try_from(placed.block_top).ok()?;
            let viewport_offset = i64::try_from(view.viewport_offset()).ok()?;
            Some(ViewportAnchor {
                block,
                distance_below_viewport_top: block_top - viewport_offset,
            })
        });
        caret_block_place.or_else(|| view.viewport_anchor())
    }
}

fn nearest_text_size(saved: u32) -> u16 {
    TEXT_SIZES
        .into_iter()
        .min_by_key(|text_size| u32::from(*text_size).abs_diff(saved))
        .unwrap_or(DEFAULT_TEXT_SIZE)
}

fn stepped_text_size(text_size: u16, change: TextSizeChange, default_text_size: u16) -> u16 {
    let larger = TEXT_SIZES.into_iter().find(|size| *size > text_size);
    let smaller = TEXT_SIZES.into_iter().rev().find(|size| *size < text_size);
    match change {
        TextSizeChange::Larger => larger.unwrap_or(text_size),
        TextSizeChange::Smaller => smaller.unwrap_or(text_size),
        TextSizeChange::Default => default_text_size,
    }
}
