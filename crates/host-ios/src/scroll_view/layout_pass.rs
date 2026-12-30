use host_apple::{ScrollViewPlace, ScrollerHost, SheetChange, ShownByPlatformToFollow, SlotArea};
use host_contract::{App, AppearanceAsked, HostTime, TextInputRequest};
use host_shared::FrameLog;
use objc2::DefinedClass;

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use super::text_input_answering::place_of_text_input;
use crate::frame_drawing::{FrameDrawing, UpperSurfaceHolders};
use crate::frame_watcher::tell_frame_watcher;
use crate::layout_pass_work::LayoutPassWork;
use crate::platform_sheet::SheetView;
use crate::text_input_place::TextInputPlace;

struct AfterLayout {
    text_input: Vec<TextInputRequest>,
    text_input_place: TextInputPlace,
    edit_menu_wanted: bool,
    appearance: Option<AppearanceAsked>,
    pasted_formats: Option<Vec<String>>,
    sheet: Option<SheetChange>,
    content_moved: bool,
    shown_by_platform: ShownByPlatformToFollow,
    wake_at: Option<HostTime>,
    now: HostTime,
}

fn waits_for_next_refresh(
    drawing: &mut FrameDrawing,
    host: &ScrollerHost<Box<dyn App>>,
    frame_log: Option<&FrameLog>,
) -> bool {
    let waits = drawing.begin_layout_pass(host.wants_frame()) == LayoutPassWork::WaitForNextRefresh;
    if waits && let Some(frame_log) = frame_log {
        frame_log.happening("frame held for the next refresh", "");
    }
    waits
}

impl AfterLayout {
    const fn waiting(
        content_moved: bool,
        shown_by_platform: ShownByPlatformToFollow,
        wake_at: Option<HostTime>,
        now: HostTime,
    ) -> Self {
        Self {
            text_input: Vec::new(),
            text_input_place: TextInputPlace::AppArea,
            edit_menu_wanted: false,
            appearance: None,
            pasted_formats: None,
            sheet: None,
            content_moved,
            shown_by_platform,
            wake_at,
            now,
        }
    }
}

impl HostScrollView {
    pub fn lay_out(&self) {
        self.tell_of_untold_sheet_dismissal();
        self.take_waiting_sheet_step();
        self.report_keyboard_before_drawing();
        let pass_started = std::time::Instant::now();
        let after = self.lay_out_pass();
        tell_frame_watcher(|watcher| watcher.layout_pass_ended(pass_started.elapsed()));
        if let Some(after) = after {
            self.do_what_the_app_asked(after);
        }
        self.carry_lifted_row();
        self.after_lay_out_pass();
    }

    fn do_what_the_app_asked(&self, after: AfterLayout) {
        self.set_wake_timer(after.wake_at, after.now);
        self.follow_shown_over_app(after.shown_by_platform);
        if after.content_moved
            && let Some(view) = self.answering_text_input_view()
        {
            view.redraw_selection();
        }
        self.follow_text_input(after.text_input, after.text_input_place);
        self.follow_menus(after.shown_by_platform.menus);
        if let Some(change) = after.sheet {
            self.change_sheet(change);
        }
        if let Some(appearance) = after.appearance {
            self.draw_window_in(appearance);
        }
        if let Some(formats) = after.pasted_formats {
            self.accept_pasted_formats(&formats);
        }
        if after.edit_menu_wanted
            && let Some(view) = self.answering_text_input_view()
        {
            view.show_edit_menu();
        }
    }

    fn lay_out_pass(&self) -> Option<AfterLayout> {
        let mut running = self.ivars().running.try_borrow_mut().ok()?;
        let bounds = self.bounds();
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return None;
        }
        let now = HostTime(running.timing.started.elapsed());
        let view = self.view_size();
        let running = &mut *running;
        self.start_or_update_host(running, view, now)?;
        let host = running.host.as_mut()?;
        let offset_before = self.text_input_view_offset(host);
        self.report_scrollers(host, running.timing.frame_log.as_ref(), now);
        let notebook_moved_under_field = !self.scrolls_the_text_input(host)
            && (self.text_input_view_offset(host) - offset_before).abs() > f64::EPSILON;
        if waits_for_next_refresh(
            &mut running.drawing,
            host,
            running.timing.frame_log.as_ref(),
        ) {
            host.end_layout_pass(now);
            return Some(AfterLayout::waiting(
                notebook_moved_under_field,
                host.take_shown_by_platform_to_follow(),
                host.wake_at(),
                now,
            ));
        }
        if !running.drawing.draw_in_place_of_app(host.frame_size()) {
            running
                .drawing
                .draw_if_wanted(host, running.timing.frame_log.as_mut(), now);
        }
        let notebook_scroller_set =
            self.apply_scroller_changes(host, running.timing.frame_log.as_ref());
        host.end_layout_pass(now);
        let text_input = host.take_text_input_requests();
        host.tell_of_keyboard_where_text_input_started(now);
        let frame_waits =
            running.drawing.holds_frames_back() || running.drawing.holds_frame_for_next_refresh();
        if host.wants_layout() && !(frame_waits && host.wants_frame()) {
            self.need_layout();
        }
        self.cover_content_with_text_input_view();
        if !running.drawing.frame_owed() {
            self.place_paste_controls(host);
        }
        self.hold_upper_surfaces(&running.drawing);
        Some(AfterLayout {
            text_input,
            text_input_place: place_of_text_input(host),
            edit_menu_wanted: host.take_edit_menu_wanted(),
            appearance: host.take_appearance(),
            pasted_formats: host.take_pasted_formats(),
            sheet: host.take_sheet_change(),
            content_moved: notebook_moved_under_field || notebook_scroller_set,
            shown_by_platform: host.take_shown_by_platform_to_follow(),
            wake_at: host.wake_at(),
            now,
        })
    }

    fn place_paste_controls(&self, host: &ScrollerHost<Box<dyn App>>) {
        if let Some(paste_controls) = self.ivars().paste_controls.get() {
            paste_controls.place(&host.paste_controls(SlotArea::App));
        }
        if host.state().sheet.is_some()
            && let Some(sheet) = self.sheet_view()
        {
            sheet.place_paste_controls(&host.paste_controls(SlotArea::Sheet));
        }
    }

    fn hold_upper_surfaces(&self, drawing: &FrameDrawing) {
        let ivars = self.ivars();
        if let Some(paste_controls) = ivars.paste_controls.get() {
            drawing.hold_upper_surfaces(&UpperSurfaceHolders {
                over_selection: &ivars.over_selection_view,
                paste_controls,
            });
        }
        if let Some(sheet) = self.sheet_view()
            && let Some(holders) = sheet.upper_surface_holders()
        {
            drawing.hold_upper_surfaces_in_sheet(&holders);
        }
    }

    fn accept_pasted_formats(&self, formats: &[String]) {
        if let Some(in_notebook) = self.text_input_view() {
            in_notebook.accept_pasted_formats(formats);
        }
        if let Some(in_sheet) = (self.sheet_view())
            .as_deref()
            .and_then(SheetView::text_input_view)
        {
            in_sheet.accept_pasted_formats(formats);
        }
    }

    fn apply_scroller_changes(
        &self,
        host: &mut ScrollerHost<Box<dyn App>>,
        frame_log: Option<&FrameLog>,
    ) -> bool {
        let mut notebook_scroller_set = false;
        for change in host.take_scroller_changes() {
            notebook_scroller_set |= self.apply(change, frame_log);
        }
        self.ivars()
            .children
            .borrow()
            .place(self.contentOffset(), self.sheet_view().as_deref());
        notebook_scroller_set
    }

    fn report_scrollers(
        &self,
        host: &mut ScrollerHost<Box<dyn App>>,
        frame_log: Option<&FrameLog>,
        now: HostTime,
    ) {
        let offset = self.contentOffset().y;
        let motion = self.motion();
        if let Some(frame_log) = frame_log {
            frame_log.happening(
                "scroller moved",
                &format!("offset={offset:.3} motion={motion:?}"),
            );
        }
        if let Some(name) = self.ivars().scroller.get() {
            let place = ScrollViewPlace {
                scroller: name,
                scroller_offset: offset,
                motion,
            };
            host.move_scroller(place, now);
        }
        self.ivars().children.borrow().report(host, now);
    }
}
