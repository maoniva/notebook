use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{ScrollAxis, ScrollBar, ScrollerName};
use interface_kit::{
    DragDirection, DrawContext, Gesture, GestureDrag, GesturePhase, Length, OverlayOfViews,
    Placing, Recognizer, RecognizerAnswer, Role, ScrollViewOptions, Style, TextLook, Theme, Touch,
    TouchPhase, View, column, scroll_view, text,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::menu_page::{FILLS_ITS_PARENT, fill_paper, page_button, page_line};

/// Where the gestures page's card lies.
pub const GESTURE_CARD: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(160.0, 60.0));

/// Where the gestures page's view that is pulled down lies, which its scroll view fills.
pub const GESTURE_PULL: Rect = Rect::new(Point::new(20.0, 100.0), Size::new(160.0, 120.0));

/// Where the view over the gestures page's scroll view lies.
pub const GESTURE_BADGE: Rect = Rect::new(Point::new(120.0, 180.0), Size::new(40.0, 40.0));

/// Where the gestures page's tile lies.
pub const GESTURE_TILE: Rect = Rect::new(Point::new(200.0, 100.0), Size::new(160.0, 120.0));

/// Where the button of the older routing lies, in the tile.
pub const GESTURE_OLDER_BUTTON: Rect = Rect::new(Point::new(220.0, 120.0), Size::new(80.0, 28.0));

/// Where the button that covers the gestures page lies.
pub const GESTURE_COVER_BUTTON: Rect = Rect::new(Point::new(200.0, 20.0), Size::new(80.0, 28.0));

const CHIP: Rect = Rect::new(Point::new(300.0, 20.0), Size::new(80.0, 28.0));
const GRIP: Rect = Rect::new(Point::new(300.0, 56.0), Size::new(80.0, 28.0));
const PHOTO: Rect = Rect::new(Point::new(270.0, 232.0), Size::new(110.0, 60.0));
const SCRATCH: Rect = Rect::new(Point::new(20.0, 264.0), Size::new(160.0, 28.0));
const FADE: Rect = Rect::new(Point::new(20.0, 60.0), Size::new(160.0, 20.0));
const COVER: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(160.0, 180.0));
const WINNER_LINE: Point = Point::new(20.0, 240.0);
const WINNER_LINE_WIDTH: f32 = 240.0;
const LINES: usize = 20;
const LINE_HEIGHT: f32 = 20.0;

/// A gesture that the gestures page's views declare, or its buttons' presses, by who won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureAction {
    /// The card's tap won.
    CardTap,
    /// The card's double tap won.
    CardDoubleTap,
    /// The card's hold won.
    CardHold,
    /// The card's drag won, moved on or ended.
    CardDrag(GesturePhase),
    /// The page's drag won, moved on or ended.
    PageDrag(GesturePhase),
    /// The pulled view's drag won, moved on or ended.
    PullDrag(GesturePhase),
    /// The tap of the view over the scroll view won.
    BadgeTap,
    /// The tile's tap won.
    TileTap,
    /// The photo's pinch won, moved on or ended.
    PhotoPinch(GesturePhase),
    /// The photo's drag won, moved on or ended.
    PhotoDrag(GesturePhase),
    /// The chip was held, and its drag then moved on or ended.
    ChipDrag(GesturePhase),
    /// The grip was touched, and its drag then moved on or ended.
    GripDrag(GesturePhase),
    /// The page's own gesture won on the scratch strip, moved on or ended.
    Scratch(GesturePhase),
    /// The button of the older routing was pressed.
    OlderPress,
    /// The button that covers the page was pressed.
    Cover,
    /// The cover's tap won.
    CoverTap,
    /// A press outside the cover, or Escape, takes it away.
    Uncover,
}

impl GestureAction {
    const fn winner(self) -> Option<&'static str> {
        match self {
            Self::CardTap => Some("card tap"),
            Self::CardDoubleTap => Some("card double tap"),
            Self::CardHold => Some("card hold"),
            Self::CardDrag(_) => Some("card drag"),
            Self::PageDrag(_) => Some("page drag"),
            Self::PullDrag(_) => Some("pull drag"),
            Self::BadgeTap => Some("badge tap"),
            Self::TileTap => Some("tile tap"),
            Self::PhotoPinch(_) => Some("photo pinch"),
            Self::PhotoDrag(_) => Some("photo drag"),
            Self::ChipDrag(_) => Some("chip hold then drag"),
            Self::GripDrag(_) => Some("grip everything"),
            Self::Scratch(_) => Some("scratch there and back"),
            Self::OlderPress => Some("older button"),
            Self::CoverTap => Some("cover tap"),
            Self::Cover | Self::Uncover => None,
        }
    }
}

/// What the gestures page keeps: which gesture won last, and whether the page is covered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GesturesPageModel {
    winner: Option<&'static str>,
    covered: bool,
}

impl GesturesPageModel {
    /// The page after `action`.
    #[must_use]
    pub fn apply(self, action: GestureAction) -> Self {
        Self {
            winner: action.winner().or(self.winner),
            covered: match action {
                GestureAction::Cover => true,
                GestureAction::Uncover => false,
                _ => self.covered,
            },
        }
    }
}

/// The gestures page's values: which gesture won last, whether the page is covered, and how far its lines have
/// scrolled.
#[derive(Clone, Copy, Debug)]
pub struct GesturesPageValues {
    winner: Reactive<Option<&'static str>>,
    covered: Reactive<bool>,
    lines_scrolled: Reactive<f64>,
}

impl GesturesPageValues {
    /// The values of `model`, the lines at their top.
    #[must_use]
    pub fn new(model: GesturesPageModel) -> Self {
        Self {
            winner: Reactive::new("gesture that won", model.winner),
            covered: Reactive::new("gestures page covered", model.covered),
            lines_scrolled: Reactive::new("gestures page lines scrolled", 0.0),
        }
    }

    /// Sets the values to `model`'s.
    pub fn stamp(self, model: GesturesPageModel) {
        self.winner.set(model.winner);
        self.covered.set(model.covered);
    }
}

const fn sent(action: GestureAction) -> ControlsAction {
    ControlsAction::Gesture(action)
}

const fn placed(rect: Rect) -> Style {
    Style {
        placing: Placing::At(rect.origin),
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        ..Style::COLUMN
    }
}

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Theme::LIGHT.row_fill,
    });
}

fn card() -> View<ControlsAction> {
    column(())
        .named("card")
        .style(placed(GESTURE_CARD))
        .draw(fill_box)
        .gesture(Gesture::tap(sent(GestureAction::CardTap)))
        .gesture(Gesture::double_tap(sent(GestureAction::CardDoubleTap)))
        .gesture(Gesture::hold(sent(GestureAction::CardHold)))
        .gesture(Gesture::drag(
            &[DragDirection::Right],
            |drag: GestureDrag| sent(GestureAction::CardDrag(drag.phase)),
        ))
}

fn pulled_lines(scrolled: Reactive<f64>) -> View<ControlsAction> {
    let lines: Vec<View<ControlsAction>> = (1..=LINES)
        .map(|line| {
            column((text(TextLook::WORDS, format!("Line {line}")),)).style(Style {
                height: Length::Fixed(LINE_HEIGHT),
                shrink: 0.0,
                ..Style::COLUMN
            })
        })
        .collect();
    let options = ScrollViewOptions {
        scroller: ScrollerName("lines"),
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Shown,
        line_length: LINE_HEIGHT,
    };
    column((scroll_view(options, column(lines))
        .named("lines")
        .style(FILLS_ITS_PARENT)
        .offset_kept_in(scrolled),))
    .named("pull")
    .style(placed(GESTURE_PULL))
    .gesture(
        Gesture::drag(&[DragDirection::Down], |drag| {
            sent(GestureAction::PullDrag(drag.phase))
        })
        .only_while(scrolled.map(|scrolled| *scrolled <= 0.0))
        .goes_first("the lines at their top have nothing above them to scroll to"),
    )
}

fn tapped_box(name: &'static str, place: Rect, action: GestureAction) -> View<ControlsAction> {
    box_with(name, place, Gesture::tap(sent(action)))
}

fn tile_with_an_older_button() -> View<ControlsAction> {
    let in_tile = Rect::new(
        Point::new(
            GESTURE_OLDER_BUTTON.origin.x - GESTURE_TILE.origin.x,
            GESTURE_OLDER_BUTTON.origin.y - GESTURE_TILE.origin.y,
        ),
        GESTURE_OLDER_BUTTON.size,
    );
    column((page_button("older button", "Older", in_tile)
        .describe(Role::Button, "Older")
        .on_release(sent(GestureAction::OlderPress)),))
    .named("tile")
    .style(placed(GESTURE_TILE))
    .draw(fill_box)
    .gesture(Gesture::tap(sent(GestureAction::TileTap)))
}

fn box_with(
    name: &'static str,
    place: Rect,
    gesture: Gesture<ControlsAction>,
) -> View<ControlsAction> {
    filled_box(name, place).gesture(gesture)
}

fn filled_box(name: &'static str, place: Rect) -> View<ControlsAction> {
    column(()).named(name).style(placed(place)).draw(fill_box)
}

fn photo() -> View<ControlsAction> {
    filled_box("photo", PHOTO).gestures_together(
        Gesture::pinch(|pinch| sent(GestureAction::PhotoPinch(pinch.phase))),
        Gesture::drag(&[DragDirection::Right], |drag| {
            sent(GestureAction::PhotoDrag(drag.phase))
        }),
        "two fingers move a photo as they resize it",
    )
}

#[derive(Default)]
struct ThereAndBack {
    has_been_there: bool,
}

impl Recognizer for ThereAndBack {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        let down = touch.now.point.y - touch.went_down.point.y;
        self.has_been_there |= down >= touch.values.drag_distance;
        if touch.phase == TouchPhase::Lifted {
            RecognizerAnswer::NotMine
        } else if self.has_been_there && down <= 0.0 {
            RecognizerAnswer::Mine
        } else {
            RecognizerAnswer::StillDeciding
        }
    }
}

fn scratch() -> View<ControlsAction> {
    box_with(
        "scratch",
        SCRATCH,
        Gesture::recognized_by("there and back", ThereAndBack::default, |phase, _| {
            sent(GestureAction::Scratch(phase))
        }),
    )
}

fn cover(_: ()) -> View<ControlsAction> {
    column((tapped_box("cover", COVER, GestureAction::CoverTap),))
        .named("cover overlay")
        .style(FILLS_ITS_PARENT)
}

/// The gestures page: views that declare gestures beside, around and over each other and a scroller, a button of the
/// older routing, a photo that is pinched and dragged at once, a recognizer of its own, and a line that says which gesture won last.
pub fn gestures_page(values: GesturesPageValues) -> View<ControlsAction> {
    let GesturesPageValues {
        winner,
        covered,
        lines_scrolled,
    } = values;
    let winner_words = derived("winner words", move || {
        format!("Won by {}", winner.get().unwrap_or("Nothing"))
    });
    column(vec![
        card(),
        column(()).named("fade").style(placed(FADE)).draw(fill_box),
        pulled_lines(lines_scrolled),
        tapped_box("badge", GESTURE_BADGE, GestureAction::BadgeTap),
        tile_with_an_older_button(),
        photo(),
        box_with(
            "chip",
            CHIP,
            Gesture::hold_then_drag(|drag| sent(GestureAction::ChipDrag(drag.phase))),
        ),
        box_with(
            "grip",
            GRIP,
            Gesture::everything(|drag| sent(GestureAction::GripDrag(drag.phase))),
        ),
        scratch(),
        page_button("cover button", "Cover", GESTURE_COVER_BUTTON)
            .describe(Role::Button, "Cover")
            .on_release(sent(GestureAction::Cover))
            .overlay_of_views(
                covered,
                "cover overlay",
                (),
                OverlayOfViews {
                    set_up: cover,
                    close: sent(GestureAction::Uncover),
                },
            ),
        page_line("winner words", winner_words, WINNER_LINE, WINNER_LINE_WIDTH),
    ])
    .named("page")
    .style(FILLS_ITS_PARENT)
    .draw(fill_paper)
    .gesture(Gesture::drag(
        &[DragDirection::Left, DragDirection::Right],
        |drag| sent(GestureAction::PageDrag(drag.phase)),
    ))
}
