use drawing::{DisplayItem, DisplayList, Group, PlatformViewSlot};
use geometry::{Point, Rect};
use host_contract::{Frame, FrameRequest, HostTime, PasteControl, SheetFrame};
use part_timing::{time_part, time_part_and_its_steps, time_step};
use reactive_values::{CheckSwitch, check_derived_values, check_switch};

use crate::animation::set_current_frame_time;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::timed_parts::{
    ADVANCE_LEAVES, ADVANCE_LEAVES_AND_SCROLLERS, ADVANCE_SCROLLERS, CHECK_FRAME, DISPLAY_LIST,
    FOLLOW_TEXT_INPUT, GATHER_DRAWN_AGAIN, HAND_OUT_KEPT_FRAME, KEEP_FRAME_COPY, SHOW_FOCUS,
    TELL_VIEWS_FOLLOWERS_AND_END_STALE_FOCUS_WAIT, WANT_FRAME_UNLESS_STILL,
};
use crate::view_tree::layer::{FrameDrawing, check_layer_keys};

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn draw_and_keep_frame(&mut self, request: FrameRequest) -> Frame {
        self.move_on_to_frame(request.time);
        let (area, abilities) = self
            .host_state
            .state()
            .map(|state| (state.area, state.abilities))
            .expect("the host starts the app before asking for a frame");
        if (self.keeps_last_frame)(self.model())
            && let Some(last) = &self.last_frame
        {
            self.drawn_again.clear();
            return time_part(HAND_OUT_KEPT_FRAME, || self.kept_frame_for_this_sheet(last));
        }
        self.focus.set_event_scrolls_to_focus(true);
        self.lay_out_and_start_focus(area);
        self.focus.want_the_scroll_that_waits();
        self.scroll_to_moved_focus(area);
        time_part(FOLLOW_TEXT_INPUT, || self.follow_text_input());
        time_part(TELL_VIEWS_FOLLOWERS_AND_END_STALE_FOCUS_WAIT, || {
            self.tell_views_followers_and_end_stale_focus_wait();
        });
        self.scroll_to_focus_moved_by_followers(area);
        self.frame.device_scale.set(area.scale.0);
        let origin = Point::new(0.0, 0.0);
        let frame = FrameDrawing {
            scale: area.scale.0,
            scale_stamp: self.frame.device_scale.changed_at(),
            shown_area: Rect::new(origin, area.size),
            selection_views_leaf: abilities
                .draws_selection
                .then(|| self.text_input_holder())
                .flatten(),
        };
        time_part(SHOW_FOCUS, || self.show_focus());
        let root_group = self.root_group_with_overlays(&frame, abilities.paste_control);
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::Group(root_group));
        let sheet = self.draw_sheet(&frame, abilities.paste_control);
        self.drawn_again.clear();
        time_part(GATHER_DRAWN_AGAIN, || {
            self.tree.gather_drawn_again(&mut self.drawn_again);
        });
        time_part(CHECK_FRAME, || {
            self.check_frame(&display_list, sheet.as_ref());
        });
        time_part(WANT_FRAME_UNLESS_STILL, || {
            if !self.tree.is_still() {
                self.want_frame();
            }
        });
        let frame = Frame {
            size: area.size,
            scale: area.scale,
            display_list,
            sheet,
        };
        time_part(KEEP_FRAME_COPY, || self.last_frame = Some(frame.clone()));
        frame
    }

    fn move_on_to_frame(&mut self, time: HostTime) {
        set_current_frame_time(self.frame.time, time);
        self.frame.time.set(time);
        self.now = time;
        if let Some(pending) = &mut self.actions_pending {
            self.actions_applied = std::mem::take(pending);
        }
        time_part_and_its_steps(ADVANCE_LEAVES_AND_SCROLLERS, || {
            time_step(ADVANCE_LEAVES, || {
                self.overlays_mounted
                    .visit_tree_and_mounted(&self.tree, &mut |views| views.advance_leaves(time));
            });
            time_step(ADVANCE_SCROLLERS, || self.tree.advance_scrollers(time));
        });
        self.stamp();
        self.let_go_of_release_press_on_a_view_that_lets_go();
    }

    pub(super) fn root_group_with_overlays(
        &mut self,
        frame: &FrameDrawing,
        paste_control: PasteControl,
    ) -> Group {
        time_part(DISPLAY_LIST, || {
            self.untimed_root_group_with_overlays(frame, paste_control)
        })
    }

    fn untimed_root_group_with_overlays(
        &mut self,
        frame: &FrameDrawing,
        paste_control: PasteControl,
    ) -> Group {
        let mut root_group = self.tree.root_group(frame);
        self.tree.visit_mounted_overlays_mut(&mut |overlay| {
            if !overlay.lies_in_sheet() {
                root_group
                    .items
                    .push(DisplayItem::Group(overlay.overlay_group(frame)));
            }
        });
        if paste_control == PasteControl::Platform
            && let Some(control) = self.tree.paste_control()
        {
            root_group.items.push(DisplayItem::PlatformViewSlot(
                PlatformViewSlot::PasteControl(control),
            ));
        }
        root_group
    }

    fn check_frame(&mut self, display_list: &DisplayList, sheet: Option<&SheetFrame>) {
        if check_switch() == CheckSwitch::On
            && let Err(failure) = check_layer_keys(display_list)
                .and_then(|()| sheet.map_or(Ok(()), |sheet| check_layer_keys(&sheet.display_list)))
                .and_then(|()| self.tree.check_layer_items(None))
                .and_then(|()| {
                    let mut checked = Ok(());
                    self.tree.visit_mounted_overlays_mut(&mut |overlay| {
                        if checked.is_ok() {
                            checked = overlay.check_layer_items(None);
                        }
                    });
                    checked
                })
        {
            panic!("{failure}");
        }
        if let Err(missed) = check_derived_values() {
            panic!("{missed}");
        }
    }
}
