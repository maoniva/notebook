use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::{HostRequest, HostTime, PointerEvent, PointerKind, PointerPhase};
use interface_kit::{Ease, Eased, Easing, SidebarSide};
use notebook_editor::{Action, ChromeLevel, ChromeRegion, Sidebar};

use super::NotebookApp;

const CHROME_FADE: Ease = Ease {
    millis: 400,
    easing: Easing::CubicInOut,
};

const RESTING_OPACITY: f64 = 0.3;

const CHROME_REGIONS: [ChromeRegion; 4] = [
    ChromeRegion::Sidebar(Sidebar::Notes),
    ChromeRegion::Sidebar(Sidebar::Info),
    ChromeRegion::SidebarButton(Sidebar::Notes),
    ChromeRegion::SidebarButton(Sidebar::Info),
];

/// The opacity each chrome region is drawn at as it fades between levels, and where the mouse is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChromeFading {
    opacities: Option<[Eased; 4]>,
    pointer_at: Option<Point>,
    now: HostTime,
}

impl ChromeFading {
    fn opacity(&self, region: ChromeRegion) -> f64 {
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

impl NotebookApp {
    /// How opaque the chrome region is drawn now, from 0 to 1, or `None` where the host's pointer is a finger, which
    /// has no sidebars beside the notebook view yet.
    ///
    /// A frame draws a faded region as one picture, so this is how a script sees how far a fade has gone.
    #[must_use]
    pub fn chrome_opacity(&self, region: ChromeRegion) -> Option<f32> {
        self.sidebars.sidebars.as_ref()?;
        Some(geometry::pixels_from_f64(
            self.sidebars.chrome.opacity(region),
        ))
    }

    pub(super) fn advance_chrome(&mut self, time: HostTime) {
        self.sidebars.chrome.now = self.sidebars.chrome.now.max(time);
        self.follow_chrome();
    }

    /// Heads each region for the level the model and the pointer now give it.
    pub(super) fn follow_chrome(&mut self) {
        if self.sidebars.sidebars.is_none() {
            return;
        }
        let chrome = self.model.chrome();
        let now = self.sidebars.chrome.now;
        let levels = CHROME_REGIONS.map(|region| {
            let rect = self.chrome_region_rect(region);
            let under_pointer = self
                .sidebars
                .chrome
                .pointer_at
                .is_some_and(|point| rect.is_some_and(|rect| rect.contains(point)));
            let unseen = rect.is_none_or(|rect| rect.size.width <= 0.0);
            (opacity_at(chrome.level(region, under_pointer)), unseen)
        });
        let opacities = self.sidebars.chrome.opacities.get_or_insert_with(|| {
            levels.map(|(level, _)| Eased::still_easing(level, CHROME_FADE))
        });
        let mut changed = false;
        for (opacity, (level, unseen)) in opacities.iter_mut().zip(levels) {
            if opacity.goal().total_cmp(&level).is_eq() {
                continue;
            }
            if unseen {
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

    /// Follows the mouse: a move brings back chrome that typing hid or a scroll rested, and the mouse entering an
    /// open sidebar keeps it in full.
    pub(super) fn follow_pointer_with_chrome(&mut self, pointer: &PointerEvent, time: HostTime) {
        if pointer.kind != PointerKind::Mouse || self.sidebars.sidebars.is_none() {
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
        self.follow_chrome();
    }

    /// Rests the chrome, as a scroll of the notebook view by the person does.
    pub(super) fn rest_chrome_for_scroll(&mut self, time: HostTime) {
        let chrome = self.model.chrome();
        if self.sidebars.sidebars.is_some() && (chrome.is_hidden() || !chrome.is_resting()) {
            self.apply_action(Action::RestChrome, time);
        }
    }

    pub(super) fn chrome_frames(&mut self) {
        if !self.sidebars.chrome.is_still() {
            self.requests.push(HostRequest::Frame);
        }
    }

    /// Adds `items`, drawn for `region`, at the opacity the region is drawn at now.
    pub(super) fn draw_faded_chrome(
        &self,
        region: ChromeRegion,
        items: DisplayList,
        display_list: &mut DisplayList,
    ) {
        let opacity = self.sidebars.chrome.opacity(region);
        let opacity = u8::try_from(geometry::whole_pixels_nearest(opacity * 255.0).clamp(0, 255))
            .unwrap_or(u8::MAX);
        match opacity {
            0 => {}
            u8::MAX => {
                for item in items.items() {
                    display_list.push(item.clone());
                }
            }
            _ => display_list.push(DisplayItem::Faded { opacity, items }),
        }
    }

    fn chrome_region_rect(&self, region: ChromeRegion) -> Option<Rect> {
        let sidebars = self.sidebars.sidebars.as_ref()?;
        let places = sidebars.places();
        match region {
            ChromeRegion::Sidebar(Sidebar::Notes) => Some(places.left.shown),
            ChromeRegion::Sidebar(Sidebar::Info) => Some(places.right.shown),
            ChromeRegion::SidebarButton(Sidebar::Notes) => sidebars.button_place(SidebarSide::Left),
            ChromeRegion::SidebarButton(Sidebar::Info) => sidebars.button_place(SidebarSide::Right),
        }
    }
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
    }
}
