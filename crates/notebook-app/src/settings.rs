use notebook_view::NoteViewMargins;

pub const TEXT_SIZE: u16 = 17;
pub const LONGEST_TEXT_WIDTH: u16 = 640;
pub const SIDE_MARGIN: u16 = 24;
pub const SCROLL_LINE_IN_TEXT_LINES: u16 = 3;
pub const SCREENS_LOADED_AROUND_VIEWPORT: u64 = 1;
pub const SCREENS_KEPT_AROUND_VIEWPORT: u64 = 3;

pub const NOTE_VIEW_MARGINS: NoteViewMargins = NoteViewMargins {
    top_margin: 64,
    bottom_margin: 64,
    separator_height: 1,
};
