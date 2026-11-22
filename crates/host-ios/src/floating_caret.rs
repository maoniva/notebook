/// How wide the floating caret is, in points: `UIStandardTextCursorView`'s width in `UITextView`
/// (`docs/research/ios-space-bar-caret.md`).
pub const FLOATING_CARET_WIDTH: f64 = 2.0;

/// How far the floating caret must be from the caret in the text, in points, for that caret to show as a grey ghost.
///
/// `UITextView` hid it at 14.1 points and showed it at 15.5 (`docs/research/ios-space-bar-caret.md`).
pub const GHOST_CARET_DISTANCE: f64 = 15.0;

/// How the caret in the text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextCaretLook {
    /// As always: nothing floats.
    Usual,
    /// Nearly transparent, as the floating caret is close enough to stand for it.
    Faded,
    /// Grey and opaque, as a ghost of where the text will take the floating caret.
    Ghost,
}

/// A caret's rectangle in the text input view, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretBox {
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How tall it is.
    pub height: f64,
}

/// The part of the text input view the person sees, in points from its top: the text between the status bar and the
/// keyboard or the home indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShown {
    /// Where it starts.
    pub top: f64,
    /// Where it ends.
    pub bottom: f64,
}

impl TextShown {
    /// `y` kept at least half a caret of `caret_height` inside it.
    #[must_use]
    pub fn keep_caret_inside(self, y: f64, caret_height: f64) -> f64 {
        let half = caret_height / 2.0;
        y.clamp(self.top + half, (self.bottom - half).max(self.top + half))
    }
}

/// The caret that follows the finger while the keyboard's space bar is held and dragged, as `UITextView` draws it.
///
/// The keyboard moves the selection itself, a character at a time; this caret moves with every point it reports,
/// fractions included, between `beginFloatingCursorAtPoint:` and `endFloatingCursor`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloatingCaret {
    point: Option<(f64, f64)>,
    scrolled_y: f64,
}

impl FloatingCaret {
    /// The keyboard began floating the caret at a point of the text input view.
    pub const fn begin(&mut self, x: f64, y: f64) {
        self.point = Some((x, y));
        self.scrolled_y = 0.0;
    }

    /// The keyboard moved the floating caret to a point of the text input view.
    pub const fn move_to(&mut self, x: f64, y: f64) {
        if self.point.is_some() {
            self.point = Some((x, y));
        }
    }

    /// The text scrolled by `y` points under the floating caret, down the text when positive, as when the caret is
    /// held at an edge. The floating caret keeps its place on screen, so it moves through the text by as much.
    pub fn text_scrolled(&mut self, y: f64) {
        if self.point.is_some() {
            self.scrolled_y += y;
        }
    }

    /// Where a point the keyboard gives during this float lies in the text: the keyboard counts from where the text
    /// lay when the float began and does not see it scroll, as `UITextView`'s selection jumping back after an edge
    /// scroll shows (`docs/research/ios-space-bar-caret.md`).
    #[must_use]
    pub fn in_text(&self, x: f64, y: f64) -> (f64, f64) {
        (x, y + self.scrolled_y)
    }

    /// The finger lifted, and the caret in the text is the one left.
    pub const fn end(&mut self) {
        self.point = None;
        self.scrolled_y = 0.0;
    }

    /// Whether the keyboard floats the caret now.
    #[must_use]
    pub const fn is_floating(&self) -> bool {
        self.point.is_some()
    }

    /// Where the floating caret shows: centred on the keyboard's point, as tall as the caret in the text.
    #[must_use]
    pub fn floating_box(&self, text_caret: CaretBox) -> Option<CaretBox> {
        let (x, y) = self.point?;
        let (x, y) = self.in_text(x, y);
        Some(CaretBox {
            x: x - FLOATING_CARET_WIDTH / 2.0,
            y: y - text_caret.height / 2.0,
            width: FLOATING_CARET_WIDTH,
            height: text_caret.height,
        })
    }

    /// How the caret in the text shows: faded while the floating caret is near it, as a ghost while it is further.
    #[must_use]
    pub fn text_caret_look(&self, text_caret: CaretBox) -> TextCaretLook {
        let Some(floating) = self.floating_box(text_caret) else {
            return TextCaretLook::Usual;
        };
        let distance = (floating.x - text_caret.x).hypot(floating.y - text_caret.y);
        if distance > GHOST_CARET_DISTANCE {
            TextCaretLook::Ghost
        } else {
            TextCaretLook::Faded
        }
    }

    /// The point the caret in the text is put nearest while the text scrolls under the floating caret: the floating
    /// caret's middle, kept inside the text shown, so that the caret stays on screen when the floating caret is held
    /// past an edge.
    #[must_use]
    pub fn text_caret_aim(&self, text_caret: CaretBox, shown: TextShown) -> Option<(f64, f64)> {
        let floating = self.floating_box(text_caret)?;
        let middle_y = floating.y + floating.height / 2.0;
        Some((
            floating.x + floating.width / 2.0,
            shown.keep_caret_inside(middle_y, floating.height),
        ))
    }

    /// Where a point `(x, y)` the keyboard gives during this float lies in the text, kept inside the text shown: a
    /// hit test there puts a caret of `caret_height` on screen however far past an edge the floating caret is held.
    #[must_use]
    pub fn in_text_shown(
        &self,
        point: (f64, f64),
        caret_height: f64,
        shown: TextShown,
    ) -> (f64, f64) {
        let (x, y) = self.in_text(point.0, point.1);
        (x, shown.keep_caret_inside(y, caret_height))
    }
}
