use geometry::{Point, Rect};
use host_contract::{App, HeldRow, HeldRowId, HostEventKind, HostTime, PlatformMenu};

use super::ScrollerHost;

impl<A: App> ScrollerHost<A> {
    /// The row a finger rests on, which the platform may lift, or `None` when there is none or a menu, an
    /// alert or a day picker of the platform's is open or waits to open.
    pub fn held_row(&self) -> Option<HeldRow> {
        if self.has_shown_by_platform() {
            return None;
        }
        self.app.held_row()
    }

    /// Tells the app the platform lifts the row `id`, which a finger holds at `at`, and gives the menu to show beside
    /// it, as [`Self::take_menu_to_open`] does. The app draws a frame in this call when it needs one to ask for the
    /// menu, and the next one it draws is shown. With no menu, the row is told to be back and `None` given. While a
    /// menu, an alert or a day picker of the platform's is open or waits to open, as when another finger opened a menu
    /// since [`Self::held_row`] was asked, the app is told nothing and `None` given.
    pub fn lift_held_row(
        &mut self,
        id: HeldRowId,
        at: Point,
        now: HostTime,
    ) -> Option<PlatformMenu> {
        if self.has_shown_by_platform() {
            return None;
        }
        self.deliver(now, HostEventKind::HeldRowLifted { id, at });
        if !self.wants_menu_opened() {
            self.lay_out_app_without_showing(now);
        }
        let menu = self.take_menu_to_open(now);
        if menu.is_none() {
            self.lifted_row_back(now);
        }
        menu
    }

    /// Where the row `id` lies in the app area after what the app was told last, as [`Self::place_of_row`] gives it.
    pub fn place_of_row_now(&mut self, id: HeldRowId, now: HostTime) -> Option<Rect> {
        self.lay_out_app_without_showing(now);
        self.place_of_row(id)
    }

    /// Where the row `id` lies in the app area as of the last frame, or `None` when it left its list or lies out of
    /// its sight.
    pub fn place_of_row(&self, id: HeldRowId) -> Option<Rect> {
        self.app.place_of_row(id)
    }

    /// Tells the app nothing of the platform's shows the lifted row any more.
    pub fn lifted_row_back(&mut self, now: HostTime) {
        self.deliver(now, HostEventKind::LiftedRowBack);
    }

    fn lay_out_app_without_showing(&mut self, now: HostTime) {
        if self.wants_frame() {
            self.frame(now);
            self.frame_wanted = true;
        }
    }
}
