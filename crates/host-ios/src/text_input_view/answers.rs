use std::ptr::NonNull;

use geometry::{Point, Rect};
use host_contract::{Capitalize, InputContentType, ReturnKey, TextDirection, TextUnit};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{NSArray, NSComparisonResult, NSInteger, NSString};
use objc2_ui_kit::{
    UIReturnKeyType, UITextAutocapitalizationType, UITextAutocorrectionType, UITextLayoutDirection,
    UITextPosition, UITextRange, UITextSelectionRect, UITextSpellCheckingType,
};

use super::TextInputView;
use crate::scroll_view::moved_rect;
use crate::text_input_place::{TextInputPlace, ViewOffset};
use crate::text_positions::{SelectionRectIvars, TextPosition, TextRange, TextSelectionRect};
use host_apple::{Utf16Document, Utf16Range};

pub fn compare(position: &UITextPosition, other: &UITextPosition) -> NSComparisonResult {
    match (
        TextPosition::units_of(position),
        TextPosition::units_of(other),
    ) {
        (Some(position), Some(other)) => match position.cmp(&other) {
            std::cmp::Ordering::Less => NSComparisonResult::Ascending,
            std::cmp::Ordering::Greater => NSComparisonResult::Descending,
            std::cmp::Ordering::Equal => NSComparisonResult::Same,
        },
        _ => NSComparisonResult::Same,
    }
}

pub fn distance(from: &UITextPosition, to: &UITextPosition) -> NSInteger {
    match (TextPosition::units_of(from), TextPosition::units_of(to)) {
        (Some(from), Some(to)) => signed(to) - signed(from),
        _ => 0,
    }
}

pub fn farthest(
    mtm: MainThreadMarker,
    range: &UITextRange,
    direction: UITextLayoutDirection,
) -> Option<Retained<UITextPosition>> {
    let range = TextRange::units_of(range)?;
    let units =
        if direction == UITextLayoutDirection::Left || direction == UITextLayoutDirection::Up {
            range.start
        } else {
            range.end
        };
    Some(TextPosition::at(mtm, units))
}

fn string_of_code_units(units: &[u16]) -> Retained<NSString> {
    let first = NonNull::from(units).cast::<u16>();
    // SAFETY: `first` points at `units.len()` code units that live through the call, and `initWithCharacters:length:`
    // copies them into the new string without writing through the pointer.
    unsafe { NSString::initWithCharacters_length(NSString::alloc(), first, units.len()) }
}

fn signed(units: usize) -> NSInteger {
    NSInteger::try_from(units).unwrap_or(NSInteger::MAX)
}

fn view_rect(rect: Rect, offset: ViewOffset) -> CGRect {
    let (across, down) = offset.in_view(rect.origin);
    let at_the_corner = Rect::new(Point::new(0.0, 0.0), rect.size);
    moved_rect(at_the_corner, CGPoint::new(across, down))
}

impl TextInputView {
    pub(super) fn app_point_of(&self, point: CGPoint) -> Option<Point> {
        let scroll_view = self.ivars().scroll_view.load()?;
        scroll_view.with_host(|host, _| {
            self.view_offset(&scroll_view, host)
                .in_app(point.x, point.y)
        })
    }

    pub(super) fn position_at_offset(
        &self,
        position: &UITextPosition,
        offset: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let start = TextPosition::units_of(position)?;
        let length = self.with_document(|document| document.len())?;
        let target = signed(start).checked_add(offset)?;
        let target = usize::try_from(target)
            .ok()
            .filter(|units| *units <= length)?;
        Some(TextPosition::at(self.mtm(), target))
    }

    pub(super) fn position_moved(
        &self,
        position: &UITextPosition,
        direction: UITextLayoutDirection,
        offset: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let start = TextPosition::units_of(position)?;
        let steps = usize::try_from(offset).unwrap_or(0);
        let units = self.with_document_at(|document, _| {
            (0..steps).fold(start, |units, _| step(document, units, direction))
        })?;
        Some(TextPosition::at(self.mtm(), units))
    }

    pub(super) fn extended(
        &self,
        position: &UITextPosition,
        direction: UITextLayoutDirection,
    ) -> Option<Retained<UITextRange>> {
        let units = TextPosition::units_of(position)?;
        let range = self.with_document(|document| {
            let line = |towards| {
                document
                    .unit_boundary(units, TextUnit::Line, towards)
                    .unwrap_or(units)
            };
            if direction == UITextLayoutDirection::Left {
                Utf16Range {
                    start: line(TextDirection::Backward),
                    end: units,
                }
            } else if direction == UITextLayoutDirection::Right {
                Utf16Range {
                    start: units,
                    end: line(TextDirection::Forward),
                }
            } else if direction == UITextLayoutDirection::Up {
                Utf16Range {
                    start: 0,
                    end: units,
                }
            } else {
                Utf16Range {
                    start: units,
                    end: document.len(),
                }
            }
        })?;
        Some(TextRange::of(self.mtm(), range))
    }

    pub(super) fn first_rect(&self, range: &UITextRange) -> CGRect {
        let Some(range) = TextRange::units_of(range) else {
            return CGRect::default();
        };
        self.with_document_at(|document, offset| {
            let rect = if range.is_empty() {
                Some(document.caret_rect(range.start))
            } else {
                document.line_rects(range).first().map(|line| line.rect)
            };
            rect.map(|rect| view_rect(rect, offset))
        })
        .flatten()
        .unwrap_or_default()
    }

    pub(super) fn caret_rect(&self, position: &UITextPosition) -> CGRect {
        let Some(units) = TextPosition::units_of(position) else {
            return CGRect::default();
        };
        self.with_document_at(|document, offset| view_rect(document.caret_rect(units), offset))
            .unwrap_or_default()
    }

    pub(super) fn selection_rects(
        &self,
        range: &UITextRange,
    ) -> Retained<NSArray<UITextSelectionRect>> {
        let mtm = self.mtm();
        let rects = TextRange::units_of(range)
            .and_then(|range| {
                self.with_document_at(|document, offset| {
                    let lines = document.line_rects(range);
                    let last = lines.len().saturating_sub(1);
                    lines
                        .iter()
                        .enumerate()
                        .map(|(index, line)| {
                            TextSelectionRect::of(
                                mtm,
                                SelectionRectIvars {
                                    rect: view_rect(line.rect, offset),
                                    contains_start: index == 0,
                                    contains_end: index == last,
                                },
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .unwrap_or_default();
        NSArray::from_retained_slice(&rects)
    }

    pub(super) fn closest(
        &self,
        point: CGPoint,
        within: Option<Utf16Range>,
    ) -> Option<Retained<UITextPosition>> {
        let units = self.with_document_at(|document, offset| {
            document.units_at_point(offset.in_app(point.x, point.y))
        })?;
        let units = within.map_or(units, |range| units.clamp(range.start, range.end));
        Some(TextPosition::at(self.mtm(), units))
    }

    pub(super) fn character_range(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
        let range = self.with_document_at(|document, offset| {
            let start = document.units_at_point(offset.in_app(point.x, point.y));
            let end = document
                .unit_boundary(start, TextUnit::Character, TextDirection::Forward)
                .unwrap_or(start);
            Utf16Range { start, end }
        })?;
        Some(TextRange::of(self.mtm(), range))
    }

    fn content_type(&self) -> Option<InputContentType> {
        self.ivars().content_type.get()
    }

    pub(super) fn autocapitalization(&self) -> UITextAutocapitalizationType {
        match self.content_type().map(|kind| kind.capitalize) {
            Some(Capitalize::Sentences) => UITextAutocapitalizationType::Sentences,
            Some(Capitalize::Words) => UITextAutocapitalizationType::Words,
            Some(Capitalize::None) | None => UITextAutocapitalizationType::None,
        }
    }

    pub(super) fn autocorrection(&self) -> UITextAutocorrectionType {
        if self.content_type().is_some_and(|kind| kind.autocorrect) {
            UITextAutocorrectionType::Yes
        } else {
            UITextAutocorrectionType::No
        }
    }

    pub(super) fn spell_checking(&self) -> UITextSpellCheckingType {
        if self.content_type().is_some_and(|kind| kind.spellcheck) {
            UITextSpellCheckingType::Yes
        } else {
            UITextSpellCheckingType::No
        }
    }

    pub(super) fn return_key(&self) -> UIReturnKeyType {
        match self.content_type().map(|kind| kind.return_key) {
            Some(ReturnKey::Done) => UIReturnKeyType::Done,
            Some(ReturnKey::NewLine) | None => UIReturnKeyType::Default,
        }
    }
}

fn step(document: &Utf16Document<'_>, units: usize, direction: UITextLayoutDirection) -> usize {
    let along = |towards| {
        document
            .unit_boundary(units, TextUnit::Character, towards)
            .unwrap_or(units)
    };
    if direction == UITextLayoutDirection::Right {
        return along(TextDirection::Forward);
    }
    if direction == UITextLayoutDirection::Left {
        return along(TextDirection::Backward);
    }
    let caret = document.caret_rect(units);
    let x = caret.origin.x;
    let y = if direction == UITextLayoutDirection::Up {
        caret.origin.y - caret.size.height / 2.0
    } else {
        caret.size.height.mul_add(1.5, caret.origin.y)
    };
    document.units_at_point(Point::new(x, y))
}

impl TextInputView {
    pub(super) fn text_in(&self, range: &UITextRange) -> Option<Retained<NSString>> {
        let range = TextRange::units_of(range)?;
        let units = self.with_document(|document| document.code_units(range))?;
        Some(string_of_code_units(&units))
    }

    pub(super) fn selected(&self) -> Option<Retained<UITextRange>> {
        let range = self.with_document(|document| document.selected_range())?;
        Some(TextRange::of(self.mtm(), range))
    }

    pub(super) fn marked(&self) -> Option<Retained<UITextRange>> {
        let range = self.with_document(|document| document.marked_range())??;
        Some(TextRange::of(self.mtm(), range))
    }

    pub(super) fn range_between(
        &self,
        from: &UITextPosition,
        to: &UITextPosition,
    ) -> Option<Retained<UITextRange>> {
        let start = TextPosition::units_of(from)?;
        let end = TextPosition::units_of(to)?;
        Some(TextRange::of(self.mtm(), Utf16Range { start, end }))
    }

    pub(super) fn allows_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
        let selected = self
            .with_document(|document| (document.selected_range(), document.len()))
            .unwrap_or_default();
        let has_range = !selected.0.is_empty();
        let has_text = selected.1 > 0;
        if action == sel!(cut:) || action == sel!(copy:) {
            has_range
        } else if action == sel!(paste:) {
            true
        } else if action == sel!(toggleBoldface:)
            || action == sel!(toggleItalics:)
            || action == sel!(toggleUnderline:)
        {
            self.place() == TextInputPlace::AppArea
        } else if action == sel!(select:) || action == sel!(selectAll:) {
            has_text && !has_range
        } else if action == sel!(delete:) {
            false
        } else {
            // SAFETY: `canPerformAction:withSender:` takes a selector and an optional sender and returns a `BOOL`, on
            // the superclass as here, and is called with the arguments UIKit passed.
            unsafe { msg_send![super(self), canPerformAction: action, withSender: sender] }
        }
    }
}
