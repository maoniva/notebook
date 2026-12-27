use geometry::{Point, Rect, Size};
use interface_kit::{BarButtonContent, BarItemSized, Theme, View, bar, bar_button, bar_size};
use reactive_values::Reactive;

/// The name of the bar's one button.
pub const NEW_NOTE_BAR_BUTTON: &str = "new note";

/// How the new note control's bar of one button looks, drawn by the notebook view or by a pull past its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewNoteBar {
    /// The theme it is drawn in.
    pub theme: Theme,
    /// Where its top left corner is, in the notebook view's place.
    pub top_left: Point,
    /// How opaque it is, from 0 for not drawn to 255 for drawn whole.
    pub opacity: u8,
    /// Whether its button is shown on.
    pub on: bool,
    /// Whether it takes the pointer and the keyboard's focus.
    pub takes_pointer: bool,
}

impl NewNoteBar {
    /// A bar that is not drawn.
    pub const HIDDEN: Self = Self {
        theme: Theme::LIGHT,
        top_left: Point::new(0.0, 0.0),
        opacity: 0,
        on: false,
        takes_pointer: false,
    };

    /// Whether any of it is drawn.
    #[must_use]
    pub const fn is_drawn(&self) -> bool {
        self.opacity > 0
    }

    /// Where the bar is, in the notebook view's place.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, new_note_bar_size(&self.theme))
    }

    /// Where the bar's button is, in the notebook view's place.
    #[must_use]
    pub fn button_rect(&self) -> Rect {
        let sizes = &self.theme.sizes;
        let button_side = f32::from(sizes.control_size);
        Rect::new(
            Point::new(
                self.top_left.x + f32::from(sizes.row_side_padding),
                self.top_left.y + f32::from(sizes.row_end_padding),
            ),
            Size::new(button_side, button_side),
        )
    }
}

/// How large the bar is in `theme`.
#[must_use]
pub fn new_note_bar_size(theme: &Theme) -> Size {
    bar_size(theme, &[BarItemSized::Button(&button_content())])
}

/// What the bar's views read, each value stamped apart, so that a fade draws none of them again.
#[derive(Clone, Copy, Debug)]
pub struct NewNoteBarValues {
    theme: Reactive<Theme>,
    top_left: Reactive<Point>,
    opacity: Reactive<u8>,
    on: Reactive<bool>,
    out_of_reach: Reactive<bool>,
}

impl NewNoteBarValues {
    /// New values that say `look`.
    #[must_use]
    pub fn of(look: &NewNoteBar) -> Self {
        Self {
            theme: Reactive::new("new note bar theme", look.theme),
            top_left: Reactive::new("new note bar top left", look.top_left),
            opacity: Reactive::new("new note bar opacity", look.opacity),
            on: Reactive::new("new note button on", look.on),
            out_of_reach: Reactive::new("new note bar out of reach", !look.takes_pointer),
        }
    }

    /// Stamps the values that differ in `look`.
    pub fn stamp(self, look: &NewNoteBar) {
        self.theme.set(look.theme);
        self.top_left.set(look.top_left);
        self.opacity.set(look.opacity);
        self.on.set(look.on);
        self.out_of_reach.set(!look.takes_pointer);
    }

    /// The bar, whose button sends `pressed` when a press on it is let go over it, and for Return and Space.
    #[must_use]
    pub fn view<A: Clone + 'static>(self, pressed: A) -> View<A> {
        let enabled = true;
        let button = bar_button(
            NEW_NOTE_BAR_BUTTON,
            self.theme,
            button_content(),
            self.on,
            enabled,
        )
        .on_release(pressed);
        bar(self.theme, self.top_left, self.opacity, vec![button])
            .out_of_reach_while(self.out_of_reach)
            .passes_secondary_presses()
    }
}

fn button_content() -> BarButtonContent {
    BarButtonContent::plus("New Note")
}
