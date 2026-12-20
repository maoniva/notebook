use interface_kit::{Picture, PictureStep};

use PictureStep::{CubicTo, Dot, LineTo, MoveTo};

const DASH_START: f32 = 2.4;
const DASH_END: f32 = 5.2;
const LIST_LINE_START: f32 = 9.0;
const LINE_END: f32 = 22.0;

/// Three dots, each before a line: what the list control shows when a press makes bullets.
pub const BULLET_LIST: Picture = Picture {
    steps: &[
        Dot(4.0, 6.0, 1.9),
        Dot(4.0, 12.0, 1.9),
        Dot(4.0, 18.0, 1.9),
        MoveTo(LIST_LINE_START, 6.0),
        LineTo(LINE_END, 6.0),
        MoveTo(LIST_LINE_START, 12.0),
        LineTo(LINE_END, 12.0),
        MoveTo(LIST_LINE_START, 18.0),
        LineTo(LINE_END, 18.0),
    ],
};

/// Three dashes, each before a line: what the list control shows when a press makes dashes.
pub const DASH_LIST: Picture = Picture {
    steps: &[
        MoveTo(DASH_START, 6.0),
        LineTo(DASH_END, 6.0),
        MoveTo(DASH_START, 12.0),
        LineTo(DASH_END, 12.0),
        MoveTo(DASH_START, 18.0),
        LineTo(DASH_END, 18.0),
        MoveTo(LIST_LINE_START, 6.0),
        LineTo(LINE_END, 6.0),
        MoveTo(LIST_LINE_START, 12.0),
        LineTo(LINE_END, 12.0),
        MoveTo(LIST_LINE_START, 18.0),
        LineTo(LINE_END, 18.0),
    ],
};

/// A 1, a 2 and a 3, each before a line: what the list control shows when a press makes a numbered list.
pub const NUMBERED_LIST: Picture = Picture {
    steps: &[
        MoveTo(2.6, 4.4),
        LineTo(4.0, 3.4),
        LineTo(4.0, 8.4),
        MoveTo(2.4, 10.6),
        CubicTo(2.8, 9.2, 5.6, 9.2, 5.6, 11.0),
        CubicTo(5.6, 12.2, 2.4, 13.4, 2.4, 14.6),
        LineTo(5.8, 14.6),
        MoveTo(2.4, 16.2),
        CubicTo(3.4, 15.2, 5.8, 15.6, 5.6, 17.2),
        CubicTo(5.4, 18.2, 4.4, 18.4, 3.8, 18.4),
        CubicTo(4.6, 18.4, 5.8, 18.8, 5.6, 19.8),
        CubicTo(5.4, 21.2, 3.2, 21.4, 2.4, 20.6),
        MoveTo(LIST_LINE_START, 6.0),
        LineTo(LINE_END, 6.0),
        MoveTo(LIST_LINE_START, 12.0),
        LineTo(LINE_END, 12.0),
        MoveTo(LIST_LINE_START, 18.0),
        LineTo(LINE_END, 18.0),
    ],
};

/// Two ticks, each before a line: what the list control shows when a press makes a checkbox list.
pub const CHECKBOX_LIST: Picture = Picture {
    steps: &[
        MoveTo(1.8, 7.2),
        LineTo(3.6, 9.0),
        LineTo(7.0, 4.6),
        MoveTo(1.8, 16.2),
        LineTo(3.6, 18.0),
        LineTo(7.0, 13.6),
        MoveTo(10.0, 7.0),
        LineTo(LINE_END, 7.0),
        MoveTo(10.0, 16.0),
        LineTo(LINE_END, 16.0),
    ],
};

/// Four lines from the left edge, long and short: what the list control shows when a press ends the list.
pub const NO_LIST: Picture = Picture {
    steps: &[
        MoveTo(3.0, 5.0),
        LineTo(21.0, 5.0),
        MoveTo(3.0, 10.0),
        LineTo(15.0, 10.0),
        MoveTo(3.0, 15.0),
        LineTo(21.0, 15.0),
        MoveTo(3.0, 20.0),
        LineTo(15.0, 20.0),
    ],
};

/// Lines with an arrow pointing back to the left: outdent.
pub const OUTDENT: Picture = Picture {
    steps: &[
        MoveTo(3.0, 4.0),
        LineTo(21.0, 4.0),
        MoveTo(11.0, 10.0),
        LineTo(21.0, 10.0),
        MoveTo(11.0, 15.0),
        LineTo(21.0, 15.0),
        MoveTo(3.0, 21.0),
        LineTo(21.0, 21.0),
        MoveTo(7.0, 9.0),
        LineTo(3.5, 12.5),
        LineTo(7.0, 16.0),
    ],
};

/// Lines with an arrow pointing in to the right: indent.
pub const INDENT: Picture = Picture {
    steps: &[
        MoveTo(3.0, 4.0),
        LineTo(21.0, 4.0),
        MoveTo(11.0, 10.0),
        LineTo(21.0, 10.0),
        MoveTo(11.0, 15.0),
        LineTo(21.0, 15.0),
        MoveTo(3.0, 21.0),
        LineTo(21.0, 21.0),
        MoveTo(3.5, 9.0),
        LineTo(7.0, 12.5),
        LineTo(3.5, 16.0),
    ],
};

/// An arrow that turns back to point left: undo.
pub const UNDO: Picture = Picture {
    steps: &[
        MoveTo(4.0, 9.0),
        LineTo(14.5, 9.0),
        CubicTo(21.5, 9.0, 21.5, 20.0, 14.5, 20.0),
        LineTo(9.0, 20.0),
        MoveTo(8.5, 4.5),
        LineTo(4.0, 9.0),
        LineTo(8.5, 13.5),
    ],
};

/// An arrow that turns back to point right: redo.
pub const REDO: Picture = Picture {
    steps: &[
        MoveTo(20.0, 9.0),
        LineTo(9.5, 9.0),
        CubicTo(2.5, 9.0, 2.5, 20.0, 9.5, 20.0),
        LineTo(15.0, 20.0),
        MoveTo(15.5, 4.5),
        LineTo(20.0, 9.0),
        LineTo(15.5, 13.5),
    ],
};

/// Three dots in a line: more.
pub const MORE: Picture = Picture {
    steps: &[
        Dot(4.5, 12.0, 2.0),
        Dot(12.0, 12.0, 2.0),
        Dot(19.5, 12.0, 2.0),
    ],
};
