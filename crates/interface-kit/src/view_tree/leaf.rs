use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use drawing::{Colour, DisplayList};
use geometry::{Point, Scale, Size, pixels_from_whole_u32};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostRequest, HostState, HostTime, InputChanges,
    InputContentType, KeyEvent, PlatformPasteControl, PointerEvent, RequestId, ScrollEvent,
    ServiceRequest, ServiceResult, SystemFontFiles, TextCommand, TextInputDocument,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::describing::ControlDescriptions;
use crate::theme::Theme;
use crate::view_tree::leaf_context::LeafContext;
use crate::view_tree::property::Property;
use crate::view_tree::views_seen::{FocusRequest, ViewsSeen};

/// What a view's drawing may read about the view. Each read but the size, which the drawing is given, is tracked.
#[derive(Clone, Copy, Debug)]
pub struct DrawContext {
    pub(crate) size: Size,
    pub(crate) held: Option<Reactive<bool>>,
    pub(crate) focused: Reactive<bool>,
    pub(crate) frame: FrameValues,
}

/// The values of the frame being drawn that a view's drawing may read: its time, and the screen's device scale.
#[derive(Clone, Copy, Debug)]
pub struct FrameValues {
    pub time: Reactive<HostTime>,
    pub device_scale: Reactive<f32>,
}

impl FrameValues {
    /// The values before the first frame, held by the scope being set up.
    pub fn before_the_first_frame() -> Self {
        Self {
            time: Reactive::new_for_kit("frame time", HostTime::default()),
            device_scale: Reactive::new_for_kit("device pixel scale", 1.0_f32),
        }
    }
}

impl DrawContext {
    /// The view's laid-out size, read when its drawing runs.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Whether a press of the pointer on the view has not yet let go.
    #[must_use]
    pub fn held(&self) -> bool {
        self.held.is_some_and(|held| held.get())
    }

    /// Whether the view has the keyboard's focus, drawn or not.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused.get()
    }

    /// The time of the frame being drawn, which only a view that moves reads.
    #[must_use]
    pub fn frame_time(&self) -> HostTime {
        self.frame.time.get()
    }

    /// How many device pixels make one of the app's pixels on the screen the frame is drawn for.
    #[must_use]
    pub fn device_scale(&self) -> Scale {
        Scale(self.frame.device_scale.get())
    }
}

/// A view with logic of its own, which measures, draws and describes itself and takes keys and scrolls.
///
/// It draws in its own coordinates, says whether a press gives it the keyboard's focus, and is generic over the app's
/// action type, which it sends through the context its events are given, and asks the host for something through.
///
/// The kit's views implement it; no screen does (`docs/design/components.md`, "Leaves"). Measuring and drawing are
/// tracked reads, so the kit measures and draws a leaf again when a value it read changes.
pub trait Leaf<A>: 'static {
    /// The size the leaf asks for.
    fn measure(&self) -> Size;

    /// Draws the leaf into `display_list`, in its own coordinates.
    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList);

    /// Takes the size it is laid out at, whenever that changes and before it is next drawn or described, also while
    /// none of it shows and it is not drawn.
    fn sized(&self, size: Size) {
        let _ = size;
    }

    /// Whether the leaf is at rest; the kit asks the host for frames while any leaf is not.
    fn is_still(&self) -> bool {
        true
    }

    /// Takes a key that reached it, as the focused view, a parent of it or a leaf that describes nothing inside the
    /// focused view, and says whether it used it. A press of Escape also reaches a leaf that holds the pointer
    /// and [asks for it](Self::takes_escape_while_held), before the focused view.
    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (key, context);
        EventOutcome::Ignored
    }

    /// Whether the leaf, holding the pointer, is offered a press of Escape before the focused view, wherever the focus
    /// is, as a drag that Escape takes back is.
    fn takes_escape_while_held(&self) -> bool {
        false
    }

    /// Takes a scroll whose point lies in its rectangle, in its own coordinates, and says whether it used it.
    fn scroll(&self, scroll: &ScrollEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (scroll, context);
        EventOutcome::Ignored
    }

    /// Takes the pointer, in its own coordinates: a press whose point lies on it, when no view over it takes the
    /// pointer there, and, once it took a press of the primary button, every pointer event of that pointer and button
    /// up to and including the release or a cancel; another pointer's primary press elsewhere ends that hold with a
    /// cancel, but for one a view that follows the pointer takes, which leaves the hold, and one on the leaf is offered
    /// to it in its place. A secondary press, the press alone without its release, reaches a leaf that takes the
    /// pointer, and only while no press of a view, a row or a leaf, and no drag, is held; no other button's press or
    /// release reaches it while it holds the pointer. A leaf that takes the pointer is also given a mouse's enter and
    /// move over it that no hold takes, passing over the views that follow the pointer with every view inside them, and
    /// a leave once a later move goes off it, or the mouse leaves the window or is cancelled; while a leaf holds any
    /// pointer or a view or a row holds the mouse's press, no such move and no leave reaches a leaf, and the hover
    /// stays as it was. Says whether it used it; a press it uses is the views' presses no more.
    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        let _ = (pointer, time, context);
        EventOutcome::Ignored
    }

    /// Takes an editing command from the platform, such as select all or copy, while it has the keyboard's focus, or,
    /// when no leaf describes the focused control, while it describes nothing and lies inside the focused view.
    fn text_command(&self, command: TextCommand, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (command, context);
        EventOutcome::Ignored
    }

    /// Takes an event of the platform's editing or its menu bar: the edit menu wanted, the paste control pressed, the
    /// selection drag's start and end, the keyboard caret float's start and end, and a menu bar item chosen. An open
    /// overlay's leaf, when the overlay is one leaf, is offered the edit menu and the paste control; every kind that no
    /// overlay settled is offered to the focused leaf of an open overlay of views that holds a text input document,
    /// then to the leaf outside the overlays that the kit lends the host's text input, or would while no overlay holds
    /// it. The text changed in an alert of the platform's goes to the leaf that asked for the alert.
    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (event, context);
        EventOutcome::Ignored
    }

    /// Whether, as the one leaf of an open overlay, it settles every input event, so that what it does not take goes
    /// back to the host and reaches nothing under it, as a dialog does.
    fn is_modal(&self) -> bool {
        false
    }

    /// Whether it takes a press of either button on its rectangle, where no view over it takes the pointer, even when
    /// it takes no focus and its view gives no hit kind, as a view that runs its own selection does. Its node then
    /// takes the pointer.
    fn takes_pointer(&self) -> bool {
        false
    }

    /// Whether the finger it holds, moved as `finger` says in its own coordinates, is its own from then on, as one that
    /// drags a slider sideways is: the kit then keeps it from the scroll views and the panes that would scroll or pan
    /// by it. It is asked before each move and the lift are offered to them.
    fn keeps_finger_from_scrolling(&self, finger: &PointerEvent) -> bool {
        let _ = finger;
        false
    }

    /// Whether a press of the pointer on it gives it the keyboard's focus, as on a text field. The focus goes to the
    /// first control it describes.
    fn takes_focus(&self) -> bool {
        false
    }

    /// Starts going, as an overlay does once the property that shows it turns false: it takes no event from then on,
    /// and the kit drops it once every leaf in it is still. A leaf that goes at once does nothing.
    fn close(&self, time: HostTime) {
        let _ = time;
    }

    /// Moves on to the frame at `time`, before the kit stamps the model's values and lays out, as a leaf whose own
    /// model moves on with time does.
    fn advance(&self, time: HostTime) {
        let _ = time;
    }

    /// Moves the requests it has for the host onto `requests`, which go to the host with the kit's, with any place in
    /// them in the app area.
    fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        let _ = requests;
    }

    /// Asks the host, through `ask`, for services no event led it to ask for, such as an overlay's for a menu of the
    /// platform's as it is mounted. Each reply comes to [`Leaf::reply`]. The kit calls it each time it takes the
    /// leaves' requests.
    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        let _ = ask;
    }

    /// Moves onto `requests` what ends anything it still has the host do, as the kit drops it.
    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        let _ = requests;
    }

    /// Follows the host's state when the host starts the app and whenever its state changes.
    fn follow_host(&self, state: &HostState) {
        let _ = state;
    }

    /// What lies under `point`, in its own coordinates, unless the view says otherwise.
    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        let _ = point;
        None
    }

    /// Whether only paper lies under `point`, in its own coordinates, for the host to move the window by; `None` leaves
    /// the answer to the view. By default it follows [`Leaf::hit_kind`]: bare where that is [`HitKind::Background`],
    /// not where it is another kind, and `None` where it is.
    fn is_bare_paper(&self, point: Point) -> Option<bool> {
        self.hit_kind(point).map(|kind| kind == HitKind::Background)
    }

    /// What it types, for a leaf that holds a text input document: the kit starts the host's text input with it
    /// while the leaf has the keyboard's focus.
    fn text_input_content_type(&self) -> Option<InputContentType> {
        None
    }

    /// Whether the focused field under it holds no text input while this leaf is the topmost open overlay, as while the
    /// platform shows it as an alert, whose field is the platform's. The field takes it again once that is over. A leaf
    /// that holds its own text input ([`Leaf::holds_own_text_input`]) stops and starts it itself.
    fn stops_text_input_under_it(&self) -> bool {
        false
    }

    /// Whether it holds the host's text input without the keyboard's focus, starting and stopping the host's text
    /// input itself: the kit lends its text input document while no overlay's or focused leaf holds one. At most one
    /// leaf of a tree holds its own text input at a time; the kit lends the first in the tree's order.
    fn holds_own_text_input(&self) -> bool {
        false
    }

    /// Its text input document, in its own coordinates, which the kit lends the host while the leaf has the
    /// keyboard's focus, or while it holds its own text input.
    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        None
    }

    /// Whether, as the leaf of an overlay, it takes the keys that type from text under it that holds the host's text
    /// input ([`App::takes_keys_before_text_input`](host_contract::App::takes_keys_before_text_input)).
    fn takes_keys_before_text_input(&self) -> bool {
        false
    }

    /// What changed in its text input document since it was last asked, other than by an event or the host, such as
    /// its text following a value while it drew; the kit tells the host while the leaf has the text input.
    fn text_input_changed(&self) -> Option<InputChanges> {
        None
    }

    /// Takes in what the host wrote to its text input document since the kit lent it, or the end of its composition
    /// when the focus leaves it, such as by sending an edit. The kit calls it when the host next takes the app's
    /// requests or sends an event, before the focus moves off it, and once it ended the leaf's composition.
    fn text_input_written(&self, context: &mut LeafContext<'_, A>) {
        let _ = context;
    }

    /// Takes the host's reply to a service it asked for with [`LeafContext::ask`].
    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let _ = (id, result, context);
    }

    /// Takes the host's reply to a service it put, with an id of its own, on the requests it drained, as a leaf of
    /// the tree or of an overlay, and says whether it used it; a reply it ignores goes on to the app's
    /// `other_events`. The kit keeps which leaf drained each service, at its place when it drained it, until the reply
    /// comes or that leaf is gone; a later leaf that drains the same id takes its reply.
    fn reply_to_drained(
        &self,
        id: RequestId,
        result: &ServiceResult,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        let _ = (id, result, context);
        EventOutcome::Ignored
    }

    /// Where the platform's paste control goes, for a leaf that places it, in the app area.
    fn paste_control(&self) -> Option<PlatformPasteControl> {
        None
    }

    /// Whether it follows the views: the kit tells it what they describe and where the keyboard's focus is, and takes
    /// its focus requests, after each event, but for those that leave it untold ([`ViewsSeen`]), and before each frame.
    /// The kit tells the followers only while the tree or an open overlay holds a leaf that follows the views,
    /// since telling them describes the tree.
    fn follows_views(&self) -> bool {
        false
    }

    /// Takes what the views describe and where the kit's keyboard focus is, while it follows the views, wherever its
    /// own description is, such as on a view around it.
    fn follow_views(&self, views: &ViewsSeen) {
        let _ = views;
    }

    /// Where it asks the kit to move the keyboard's focus, while it follows the views. The kit takes it after each
    /// event and before each frame: once before telling the leaves that follow the views of them and once after, or
    /// only once when the event leaves them untold ([`ViewsSeen`]) and no request moves the focus, and once more after
    /// an event's actions are applied. The kit moves the focus, follows the text input to it and tells those leaves the
    /// new focus. `None` asks nothing. Requests from several leaves are applied in tree order, an open overlay's
    /// after the tree's, so the last usable one wins. A `MoveTo` whose control no view describes yet is kept and
    /// applied once a view describes it, within the same event when an action of that event shows it; when it starts to
    /// wait the kit asks for a frame, and it ends when a newer request replaces it or when the first frame drawn after
    /// the one it was taken in still shows no such view, or, for a request made while actions are applied in an event
    /// that does not lay the tree out again, the frame after the one that first tries it.
    fn take_focus_request(&self) -> Option<FocusRequest> {
        None
    }

    /// Adds what it shows to `descriptions`, in its own coordinates; the kit moves them into the app area and makes
    /// each that is a part of nothing a part of the nearest described view around it.
    fn describe(&self, descriptions: &mut ControlDescriptions) {
        let _ = descriptions;
    }
}

thread_local! {
    static KIT_FONTS: RefCell<Option<Fonts>> = const { RefCell::new(None) };
}

/// Has every view of this thread draw its labels in the platform's own font from `files`, which a program finds
/// through its host.
///
/// It lasts for the thread, until it is called again. Until it is first called, and when the files cannot be read, the
/// labels are in Inter.
pub fn draw_labels_in_system_font(files: &SystemFontFiles) {
    let mut fonts = Fonts::bundled();
    fonts.name_system_font_files(&files.upright, &files.italic);
    KIT_FONTS.set(Some(fonts));
}

/// Runs `work` with the kit's fonts, which every leaf of this thread shares.
pub fn with_kit_fonts<R>(work: impl FnOnce(&mut Fonts) -> R) -> R {
    KIT_FONTS.with(|fonts| work(fonts.borrow_mut().get_or_insert_with(Fonts::bundled)))
}

/// One line of `text` in `style`, laid out with no limit on its width, so it never wraps.
pub fn lay_out_line(text: &str, style: ParagraphStyle) -> ParagraphLayout {
    with_kit_fonts(|fonts| fonts.lay_out_paragraph(Paragraph::plain(text, style), u16::MAX))
}

/// The room a line takes: its width rounded up to a whole pixel, and its height.
pub fn line_size(layout: &ParagraphLayout) -> Size {
    Size::new(
        layout.width().ceil(),
        pixels_from_whole_u32(layout.height()),
    )
}

/// Draws a line at the leaf's top left corner, its glyphs and its highlight in `ink`.
pub fn draw_line(layout: &ParagraphLayout, ink: Colour, display_list: &mut DisplayList) {
    let colours = TextColours {
        ink,
        highlight: ink,
    };
    layout.draw(Point::new(0.0, 0.0), colours, display_list);
}

/// How a text view's words look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLook {
    /// The size, line height and weights of its type.
    pub paragraph: ParagraphStyle,
    /// The colour of its glyphs.
    pub ink: Colour,
}

impl TextLook {
    /// Plain words, as a page shows them.
    pub const WORDS: Self = Self {
        paragraph: Theme::LIGHT.sizes.words,
        ink: Theme::LIGHT.ink,
    };

    /// A control's label.
    pub const LABEL: Self = Self {
        paragraph: Theme::LIGHT.sizes.label,
        ink: Theme::LIGHT.ink,
    };
}

pub struct TextLeaf {
    laid_out: Derived<ParagraphLayout>,
    ink: Colour,
}

impl TextLeaf {
    pub fn new(look: TextLook, shown: impl Property<String>) -> Self {
        Self {
            laid_out: derived_for_kit("text layout", move || {
                shown.read_with(|text| lay_out_line(text, look.paragraph))
            }),
            ink: look.ink,
        }
    }
}

impl<A> Leaf<A> for TextLeaf {
    fn measure(&self) -> Size {
        self.laid_out.with(line_size)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        self.laid_out
            .with(|layout| draw_line(layout, self.ink, display_list));
    }
}

/// A line of words cut to the width its view is given, ending in an ellipsis where it is cut.
pub struct CutTextLeaf {
    shown: Derived<String>,
    look: Derived<TextLook>,
}

impl CutTextLeaf {
    pub fn new(look: impl Property<TextLook>, shown: impl Property<String>) -> Self {
        Self {
            shown: derived_for_kit("cut text", move || shown.read_with(Clone::clone)),
            look: derived_for_kit("cut text look", move || look.read_with(|look| *look)),
        }
    }
}

impl<A> Leaf<A> for CutTextLeaf {
    fn measure(&self) -> Size {
        Size::new(
            0.0,
            self.look.with(|look| f32::from(look.paragraph.line_height)),
        )
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        let width = u16::try_from(geometry::whole_pixels_at_most(context.size().width).max(0))
            .unwrap_or(u16::MAX);
        let look = self.look.get();
        let laid_out = self.shown.with(|text| {
            with_kit_fonts(|fonts| {
                crate::one_line::cut_to_width(fonts, text, look.paragraph, width)
            })
        });
        laid_out.draw(
            Point::new(0.0, 0.0),
            TextColours {
                ink: look.ink,
                highlight: look.ink,
            },
            display_list,
        );
    }
}

/// Whether `leaf` holds a text input document for the kit to lend the host while the leaf has the focus.
pub fn holds_text_input<A: 'static>(leaf: &dyn Leaf<A>) -> bool {
    leaf.text_input_content_type().is_some()
}

pub fn is_same_leaf<A>(leaf: &Rc<dyn Leaf<A>>, other: &Rc<dyn Leaf<A>>) -> bool {
    leaf_identity(leaf) == leaf_identity(other)
}

/// Which leaf a shared handle points to, compared by the pointer and kept apart from the handle, so that it can be
/// compared once the handle is dropped, as the frame's leaf of the platform's selection views is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeafIdentity(*const ());

pub fn leaf_identity<A>(leaf: &Rc<dyn Leaf<A>>) -> LeafIdentity {
    LeafIdentity(Rc::as_ptr(leaf).cast::<()>())
}
