use std::collections::{HashMap, HashSet};

use drawing::DisplayList;
use geometry::{Size, WHOLE_SHARE, share_of_the_way};
use notebook_drawing::{
    APPEARANCE_PREVIEW_ROOM_ABOVE, BlockLayout, DEFAULT_TEXT_WIDTH, NOTE_VIEW_MARGINS,
    NoteDatePaint, TextLayoutEnvironment, Theme, Typography, ViewportPicture, draw_note_dates,
    draw_viewport, lay_out_block, lay_out_note_date,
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

use crate::environment::TextColumn;
use crate::shell::{note_separator_look_in, note_spacing_in, type_settings_in};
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

/// What the appearance preview is drawn with.
#[derive(Clone, Copy, Debug)]
pub struct AppearancePreviewLook<'a> {
    /// The settings it shows.
    pub settings: &'a SettingsInEffect,
    /// The part it shows.
    pub part: AppearancePreviewPart,
    /// The colours of the mode in effect.
    pub theme: Theme,
    /// Its size.
    pub size: Size,
    /// The app area's height, which the note spacing is scaled down from.
    pub app_area_height: f32,
}

impl AppearancePreviewLook<'_> {
    fn text_column(&self) -> TextColumn {
        TextColumn {
            left: 0.0,
            width: geometry::whole_pixels_u16(whole_pixels_of(self.size.width)),
            widest_text: DEFAULT_TEXT_WIDTH,
        }
    }

    fn environment(&self) -> TextLayoutEnvironment {
        TextLayoutEnvironment {
            text_width: self.text_column().text_width(),
            type_settings: type_settings_in(self.settings),
        }
    }

    fn height(&self) -> u32 {
        whole_pixels_of(self.size.height)
    }

    fn picture(&self) -> ViewportPicture {
        let text_column = self.text_column();
        ViewportPicture {
            area: self.size,
            text_left: text_column.text_left(),
            text_width: text_column.text_width(),
            theme: self.theme,
            bounce: 0,
            scroller_fraction: 0.0,
            viewport_below_content_origin: 0,
            note_separator: note_separator_look_in(self.settings),
        }
    }

    fn margins(&self) -> NoteViewMargins {
        let share = (self.height() * WHOLE_SHARE)
            .checked_div(whole_pixels_of(self.app_area_height))
            .unwrap_or(WHOLE_SHARE);
        let scaled = |pixels: u32| {
            u32::try_from(share_of_the_way(0, u64::from(pixels), share)).unwrap_or(pixels)
        };
        let spacing = note_spacing_in(self.settings);
        NoteViewMargins {
            top_margin: scaled(NOTE_VIEW_MARGINS.top_margin),
            bottom_margin: scaled(NOTE_VIEW_MARGINS.bottom_margin),
            separator_height: NOTE_VIEW_MARGINS.separator_height,
            room_above_short_note_percent: 0,
            spacing: NoteSpacing {
                line_height: scaled(spacing.line_height),
                ..spacing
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

impl AppearancePreview {
    /// The appearance preview, with nothing laid out.
    pub fn new() -> Self {
        Self {
            notes: SampleNotes::new(),
            laid_out_in: None,
            layouts: HashMap::new(),
        }
    }

    /// Draws the part of the sample notes `look` names, laying the blocks out again when the text layout
    /// environment changed.
    pub fn draw(
        &mut self,
        fonts: &mut Fonts,
        look: AppearancePreviewLook<'_>,
        items: &mut DisplayList,
    ) {
        let environment = look.environment();
        self.lay_out(fonts, environment);
        let view = self.view_showing(look, environment);
        let picture = look.picture();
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
        for note_date in draw_note_dates(
            &view,
            &note_dates,
            picture,
            paint,
            &view.stretch_of_whole_parts(),
        ) {
            items.push_all_of(&note_date.items);
        }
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
