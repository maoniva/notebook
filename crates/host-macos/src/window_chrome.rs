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
    buttons_asked: f64,
    edge_asked: f64,
    voiceover_runs: bool,
    rim_read_at: f64,
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            buttons_asked: f64::from(WINDOW_CHROME_OPACITY_UNTIL_ASKED),
            edge_asked: f64::from(WINDOW_CHROME_OPACITY_UNTIL_ASKED),
            voiceover_runs: false,
            rim_read_at: 1.0,
        }
    }
}

impl WindowChrome {
    /// Keeps what the app asked for the window's own buttons, from 0 to 1.
    pub const fn ask_buttons(&mut self, opacity: f32) {
        self.buttons_asked = opacity as f64;
    }

    /// Keeps what the app asked for the window's edge, from 0 to 1.
    pub const fn ask_edge(&mut self, opacity: f32) {
        self.edge_asked = opacity as f64;
    }

    /// Keeps whether `VoiceOver` runs.
    pub const fn follow_voiceover(&mut self, runs: bool) {
        self.voiceover_runs = runs;
    }

    /// How opaque the window's own buttons are now, from 0 to 1.
    #[must_use]
    pub const fn buttons_opacity(&self) -> f64 {
        self.unless_voiceover_runs(self.buttons_asked)
    }

    /// How opaque the window's edge is now, from 0 to 1.
    #[must_use]
    pub const fn edge_opacity(&self) -> f64 {
        self.unless_voiceover_runs(self.edge_asked)
    }

    const fn unless_voiceover_runs(&self, asked: f64) -> f64 {
        if self.voiceover_runs { 1.0 } else { asked }
    }

    /// What brings the window to those opacities, leaving out each part of the edge that was not found. The rim is read
    /// again only where its opacity changed, since the shadow is made again for it.
    pub fn changes(&mut self, found: WindowEdgeParts) -> Vec<WindowChromeChange> {
        let edge = self.edge_opacity();
        let mut changes = vec![WindowChromeChange::ButtonsOpacity(self.buttons_opacity())];
        if found.top_line {
            changes.push(WindowChromeChange::TopLineOpacity(edge));
        }
        if found.rim && self.rim_read_at.total_cmp(&edge).is_ne() {
            self.rim_read_at = edge;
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
