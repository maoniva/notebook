use geometry::Size;
use interface_kit::PanesRoom;
use reactive_values::Readable;

use super::{Asked, room, started};

#[test]
fn a_value_worked_out_from_the_panes_places_follows_a_new_height() {
    let mut run = started();
    let worked_out = run.model.borrow().first_pane_worked_out;
    let first_pane = || worked_out.expect("it is made at set-up").get().content;
    assert_eq!(first_pane().size.height, 800.0);

    run.ask(
        Asked::LayOut(PanesRoom {
            area: Size::new(400.0, 500.0),
            ..room(400.0)
        }),
        0,
    );

    assert_eq!(first_pane().size.height, 500.0);
}
