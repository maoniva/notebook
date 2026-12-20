const RIM_DENSITY: &str = "RimDensity";

/// How opaque the window's own buttons and its edge are until the app first asks, from 0 to 1.
pub const WINDOW_CHROME_OPACITY_UNTIL_ASKED: f32 = 1.0;

/// Which parts of the window's edge the host found, each a private part of `AppKit` that a version of macOS may lack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowEdgeParts {
    /// The rim in the window's shadow, the edge on its four sides, whose density the window's shadow parameters hold.
    pub rim: bool,
    /// The fainter line along the top alone, which the title bar's decoration view draws.
    pub top_line: bool,
}

/// A change the host makes to the window so that its own buttons and its edge are as opaque as they should be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowChromeChange {
    /// Draw the window's own buttons this opaque.
    ButtonsOpacity(f64),
    /// Draw the line along the top this opaque.
    TopLineOpacity(f64),
    /// Have `AppKit` read the shadow's parameters again, for the rim.
    RimReadAgain,
}

/// How opaque the window's own buttons and its edge are: as the app last asked, or at full strength while `VoiceOver`
/// runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowChrome {
    asked: f64,
    voiceover_runs: bool,
    rim_read_at: f64,
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            asked: f64::from(WINDOW_CHROME_OPACITY_UNTIL_ASKED),
            voiceover_runs: false,
            rim_read_at: 1.0,
        }
    }
}

impl WindowChrome {
    /// Keeps what the app asked for, from 0 to 1.
    pub const fn ask(&mut self, opacity: f32) {
        self.asked = opacity as f64;
    }

    /// Keeps whether `VoiceOver` runs.
    pub const fn follow_voiceover(&mut self, runs: bool) {
        self.voiceover_runs = runs;
    }

    /// How opaque they are now, from 0 to 1.
    #[must_use]
    pub const fn opacity(&self) -> f64 {
        if self.voiceover_runs { 1.0 } else { self.asked }
    }

    /// What brings the window to that opacity, leaving out each part of the edge that was not found. The rim is read
    /// again only where its opacity changed, since the shadow is made again for it.
    pub fn changes(&mut self, found: WindowEdgeParts) -> Vec<WindowChromeChange> {
        let opacity = self.opacity();
        let mut changes = vec![WindowChromeChange::ButtonsOpacity(opacity)];
        if found.top_line {
            changes.push(WindowChromeChange::TopLineOpacity(opacity));
        }
        if found.rim && self.rim_read_at.total_cmp(&opacity).is_ne() {
            self.rim_read_at = opacity;
            changes.push(WindowChromeChange::RimReadAgain);
        }
        changes
    }
}

/// The shadow parameter `name`, which `AppKit` has at `density`, for a rim of this opacity, or `None` for a parameter
/// that is not the density of a rim and stays as it is.
#[must_use]
pub fn rim_density_scaled(name: &str, density: f64, opacity: f64) -> Option<f64> {
    name.contains(RIM_DENSITY).then_some(density * opacity)
}
