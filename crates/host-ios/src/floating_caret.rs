/// How wide the floating caret is, in points: `UIStandardTextCursorView`'s width in `UITextView`
/// (`docs/research/ios-space-bar-caret.md`).
pub const FLOATING_CARET_WIDTH: f64 = 2.0;

/// How far to the side of the caret in the text the floating caret must be, on its line, in points, for that caret to
/// show as a grey ghost.
///
/// `UITextView` hid it at 14.1 points and showed it at 15.5 (`docs/research/ios-space-bar-caret.md`).
pub const GHOST_CARET_DISTANCE: f64 = 15.0;

/// How long the caret in the text takes to fade in as a ghost, in seconds.
///
/// Once the floating caret had gone far enough from it, `UITextView` took about 0.13 s from an opacity of 0.01 to 1
/// (`docs/research/ios-space-bar-caret.md`).
pub const GHOST_CARET_FADE_SECONDS: f64 = 0.13;

/// The name of the layer of the caret in the text while the keyboard floats the caret, which the host draws itself, so
/// that a scenario finds it among the platform's caret views.
pub const TEXT_CARET_LAYER_NAME: &str = "caret in the text";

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

impl TextCaretLook {
    /// Whether the caret in the text fades in on taking this look after `earlier`: it does on becoming a ghost.
    #[must_use]
    pub fn fades_in_after(self, earlier: Self) -> bool {
        self == Self::Ghost && earlier != Self::Ghost
    }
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
/// fractions included, between `beginFloatingCursorAtPoint:` and `endFloatingCursor`. The points are in the text
/// input view, which scrolls with the text, so the floating caret scrolls with the text too, as in `UITextView`, and
/// comes back into the text shown when the text scrolled under it while it was held past an edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloatingCaret {
    point: Option<(f64, f64)>,
    text_scrolled: bool,
}

impl FloatingCaret {
    /// The keyboard began floating the caret at a point of the text input view.
    pub const fn begin(&mut self, x: f64, y: f64) {
        self.point = Some((x, y));
        self.text_scrolled = false;
    }

    /// The keyboard moved the floating caret to a point of the text input view.
    pub const fn move_to(&mut self, x: f64, y: f64) {
        if self.point.is_some() {
            self.point = Some((x, y));
        }
    }

    /// The text scrolled by `y` points, down the text when positive, as when the floating caret is held at an edge.
    pub fn text_scrolled(&mut self, y: f64) {
        if self.point.is_some() && y.abs() > f64::EPSILON {
            self.text_scrolled = true;
        }
    }

    /// The finger lifted, and the caret in the text is the one left.
    pub const fn end(&mut self) {
        self.point = None;
        self.text_scrolled = false;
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
        Some(CaretBox {
            x: x - FLOATING_CARET_WIDTH / 2.0,
            y: y - text_caret.height / 2.0,
            width: FLOATING_CARET_WIDTH,
            height: text_caret.height,
        })
    }

    /// How the caret in the text shows: as a ghost while the floating caret is on its line and further than
    /// [`GHOST_CARET_DISTANCE`] to its side, and faded otherwise, as in `UITextView`, which kept it faded with the
    /// floating caret 36 points away on another line.
    #[must_use]
    pub fn text_caret_look(&self, text_caret: CaretBox) -> TextCaretLook {
        let Some(floating) = self.floating_box(text_caret) else {
            return TextCaretLook::Usual;
        };
        let floating_middle_y = floating.y + floating.height / 2.0;
        let on_its_line =
            (text_caret.y..=text_caret.y + text_caret.height).contains(&floating_middle_y);
        if on_its_line && (floating.x - text_caret.x).abs() > GHOST_CARET_DISTANCE {
            TextCaretLook::Ghost
        } else {
            TextCaretLook::Faded
        }
    }

    /// A point's `y` the keyboard gives, kept within the text from the top of its first caret to the middle of its
    /// last: `UITextView` keeps its floating caret so, and the keyboard does not.
    #[must_use]
    pub fn kept_within_text(y: f64, first_caret: CaretBox, last_caret: CaretBox) -> f64 {
        y.clamp(
            first_caret.y,
            (last_caret.y + last_caret.height / 2.0).max(first_caret.y),
        )
    }

    /// The point the caret in the text is put nearest while the text scrolls by `scrolled` points with the floating
    /// caret held past an edge: on the line at that edge, inside the text shown, below the floating caret's middle.
    /// `UITextView` puts it on the line at the edge too, the bottom one under the keyboard's top.
    #[must_use]
    pub fn text_caret_aim(
        &self,
        text_caret: CaretBox,
        shown: TextShown,
        scrolled: f64,
    ) -> Option<(f64, f64)> {
        let floating = self.floating_box(text_caret)?;
        let edge = if scrolled > 0.0 {
            shown.bottom
        } else {
            shown.top
        };
        Some((
            floating.x + floating.width / 2.0,
            shown.keep_caret_inside(edge, floating.height),
        ))
    }

    /// Where a hit test the keyboard asks for at `point` during this float lands: on the point when it is inside the
    /// text shown, kept inside it before the text scrolled, and nowhere, leaving the caret in the text where the
    /// scroll put it, after the text scrolled. A caret of `caret_height` is so never left off screen.
    #[must_use]
    pub fn in_text_shown(
        &self,
        point: (f64, f64),
        caret_height: f64,
        shown: TextShown,
    ) -> Option<(f64, f64)> {
        let (x, y) = point;
        let kept = shown.keep_caret_inside(y, caret_height);
        if (kept - y).abs() > f64::EPSILON && self.text_scrolled {
            None
        } else {
            Some((x, kept))
        }
    }
}
