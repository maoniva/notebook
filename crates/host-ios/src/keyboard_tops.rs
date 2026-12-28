const STILL_GUIDE_TOLERANCE_POINTS: f64 = 0.01;
const LEAST_HEIGHT_COVERED: f64 = 1.0;

/// How much of a view the on-screen keyboard covers, from the view's foot up, in points.
///
/// The view is `view_height` tall, and the keyboard's top is `keyboard_top` from the view's top. Less than one point
/// counts as none.
#[must_use]
pub fn height_covered(view_height: f64, keyboard_top: f64) -> f64 {
    let covered = view_height - keyboard_top.max(0.0);
    if covered < LEAST_HEIGHT_COVERED {
        0.0
    } else {
        covered
    }
}

/// Where the on-screen keyboard's top is, in points from the top of the app area, as two hidden views show it.
///
/// One view is tied to the keyboard layout guide, which follows the keyboard as UIKit animates it and as an
/// interactive dismissal drags it. When UIKit ends an interactive dismissal and animates the keyboard the rest of the
/// way, it lays the guide out at the keyboard's end at once, with no animation; the other view then animates to that
/// end itself, with the duration and curve the keyboard's move announces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyboardTops {
    /// The top the guide's view shows on screen now.
    pub guide_shown: f64,
    /// The top the guide's view is laid out at, where it ends once any animation of it ends.
    pub guide_laid_out: f64,
    /// The top the announced move's view shows on screen now, while its animation runs.
    pub announced_shown: Option<f64>,
}

impl KeyboardTops {
    /// The keyboard's top on screen: the guide's while the guide animates, or else the announced move's while it
    /// runs, or else the guide's.
    #[must_use]
    pub fn on_screen(&self) -> f64 {
        let guide_animates =
            (self.guide_shown - self.guide_laid_out).abs() > STILL_GUIDE_TOLERANCE_POINTS;
        match self.announced_shown {
            Some(announced) if !guide_animates => announced,
            _ => self.guide_shown,
        }
    }
}
