use geometry::{Point, Rect, Size};

use super::{LaidOutItem, Menu, MenuItem, MenuItemKey, Panel};
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

const SUBMENU_PART: u64 = 1 << 32;

impl<K: MenuItemKey> Menu<K> {
    /// Adds itself while it is open, inside no control, as a [`Role::Menu`] with its items
    /// as [`Role::MenuItem`]s: `Disabled`, `On` for a check mark, `Focused` for the highlighted one, `Destructive`,
    /// and `Expanded` for the item whose submenu is open, which follows as a menu of its own inside it.
    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        if !self.is_open() {
            return;
        }
        let Some(menu) = self.panels.first() else {
            return;
        };
        let submenu = self.panels.get(1);
        descriptions.push(panel_description(self.id, None, &self.label, menu.rect));
        for index in 0..menu.items.len() {
            let id = ControlId::new(self.id.control, part_of(index, None));
            let expanded = submenu.is_some_and(|submenu| submenu.opened_from == Some(index));
            if let Some(description) = describe_item(
                menu,
                index,
                ItemIds {
                    item: id,
                    menu: self.id,
                },
                expanded,
            ) {
                descriptions.push(description);
            }
        }
        let Some((submenu, opened_from)) =
            submenu.and_then(|submenu| Some((submenu, submenu.opened_from?)))
        else {
            return;
        };
        let item_id = ControlId::new(self.id.control, part_of(opened_from, None));
        let submenu_id = ControlId::new(self.id.control, SUBMENU_PART * (opened_from as u64 + 1));
        let label = menu.items[opened_from].item.label().unwrap_or_default();
        descriptions.push(panel_description(
            submenu_id,
            Some(item_id),
            label,
            submenu.rect,
        ));
        for index in 0..submenu.items.len() {
            let id = ControlId::new(self.id.control, part_of(index, Some(opened_from)));
            if let Some(description) = describe_item(
                submenu,
                index,
                ItemIds {
                    item: id,
                    menu: submenu_id,
                },
                false,
            ) {
                descriptions.push(description);
            }
        }
    }
}

fn panel_description(
    id: ControlId,
    parent: Option<ControlId>,
    label: &str,
    rect: Rect,
) -> ControlDescription {
    ControlDescription {
        id,
        parent,
        role: Role::Menu,
        label: label.to_owned(),
        value: None,
        rect,
        states: ControlStates::NONE,
        place_in_set: None,
        steps: None,
        problem: None,
    }
}

fn part_of(index: usize, submenu_of: Option<usize>) -> u64 {
    let item = index as u64 + 1;
    submenu_of.map_or(item, |parent| SUBMENU_PART * (parent as u64 + 1) + item)
}

#[derive(Clone, Copy)]
struct ItemIds {
    item: ControlId,
    menu: ControlId,
}

fn describe_item<K: MenuItemKey>(
    panel: &Panel<K>,
    index: usize,
    ids: ItemIds,
    expanded: bool,
) -> Option<ControlDescription> {
    let laid_out: &LaidOutItem<K> = &panel.items[index];
    let highlighted = panel.highlighted == Some(index);
    let (states, value) = match &laid_out.item {
        MenuItem::Item {
            second_line,
            checked,
            enabled,
            destructive,
            ..
        } => (
            ControlStates::NONE
                .with_if(ControlState::Disabled, !enabled)
                .with_if(ControlState::On, *checked)
                .with_if(ControlState::Destructive, *destructive),
            second_line.clone(),
        ),
        MenuItem::Submenu { .. } => (
            ControlStates::NONE.with_if(ControlState::Expanded, expanded),
            None,
        ),
        MenuItem::Section => return None,
    };
    let top = panel.rect.origin.y + laid_out.top;
    let rect = Rect::new(
        Point::new(panel.rect.origin.x + panel.padding, top),
        Size::new(
            panel.padding.mul_add(-2.0, panel.rect.size.width),
            laid_out.height,
        ),
    );
    let shown = rect
        .overlap(panel.rect)
        .unwrap_or_else(|| Rect::new(rect.origin, Size::new(rect.size.width, 0.0)));
    Some(ControlDescription {
        id: ids.item,
        parent: Some(ids.menu),
        role: Role::MenuItem,
        label: laid_out.item.label()?.to_owned(),
        value,
        rect: shown,
        states: states.with_if(ControlState::Focused, highlighted),
        place_in_set: None,
        steps: None,
        problem: None,
    })
}
