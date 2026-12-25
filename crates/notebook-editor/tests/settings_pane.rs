use notebook_editor::{
    Action, InterfaceModel, NamedAction, OpenSidebars, TextRange, ToolbarShowing,
};
use notebook_model::SettingValue;
use notebook_settings::{NOTE_DATE_FORMAT, SettingsHolder};

use crate::interface_model::{FixedNotebook, apply, at, block_id};

fn block_of_eggs() -> FixedNotebook {
    FixedNotebook::of(&[(1, "Eggs")])
}

fn applied(model: &mut InterfaceModel, action: Action) -> bool {
    model
        .apply(action, &mut block_of_eggs())
        .expect("the action reads nothing")
        .taken
}

fn toggled(model: &mut InterfaceModel) -> bool {
    apply(model, NamedAction::ToggleSettingsPane, &mut block_of_eggs())
        .expect("the settings pane reads nothing")
        .taken
}

#[test]
fn its_action_opens_the_settings_pane_and_closes_it() {
    let mut model = InterfaceModel::new();
    let mut open = vec![model.settings_pane_open()];
    for _ in 0..2 {
        assert!(toggled(&mut model));
        open.push(model.settings_pane_open());
    }

    assert_eq!(open, [false, true, false]);
}

#[test]
fn the_panel_s_own_closing_closes_the_settings_pane_once() {
    let mut model = InterfaceModel::new();
    toggled(&mut model);

    let taken = [
        applied(&mut model, Action::CloseSettingsPane),
        applied(&mut model, Action::CloseSettingsPane),
    ];

    assert_eq!(taken, [true, false]);
    assert!(!model.settings_pane_open());
}

#[test]
fn the_toolbar_is_gone_while_the_settings_pane_is_open_and_back_as_it_closes() {
    let mut model = InterfaceModel::new();
    applied(&mut model, Action::ShowToolbar);
    let mut toolbar = vec![model.toolbar()];
    for _ in 0..2 {
        toggled(&mut model);
        toolbar.push(model.toolbar());
    }

    assert_eq!(
        toolbar,
        [
            ToolbarShowing::Shown,
            ToolbarShowing::Hidden,
            ToolbarShowing::Shown
        ]
    );
}

#[test]
fn opening_the_settings_pane_brings_back_the_chrome_typing_hid_and_typing_hides_none_while_it_is_open()
 {
    let mut model = InterfaceModel::new().with_open_sidebars(OpenSidebars::default());
    let typed = || Action::Type {
        over: TextRange {
            start: at(1, "Eggs", 0),
            end: at(1, "Eggs", 0),
        },
        text: "a".to_owned(),
    };
    applied(&mut model, typed());
    let mut hidden = vec![model.chrome().is_hidden()];
    toggled(&mut model);
    hidden.push(model.chrome().is_hidden());
    applied(&mut model, typed());
    hidden.push(model.chrome().is_hidden());

    assert_eq!(hidden, [true, false, false]);
}

#[test]
fn opening_the_settings_pane_puts_back_a_dragged_list_item() {
    let mut model = InterfaceModel::new();
    applied(&mut model, Action::LiftListItem(block_id(1)));

    toggled(&mut model);

    assert_eq!(model.dragged_list_item(), None);
}

#[test]
fn the_custom_format_s_text_is_kept_only_while_the_settings_pane_is_open() {
    let mut model = InterfaceModel::new();
    let edit = || Action::EditCustomNoteDateFormat(Some("d.M.yyQ".to_owned()));

    assert!(!applied(&mut model, edit()));
    assert_eq!(model.custom_note_date_format(), None);
    toggled(&mut model);
    assert!(applied(&mut model, edit()));
    assert_eq!(model.custom_note_date_format(), Some("d.M.yyQ"));
    toggled(&mut model);

    assert_eq!(model.custom_note_date_format(), None);
}

#[test]
fn setting_the_library_s_pattern_and_resetting_appearance_each_end_the_custom_format_s_text() {
    for ending in [
        Action::SetSetting {
            holder: SettingsHolder::Library,
            setting: &NOTE_DATE_FORMAT,
            value: SettingValue::Text("d.M.yy".to_owned()),
            settled: true,
        },
        Action::ResetAppearance,
    ] {
        let mut model = InterfaceModel::new();
        toggled(&mut model);
        applied(
            &mut model,
            Action::EditCustomNoteDateFormat(Some("d.M.yy".to_owned())),
        );

        applied(&mut model, ending);

        assert_eq!(model.custom_note_date_format(), None);
    }
}
