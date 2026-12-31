use drawing::Colour;
use text_layout::ParagraphStyle;

mod bar_motions;
mod choosing_theme;
mod control_sizes;
mod label_colours;

use bar_motions::MOUSE_BAR_MOTION;

use crate::{BarMotion, CoastTimes, Easing, FadeTimes, FloatingControlSizes, SpringTimes};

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
    /// The fill of a floating control, such as those over a sidebar's foot: the row fill, closer to opaque, since what
    /// scrolls under the sidebars' controls does not fade there and its words would show through theirs.
    pub floating_control_fill: Colour,
    /// Whether the controls that float over a sidebar, and a text field in their look, have the row's hairline edge
    /// round them. Without one their fill and their shadow alone set them off from what is under them. A control drawn
    /// by [`FloatingControlDrawing::draw_with_hairline`](crate::FloatingControlDrawing::draw_with_hairline) has one
    /// always.
    pub floating_control_has_hairline: bool,
    /// The colour of a row's soft shadow where it is deepest. The shadow falls
    /// [`ControlSizes::row_shadow_drop`] below the row, blurred by [`ControlSizes::row_shadow_blur_deviation`], and
    /// is drawn only outside the row, so that the row's see-through fill shows the paper with no shadow in it.
    pub row_shadow: Colour,
    /// The fill of a menu's item under the mouse or the keys: like the fills of a control, the ink mixed into the
    /// paper, opaque, so that a label is drawn over one fill. In the dark appearance this fill, the on fill, the held
    /// fill and the field fill are fixed values, close to such a mix.
    pub menu_highlight_fill: Colour,
    /// The fill of a control that is shown on: fixed in the dark, as the menu highlight fill is.
    pub on_fill: Colour,
    /// The fill of a control held down by the pointer: fixed in the dark, as the menu highlight fill is.
    pub held_fill: Colour,
    /// The line between two groups of controls.
    pub divider: Colour,
    /// The track behind the segments of a bar's segmented control, such as the toolbar's headings. In the theme of form
    /// rows it is [`Self::form_control_track`].
    pub segment_track: Colour,
    /// The raised fill of the segment that is on in a bar's segmented control. In the theme of form rows it is
    /// [`Self::form_control_fill`].
    pub segment_on_fill: Colour,
    /// The see-through background of a form's segmented control and of a slider, on every platform the one iOS's
    /// segmented control has.
    pub form_control_track: Colour,
    /// The fill, over that track, of a form's chosen segment: on every platform the one iOS gives a chosen segment,
    /// see-through in the dark.
    pub form_control_fill: Colour,
    /// The see-through fill, over that track, of a slider's bar from its leading side to its value: in the light a grey
    /// a step darker than the track, in the dark [`Self::form_control_fill`].
    pub slider_fill: Colour,
    /// The ring around a focused control.
    pub focus_ring: Colour,
    /// A label's glyphs and lines, and a picture's.
    pub ink: Colour,
    /// A disabled control's label and picture.
    pub disabled_ink: Colour,
    /// The fill behind a label's highlighted text.
    pub label_highlight: Colour,
    /// The spring a sidebar opens and closes on, and the kit's spring for any value that moves on one.
    pub panel_spring: SpringTimes,
    /// How a value let go with a speed slows down to rest, as a fling on a platform's scroller does.
    pub coast: CoastTimes,
    /// The fill of a list's marked row: about halfway between the paper and the menu highlight fill, opaque.
    pub marked_row_fill: Colour,
    /// The outline of the list row a menu was opened on, while the menu shows: opaque, as clear on the marked row's
    /// fill as on the paper.
    pub list_row_outline: Colour,
    /// Words a person reads beside the main ones: a list row's second line.
    pub secondary_ink: Colour,
    /// How long a list takes to scroll a row into view, in milliseconds, easing out as a cubic.
    pub list_reveal_millis: u16,
    /// How a row a finger swiped springs back to its place as the finger lifts.
    pub row_return_spring: SpringTimes,
    /// The fill of a menu's panel: the paper, opaque.
    pub panel_fill: Colour,
    /// A destructive item's label.
    pub destructive: Colour,
    /// How long the mouse rests on an item before its submenu opens, or on another item before an open submenu
    /// closes, in milliseconds.
    pub submenu_rest_millis: u16,
    /// How long after a letter typed in a menu the next one adds to it, in milliseconds.
    pub type_to_find_millis: u16,
    /// The word on a destructive button.
    pub on_destructive: Colour,
    /// The fill of a text field in a dialog: the ink mixed into the paper, opaque, fixed in the dark as the menu
    /// highlight fill is.
    pub field_fill: Colour,
    /// The fill behind selected text in a text field.
    pub text_selection: Colour,
    /// What dims the app area behind a dialog.
    pub scrim: Colour,
    /// A dialog's shadow, and a floating panel's, where it is deepest.
    pub panel_shadow: Colour,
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
    /// The sizes of the round controls that float over a sidebar's foot.
    pub floating_control: FloatingControlSizes,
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
    /// How wide the button that opens a sidebar is.
    pub sidebar_button_width: u16,
    /// How tall the button that opens a sidebar is.
    pub sidebar_button_height: u16,
    /// How far in from the top of the area and from its side the button that opens a sidebar sits, where the platform
    /// draws no window buttons over the area.
    pub sidebar_button_inset: u16,
    /// The room between the window's own buttons and the button that opens the left sidebar, where the platform
    /// draws its buttons over the area, and between the right sidebar's button and a floating panel below it.
    pub sidebar_button_gap: u16,
    /// The width and height of the picture on the button that opens a sidebar.
    pub sidebar_button_picture_size: u16,
    /// The radius of the corners of the fill of the button that opens a sidebar, while a press holds it.
    pub sidebar_button_corner_radius: u16,
    /// How tall the header band at the top of a sidebar beside the middle part is.
    pub header_band_height: u16,
    /// The room kept clear above and below the label of the kit's button view.
    pub view_button_padding_vertical: u16,
    /// The room kept clear left and right of the label of the kit's button view.
    pub view_button_padding_horizontal: u16,
    /// The radius of the corners of the fill of the kit's button view.
    pub view_button_corner_radius: u16,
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
    /// The radius of the continuous corners of a list's marked row.
    pub list_marked_corner_radius: u16,
    /// How thick the outline of the list row a menu was opened on is, inside the row.
    pub list_row_outline_width: u16,
    /// The width and height of a list row's action.
    pub list_action_size: u16,
    /// The width and height of the picture on a list row's action.
    pub list_action_picture_size: u16,
    /// The room between a list row's actions, and between its lines and its first action.
    pub list_action_gap: u16,
    /// How wide the picture a finger's swipe of a row uncovers is.
    pub list_swipe_picture_size: u16,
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
    /// The height of a text field.
    pub text_field_height: u16,
    /// The room between a text field's sides and what it holds.
    pub text_field_inset: u16,
    /// The width of a text field's leading picture.
    pub text_field_picture_size: u16,
    /// The room between a text field's leading picture and its text.
    pub text_field_picture_gap: u16,
    /// The width and height of a text field's clear button.
    pub text_field_clear_size: u16,
    /// The width of the filled circle a text field's clear button draws its cross in.
    pub text_field_clear_circle: u16,
    /// The room between a text field's clear button and its trailing side.
    pub text_field_clear_room: u16,
    /// The radius of the corners of a rounded text field.
    pub text_field_corner_radius: u16,
    /// The width of the caret a text field draws.
    pub text_field_caret_width: u16,
    /// The type of a text field's text and placeholder.
    pub text_field: ParagraphStyle,
    /// The width of a dialog's panel.
    pub dialog_width: u16,
    /// The least room between a dialog's panel and the sides of the room it is centred in.
    pub dialog_side_room: u16,
    /// The radius of the corners of a dialog's panel and of a floating panel.
    pub dialog_corner_radius: u16,
    /// The room between a dialog's edge and what it holds.
    pub dialog_padding: u16,
    /// How far a dialog's shadow, and a floating panel's, is blurred, as the deviation of a Gaussian blur.
    pub dialog_shadow_blur_deviation: u16,
    /// The room between a dialog's title and its message.
    pub dialog_title_gap: u16,
    /// The room between a dialog's message and its body.
    pub dialog_message_gap: u16,
    /// The room between a dialog's body and its buttons.
    pub dialog_buttons_gap: u16,
    /// The room between a dialog's text field and its problem line.
    pub dialog_problem_gap: u16,
    /// The height of a dialog's button.
    pub dialog_button_height: u16,
    /// The room on each side of a dialog button's word.
    pub dialog_button_side_padding: u16,
    /// The radius of the corners of a dialog's button.
    pub dialog_button_corner_radius: u16,
    /// The room between two of a dialog's buttons.
    pub dialog_button_gap: u16,
    /// The type of a dialog's title.
    pub dialog_title: ParagraphStyle,
    /// The type of a dialog's message.
    pub dialog_message: ParagraphStyle,
    /// The type of a dialog button's word.
    pub dialog_button: ParagraphStyle,
    /// The type of the line that says what is wrong with what is typed in a text field.
    pub problem_line: ParagraphStyle,
    /// The width and height of one day of a calendar.
    pub calendar_day_size: u16,
    /// The height of a calendar's header, which holds its month and the buttons that change it.
    pub calendar_header_height: u16,
    /// The height of the row of a calendar's weekdays.
    pub calendar_weekday_height: u16,
    /// How wide the circle behind a calendar's chosen day is.
    pub calendar_circle_size: u16,
    /// The room between the calendar's panel's edge and what it holds, and between the calendar and its buttons.
    pub calendar_panel_padding: u16,
    /// The radius of the corners of the calendar's panel.
    pub calendar_panel_corner_radius: u16,
    /// The type of a calendar's month and year.
    pub calendar_header: ParagraphStyle,
    /// The type of a calendar's weekdays.
    pub calendar_weekday: ParagraphStyle,
    /// The type of a calendar's days.
    pub calendar_day: ParagraphStyle,
    /// The height of a row of a form, or of the line that holds its label when its view goes below it.
    pub form_row_height: u16,
    /// The room at each side of a form's rows and of its groups' titles, and above a group's title.
    pub form_side_room: u16,
    /// The least room between a form row's label and its view, and between the label and the view below it.
    pub form_label_gap: u16,
    /// The room between a form group's title and its first row.
    pub form_title_gap: u16,
    /// The height of a control of a form's row, such as a segmented control and its track.
    pub form_control_height: u16,
    /// The width of each segment of a segmented control in a form's row, but where its words need more.
    pub form_segment_width: u16,
    /// The least room on each side of the words in such a segment: longer words make that segment wider.
    pub form_segment_least_side_room: u16,
    /// The height of a slider's bar.
    pub slider_height: u16,
    /// The radius of the continuous corners of a slider's bar.
    pub slider_corner_radius: u16,
    /// The room between a slider's ends and its words.
    pub slider_side_room: u16,
    /// The least room between a slider's label, cut where it is longer, and its value.
    pub slider_words_gap: u16,
    /// How near its default a slider dragged under this pointer is caught at it.
    pub slider_catch_distance: u16,
    /// How wide a panel is, where the room is no narrower.
    pub panel_width: u16,
    /// The least room between a floating panel and the sides, the bottom and an on-screen keyboard.
    pub panel_edge_room: u16,
    /// The height of the header of a panel that is a sheet, which holds its title and Done.
    pub panel_header_height: u16,
    /// The room between the end of a sheet's header and Done, whose word has the room of a worded control beside it.
    pub panel_header_side_room: u16,
}

const fn with_alpha(colour: Colour, alpha: u8) -> Colour {
    Colour { alpha, ..colour }
}

const LIGHT_INK: Colour = Colour::opaque(55, 52, 44);
const DARK_INK: Colour = Colour::opaque(224, 224, 224);

const IOS_CONTROL_GREY: Colour = Colour::opaque(118, 118, 128);
const DARK_FORM_CONTROL_FILL: Colour = with_alpha(Colour::opaque(235, 235, 245), 76);

const FLOATING_CONTROL_OPACITY: u8 = 250;

const LIGHT_ROW_FILL: Colour = Colour {
    red: 255,
    green: 254,
    blue: 252,
    alpha: 235,
};

const DARK_ROW_FILL: Colour = Colour {
    red: 28,
    green: 27,
    blue: 24,
    alpha: 235,
};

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
        row_fill: LIGHT_ROW_FILL,
        floating_control_fill: with_alpha(LIGHT_ROW_FILL, FLOATING_CONTROL_OPACITY),
        floating_control_has_hairline: false,
        row_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 33,
        },
        menu_highlight_fill: Colour::opaque(241, 240, 237),
        on_fill: Colour::opaque(229, 228, 225),
        held_fill: Colour::opaque(223, 222, 219),
        divider: with_alpha(LIGHT_INK, 38),
        segment_track: Colour::opaque(241, 240, 237),
        segment_on_fill: Colour::opaque(255, 254, 252),
        form_control_track: with_alpha(IOS_CONTROL_GREY, 31),
        form_control_fill: Colour::opaque(255, 255, 255),
        slider_fill: with_alpha(IOS_CONTROL_GREY, 46),
        focus_ring: Colour::opaque(135, 133, 127),
        ink: LIGHT_INK,
        disabled_ink: Colour::opaque(185, 183, 179),
        label_highlight: Colour::opaque(255, 236, 153),
        panel_spring: SpringTimes {
            response_millis: 320,
            damping_percent: 85,
        },
        coast: CoastTimes {
            time_constant_millis: 325,
        },
        marked_row_fill: Colour::opaque(248, 247, 245),
        list_row_outline: LIGHT_INK,
        secondary_ink: with_alpha(LIGHT_INK, 128),
        list_reveal_millis: 180,
        row_return_spring: SpringTimes {
            response_millis: 300,
            damping_percent: 80,
        },
        panel_fill: Colour::opaque(255, 254, 252),
        destructive: Colour::opaque(201, 52, 37),
        submenu_rest_millis: 200,
        type_to_find_millis: 700,
        on_destructive: Colour::opaque(255, 255, 255),
        field_fill: Colour::opaque(241, 240, 237),
        text_selection: Colour::opaque(199, 220, 250),
        scrim: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 51,
        },
        panel_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 51,
        },
    };

    /// Light ink on a dark row, for a mouse.
    pub const DARK: Self = Self {
        row_edge: with_alpha(DARK_INK, 31),
        row_fill: DARK_ROW_FILL,
        floating_control_fill: with_alpha(DARK_ROW_FILL, FLOATING_CONTROL_OPACITY),
        row_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 91,
        },
        menu_highlight_fill: Colour::opaque(43, 41, 38),
        on_fill: Colour::opaque(55, 54, 50),
        held_fill: Colour::opaque(61, 60, 56),
        divider: with_alpha(DARK_INK, 38),
        segment_track: Colour::opaque(43, 41, 38),
        segment_on_fill: Colour::opaque(74, 72, 68),
        form_control_track: with_alpha(IOS_CONTROL_GREY, 61),
        form_control_fill: DARK_FORM_CONTROL_FILL,
        slider_fill: DARK_FORM_CONTROL_FILL,
        focus_ring: Colour::opaque(153, 151, 143),
        ink: DARK_INK,
        disabled_ink: Colour::opaque(101, 99, 94),
        label_highlight: Colour::opaque(94, 80, 24),
        marked_row_fill: Colour::opaque(22, 21, 19),
        list_row_outline: Colour::opaque(240, 239, 236),
        secondary_ink: with_alpha(DARK_INK, 128),
        panel_fill: Colour::opaque(28, 27, 24),
        destructive: Colour::opaque(255, 105, 97),
        on_destructive: Colour::opaque(28, 27, 24),
        field_fill: Colour::opaque(43, 41, 38),
        text_selection: Colour::opaque(42, 70, 110),
        panel_shadow: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 92,
        },
        ..Self::LIGHT
    };
}
