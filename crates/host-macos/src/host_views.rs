use std::time::{Duration, Instant};

use drawing_skia::GraphicsCardRenderer;
use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{
    App, Appearance, AppearanceAsked, Frame, HostTime, Preferences, ScrollerName, TimeZoneOffsets,
    WindowGrowth,
};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSAutoresizingMaskOptions, NSEvent, NSSpellChecker, NSView, NSWindow,
    NSWindowButton, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSArray, NSRect};

use super::child_scroll_views::{ChildScrollViews, set_child};
use super::covered_by_title_bar;
use super::scroll_view::{HostDocumentView, HostScrollView, apply, fit_width};
use super::window_watcher::tell_watcher;
use host_apple::{
    AfterFailedFrames, FinishedFrames, LayerDrawing, ScrollViewPlace, ScrollerChange, ScrollerHost,
    ViewSize,
};
use host_shared::FrameLog;
use host_shared::fallback_preferences;

/// The views of the host's window: the layer the app's frames are drawn onto on the graphics card, and over it a
/// transparent scroll view, whose document view is as long as the app says.
pub struct HostViews {
    /// The layer the app's frames are drawn onto.
    pub drawing: LayerDrawing,
    last_presented: Option<Frame>,
    frames_drawn: u64,
    frame_owed: bool,
    /// The window's scroll view, for the first scroller the app sets.
    pub scroll_view: Retained<HostScrollView>,
    /// The scroll view's document view, as long as the app says.
    pub document_view: Retained<HostDocumentView>,
    /// The scroller the window's scroll view is for, once the app sets one.
    pub scroll_view_scroller: Option<ScrollerName>,
    /// The scroll views of the app's other scrollers, inside the window's.
    pub children: ChildScrollViews,
}

impl std::fmt::Debug for HostViews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostViews")
            .field("frames_drawn", &self.frames_drawn)
            .field("scroll_view_scroller", &self.scroll_view_scroller)
            .finish_non_exhaustive()
    }
}

impl HostViews {
    /// Waits for the graphics card to finish every frame presented and reports them, and those lost, as a frame
    /// does, so that a trace's last frames are counted before the program ends.
    pub fn report_frames_left(&mut self, frame_log: Option<&FrameLog>) {
        report_finished_frames(self.drawing.wait_for_the_graphics_card(), frame_log);
    }

    /// Makes the views, `bounds` large and filling whatever holds them, drawing with `renderer`, and gives the view
    /// that holds the drawing layer, which goes below the scroll view.
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        bounds: NSRect,
        renderer: GraphicsCardRenderer,
    ) -> (Retained<NSView>, Self) {
        let filling = NSAutoresizingMaskOptions::ViewWidthSizable
            | NSAutoresizingMaskOptions::ViewHeightSizable;
        let drawing = LayerDrawing::new(renderer);
        let drawing_view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        drawing_view.setLayer(Some(drawing.layer()));
        drawing_view.setWantsLayer(true);
        drawing_view.setAutoresizingMask(filling);
        let scroll_view = HostScrollView::new(mtm, bounds);
        scroll_view.setAutoresizingMask(filling);
        let document_view = HostDocumentView::new(mtm, bounds.size.width);
        scroll_view.setDocumentView(Some(&document_view));
        (
            drawing_view,
            Self {
                drawing,
                last_presented: None,
                frames_drawn: 0,
                frame_owed: false,
                scroll_view,
                document_view,
                scroll_view_scroller: None,
                children: ChildScrollViews::default(),
            },
        )
    }

    /// Applies a change of a scroller the app asked for. The window's scroll view holds the first scroller the app
    /// sets, and every later one is a child scroll view laid over it.
    pub fn apply(&mut self, change: ScrollerChange, frame_log: Option<&FrameLog>) {
        match change {
            ScrollerChange::Set {
                scroller,
                offset_moved,
            } if self
                .scroll_view_scroller
                .is_none_or(|name| name == scroller.name) =>
            {
                self.scroll_view_scroller = Some(scroller.name);
                apply(
                    (&self.scroll_view, &self.document_view),
                    scroller,
                    offset_moved,
                    frame_log,
                );
            }
            ScrollerChange::Removed(name) if self.scroll_view_scroller == Some(name) => {
                self.scroll_view_scroller = None;
            }
            ScrollerChange::Set {
                scroller,
                offset_moved,
            } => set_child(
                &mut self.children,
                &self.scroll_view,
                (scroller, offset_moved),
                frame_log,
            ),
            ScrollerChange::Removed(name) => self.children.remove(name),
        }
    }

    fn let_go_after_failed_frames(&mut self, frame_log: Option<&FrameLog>) {
        if let Some(after) = self.drawing.let_go_after_failed_frames(frame_log) {
            self.last_presented = None;
            self.frame_owed |= after == AfterFailedFrames::DrawAgain;
        }
    }

    /// How many frames were drawn and presented so far, leaving out those equal to the frame already on screen.
    #[must_use]
    pub const fn frames_drawn(&self) -> u64 {
        self.frames_drawn
    }
}

/// One layout pass of the host. Gives whether a frame was presented.
///
/// It lets go of every kept image when the graphics card failed a frame since the last pass, and then draws the frame
/// again unless several failed in a row.
///
/// It passes on to the app the gestures across the window's scroll view's axis that it left, tells the app where the
/// scroll view is, draws and presents a frame if the app asked for one or the last one asked for was not presented,
/// hands over the move of the scroll view the app asked for, and ends the pass.
///
/// A frame is not presented while the window cannot be seen, as when it is on another Space: the graphics card
/// gives no drawable then. It is owed, and drawn at the next layout pass, such as the one that follows the window
/// becoming visible.
pub fn lay_out_pass<A: App>(
    host: &mut ScrollerHost<A>,
    views: &mut HostViews,
    now: HostTime,
    frame_log: Option<&mut FrameLog>,
) -> bool {
    views.let_go_after_failed_frames(frame_log.as_deref());
    for scroll in views.scroll_view.take_passed_on() {
        if let Some(frame_log) = frame_log.as_deref() {
            frame_log.happening(
                "scroll passed on",
                &format!("phase={:?} delta={:?}", scroll.phase, scroll.delta),
            );
        }
        let _ = host.pass_on_scroll(scroll, now);
    }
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
    if let Some(name) = views.scroll_view_scroller {
        let place = ScrollViewPlace {
            scroller: name,
            scroller_offset: offset,
            motion,
        };
        let _ = host.move_scroller(place, now);
    }
    views.children.report(host, now);
    let mut frame_log = frame_log;
    let wanted = host.wants_frame() || views.frame_owed;
    let presented = wanted && draw_frame(host, views, now, frame_log.as_deref_mut());
    views.frame_owed = wanted && !presented;
    for change in host.take_scroller_changes() {
        views.apply(change, frame_log.as_deref());
    }
    host.end_layout_pass(now);
    presented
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
        window_buttons: window_buttons_in(view, &window),
    })
}

/// Whether `view`'s window can grow when the app asks: on either side, and not at all in full screen.
pub fn window_growth_of(view: &NSView) -> WindowGrowth {
    match view.window() {
        Some(window) if window.styleMask().contains(NSWindowStyleMask::FullScreen) => {
            WindowGrowth::Never
        }
        _ => WindowGrowth::EitherSide,
    }
}

fn window_buttons_in(view: &NSView, window: &NSWindow) -> Option<Rect> {
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return None;
    }
    let in_view = |kind| {
        let button = window.standardWindowButton(kind)?;
        Some(button.convertRect_toView(button.bounds(), Some(view)))
    };
    let close = in_view(NSWindowButton::CloseButton)?;
    let zoom = in_view(NSWindowButton::ZoomButton).unwrap_or(close);
    let left = close.origin.x.min(zoom.origin.x);
    let right = (close.origin.x + close.size.width).max(zoom.origin.x + zoom.size.width);
    let low = close.origin.y.min(zoom.origin.y);
    let high = (close.origin.y + close.size.height).max(zoom.origin.y + zoom.size.height);
    let (top, bottom) = if view.isFlipped() {
        (low, high)
    } else {
        let height = view.bounds().size.height;
        (height - high, height - low)
    };
    Some(Rect::new(
        Point::new(pixels_from_f64(left), pixels_from_f64(top)),
        Size::new(pixels_from_f64(right - left), pixels_from_f64(bottom - top)),
    ))
}

/// The preferences the platform is set to, its appearance as the program has it rather than as the app asked `view`'s
/// window to be drawn, in `time_zone`, the zone the host keeps.
pub fn preferences_of(view: &NSView, time_zone: TimeZoneOffsets) -> Preferences {
    let appearance = appearance_of_platform(view.mtm());
    let double_click_interval =
        Duration::try_from_secs_f64(NSEvent::doubleClickInterval()).unwrap_or_default();
    Preferences {
        double_click_interval,
        reduce_motion: NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
        time_zone,
        replaces_misspelled_words: NSSpellChecker::isAutomaticSpellingCorrectionEnabled(),
        ..fallback_preferences(appearance)
    }
}

/// Asks the app for its frame, draws it on the graphics card and presents it on the drawing layer, with the
/// commit that follows, and gives whether it was presented.
pub fn draw_frame<A: App>(
    host: &mut ScrollerHost<A>,
    views: &mut HostViews,
    now: HostTime,
    mut frame_log: Option<&mut FrameLog>,
) -> bool {
    let frame_started = Instant::now();
    let frame = host.frame(now);
    if views.last_presented.as_ref() == Some(&frame) {
        if let Some(frame_log) = frame_log {
            frame_log.happening("frame already presented", "");
        }
        return true;
    }
    let frame_drawn = Instant::now();
    let presented = views.drawing.draw(&frame, host.frame_size());
    tell_watcher(|watcher| watcher.frame_drawn(frame_started.elapsed()));
    if let Some(frame_log) = frame_log.as_deref_mut() {
        match &presented {
            Ok(_) => {
                frame_log.frame_presented(frame_started, frame_drawn);
                views.drawing.log_kept_images(frame_log);
            }
            Err(not_presented) => {
                frame_log.happening("frame not presented", &not_presented.reason());
            }
        }
    }
    report_finished_frames(views.drawing.finished_frames(), frame_log.as_deref());
    let was_presented = presented.is_ok();
    views.frames_drawn += u64::from(was_presented);
    views.last_presented = was_presented.then_some(frame);
    was_presented
}

fn report_finished_frames(frames: FinishedFrames, frame_log: Option<&FrameLog>) {
    if frames.lost > 0 {
        if let Some(frame_log) = frame_log {
            frame_log.happening("frames lost", &format!("count={}", frames.lost));
        }
        tell_watcher(|watcher| watcher.frames_lost(frames.lost));
    }
    for finished in frames.finished {
        if let Some(frame_log) = frame_log {
            frame_log.happening(
                "frame finished",
                &format!("drawing_ms={:.3}", finished.drawing.as_secs_f64() * 1000.0),
            );
        }
        tell_watcher(|watcher| watcher.frame_finished(finished));
    }
}

/// Draws `window` and the platform's views in it in the appearance asked for: with none of its own where that is the
/// platform's, so that the window goes on following it.
pub fn draw_window_in(window: &NSWindow, asked: AppearanceAsked) {
    let in_place_of_the_platforms = match asked {
        AppearanceAsked::PlatformsOwn => None,
        AppearanceAsked::Always(appearance) => Some(named_appearance(appearance)),
    };
    window.setAppearance(in_place_of_the_platforms.as_deref());
}

/// The platform's own appearance named by `appearance`, which a window can be drawn in.
#[must_use]
pub fn named_appearance(appearance: Appearance) -> Retained<NSAppearance> {
    // SAFETY: the two names are constant strings that AppKit defines and never frees.
    let name = unsafe {
        match appearance {
            Appearance::Light => NSAppearanceNameAqua,
            Appearance::Dark => NSAppearanceNameDarkAqua,
        }
    };
    NSAppearance::appearanceNamed(name).unwrap_or_else(NSAppearance::currentDrawingAppearance)
}

fn appearance_of_platform(mtm: MainThreadMarker) -> Appearance {
    appearance_of(&NSApplication::sharedApplication(mtm).effectiveAppearance())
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
