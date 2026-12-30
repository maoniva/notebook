use drawing::Colour;
use geometry::Size;
use host_contract::{Frame, ModifierKey, Modifiers};
use host_test::ios_state;
use notebook_test_support::{DrawnShape, drawn_items};

use crate::support::{described_control, open_small_library_on, type_key};

const PHONE: Size = Size::new(390.0, 800.0);
const TICK: Size = Size::new(38.0, 38.0);
const ROW_EDGE: Colour = Colour {
    red: 55,
    green: 52,
    blue: 44,
    alpha: 31,
};

#[test]
fn the_tick_that_closes_the_settings_pane_in_its_sheet_keeps_its_hairline() {
    let (mut host, _library_folder) = open_small_library_on(ios_state(PHONE));
    host.refresh();
    type_key(&mut host, ",", Modifiers::NONE.with(ModifierKey::Command));
    host.refresh();
    let tick = described_control(&host, "settings pane done");
    let frame = host.force_frame();
    let sheet = frame.sheet.as_ref().expect("the settings pane is drawn");

    let hairlines = drawn_items(&Frame {
        size: PHONE,
        scale: frame.scale,
        display_list: sheet.display_list.clone(),
        sheet: None,
    })
    .iter()
    .filter(|item| {
        item.shape == DrawnShape::Stroke { width: 1.0 }
            && item.colour == ROW_EDGE
            && item.bounds.size == TICK
    })
    .count();

    assert_eq!((tick.label.as_str(), tick.rect.size), ("Done", TICK));
    assert_eq!(hairlines, 1);
}
