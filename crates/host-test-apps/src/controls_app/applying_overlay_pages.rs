use crate::controls_app::{ControlsAction, ControlsModel};
use crate::dialog_page::answered;

pub fn apply_to_overlay_pages(mut model: ControlsModel, action: ControlsAction) -> ControlsModel {
    match action {
        ControlsAction::MenuOpened(open) => model.open_menu = Some(open),
        ControlsAction::MenuChose(chosen) => model.chosen = Some(chosen),
        ControlsAction::MenuClosed => model.open_menu = None,
        ControlsAction::DialogAsked(asking) if model.fruit_name.is_some() => {
            model.asking = Some(asking);
        }
        ControlsAction::DialogAnswered(asking, answer) => {
            let (name, closes) = answered(model.fruit_name.take(), asking, &answer);
            model.fruit_name = name;
            if closes {
                model.asking = None;
            }
        }
        ControlsAction::DayPickerOpened(open) => model.open_day_picker = Some(open),
        ControlsAction::DaySet(day) => {
            model.day = day;
            model.open_day_picker = None;
        }
        ControlsAction::DayPickerClosed => model.open_day_picker = None,
        ControlsAction::AreaSized(height) => model.area_height = height,
        ControlsAction::Overlay(action) => model.overlay = model.overlay.apply(action),
        ControlsAction::Panel(action) => model.panel = model.panel.apply(action),
        ControlsAction::Sheet(action) => model.sheet = model.sheet.apply(action),
        _ => {}
    }
    model
}
