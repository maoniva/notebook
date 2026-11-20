use drawing::Colour;
use host_contract::PointerKind;
use text_layout::{ParagraphStyle, TextColours};

/// The design values controls are laid out and drawn with: their sizes, corners and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The sizes, for the pointer the controls are pressed with.
    pub sizes: ControlSizes,
    /// How long a control takes to fade in, in milliseconds.
    pub fade_in_millis: u16,
    /// How long a control takes to fade out, in milliseconds.
    pub fade_out_millis: u16,
    /// A row's hairline edge, drawn over its fill.
    pub row_edge: Colour,
    /// The see-through fill of a row behind its controls.
    pub row_fill: Colour,
    /// The shadow behind a row, a pixel wider on each side and a pixel lower.
    pub row_shadow: Colour,
    /// The fill of a control the mouse is over: like the others, the ink mixed into the paper, opaque, so that a
    /// label is drawn over one fill.
    pub hovered_fill: Colour,
    /// The fill of a control that is shown on.
    pub on_fill: Colour,
    /// The fill of a control held down by the pointer.
    pub held_fill: Colour,
    /// The line between two groups of controls.
    pub divider: Colour,
    /// The track behind the segments of a segmented control.
    pub segment_track: Colour,
    /// The raised fill of the segment that is on.
    pub segment_on_fill: Colour,
    /// The ring around a focused control.
    pub focus_ring: Colour,
    /// A label's glyphs and lines, and a picture's.
    pub ink: Colour,
    /// A disabled control's label and picture.
    pub disabled_ink: Colour,
    /// The fill behind a label's highlighted text.
    pub label_highlight: Colour,
}

/// The sizes controls are laid out with, in pixels, for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ControlSizes {
    /// The width and height of a square control, and the height of every control.
    pub control_size: u16,
    /// The width and height of a picture on a control.
    pub picture_size: u16,
    /// The room between two items of a row side by side.
    pub control_gap: u16,
    /// The room between a row's ends and its items.
    pub row_side_padding: u16,
    /// The room between a row's edge and its items, above and below.
    pub row_end_padding: u16,
    /// The height of the line between two groups of controls.
    pub divider_height: u16,
    /// The room on each side of that line.
    pub divider_side_room: u16,
    /// The room on each side of a worded control's word.
    pub word_side_padding: u16,
    /// The width of one segment of a segmented control.
    pub segment_width: u16,
    /// The height of a segmented control's track.
    pub segment_track_height: u16,
    /// The room before a segmented control's track, beyond the gap.
    pub segment_lead: u16,
    /// How thick the ring around a focused control is.
    pub focus_ring_width: u16,
    /// How far a pointer moves along a row from where it pressed before the press becomes a drag of the row.
    pub drag_distance: u16,
    /// The type of a control's letters.
    pub label: ParagraphStyle,
    /// The type of a worded control's word.
    pub words: ParagraphStyle,
    /// The type of a segment's label.
    pub segment_label: ParagraphStyle,
}

impl ControlSizes {
    /// The sizes for a mouse or a pen.
    pub const MOUSE: Self = Self {
        control_size: 26,
        picture_size: 12,
        control_gap: 2,
        row_side_padding: 5,
        row_end_padding: 5,
        divider_height: 16,
        divider_side_room: 3,
        word_side_padding: 10,
        segment_width: 30,
        segment_track_height: 24,
        segment_lead: 3,
        focus_ring_width: 2,
        drag_distance: 10,
        label: ParagraphStyle {
            font_size: 14,
            line_height: 18,
            weight: 500,
            bold_weight: 750,
        },
        words: ParagraphStyle {
            font_size: 13,
            line_height: 18,
            weight: 500,
            bold_weight: 750,
        },
        segment_label: ParagraphStyle {
            font_size: 11,
            line_height: 14,
            weight: 600,
            bold_weight: 750,
        },
    };

    /// The sizes for a finger.
    pub const FINGER: Self = Self {
        control_size: 38,
        picture_size: 15,
        control_gap: 2,
        row_side_padding: 6,
        row_end_padding: 6,
        divider_height: 20,
        divider_side_room: 3,
        word_side_padding: 10,
        segment_width: 44,
        segment_track_height: 32,
        segment_lead: 3,
        focus_ring_width: 2,
        drag_distance: 10,
        label: ParagraphStyle {
            font_size: 17,
            line_height: 22,
            weight: 500,
            bold_weight: 750,
        },
        words: ParagraphStyle {
            font_size: 15,
            line_height: 20,
            weight: 500,
            bold_weight: 750,
        },
        segment_label: ParagraphStyle {
            font_size: 13,
            line_height: 16,
            weight: 600,
            bold_weight: 750,
        },
    };

    /// The sizes for `pointer`.
    #[must_use]
    pub const fn for_pointer(pointer: PointerKind) -> Self {
        match pointer {
            PointerKind::Finger => Self::FINGER,
            PointerKind::Mouse | PointerKind::Pen => Self::MOUSE,
        }
    }
}

const fn with_alpha(colour: Colour, alpha: u8) -> Colour {
    Colour { alpha, ..colour }
}

const LIGHT_INK: Colour = Colour::opaque(55, 52, 44);
const DARK_INK: Colour = Colour::opaque(237, 233, 223);

impl Theme {
    /// Dark ink on a light row, sized for a mouse.
    pub const LIGHT: Self = Self {
        sizes: ControlSizes::MOUSE,
        fade_in_millis: 150,
        fade_out_millis: 200,
        row_edge: with_alpha(LIGHT_INK, 31),
        row_fill: Colour {
            red: 255,
            green: 254,
            blue: 252,
            alpha: 235,
        },
        row_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 20,
        },
        hovered_fill: Colour::opaque(241, 240, 237),
        on_fill: Colour::opaque(229, 228, 225),
        held_fill: Colour::opaque(223, 222, 219),
        divider: with_alpha(LIGHT_INK, 38),
        segment_track: Colour::opaque(241, 240, 237),
        segment_on_fill: Colour::opaque(255, 254, 252),
        focus_ring: Colour::opaque(135, 133, 127),
        ink: LIGHT_INK,
        disabled_ink: Colour::opaque(185, 183, 179),
        label_highlight: Colour::opaque(255, 236, 153),
    };

    /// Light ink on a dark row, sized for a mouse.
    pub const DARK: Self = Self {
        row_edge: with_alpha(DARK_INK, 31),
        row_fill: Colour {
            red: 28,
            green: 27,
            blue: 24,
            alpha: 235,
        },
        row_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 48,
        },
        hovered_fill: Colour::opaque(43, 41, 38),
        on_fill: Colour::opaque(55, 54, 50),
        held_fill: Colour::opaque(61, 60, 56),
        divider: with_alpha(DARK_INK, 38),
        segment_track: Colour::opaque(43, 41, 38),
        segment_on_fill: Colour::opaque(74, 72, 68),
        focus_ring: Colour::opaque(153, 151, 143),
        ink: DARK_INK,
        disabled_ink: Colour::opaque(101, 99, 94),
        label_highlight: Colour::opaque(94, 80, 24),
        ..Self::LIGHT
    };

    /// This theme sized for `pointer`.
    #[must_use]
    pub const fn sized_for(self, pointer: PointerKind) -> Self {
        Self {
            sizes: ControlSizes::for_pointer(pointer),
            ..self
        }
    }

    /// This theme part way through a fade: every colour keeps `opacity` 255ths of how opaque it is, from 0 for not
    /// drawn to 255 for drawn whole. Its sizes stay.
    #[must_use]
    pub fn faded(&self, opacity: u8) -> Self {
        let fade = |colour: Colour| {
            let alpha = (u32::from(colour.alpha) * u32::from(opacity) + 127) / 255;
            with_alpha(colour, u8::try_from(alpha).unwrap_or(u8::MAX))
        };
        Self {
            row_edge: fade(self.row_edge),
            row_fill: fade(self.row_fill),
            row_shadow: fade(self.row_shadow),
            hovered_fill: fade(self.hovered_fill),
            on_fill: fade(self.on_fill),
            held_fill: fade(self.held_fill),
            divider: fade(self.divider),
            segment_track: fade(self.segment_track),
            segment_on_fill: fade(self.segment_on_fill),
            focus_ring: fade(self.focus_ring),
            ink: fade(self.ink),
            disabled_ink: fade(self.disabled_ink),
            label_highlight: fade(self.label_highlight),
            ..*self
        }
    }

    pub(crate) const fn ink_for(&self, enabled: bool) -> Colour {
        if enabled { self.ink } else { self.disabled_ink }
    }

    pub(crate) const fn label_colours(&self, enabled: bool) -> TextColours {
        TextColours {
            ink: self.ink_for(enabled),
            highlight: self.label_highlight,
        }
    }
}
