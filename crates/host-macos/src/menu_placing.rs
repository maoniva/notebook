/// A control and a menu that opens from it, up the screen from its foot as `AppKit` counts, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuByControl {
    /// Where the control's top lies.
    pub control_top: f64,
    /// Where the control's foot lies.
    pub control_foot: f64,
    /// How far the menu keeps from the control.
    pub gap: f64,
    /// How tall the menu is.
    pub menu_height: f64,
    /// Where the part of the screen that windows may cover begins at its foot.
    pub screen_foot: f64,
    /// Where that part ends at its top.
    pub screen_top: f64,
}

impl MenuByControl {
    /// Where the menu's top goes: the gap below the control, or as far above it when the screen has no room below
    /// and has it above. `AppKit` keeps a menu that fits neither on the screen, over the control.
    #[must_use]
    pub fn menu_top(&self) -> f64 {
        let below = self.control_foot - self.gap;
        let above = self.control_top + self.gap + self.menu_height;
        let fits_below = below - self.menu_height >= self.screen_foot;
        if !fits_below && above <= self.screen_top {
            above
        } else {
            below
        }
    }
}
