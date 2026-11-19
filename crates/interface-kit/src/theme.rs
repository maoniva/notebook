use drawing::Colour;
use text_layout::{ParagraphStyle, TextColours};

/// The design values controls are laid out and drawn with: their sizes, corners and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The width and height of a control, in pixels.
    pub control_size: u16,
    /// The room between two controls side by side, in pixels.
    pub control_gap: u16,
    /// The room between a row's edge and its controls, left and right, in pixels.
    pub row_side_padding: u16,
    /// The room between a row's edge and its controls, above and below, in pixels.
    pub row_end_padding: u16,
    /// The radius of a row's rounded corners, in pixels.
    pub row_corner_radius: u16,
    /// The radius of a control's rounded corners, in pixels.
    pub control_corner_radius: u16,
    /// How thick a row's edge is, in pixels.
    pub row_edge_width: u16,
    /// How thick the ring around a focused control is, in pixels.
    pub focus_ring_width: u16,
    /// The type of a control's label.
    pub label: ParagraphStyle,
    /// A row's edge.
    pub row_edge: Colour,
    /// The fill of a row behind its controls.
    pub row_fill: Colour,
    /// The fill of a control the mouse is over.
    pub hovered_fill: Colour,
    /// The fill of a control that is shown on.
    pub on_fill: Colour,
    /// The fill of a control held down by the pointer.
    pub held_fill: Colour,
    /// The ring around a focused control.
    pub focus_ring: Colour,
    /// A label's glyphs and lines.
    pub ink: Colour,
    /// A disabled control's label.
    pub disabled_ink: Colour,
    /// The fill behind a label's highlighted text.
    pub label_highlight: Colour,
}

impl Theme {
    /// Dark ink on a light row.
    pub const LIGHT: Self = Self {
        row_edge: Colour::opaque(219, 218, 215),
        row_fill: Colour::opaque(255, 254, 252),
        hovered_fill: Colour::opaque(239, 238, 235),
        on_fill: Colour::opaque(223, 222, 219),
        held_fill: Colour::opaque(211, 210, 206),
        focus_ring: Colour::opaque(135, 133, 127),
        ink: Colour::opaque(55, 52, 44),
        disabled_ink: Colour::opaque(185, 183, 179),
        label_highlight: Colour::opaque(255, 236, 153),
        ..SIZES
    };

    /// Light ink on a dark row.
    pub const DARK: Self = Self {
        row_edge: Colour::opaque(66, 64, 60),
        row_fill: Colour::opaque(28, 27, 24),
        hovered_fill: Colour::opaque(45, 43, 40),
        on_fill: Colour::opaque(61, 60, 56),
        held_fill: Colour::opaque(74, 72, 68),
        focus_ring: Colour::opaque(153, 151, 143),
        ink: Colour::opaque(237, 233, 223),
        disabled_ink: Colour::opaque(101, 99, 94),
        label_highlight: Colour::opaque(94, 80, 24),
        ..SIZES
    };

    pub(crate) const fn label_colours(&self, enabled: bool) -> TextColours {
        TextColours {
            ink: if enabled { self.ink } else { self.disabled_ink },
            highlight: self.label_highlight,
        }
    }
}

const SIZES: Theme = Theme {
    control_size: 26,
    control_gap: 2,
    row_side_padding: 5,
    row_end_padding: 5,
    row_corner_radius: 18,
    control_corner_radius: 13,
    row_edge_width: 1,
    focus_ring_width: 2,
    label: ParagraphStyle {
        font_size: 14,
        line_height: 18,
        weight: 500,
        bold_weight: 750,
    },
    row_edge: Colour::BLACK,
    row_fill: Colour::WHITE,
    hovered_fill: Colour::WHITE,
    on_fill: Colour::WHITE,
    held_fill: Colour::WHITE,
    focus_ring: Colour::BLACK,
    ink: Colour::BLACK,
    disabled_ink: Colour::BLACK,
    label_highlight: Colour::WHITE,
};
