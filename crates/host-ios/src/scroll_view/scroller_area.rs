use geometry::Rect;
use host_contract::{PointerPhase, ScrollAxis, SheetArea};
use objc2::Message;
use objc2::rc::{Retained, Weak};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::NSSet;
use objc2_ui_kit::{UIEvent, UIGestureRecognizer, UIScrollView, UITouch, UIView};

use super::HostScrollView;
use super::notebook_pan::is_pan_of_the_window;
use super::platform_following::moved_rect;
use crate::area_views::AreaViews;
use crate::platform_sheet::SheetView;
use crate::text_input_view::TextInputView;

/// The area of our drawing that a child scroller lies in, by the view that its scroll view is put in: the app area's, or
/// that of the container of the platform's whose inside the area is.
///
/// Every scroll view has the same from its area, whichever it is: a place under what the area draws over the platform's
/// selection views, someone to pass its touches to, and a say in which pans begin. The view that the platform's segmented
/// controls of the area lie on has its pan, which so hears of a finger on one of them over it.
#[derive(Clone)]
pub enum ScrollerArea {
    App(Weak<HostScrollView>),
    Sheet(Weak<SheetView>),
}

/// A pan that asks to begin on a child scroll view.
pub struct PanAsking<'pan> {
    pub recognizer: &'pan UIGestureRecognizer,
    pub scroll_view: &'pan UIScrollView,
    pub axis: ScrollAxis,
}

impl PanAsking<'_> {
    pub fn is_the_scroll_views_own(&self) -> bool {
        let own: &UIGestureRecognizer = &self.scroll_view.panGestureRecognizer();
        std::ptr::eq(own, self.recognizer)
    }
}

impl ScrollerArea {
    /// The area that holds `region`, of the app area of `app_area` and the platform's sheet that shows, or `None` for a
    /// region of a sheet whose view is not there.
    pub fn holding(
        region: Rect,
        app_area: &HostScrollView,
        sheet: Option<&SheetView>,
    ) -> Option<Self> {
        if SheetArea::is_place_of(region.origin) {
            sheet.map(|sheet| Self::Sheet(Weak::from(sheet)))
        } else {
            Some(Self::App(Weak::from(app_area)))
        }
    }

    /// Puts `scroll_view` in it with its pan, unless it lies there.
    pub fn hold(&self, scroll_view: &UIScrollView) {
        self.with_views(|views| views.hold_scroll_view(scroll_view));
    }

    /// Where `region` lies in the view that holds its scroll views, which for the app area shows its content at
    /// `app_area_offset`.
    pub fn frame_of(&self, region: Rect, app_area_offset: CGPoint) -> CGRect {
        match self {
            Self::App(_) => moved_rect(region, app_area_offset),
            Self::Sheet(_) => {
                let origin = SheetArea::from_app_area_coordinates(region.origin);
                moved_rect(Rect::new(origin, region.size), CGPoint::ZERO)
            }
        }
    }

    /// Passes the app the fingers on a scroll view in it.
    pub fn pass_on(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>, phase: PointerPhase) {
        match self {
            Self::App(_) => {
                if let Some(view) = self.text_input_view() {
                    match phase {
                        PointerPhase::Down => view.touches_down(touches, event),
                        PointerPhase::Move => view.touches_moved_on(touches, event),
                        PointerPhase::Up => view.touches_up(touches, event, false),
                        PointerPhase::Cancel => view.touches_up(touches, event, true),
                        PointerPhase::Enter | PointerPhase::Leave => {}
                    }
                }
            }
            Self::Sheet(sheet) => {
                if let Some(sheet) = sheet.load() {
                    sheet.pass_on(touches, event, phase);
                }
            }
        }
    }

    /// Whether the platform's gestures over text may take a finger at `point` of `view`, which then goes to the area's
    /// text input view.
    pub fn has_text_at(&self, point: CGPoint, view: &UIView) -> bool {
        self.text_input_view().is_some_and(|text_input_view| {
            text_input_view.text_gestures_may_begin_at(
                text_input_view.convertPoint_fromView(point, Some(view)),
            )
        })
    }

    /// Whether it lets `pan` begin.
    pub fn lets_begin(&self, pan: &PanAsking<'_>) -> bool {
        match self {
            Self::App(_) => {
                !is_pan_of_the_window(pan.recognizer)
                    && !self.text_input_view().is_some_and(|view| {
                        view.app_keeps_pan(&pan.scroll_view.panGestureRecognizer(), pan.recognizer)
                    })
            }
            Self::Sheet(sheet) => sheet.load().is_none_or(|sheet| {
                if pan.is_the_scroll_views_own() {
                    sheet.lets_scroller_pan(pan.axis)
                } else {
                    sheet.lets_pan_begin(pan.recognizer)
                }
            }),
        }
    }

    fn text_input_view(&self) -> Option<Retained<TextInputView>> {
        self.with_views(|views| views.text_input_view().map(Message::retain))?
    }

    fn with_views<R>(&self, call: impl FnOnce(&AreaViews) -> R) -> Option<R> {
        match self {
            Self::App(app_area) => app_area.load().map(|area| call(area.area_views())),
            Self::Sheet(sheet) => sheet.load().map(|sheet| call(sheet.area_views())),
        }
    }
}
