use std::collections::{HashMap, HashSet};

use drawing::DisplayList;
use geometry::{WHOLE_SHARE, share_of_the_way};
use notebook_drawing::{
    APPEARANCE_PREVIEW_ROOM_ABOVE, BlockLayout, NOTE_VIEW_MARGINS, NoteDatePaint,
    TextLayoutEnvironment, Typography, ViewportPicture, draw_note_dates, draw_viewport,
    lay_out_block, lay_out_note_date,
};
use notebook_model::{BlockId, NoteBlock};
use notebook_settings::{
    BLOCK_SPACING, FIRST_LINE_INDENT, FONT, FONT_WEIGHT, LINE_HEIGHT, LIST_ITEM_SPACING,
    NOTE_DATE_FORMAT, NOTE_DATE_OPACITY, NOTE_DATE_SHOWN, NOTE_DATE_SIZE, NOTE_DATE_SPACE_BELOW,
    NOTE_SEPARATOR_OPACITY, NOTE_SEPARATOR_WIDTH, NOTE_SPACING, Setting, SettingsInEffect,
    TEXT_SIZE,
};
use notebook_view::{
    LaidOutBlock, LaidOutRun, NoteEntry, NoteSpacing, NoteViewMargins, NotebookView,
};
use text_layout::Fonts;

use sample_notes::{SAMPLE_WRITTEN_DAY, SampleNotes};

mod sample_notes;

const MORE_THAN_ANY_APPEARANCE_PREVIEW_IS_TALL: u32 = 100_000;

/// The part of the sample notes the appearance preview shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppearancePreviewPart {
    /// The heading, and the text below it.
    #[default]
    Heading,
    /// The end of one body block and the start of the next.
    BetweenBlocks,
    /// The list.
    List,
    /// The end of the first note, the note separator and the start of the second.
    BetweenNotes,
    /// The note date, or the heading while none shows.
    NoteDate,
}

impl AppearancePreviewPart {
    /// The part that `setting` affects, or `None` for a setting that affects every part or none.
    #[must_use]
    pub fn affected_by(setting: &Setting) -> Option<Self> {
        const PARTS: [(Setting, AppearancePreviewPart); 15] = [
            (FONT, AppearancePreviewPart::Heading),
            (FONT_WEIGHT, AppearancePreviewPart::Heading),
            (TEXT_SIZE, AppearancePreviewPart::Heading),
            (LINE_HEIGHT, AppearancePreviewPart::Heading),
            (BLOCK_SPACING, AppearancePreviewPart::BetweenBlocks),
            (FIRST_LINE_INDENT, AppearancePreviewPart::BetweenBlocks),
            (LIST_ITEM_SPACING, AppearancePreviewPart::List),
            (NOTE_SPACING, AppearancePreviewPart::BetweenNotes),
            (NOTE_SEPARATOR_OPACITY, AppearancePreviewPart::BetweenNotes),
            (NOTE_SEPARATOR_WIDTH, AppearancePreviewPart::BetweenNotes),
            (NOTE_DATE_SHOWN, AppearancePreviewPart::NoteDate),
            (NOTE_DATE_FORMAT, AppearancePreviewPart::NoteDate),
            (NOTE_DATE_OPACITY, AppearancePreviewPart::NoteDate),
            (NOTE_DATE_SIZE, AppearancePreviewPart::NoteDate),
            (NOTE_DATE_SPACE_BELOW, AppearancePreviewPart::NoteDate),
        ];
        PARTS
            .iter()
            .find(|(affecting, _)| affecting == setting)
            .map(|(_, part)| *part)
    }
}

/// What the appearance preview is drawn with, made as the notebook view's own are.
#[derive(Clone, Copy, Debug)]
pub struct AppearancePreviewLook<'a> {
    /// The settings the note date is written in.
    pub settings: &'a SettingsInEffect,
    /// What the sample notes are laid out in.
    pub environment: TextLayoutEnvironment,
    /// The room between notes in the app area, before it is scaled down.
    pub note_spacing: NoteSpacing,
    /// Where the preview's text lies in it, its size and its colours.
    pub picture: ViewportPicture,
    /// The part it shows.
    pub part: AppearancePreviewPart,
    /// The app area's height, which the note spacing is scaled down from.
    pub app_area_height: f32,
}

impl AppearancePreviewLook<'_> {
    fn height(&self) -> u32 {
        whole_pixels_of(self.picture.area.height)
    }

    fn margins(&self) -> NoteViewMargins {
        let share = (self.height() * WHOLE_SHARE)
            .checked_div(whole_pixels_of(self.app_area_height))
            .unwrap_or(WHOLE_SHARE);
        let scaled = |pixels: u32| {
            u32::try_from(share_of_the_way(0, u64::from(pixels), share)).unwrap_or(pixels)
        };
        NoteViewMargins {
            top_margin: scaled(NOTE_VIEW_MARGINS.top_margin),
            bottom_margin: scaled(NOTE_VIEW_MARGINS.bottom_margin),
            separator_height: NOTE_VIEW_MARGINS.separator_height,
            room_above_short_note_percent: 0,
            spacing: NoteSpacing {
                line_height: scaled(self.note_spacing.line_height),
                ..self.note_spacing
            },
        }
    }
}

fn whole_pixels_of(length: f32) -> u32 {
    u32::try_from(geometry::whole_pixels_at_most_from_zero(length)).unwrap_or(u32::MAX)
}

/// The appearance preview: sample notes, never the library's, laid out and drawn as the notebook view's are.
#[derive(Debug)]
pub struct AppearancePreview {
    notes: SampleNotes,
    laid_out_in: Option<TextLayoutEnvironment>,
    layouts: HashMap<BlockId, BlockLayout>,
}

impl Default for AppearancePreview {
    fn default() -> Self {
        Self {
            notes: SampleNotes::new(),
            laid_out_in: None,
            layouts: HashMap::new(),
        }
    }
}

impl AppearancePreview {
    /// Draws the part of the sample notes `look` names, laying the blocks out again when the text layout
    /// environment changed.
    pub fn draw(
        &mut self,
        fonts: &mut Fonts,
        look: AppearancePreviewLook<'_>,
        items: &mut DisplayList,
    ) {
        let AppearancePreviewLook {
            environment,
            picture,
            ..
        } = look;
        self.lay_out(fonts, environment);
        let view = self.view_showing(look, environment);
        items.push_all_of(&draw_viewport(&view, &self.layouts, picture, None));
        let words = look.settings.note_date_format.words(SAMPLE_WRITTEN_DAY);
        let note_dates: HashMap<_, _> = lay_out_note_date(fonts, words, environment)
            .map(|layout| (self.notes.note_shown_whole(), layout))
            .into_iter()
            .collect();
        let paint = NoteDatePaint {
            opacity: look.settings.note_date_opacity,
            selected: &HashSet::new(),
        };
        draw_note_dates(&view, &note_dates, picture, paint, items);
    }

    fn lay_out(&mut self, fonts: &mut Fonts, environment: TextLayoutEnvironment) {
        if self.laid_out_in == Some(environment) {
            return;
        }
        self.laid_out_in = Some(environment);
        self.layouts = self
            .notes
            .blocks()
            .iter()
            .zip(self.notes.list_places())
            .map(|(NoteBlock { block, .. }, place)| {
                (block.id(), lay_out_block(fonts, block, place, environment))
            })
            .collect();
    }

    fn view_showing(
        &self,
        look: AppearancePreviewLook<'_>,
        environment: TextLayoutEnvironment,
    ) -> NotebookView {
        let blocks: Vec<LaidOutBlock> = self
            .notes
            .blocks()
            .iter()
            .map(|NoteBlock { note, block }| LaidOutBlock {
                note: *note,
                block: block.id(),
                height: self.layouts[&block.id()].height(),
            })
            .collect();
        let entry = |id| NoteEntry {
            id,
            block_count: u64::MAX,
            exact_height: None,
            estimated_height: MORE_THAN_ANY_APPEARANCE_PREVIEW_IS_TALL,
        };
        let entries = vec![
            entry(self.notes.note_above()),
            entry(self.notes.note_shown_whole()),
        ];
        let note_date_height = Typography::of(environment.type_settings).note_date_height();
        let mut view = NotebookView::new(entries, look.margins(), look.height());
        view.set_note_date_height(note_date_height);
        view.set_laid_out_run(LaidOutRun {
            blocks,
            reaches_start: false,
            reaches_end: true,
        });
        view.scroll_to(self.viewport_offset_showing(look.part, &view, note_date_height));
        view
    }

    fn viewport_offset_showing(
        &self,
        part: AppearancePreviewPart,
        view: &NotebookView,
        note_date_height: u32,
    ) -> u64 {
        let top = |block: BlockId| view.placed(block).map_or(0, |placed| placed.block_top);
        let bottom = |block: BlockId| top(block) + u64::from(self.layouts[&block].height());
        let near_the_top =
            |place: u64| place.saturating_sub(u64::from(APPEARANCE_PREVIEW_ROOM_ABOVE));
        let in_the_middle =
            |place: u64| place.saturating_sub(u64::from(view.viewport_height()) / 2);
        match part {
            AppearancePreviewPart::Heading => near_the_top(top(self.notes.heading())),
            AppearancePreviewPart::NoteDate => {
                near_the_top(top(self.notes.heading()).saturating_sub(u64::from(note_date_height)))
            }
            AppearancePreviewPart::BetweenBlocks => {
                in_the_middle(top(self.notes.second_body_block()))
            }
            AppearancePreviewPart::List => in_the_middle(u64::midpoint(
                top(self.notes.first_item()),
                bottom(self.notes.last_item()),
            )),
            AppearancePreviewPart::BetweenNotes => {
                in_the_middle(view.note_separators().first().copied().unwrap_or(0))
            }
        }
    }
}
