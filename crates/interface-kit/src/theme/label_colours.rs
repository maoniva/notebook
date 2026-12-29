use drawing::Colour;
use text_layout::TextColours;

use crate::Theme;

impl Theme {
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
