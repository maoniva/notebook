use drawing::DisplayList;
use geometry::Size;
use reactive_values::{Derived, Readable, derived_for_kit};
use text_layout::ParagraphLayout;

use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, Property, TextLook, View, leaf};
use crate::view_tree::{draw_line, lay_out_line, line_size};

struct ThemedWords {
    laid_out: Derived<ParagraphLayout>,
    look: Derived<TextLook>,
}

impl<A> Leaf<A> for ThemedWords {
    fn measure(&self) -> Size {
        self.laid_out.with(line_size)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let ink = self.look.with(|look| look.ink);
        self.laid_out
            .with(|layout| draw_line(layout, ink, display_list));
    }
}

/// One line of fixed words, at the look a plain function gives of a property's theme.
pub fn themed_words<A>(
    words: &str,
    look: fn(&Theme) -> TextLook,
    theme: impl Property<Theme>,
) -> View<A> {
    let words = words.to_owned();
    let look = derived_for_kit("themed words look", move || theme.read_with(look));
    let laid_out = derived_for_kit("themed words layout", move || {
        look.with(|look| lay_out_line(&words, look.paragraph))
    });
    leaf("themed words", ThemedWords { laid_out, look })
}
