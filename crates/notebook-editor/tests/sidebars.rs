use notebook_editor::{DatesRead, InterfaceModel, NamedAction, OpenSidebars, Sidebar};

use crate::interface_model::{FixedNotebook, STEPS, apply};

#[test]
fn the_notes_sidebar_is_open_at_a_first_launch_and_its_action_closes_and_opens_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut open = vec![model.open_sidebars()];
    for _ in 0..2 {
        let applied = apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Notes),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        assert!(applied.taken);
        open.push(model.open_sidebars());
    }
    let notes_only = OpenSidebars {
        notes: true,
        info: false,
    };
    assert_eq!(open, [notes_only, OpenSidebars::default(), notes_only]);
}

#[test]
fn the_sidebars_a_device_kept_replace_those_of_a_first_launch() {
    let kept = OpenSidebars {
        notes: false,
        info: true,
    };
    let model = InterfaceModel::new(13, STEPS).with_open_sidebars(kept);
    assert_eq!(model.open_sidebars(), kept);
}

#[test]
fn the_info_sidebar_s_action_opens_it_beside_the_notes_sidebar_and_closes_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut open = Vec::new();
    for _ in 0..2 {
        apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Info),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        open.push(model.open_sidebars());
    }
    let both = OpenSidebars {
        notes: true,
        info: true,
    };
    assert_eq!(open, [both, OpenSidebars::AT_FIRST_LAUNCH]);
}

#[test]
fn dates_read_in_full_until_their_action_switches_them_to_relative_and_back() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut read = vec![model.dates_read()];
    for _ in 0..2 {
        let applied = apply(&mut model, NamedAction::ToggleRelativeDates, &mut notebook)
            .expect("dates read nothing");
        assert!(applied.taken);
        read.push(model.dates_read());
    }
    assert_eq!(
        read,
        [DatesRead::Full, DatesRead::Relative, DatesRead::Full]
    );
}

#[test]
fn how_dates_read_on_a_device_replaces_the_full_dates_of_a_first_launch() {
    let model = InterfaceModel::new(13, STEPS).with_dates_read(DatesRead::Relative);
    assert_eq!(model.dates_read(), DatesRead::Relative);
}
