use drawing::Colour;
use host_contract::PointerKind;
use text_layout::{ParagraphStyle, TextColours};

use crate::{BarMotion, Easing, FadeTimes, GrowTimes, Spring, SpringTimes};

/// The design values controls are laid out and drawn with: their sizes, corners and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The sizes, for the pointer the controls are pressed with.
    pub sizes: ControlSizes,
    /// How a control fades in and out on its own, such as one shown while the mouse is over its place.
    pub control_fade: FadeTimes,
    /// How a bar of controls floating over the content, such as a toolbar, comes and goes. For a mouse or a pen it
    /// shows whole at once and fades out over 240 ms easing out as a cubic, as the context menus of macOS do
    /// (`docs/research/macos-context-menu-fade.md`). For a finger it grows in and shrinks away as the edit menu of
    /// iOS does, on its springs with every time 30% shorter (`docs/research/ios-edit-menu-animation.md`).
    pub bar_motion: BarMotion,
    /// How long the raised fill of a segmented control takes to slide from one segment to the next, in milliseconds,
    /// easing out as a cubic.
    pub segment_slide_millis: u16,
    /// A row's hairline edge, drawn over its fill.
    pub row_edge: Colour,
    /// The see-through fill of a row behind its controls.
    pub row_fill: Colour,
    /// The colour of a row's soft shadow where it is deepest. The shadow falls
    /// [`ControlSizes::row_shadow_drop`] below the row, blurred by [`ControlSizes::row_shadow_blur_deviation`], and
    /// is drawn only outside the row, so that the row's see-through fill shows the paper with no shadow in it.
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
    /// The spring a sidebar opens and closes on.
    pub panel_spring: SpringTimes,
    /// The hairline along a sidebar's inner edge.
    pub pane_border: Colour,
    /// Words a person reads beside the main ones: a list row's second line.
    pub secondary_ink: Colour,
    /// How long a list takes to scroll a row into view, in milliseconds, easing out as a cubic.
    pub list_reveal_millis: u16,
    /// The fill of a menu's panel: the paper, opaque.
    pub panel_fill: Colour,
    /// A destructive item's label.
    pub destructive: Colour,
    /// How long the mouse rests on an item before its submenu opens, or on another item before an open submenu
    /// closes, in milliseconds.
    pub submenu_rest_millis: u16,
    /// How long after a letter typed in a menu the next one adds to it, in milliseconds.
    pub type_to_find_millis: u16,
}

/// The sizes controls are laid out with, in pixels, for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ControlSizes {
    /// The width and height of a square control, and the height of every control.
    pub control_size: u16,
    /// The width and height of a picture on a control.
    pub picture_size: u16,
    /// How long each bar of a plus on a control is, end to end.
    pub plus_length: u16,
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
    /// The radius of the corners of the ring around a focused control.
    pub focus_ring_corner_radius: u16,
    /// How thick a row's hairline edge is.
    pub row_edge_width: u16,
    /// How far below its row a row's shadow falls.
    pub row_shadow_drop: u16,
    /// The standard deviation of the blur of a row's shadow: the shadow is all but clear three times this far out
    /// from where it falls.
    pub row_shadow_blur_deviation: u16,
    /// How wide the line between two groups of controls is.
    pub divider_width: u16,
    /// How far inside its segment's place the raised fill of the segment that is on is drawn.
    pub segment_on_inset: u16,
    /// The room between a bar of controls and a menu that opens from it.
    pub bar_gap: u16,
    /// The room between a bar of controls and the selection it floats beside, above it or below it.
    pub selection_gap: u16,
    /// The least room between a bar of controls and the sides of the area it is placed in.
    pub bar_edge_room: u16,
    /// How wide the place that drags a sidebar's inner edge is, centred on the edge.
    pub sidebar_edge_handle_width: u16,
    /// How thick the hairline along a sidebar's inner edge is.
    pub sidebar_hairline_width: u16,
    /// How wide the button that opens a sidebar is.
    pub sidebar_button_width: u16,
    /// How tall the button that opens a sidebar is.
    pub sidebar_button_height: u16,
    /// How far in from the top of the area and from its side the button that opens a sidebar sits.
    pub sidebar_button_inset: u16,
    /// The room between the window's own buttons and the button that opens the left sidebar, where the platform
    /// draws its buttons over the area.
    pub sidebar_button_gap: u16,
    /// The width and height of the picture on the button that opens a sidebar.
    pub sidebar_button_picture_size: u16,
    /// The radius of the corners of the fill of the button that opens a sidebar, under the pointer.
    pub sidebar_button_corner_radius: u16,
    /// The height of a list's row.
    pub list_row_height: u16,
    /// The room between two rows of a list.
    pub list_row_gap: u16,
    /// The room between a list's sides and its rows.
    pub list_side_inset: u16,
    /// How far in from a row's sides its lines start.
    pub list_line_inset: u16,
    /// How far below a row's top its first line starts.
    pub list_line_top: u16,
    /// The room between a row's first line and its second.
    pub list_line_gap: u16,
    /// The radius of the corners of the border around a list's marked row.
    pub list_marked_corner_radius: u16,
    /// The type of a control's letters.
    pub label: ParagraphStyle,
    /// The type of a worded control's word.
    pub words: ParagraphStyle,
    /// The type of a segment's label.
    pub segment_label: ParagraphStyle,
    /// The type of a list row's first line; a marked row's is set at the bold weight.
    pub list_first_line: ParagraphStyle,
    /// The type of a list row's second line.
    pub list_second_line: ParagraphStyle,
    /// The height of a menu's item with one line.
    pub menu_item_height: u16,
    /// The height of a menu's item with a second line.
    pub menu_item_with_second_line_height: u16,
    /// The room between an item's sides and its words.
    pub menu_item_inset: u16,
    /// The width of the column for a check mark, kept in every item of a menu in which any item can be checked.
    pub menu_check_width: u16,
    /// The room between the check mark's column and the label.
    pub menu_check_gap: u16,
    /// The width of the chevron at the end of an item that opens a submenu.
    pub menu_chevron_width: u16,
    /// The room above and below the line between two sections of a menu.
    pub menu_section_room: u16,
    /// The radius of the corners of a menu's panel.
    pub menu_corner_radius: u16,
    /// The room between a menu's edge and its items.
    pub menu_padding: u16,
    /// The least width of a menu's panel.
    pub menu_least_width: u16,
    /// The most width of a menu's panel.
    pub menu_most_width: u16,
    /// The radius of the corners of a highlighted item's fill.
    pub menu_highlight_corner_radius: u16,
    /// The room between a control and the menu that opens from it.
    pub menu_gap: u16,
    /// The least room between a menu and the edges of the room it is placed in.
    pub menu_edge_room: u16,
    /// How far a submenu laps over the menu it opens from.
    pub submenu_overlap: u16,
    /// The type of a menu item's label.
    pub menu_item: ParagraphStyle,
    /// The type of a menu item's second line.
    pub menu_second_line: ParagraphStyle,
}

impl ControlSizes {
    /// The sizes for a mouse or a pen.
    pub const MOUSE: Self = Self {
        control_size: 26,
        picture_size: 12,
        plus_length: 8,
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
        focus_ring_corner_radius: 7,
        row_edge_width: 1,
        row_shadow_drop: 6,
        row_shadow_blur_deviation: 16,
        divider_width: 1,
        segment_on_inset: 2,
        bar_gap: 8,
        selection_gap: 8,
        bar_edge_room: 12,
        sidebar_edge_handle_width: 16,
        sidebar_hairline_width: 1,
        sidebar_button_width: 28,
        sidebar_button_height: 26,
        sidebar_button_inset: 12,
        sidebar_button_gap: 8,
        sidebar_button_picture_size: 18,
        sidebar_button_corner_radius: 6,
        list_row_height: 52,
        list_row_gap: 6,
        list_side_inset: 8,
        list_line_inset: 10,
        list_line_top: 9,
        list_line_gap: 2,
        list_marked_corner_radius: 7,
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
        list_first_line: ParagraphStyle {
            font_size: 13,
            line_height: 18,
            weight: 400,
            bold_weight: 500,
        },
        list_second_line: ParagraphStyle {
            font_size: 11,
            line_height: 14,
            weight: 400,
            bold_weight: 600,
        },
        menu_item_height: 26,
        menu_item_with_second_line_height: 40,
        menu_item_inset: 8,
        menu_check_width: 16,
        menu_check_gap: 4,
        menu_chevron_width: 12,
        menu_section_room: 5,
        menu_corner_radius: 10,
        menu_padding: 5,
        menu_least_width: 180,
        menu_most_width: 320,
        menu_highlight_corner_radius: 5,
        menu_gap: 4,
        menu_edge_room: 8,
        submenu_overlap: 4,
        menu_item: ParagraphStyle {
            font_size: 13,
            line_height: 18,
            weight: 400,
            bold_weight: 600,
        },
        menu_second_line: ParagraphStyle {
            font_size: 11,
            line_height: 14,
            weight: 400,
            bold_weight: 600,
        },
    };

    /// The sizes for a finger.
    pub const FINGER: Self = Self {
        control_size: 38,
        picture_size: 15,
        plus_length: 10,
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
        focus_ring_corner_radius: 7,
        row_edge_width: 1,
        row_shadow_drop: 6,
        row_shadow_blur_deviation: 16,
        divider_width: 1,
        segment_on_inset: 2,
        bar_gap: 8,
        selection_gap: 15,
        bar_edge_room: 16,
        sidebar_edge_handle_width: 16,
        sidebar_hairline_width: 1,
        sidebar_button_width: 28,
        sidebar_button_height: 26,
        sidebar_button_inset: 12,
        sidebar_button_gap: 8,
        sidebar_button_picture_size: 18,
        sidebar_button_corner_radius: 6,
        list_row_height: 64,
        list_row_gap: 6,
        list_side_inset: 12,
        list_line_inset: 12,
        list_line_top: 13,
        list_line_gap: 2,
        list_marked_corner_radius: 9,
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
        list_first_line: ParagraphStyle {
            font_size: 15,
            line_height: 20,
            weight: 400,
            bold_weight: 600,
        },
        list_second_line: ParagraphStyle {
            font_size: 13,
            line_height: 16,
            weight: 400,
            bold_weight: 600,
        },
        menu_item_height: 44,
        menu_item_with_second_line_height: 58,
        menu_item_inset: 12,
        menu_check_width: 20,
        menu_check_gap: 6,
        menu_chevron_width: 14,
        menu_section_room: 5,
        menu_corner_radius: 14,
        menu_padding: 6,
        menu_least_width: 220,
        menu_most_width: 320,
        menu_highlight_corner_radius: 8,
        menu_gap: 4,
        menu_edge_room: 8,
        submenu_overlap: 4,
        menu_item: ParagraphStyle {
            font_size: 17,
            line_height: 22,
            weight: 400,
            bold_weight: 600,
        },
        menu_second_line: ParagraphStyle {
            font_size: 13,
            line_height: 16,
            weight: 400,
            bold_weight: 600,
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

const MOUSE_BAR_MOTION: BarMotion = BarMotion::Fade(FadeTimes {
    in_millis: 0,
    out_millis: 240,
    out_easing: Easing::CubicOut,
});

const FINGER_BAR_MOTION: BarMotion = BarMotion::Grow(GrowTimes {
    grow: Spring {
        response_millis: 192,
        damping_percent: 85,
        settle_millis: 266,
    },
    shrink: Spring {
        response_millis: 228,
        damping_percent: 85,
        settle_millis: 315,
    },
    smallest_percent: 20,
});

const LIGHT_INK: Colour = Colour::opaque(55, 52, 44);
const DARK_INK: Colour = Colour::opaque(237, 233, 223);

impl Theme {
    /// Dark ink on a light row, for a mouse.
    pub const LIGHT: Self = Self {
        sizes: ControlSizes::MOUSE,
        control_fade: FadeTimes {
            in_millis: 150,
            out_millis: 200,
            out_easing: Easing::Linear,
        },
        bar_motion: MOUSE_BAR_MOTION,
        segment_slide_millis: 220,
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
            alpha: 33,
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
        panel_spring: SpringTimes {
            response_millis: 320,
            damping_percent: 85,
        },
        pane_border: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 18,
        },
        secondary_ink: with_alpha(LIGHT_INK, 128),
        list_reveal_millis: 180,
        panel_fill: Colour::opaque(255, 254, 252),
        destructive: Colour::opaque(201, 52, 37),
        submenu_rest_millis: 200,
        type_to_find_millis: 700,
    };

    /// Light ink on a dark row, for a mouse.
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
            alpha: 91,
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
        pane_border: Colour {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 61,
        },
        secondary_ink: with_alpha(DARK_INK, 128),
        panel_fill: Colour::opaque(28, 27, 24),
        destructive: Colour::opaque(255, 105, 97),
        ..Self::LIGHT
    };

    /// This theme for `pointer`: sized for it, with the motion of a bar of controls on its platform.
    #[must_use]
    pub const fn for_pointer(self, pointer: PointerKind) -> Self {
        Self {
            sizes: ControlSizes::for_pointer(pointer),
            bar_motion: match pointer {
                PointerKind::Finger => FINGER_BAR_MOTION,
                PointerKind::Mouse | PointerKind::Pen => MOUSE_BAR_MOTION,
            },
            ..self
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
