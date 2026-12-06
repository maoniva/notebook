use std::cell::RefCell;

use drawing::{Colour, DisplayList};
use geometry::{Point, Size, pixels_from_whole_u32};
use host_contract::{EventOutcome, HostTime, KeyEvent, RequestId, ScrollEvent, ServiceResult};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::describing::ControlDescriptions;
use crate::theme::Theme;
use crate::view_tree::leaf_context::LeafContext;
use crate::view_tree::property::Property;

/// What a view's drawing may read about the view. Each read but the size, which the drawing is given, is tracked.
#[derive(Clone, Copy, Debug)]
pub struct DrawContext {
    pub(crate) size: Size,
    pub(crate) hovered: Reactive<bool>,
    pub(crate) focused: Reactive<bool>,
    pub(crate) frame_time: Reactive<HostTime>,
}

impl DrawContext {
    /// The view's laid-out size, read when its drawing runs.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Whether the pointer is over the view.
    #[must_use]
    pub fn hovered(&self) -> bool {
        self.hovered.get()
    }

    /// Whether the view has the keyboard's focus, drawn or not.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused.get()
    }

    /// The time of the frame being drawn, which only a view that moves reads.
    #[must_use]
    pub fn frame_time(&self) -> HostTime {
        self.frame_time.get()
    }
}

/// A view with logic of its own: how it measures and draws, in its own coordinates, what it does with a key and a
/// scroll, whether a press gives it the keyboard's focus, and how it describes itself. It is generic over the app's
/// action type, which it sends through the context its events are given, and asks the host for something through.
///
/// The kit's views implement it; no screen does (`docs/design/components.md`, "Leaves"). Measuring and drawing are
/// tracked reads, so the kit measures and draws a leaf again when a value it read changes.
pub trait Leaf<A>: 'static {
    /// The size the leaf asks for.
    fn measure(&self) -> Size;

    /// Draws the leaf into `display_list`, in its own coordinates.
    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList);

    /// Whether the leaf is at rest; the kit asks the host for frames while any leaf is not.
    fn is_still(&self) -> bool {
        true
    }

    /// Takes a key that reached it, as the focused view or a parent of it, and says whether it used it.
    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (key, context);
        EventOutcome::Ignored
    }

    /// Takes a scroll whose point lies in its rectangle, in its own coordinates, and says whether it used it.
    fn scroll(&self, scroll: &ScrollEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let _ = (scroll, context);
        EventOutcome::Ignored
    }

    /// Whether a press of the pointer on it gives it the keyboard's focus, as on a text field. The focus goes to the
    /// first control it describes.
    fn takes_focus(&self) -> bool {
        false
    }

    /// Takes the host's reply to a service it asked for with [`LeafContext::ask`].
    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let _ = (id, result, context);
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

fn lay_out_line(text: &str, style: ParagraphStyle) -> ParagraphLayout {
    KIT_FONTS.with(|fonts| {
        fonts
            .borrow_mut()
            .get_or_insert_with(Fonts::bundled)
            .lay_out_paragraph(Paragraph::plain(text, style), u16::MAX)
    })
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
        self.laid_out.with(|layout| {
            Size::new(
                layout.width().ceil(),
                pixels_from_whole_u32(layout.height()),
            )
        })
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let colours = TextColours {
            ink: self.ink,
            highlight: self.ink,
        };
        self.laid_out
            .with(|layout| layout.draw(Point::new(0.0, 0.0), colours, display_list));
    }
}
