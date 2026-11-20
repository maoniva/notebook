use geometry::{Point, Rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, ClassType, msg_send};
use objc2_app_kit::{
    NSMarkedClauseSegmentAttributeName, NSUnderlineStyle, NSUnderlineStyleAttributeName, NSView,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSNotFound, NSNumber, NSPoint, NSRange,
    NSRect, NSSize, NSString,
};

use crate::apple::{Utf16Clause, Utf16Document, Utf16Range};

/// `range` as `AppKit` counts it, or `{NSNotFound, 0}` for none.
pub fn ns_range(range: Option<Utf16Range>) -> NSRange {
    range.map_or(NSRange::new(not_found(), 0), |range| {
        NSRange::new(range.start, range.len())
    })
}

/// The range `AppKit` names, or `None` when it names none with `NSNotFound`.
pub fn utf16_range(range: NSRange) -> Option<Utf16Range> {
    (range.location != not_found()).then(|| Utf16Range {
        start: range.location,
        end: range.location.saturating_add(range.length),
    })
}

/// The text `AppKit` gives to `insertText:` or `setMarkedText:`, which is a string or an attributed string.
pub fn text_of(string: &AnyObject) -> String {
    attributed_string(string).map_or_else(
        || {
            let string: *const AnyObject = string;
            // SAFETY: `AppKit` gives these calls an `NSString` when it gives no `NSAttributedString`.
            let string = unsafe { &*string.cast::<NSString>() };
            string.to_string()
        },
        |attributed| attributed.string().to_string(),
    )
}

fn attributed_string(string: &AnyObject) -> Option<&NSAttributedString> {
    // SAFETY: `isKindOfClass:` takes a class and answers whether the object is of it, on any object.
    let attributed: bool = unsafe { msg_send![string, isKindOfClass: NSAttributedString::class()] };
    let string: *const AnyObject = string;
    // SAFETY: the object is an `NSAttributedString`, as asked just before.
    attributed.then(|| unsafe { &*string.cast::<NSAttributedString>() })
}

/// The clauses `AppKit`'s marked string marks with its underlines, in code units of the marked text, the heavier
/// underline on the clause being converted. A plain string, or one with no underlines, has none.
pub fn clauses_of(string: &AnyObject) -> Vec<Utf16Clause> {
    let Some(attributed) = attributed_string(string) else {
        return Vec::new();
    };
    let length = attributed.length();
    let mut clauses = Vec::new();
    let mut index = 0;
    while index < length {
        let mut effective = NSRange::new(index, 0);
        // SAFETY: the index is inside the string, and the range pointer points at a range the call writes.
        let style = unsafe {
            attributed.attribute_atIndex_effectiveRange(
                NSUnderlineStyleAttributeName,
                index,
                &raw mut effective,
            )
        };
        let end = effective
            .location
            .saturating_add(effective.length)
            .max(index + 1);
        if let Some(style) = style.and_then(|style| style.downcast::<NSNumber>().ok()) {
            clauses.push(Utf16Clause {
                range: Utf16Range { start: index, end },
                active: style.integerValue() > NSUnderlineStyle::Single.0,
            });
        }
        index = end;
    }
    clauses
}

/// The attributes the view takes in marked text: the underlines that mark its clauses.
pub fn marked_text_attributes() -> Retained<NSArray<NSAttributedStringKey>> {
    // SAFETY: the two names are constant strings that AppKit defines and never frees.
    unsafe {
        NSArray::from_slice(&[
            NSUnderlineStyleAttributeName,
            NSMarkedClauseSegmentAttributeName,
        ])
    }
}

/// The text of the document in `range`, moved onto characters' starts and into the input text, as an attributed
/// string with no attributes, and the range it covers.
pub fn attributed_text(
    document: &Utf16Document<'_>,
    range: NSRange,
) -> (Retained<NSAttributedString>, NSRange) {
    let range =
        utf16_range(range).map_or_else(Utf16Range::default, |range| document.clamped(range));
    let text = NSString::from_str(&document.text(range));
    (
        NSAttributedString::initWithString(NSAttributedString::alloc(), &text),
        ns_range(Some(range)),
    )
}

/// The rectangle of the first line `range` touches, in the app area, with the part of the range on it, or the
/// caret's rectangle at its start when it covers nothing.
pub fn first_rect(document: &Utf16Document<'_>, range: NSRange) -> (Rect, NSRange) {
    let range = utf16_range(range).map_or_else(
        || document.selected_range(),
        |range| document.clamped(range),
    );
    if !range.is_empty()
        && let Some(line) = document.line_rects(range).first()
    {
        return (line.rect, ns_range(Some(line.range)));
    }
    (
        document.caret_rect(range.start),
        ns_range(Some(Utf16Range {
            start: range.start,
            end: range.start,
        })),
    )
}

/// A rectangle of the app area, which is `view`'s, in the screen's coordinates.
pub fn screen_rect(view: &NSView, rect: Rect) -> NSRect {
    let in_view = NSRect::new(
        NSPoint::new(f64::from(rect.origin.x), f64::from(rect.origin.y)),
        NSSize::new(f64::from(rect.size.width), f64::from(rect.size.height)),
    );
    let in_window = view.convertRect_toView(in_view, None);
    view.window()
        .map_or(in_window, |window| window.convertRectToScreen(in_window))
}

/// A point of the screen as a point of the app area, which is `view`'s.
pub fn app_point_from_screen(view: &NSView, point: NSPoint) -> Point {
    let in_window = view
        .window()
        .map_or(point, |window| window.convertPointFromScreen(point));
    app_point_from_window(view, in_window)
}

/// A point of `view`'s window as a point of the app area, which is `view`'s.
pub fn app_point_from_window(view: &NSView, point: NSPoint) -> Point {
    let in_view = view.convertPoint_fromView(point, None);
    Point::new(points_of(in_view.x), points_of(in_view.y))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a point of a window is well within an f32's range"
)]
const fn points_of(value: f64) -> f32 {
    value as f32
}

#[expect(
    clippy::cast_sign_loss,
    reason = "NSNotFound is NSIntegerMax, which is positive"
)]
const fn not_found() -> usize {
    NSNotFound as usize
}
