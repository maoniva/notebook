use host_apple::SheetChange;
use host_ios::{SheetPresence, SheetStep};

const SHOW: SheetChange = SheetChange::Show { height: 200.0 };
const SHOW_TALLER: SheetChange = SheetChange::Show { height: 300.0 };

#[test]
fn a_sheet_is_presented_given_another_height_and_dismissed_as_the_app_asks() {
    let mut presence = SheetPresence::default();

    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present { height: 200.0 })
    );
    assert_eq!(presence.asked(SHOW), None);
    assert_eq!(
        presence.asked(SHOW_TALLER),
        Some(SheetStep::GiveHeight { height: 300.0 })
    );
    assert_eq!(presence.asked(SheetChange::Close), Some(SheetStep::Dismiss));
}

#[test]
fn a_sheet_asked_for_while_the_last_one_leaves_is_presented_once_that_one_is_gone() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);

    assert_eq!(presence.asked(SHOW_TALLER), None);
    assert_eq!(presence.gone(), Some(SheetStep::Present { height: 300.0 }));
    assert_eq!(presence.asked(SheetChange::Close), Some(SheetStep::Dismiss));
}

#[test]
fn a_sheet_asked_for_and_closed_while_the_last_one_leaves_is_never_presented() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);
    presence.asked(SHOW_TALLER);

    assert_eq!(presence.asked(SheetChange::Close), None);
    assert_eq!(presence.gone(), None);
    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present { height: 200.0 })
    );
}

#[test]
fn closing_does_nothing_with_no_sheet_and_after_the_person_dismissed_it() {
    let mut presence = SheetPresence::default();

    assert_eq!(presence.asked(SheetChange::Close), None);
    presence.asked(SHOW);
    assert_eq!(presence.gone(), None);
    assert_eq!(presence.asked(SheetChange::Close), None);
    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present { height: 200.0 })
    );
}
