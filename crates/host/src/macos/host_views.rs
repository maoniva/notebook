use std::time::{Duration, Instant};

use drawing_cpu::Image;
use host_contract::{App, Appearance, HostTime, Preferences};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSAutoresizingMaskOptions, NSEvent, NSView, NSWorkspace,
};
use objc2_foundation::{NSArray, NSRect};
use objc2_quartz_core::{CALayer, CATransaction, kCAGravityTopLeft};

use super::covered_by_title_bar;
use super::scroll_tracing;
use super::scroll_view::{HostDocumentView, HostScrollView, apply, fit_width};
use crate::apple::{ScrollerHost, ViewSize, present};
use crate::fallback_preferences::fallback_preferences;
use crate::frame_log::FrameLog;

/// The views of the host's window: the layer the app's frames are drawn into, and over it a transparent scroll
/// view, whose document view is as long as the app says.
pub struct HostViews {
    pub drawing_layer: Retained<CALayer>,
    pub scroll_view: Retained<HostScrollView>,
    pub document_view: Retained<HostDocumentView>,
}

impl HostViews {
    /// Makes the views, `bounds` large and filling whatever holds them, and gives the view that holds the drawing
    /// layer, which goes below the scroll view.
    pub fn new(mtm: MainThreadMarker, bounds: NSRect) -> (Retained<NSView>, Self) {
        let filling = NSAutoresizingMaskOptions::ViewWidthSizable
            | NSAutoresizingMaskOptions::ViewHeightSizable;
        let drawing_layer = CALayer::new();
        drawing_layer.setContentsGravity(
            // SAFETY: `kCAGravityTopLeft` is a constant string that Core Animation defines and never frees.
            unsafe { kCAGravityTopLeft },
        );
        let drawing_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        drawing_view.setLayer(Some(&drawing_layer));
        drawing_view.setWantsLayer(true);
        drawing_view.setAutoresizingMask(filling);
        let scroll_view = HostScrollView::new(mtm, bounds);
        scroll_view.setAutoresizingMask(filling);
        let document_view = HostDocumentView::new(mtm, bounds.size.width);
        scroll_view.setDocumentView(Some(&document_view));
        (
            drawing_view,
            Self {
                drawing_layer,
                scroll_view,
                document_view,
            },
        )
    }
}

/// One layout pass of the host: tells the app where the scroll view is, draws and presents a frame if the app
/// asked for one, hands over the move of the scroll view the app asked for, and ends the pass. Gives the image
/// presented, if one was.
pub fn lay_out_pass<A: App>(
    host: &mut ScrollerHost<A>,
    views: &HostViews,
    now: HostTime,
    frame_log: Option<&mut FrameLog>,
) -> Option<Image> {
    let clip_bounds = views.scroll_view.contentView().bounds();
    fit_width(&views.document_view, clip_bounds.size.width);
    let offset = clip_bounds.origin.y;
    let motion = views.scroll_view.motion();
    if let Some(frame_log) = frame_log.as_deref() {
        frame_log.happening(
            "scroller moved",
            &format!("offset={offset:.1} motion={motion:?}"),
        );
    }
    let _ = host.move_scroller(offset, motion, now);
    let mut frame_log = frame_log;
    let image = if host.wants_frame() {
        draw_frame(host, &views.drawing_layer, now, frame_log.as_deref_mut())
    } else {
        None
    };
    if let Some(change) = host.take_scroller_change() {
        apply(
            &views.scroll_view,
            &views.document_view,
            change,
            frame_log.as_deref(),
        );
    }
    host.end_layout_pass(now);
    image
}

/// The size of `view`, with the scale of its window and what the title bar covers, or `None` before it is in a
/// window with a size.
pub fn view_size_of(view: &NSView) -> Option<ViewSize> {
    let bounds = view.bounds();
    if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
        return None;
    }
    let window = view.window()?;
    let scale = window.backingScaleFactor();
    Some(ViewSize {
        width: bounds.size.width,
        height: bounds.size.height,
        scale: if scale > 0.0 { scale } else { 1.0 },
        covered: covered_by_title_bar(bounds.size.height, window.contentLayoutRect().size.height),
    })
}

/// The preferences the platform is set to, as `view` sees its appearance.
pub fn preferences_of(view: &NSView) -> Preferences {
    let appearance = appearance_of(&view.effectiveAppearance());
    let double_click_interval =
        Duration::try_from_secs_f64(NSEvent::doubleClickInterval()).unwrap_or_default();
    Preferences {
        double_click_interval,
        reduce_motion: NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
        ..fallback_preferences(appearance)
    }
}

/// Asks the app for its frame, draws it and presents it to `drawing_layer`, and gives the image presented, if it
/// was.
pub fn draw_frame<A: App>(
    host: &mut ScrollerHost<A>,
    drawing_layer: &CALayer,
    now: HostTime,
    frame_log: Option<&mut FrameLog>,
) -> Option<Image> {
    let frame_started = Instant::now();
    let frame = host.frame(now);
    let frame_drawn = Instant::now();
    let image = host.render(&frame);
    let image_drawn = Instant::now();
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let presented = present(drawing_layer, &image, f64::from(frame.scale.0));
    CATransaction::commit();
    scroll_tracing::note_frame_drawn(frame_started.elapsed());
    if let Some(frame_log) = frame_log {
        match presented {
            Ok(()) => frame_log.frame_presented(frame_started, frame_drawn, image_drawn),
            Err(not_presented) => {
                frame_log.happening("frame not presented", not_presented.reason());
            }
        }
    }
    presented.ok().map(|()| image)
}

fn appearance_of(appearance: &NSAppearance) -> Appearance {
    // SAFETY: the two names are constant strings that AppKit defines and never frees.
    let names = unsafe { NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]) };
    let best = appearance.bestMatchFromAppearancesWithNames(&names);
    // SAFETY: as above, for the dark name.
    let dark = unsafe { NSAppearanceNameDarkAqua };
    if best.is_some_and(|name| &*name == dark) {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}
