use geometry::Point;
use host_contract::{HostTime, PointerEvent, PointerKind, PointerPhase};

use super::{ItemPlace, Menu, MenuItem, MenuItemKey, MenuResponse, Resting};

impl<K: MenuItemKey> Menu<K> {
    pub(super) fn take_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> MenuResponse<K> {
        let over = self.item_at(pointer.position);
        let on_a_panel = self.panel_at(pointer.position).is_some();
        let taken = MenuResponse {
            taken: true,
            ..MenuResponse::default()
        };
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if pointer.kind == PointerKind::Mouse || self.held.is_some() {
                    self.follow_mouse(over, time);
                }
                MenuResponse {
                    taken: on_a_panel || self.held.is_some(),
                    ..MenuResponse::default()
                }
            }
            PointerPhase::Down => {
                self.opening_press = false;
                if !on_a_panel {
                    return MenuResponse {
                        closed: true,
                        ..taken
                    };
                }
                self.press(over, pointer.position);
                taken
            }
            PointerPhase::Up => {
                let held = self.held.take();
                let opening_press = std::mem::replace(&mut self.opening_press, false);
                let released_on = match held {
                    Some(held) => over.filter(|&over| over == held),
                    None if opening_press => over,
                    None => None,
                };
                self.release_on(released_on, taken)
            }
            PointerPhase::Cancel => {
                self.held = None;
                taken
            }
            PointerPhase::Leave => MenuResponse {
                taken: on_a_panel,
                ..MenuResponse::default()
            },
        }
    }

    fn item_at(&self, point: Point) -> Option<ItemPlace> {
        let panel_index = self.panel_at(point)?;
        let panel = &self.panels[panel_index];
        let inside = point.y - panel.rect.origin.y;
        let item = panel.items.iter().position(|laid_out| {
            inside >= laid_out.top && inside < laid_out.top + laid_out.height
        })?;
        Some(ItemPlace {
            panel: panel_index,
            item,
        })
    }

    fn follow_mouse(&mut self, over: Option<ItemPlace>, time: HostTime) {
        let Some(over) = over else {
            let top = self.top_panel();
            if !self.submenu_is_open() || top > 0 {
                self.panels[top].highlighted = None;
            }
            return;
        };
        let item = &self.panels[over.panel].items[over.item].item;
        if !item.can_be_chosen() {
            self.panels[over.panel].highlighted = None;
            return;
        }
        let is_submenu = matches!(item, MenuItem::Submenu { .. });
        let already = self.panels[over.panel].highlighted == Some(over.item);
        self.panels[over.panel].highlighted = Some(over.item);
        if over.panel > 0 || already {
            if over.panel > 0 {
                self.resting = None;
            }
            return;
        }
        let submenu_open_from = self.panels.get(1).and_then(|submenu| submenu.opened_from);
        self.resting = match (is_submenu, submenu_open_from) {
            (true, Some(open)) if open == over.item => None,
            (true, _) => Some((Resting::OpensSubmenu(over.item), time)),
            (false, Some(_)) => Some((Resting::ClosesSubmenu, time)),
            (false, None) => None,
        };
    }

    fn press(&mut self, over: Option<ItemPlace>, point: Point) {
        let Some(over) = over else {
            return;
        };
        if over.panel == 0
            && self.submenu_is_open()
            && !self.panels[1].rect.contains(point)
            && self.panels[1].opened_from != Some(over.item)
        {
            self.close_submenu();
        }
        let item = &self.panels[over.panel].items[over.item].item;
        if !item.can_be_chosen() {
            return;
        }
        if over.panel == 0 && matches!(item, MenuItem::Submenu { .. }) {
            self.resting = None;
            self.open_submenu(over.item, false);
        }
        self.panels[over.panel].highlighted = Some(over.item);
        self.held = Some(over);
    }

    fn release_on(
        &self,
        released_on: Option<ItemPlace>,
        taken: MenuResponse<K>,
    ) -> MenuResponse<K> {
        let Some(place) = released_on else {
            return taken;
        };
        match &self.panels[place.panel].items[place.item].item {
            MenuItem::Item {
                key, enabled: true, ..
            } => MenuResponse {
                chosen: Some(*key),
                ..taken
            },
            _ => taken,
        }
    }
}
