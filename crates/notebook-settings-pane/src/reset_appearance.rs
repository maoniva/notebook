use interface_kit::{
    ControlId, DialogAnswer, DialogBody, DialogButton, DialogButtonKind, DialogContent,
    DialogEvents, StoreParts, View, dialog, form_button, store,
};
use reactive_values::{Reactive, Readable, derived};

use crate::settings_pane::{SettingsPaneAction, SettingsPaneProps};

const RESET_DIALOG: ControlId = ControlId::new("reset appearance dialog", 0);
const CANCEL: u32 = 0;
const RESET: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
enum ResetAction {
    Ask,
    Answered(DialogAnswer),
}

pub fn reset_appearance<A: Clone + From<SettingsPaneAction> + 'static>(
    props: SettingsPaneProps,
) -> View<A> {
    let settings = props.settings;
    let any_changed = derived("settings pane has changes to reset", move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .is_some_and(|settings| settings.library != settings.defaults)
        })
    });
    let reset = store(
        "reset appearance",
        StoreParts {
            model: false,
            make_values: |asking| Reactive::new("reset appearance asking", *asking),
            stamp_values: |asking, value| value.set(*asking),
            apply: |_, action| match action {
                ResetAction::Ask => (true, None),
                ResetAction::Answered(answer) => (
                    false,
                    (answer.button == RESET).then(|| A::from(SettingsPaneAction::ResetAppearance)),
                ),
            },
        },
    );
    form_button(
        "settings pane reset appearance",
        "Reset Appearance",
        any_changed,
        ResetAction::Ask,
    )
    .overlay(reset.values(), "reset appearance dialog", (), |()| {
        dialog(
            derived("reset appearance dialog content", reset_dialog),
            DialogEvents {
                answered: ResetAction::Answered,
            },
        )
    })
    .sending_to(reset)
}

fn reset_dialog() -> DialogContent {
    DialogContent {
        id: RESET_DIALOG,
        title: "Reset Appearance?".to_owned(),
        message: Some("Every setting here goes back to its default.".to_owned()),
        body: DialogBody::Nothing,
        buttons: vec![
            DialogButton {
                key: CANCEL,
                label: "Cancel".to_owned(),
                kind: DialogButtonKind::Cancel,
            },
            DialogButton {
                key: RESET,
                label: "Reset".to_owned(),
                kind: DialogButtonKind::Destructive,
            },
        ],
    }
}
