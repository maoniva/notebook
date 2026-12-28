use host_apple::SheetChange;
use host_ios::{SheetPresence, SheetStep};

const SHOW: SheetChange = SheetChange::Show {
    height: 200.0,
    after_a_close: false,
};
const SHOW_TALLER: SheetChange = SheetChange::Show {
    height: 300.0,
    after_a_close: false,
};

#[test]
fn a_sheet_is_presented_given_another_height_and_dismissed_as_the_app_asks() {
    let mut presence = SheetPresence::default();

    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 1
        })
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
    assert_eq!(
        presence.left(1),
        Some(SheetStep::Present {
            height: 300.0,
            number: 2
        })
    );
    assert_eq!(presence.asked(SheetChange::Close), Some(SheetStep::Dismiss));
}

#[test]
fn a_sheet_asked_for_and_closed_while_the_last_one_leaves_is_never_presented() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);
    presence.asked(SHOW_TALLER);

    assert_eq!(presence.asked(SheetChange::Close), None);
    assert_eq!(presence.left(1), None);
    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 2
        })
    );
}

#[test]
fn closing_does_nothing_with_no_sheet_and_after_the_person_dismissed_it() {
    let mut presence = SheetPresence::default();

    assert_eq!(presence.asked(SheetChange::Close), None);
    presence.asked(SHOW);
    assert_eq!(presence.dismissed(1), None);
    presence.dismissal_told();
    assert_eq!(presence.asked(SheetChange::Close), None);
    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 2
        })
    );
}

#[test]
fn a_sheet_the_person_dismissed_is_to_be_told_until_it_was() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    assert!(!presence.dismissal_is_untold());

    presence.dismissed(1);
    assert!(presence.dismissal_is_untold());

    presence.dismissal_told();
    assert!(!presence.dismissal_is_untold());
}

#[test]
fn what_the_app_asked_before_it_is_told_of_the_dismissal_brings_no_sheet() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.dismissed(1);

    assert_eq!(presence.asked(SHOW_TALLER), None);
    presence.dismissal_told();

    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 2
        })
    );
}

#[test]
fn a_sheet_the_app_closed_as_the_person_dragged_it_away_is_not_told_as_dismissed_and_makes_way_for_the_next()
 {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);
    presence.asked(SHOW_TALLER);

    assert_eq!(
        presence.dismissed(1),
        Some(SheetStep::Present {
            height: 300.0,
            number: 2
        })
    );
    assert!(!presence.dismissal_is_untold());
}

#[test]
fn late_word_of_a_sheet_that_is_gone_changes_nothing_of_the_next() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);
    presence.asked(SHOW_TALLER);
    assert_eq!(
        presence.dismissed(1),
        Some(SheetStep::Present {
            height: 300.0,
            number: 2
        })
    );

    assert_eq!(presence.left(1), None);
    assert_eq!(presence.dismissed(1), None);
    assert!(!presence.dismissal_is_untold());
    assert_eq!(presence.asked(SHOW_TALLER), None);
}

#[test]
fn a_sheet_asked_for_after_the_app_closed_the_last_is_presented_though_its_dismissal_was_untold() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.dismissed(1);

    assert_eq!(presence.asked(SheetChange::Close), None);
    assert!(!presence.dismissal_is_untold());
    assert_eq!(
        presence.asked(SHOW_TALLER),
        Some(SheetStep::Present {
            height: 300.0,
            number: 2
        })
    );
}

#[test]
fn a_sheet_closed_and_asked_for_again_at_once_is_presented_though_the_dismissal_of_the_last_was_untold()
 {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.dismissed(1);

    assert_eq!(
        presence.asked(SheetChange::Show {
            height: 300.0,
            after_a_close: true
        }),
        Some(SheetStep::Present {
            height: 300.0,
            number: 2
        })
    );
    assert!(!presence.dismissal_is_untold());
}

#[test]
fn a_sheet_closed_and_asked_for_again_at_once_stays_when_it_still_shows() {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);

    assert_eq!(
        presence.asked(SheetChange::Show {
            height: 200.0,
            after_a_close: true
        }),
        None
    );
}

fn with_a_sheet_that_waits_to_be_presented() -> SheetPresence {
    let mut presence = SheetPresence::default();
    presence.asked(SHOW);
    presence.asked(SheetChange::Close);
    presence.asked(SHOW_TALLER);
    presence.left(1);
    presence.presenting_waits();
    presence
}

#[test]
fn a_sheet_the_busy_host_could_not_present_is_presented_when_it_is_free() {
    let mut presence = with_a_sheet_that_waits_to_be_presented();

    assert_eq!(
        presence.waiting(),
        Some(SheetStep::Present {
            height: 300.0,
            number: 3
        })
    );
    assert_eq!(presence.waiting(), None);
}

#[test]
fn a_sheet_closed_while_it_waits_to_be_presented_is_never_presented_and_makes_way_for_the_next() {
    let mut presence = with_a_sheet_that_waits_to_be_presented();

    assert_eq!(presence.asked(SheetChange::Close), None);
    assert_eq!(presence.waiting(), None);
    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 3
        })
    );
}

#[test]
fn a_sheet_that_waits_to_be_presented_is_presented_at_the_height_asked_for_last() {
    let mut presence = with_a_sheet_that_waits_to_be_presented();

    assert_eq!(
        presence.asked(SHOW),
        Some(SheetStep::Present {
            height: 200.0,
            number: 3
        })
    );
    assert_eq!(presence.waiting(), None);
}
