use std::cell::RefCell;

use drawing::{Colour, DisplayList};
use geometry::{Point, Size, pixels_from_whole_u32};
use host_contract::HostTime;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::theme::Theme;
use crate::view_tree::property::Property;

/// What a view's drawing may read about the view. Each read but the size, which the drawing is given, is tracked.
#[derive(Clone, Copy, Debug)]
pub struct DrawContext {
    pub(crate) size: Size,
    pub(crate) hovered: Reactive<bool>,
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

    /// The time of the frame being drawn, which only a view that moves reads.
    #[must_use]
    pub fn frame_time(&self) -> HostTime {
        self.frame_time.get()
    }
}

/// A view with logic of its own: how it measures and how it draws, in its own coordinates.
///
/// The kit's text implements it, and its other views will; no screen does (`docs/design/components.md`, "Leaves").
/// Measuring and drawing are tracked reads, so the kit measures and draws a leaf again when a value it read changes.
pub trait Leaf: 'static {
    /// The size the leaf asks for.
    fn measure(&self) -> Size;

    /// Draws the leaf into `display_list`, in its own coordinates.
    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList);

    /// Whether the leaf is at rest; the kit asks the host for frames while any leaf is not.
    fn is_still(&self) -> bool {
        true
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

impl Leaf for TextLeaf {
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
