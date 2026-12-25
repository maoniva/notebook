use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::{HostTime, PasteControl};
use reactive_values::{Readable, check_derived_values};

use crate::animation::set_current_frame_time;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::layer::FrameDrawing;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// The display list of a view of the app for the host to warm its renderer up with, or `None` when `set_up` gives
    /// none or before the host has started the app.
    ///
    /// `set_up` changes the model to show the view and gives the time to draw it at and what `put_back` needs. The
    /// kit stamps the model's values, lays the tree out and draws it at that time, every view into the one list,
    /// with an overlay it shows opened at the time of the last event or frame, so drawn as it looks once it has come,
    /// without advancing anything, asking for a frame or keeping the frame. `put_back` may draw more over the list
    /// and puts the model back, and the kit stamps it again and lays the tree out again at the frame's time as it was,
    /// so the next frame shows what it would have shown without the warm-up.
    ///
    /// # Panics
    ///
    /// As drawing a frame does, when a derived value missed a change to a value it read.
    pub fn warm_up_display_list<T>(
        &mut self,
        set_up: impl FnOnce(&M) -> Option<(HostTime, T)>,
        put_back: impl FnOnce(&M, T, &mut DisplayList),
    ) -> Option<DisplayList> {
        let area = self.host_state.area()?;
        let (time, kept) = set_up(self.model())?;
        let frame_time = self.frame.time.get();
        self.stamp_and_lay_out_at(time);
        let origin = Point::new(0.0, 0.0);
        let frame = FrameDrawing {
            scale: area.scale.0,
            scale_stamp: self.frame.device_scale.changed_at(),
            shown_area: Rect::new(origin, area.size),
            drawn_area: Rect::new(origin, area.size),
            selection_views_leaf: None,
            layer_handed_on: false,
        };
        let root_group = self.root_group_with_overlays(&frame, PasteControl::Drawn);
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::Group(root_group));
        self.tree.gather_drawn_again(&mut Vec::new());
        if let Err(missed) = check_derived_values() {
            panic!("{missed}");
        }
        put_back(self.model(), kept, &mut display_list);
        self.stamp_and_lay_out_at(frame_time);
        self.tree.forget_going_overlays(&mut self.layouts);
        self.tell_followers_of_views();
        Some(display_list)
    }

    fn stamp_and_lay_out_at(&mut self, time: HostTime) {
        set_current_frame_time(self.frame.time, self.now);
        self.frame.time.set(time);
        self.stamp();
        if let Some(area) = self.host_state.area() {
            self.lay_out(area.size, area.scale.0);
        }
    }
}
