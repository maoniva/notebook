use geometry::{Point, Rect};
use host_contract::{HostRequest, HostTime, PointerEvent, PointerKind, PointerPhase};
use interface_kit::{Eased, SidebarSide};
use notebook_editor::{Action, ChromeLevel, ChromeRegion, ChromeRegionSight, Sidebar};

use super::NotebookShell;
use super::sidebars::side_of;
use crate::theme::{CHROME_FADE, RESTING_OPACITY};

const CHROME_REGIONS: [ChromeRegion; 6] = [
    ChromeRegion::Sidebar(Sidebar::Notes),
    ChromeRegion::Sidebar(Sidebar::Info),
    ChromeRegion::SidebarButton(Sidebar::Notes),
    ChromeRegion::SidebarButton(Sidebar::Info),
    ChromeRegion::WindowButtons,
    ChromeRegion::WindowEdge,
];

const WINDOW_CHROME_OPACITY_UNTIL_ASKED: f32 = 1.0;

/// The opacity each chrome region is drawn at as it fades between levels, and where the mouse is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChromeFading {
    opacities: Option<[Eased; 6]>,
    pointer_at: Option<Point>,
    now: HostTime,
    window_buttons_opacity_asked: Option<f32>,
    window_edge_opacity_asked: Option<f32>,
}

impl ChromeFading {
    pub(super) fn opacity(&self, region: ChromeRegion) -> f64 {
        self.opacities
            .as_ref()
            .map_or(1.0, |opacities| opacities[place_of(region)].value(self.now))
    }

    fn is_still(&self) -> bool {
        self.opacities
            .iter()
            .flatten()
            .all(|opacity| opacity.is_still(self.now))
    }
}

impl NotebookShell {
    /// How opaque the chrome region is drawn now, from 0 to 1, or `None` where the host's pointer is a finger, whose
    /// chrome never fades.
    ///
    /// A frame draws a faded region as one picture, so this is how a script sees how far a fade has gone.
    #[must_use]
    pub fn chrome_opacity(&self, region: ChromeRegion) -> Option<f32> {
        self.sidebars.started_side_panels()?;
        Some(geometry::pixels_from_f64(
            self.sidebars.chrome.opacity(region),
        ))
    }

    pub(super) fn advance_chrome(&mut self, time: HostTime) {
        self.sidebars.chrome.now = self.sidebars.chrome.now.max(time);
        self.follow_chrome();
    }

    fn follow_chrome(&mut self) {
        if self.sidebars.started_side_panels().is_none() {
            return;
        }
        let chrome = self.model.chrome();
        let now = self.sidebars.chrome.now;
        let levels = CHROME_REGIONS.map(|region| {
            let rect = self.chrome_region_rect(region);
            let pointer_at = self.sidebars.chrome.pointer_at;
            let sight = match rect.filter(|rect| rect.size.width > 0.0) {
                None => ChromeRegionSight::Unseen,
                Some(rect) if pointer_at.is_some_and(|point| rect.contains(point)) => {
                    ChromeRegionSight::UnderPointer
                }
                Some(_) => ChromeRegionSight::Seen,
            };
            (
                opacity_at(chrome.level(region, sight)),
                sight == ChromeRegionSight::Unseen,
            )
        });
        let opacities = self.sidebars.chrome.opacities.get_or_insert_with(|| {
            levels.map(|(level, _)| Eased::still_easing(level, CHROME_FADE))
        });
        let mut changed = false;
        for (opacity, (level, taken_at_once)) in opacities.iter_mut().zip(levels) {
            if opacity.goal().total_cmp(&level).is_eq() {
                continue;
            }
            if taken_at_once {
                *opacity = Eased::still_easing(level, CHROME_FADE);
            } else {
                opacity.head_for(level, now);
                changed = true;
            }
        }
        if changed {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn ask_for_window_chrome_opacity(&mut self) {
        let chrome = &mut self.sidebars.chrome;
        let buttons = geometry::pixels_from_f64(chrome.opacity(ChromeRegion::WindowButtons));
        let edge = geometry::pixels_from_f64(chrome.opacity(ChromeRegion::WindowEdge));
        if is_new_opacity(&mut chrome.window_buttons_opacity_asked, buttons) {
            self.requests
                .push(HostRequest::SetWindowButtonsOpacity(buttons));
        }
        if is_new_opacity(&mut chrome.window_edge_opacity_asked, edge) {
            self.requests.push(HostRequest::SetWindowEdgeOpacity(edge));
        }
    }

    pub(super) fn follow_pointer_with_chrome(&mut self, pointer: &PointerEvent, time: HostTime) {
        if pointer.kind != PointerKind::Mouse || self.sidebars.started_side_panels().is_none() {
            return;
        }
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                self.sidebars.chrome.pointer_at = Some(pointer.position);
            }
            PointerPhase::Leave => self.sidebars.chrome.pointer_at = None,
            _ => return,
        }
        let chrome = self.model.chrome();
        if pointer.phase != PointerPhase::Leave && (chrome.is_hidden() || chrome.is_resting()) {
            self.apply_action(Action::ShowChrome, time);
        }
        let open = self.model.open_sidebars();
        let entered = [(Sidebar::Notes, open.notes), (Sidebar::Info, open.info)]
            .into_iter()
            .find(|(sidebar, open)| {
                *open
                    && !self.model.chrome().shows_in_full(*sidebar)
                    && self
                        .chrome_region_rect(ChromeRegion::Sidebar(*sidebar))
                        .is_some_and(|rect| rect.contains(pointer.position))
            });
        if let Some((sidebar, _)) = entered.filter(|_| pointer.phase != PointerPhase::Leave) {
            self.apply_action(Action::KeepSidebarInFull(sidebar), time);
        }
        self.advance_chrome(time);
    }

    pub(super) fn rest_chrome_for_scroll(&mut self, time: HostTime) {
        let chrome = self.model.chrome();
        if self.sidebars.started_side_panels().is_some()
            && (chrome.is_hidden() || !chrome.is_resting())
        {
            self.apply_action(Action::RestChrome, time);
        }
    }

    pub(super) fn chrome_frames(&mut self) {
        if !self.sidebars.chrome.is_still() {
            self.requests.push(HostRequest::Frame);
        }
    }

    /// How opaque the chrome region is drawn now, from 0 to 255.
    #[must_use]
    pub fn chrome_region_opacity(&self, region: ChromeRegion) -> u8 {
        geometry::opacity_nearest(self.sidebars.chrome.opacity(region) * 255.0)
    }

    pub(super) fn sidebar_opacity(&self, sidebar: Sidebar) -> u8 {
        if self.sidebars.started_side_panels().is_some() {
            self.chrome_region_opacity(ChromeRegion::Sidebar(sidebar))
        } else {
            u8::MAX
        }
    }

    fn chrome_region_rect(&self, region: ChromeRegion) -> Option<Rect> {
        let panels = self.sidebars.started_side_panels()?;
        let places = panels.places();
        match region {
            ChromeRegion::Sidebar(sidebar) => Some(match side_of(sidebar) {
                SidebarSide::Left => places.left.shown,
                SidebarSide::Right => places.right.shown,
            }),
            ChromeRegion::SidebarButton(sidebar) => Some(panels.button_place(side_of(sidebar))),
            ChromeRegion::WindowButtons | ChromeRegion::WindowEdge => {
                self.host_state.as_ref()?.area.window_buttons
            }
        }
    }
}

fn is_new_opacity(asked: &mut Option<f32>, opacity: f32) -> bool {
    let before = asked.unwrap_or(WINDOW_CHROME_OPACITY_UNTIL_ASKED);
    let is_new = before.total_cmp(&opacity).is_ne();
    if is_new {
        *asked = Some(opacity);
    }
    is_new
}

const fn opacity_at(level: ChromeLevel) -> f64 {
    match level {
        ChromeLevel::Hidden => 0.0,
        ChromeLevel::Resting => RESTING_OPACITY,
        ChromeLevel::Full => 1.0,
    }
}

const fn place_of(region: ChromeRegion) -> usize {
    match region {
        ChromeRegion::Sidebar(Sidebar::Notes) => 0,
        ChromeRegion::Sidebar(Sidebar::Info) => 1,
        ChromeRegion::SidebarButton(Sidebar::Notes) => 2,
        ChromeRegion::SidebarButton(Sidebar::Info) => 3,
        ChromeRegion::WindowButtons => 4,
        ChromeRegion::WindowEdge => 5,
    }
}
