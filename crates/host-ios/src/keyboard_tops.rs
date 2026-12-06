/// How far apart, in points, the guide's view can show its top from where it is laid out and still be taken as still.
const GUIDE_STILL_WITHIN: f64 = 0.01;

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
        let guide_animates = (self.guide_shown - self.guide_laid_out).abs() > GUIDE_STILL_WITHIN;
        match self.announced_shown {
            Some(announced) if !guide_animates => announced,
            _ => self.guide_shown,
        }
    }
}
