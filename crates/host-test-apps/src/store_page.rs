use geometry::Insets;
use interface_kit::{
    Alignment, FieldEnd, Length, Role, Store, StoreParts, Style, TextFieldEvents, TextFieldLook,
    TextFieldShape, TextLook, View, button, column, component, row, shown_when, store, text,
    text_field_following,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;

/// The last step of the store page's form.
pub const FORM_STEPS: u8 = 3;

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

const SMALL_BUTTON_STYLE: Style = Style {
    width: Length::Fixed(60.0),
    ..BUTTON_STYLE
};

/// What the store page's form does: its own action type, which only its store applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormAction {
    /// The name field holds this text after an edit.
    Draft(String),
    /// The stepper moved the step.
    Step(StepperAction),
    /// Done, or Return in the name field, sends the draft and the step up to the page.
    Done,
    /// Escape in the name field empties the draft.
    Cancelled,
}

/// What the form's stepper does: an action type of its own, which a plain function maps to the form's at its
/// boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepperAction {
    /// One step back, down to the first.
    Back,
    /// One step on, up to the last.
    Next,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FormModel {
    draft: String,
    step: u8,
}

#[derive(Clone, Copy, Debug)]
struct FormValues {
    draft: Reactive<String>,
    step: Reactive<u8>,
}

fn make_form_values(model: &FormModel) -> FormValues {
    FormValues {
        draft: Reactive::new("form draft", model.draft.clone()),
        step: Reactive::new("form step", model.step),
    }
}

fn stamp_form_values(model: &FormModel, values: &FormValues) {
    values.draft.set(model.draft.clone());
    values.step.set(model.step);
}

fn apply_form(mut model: FormModel, action: FormAction) -> (FormModel, Option<ControlsAction>) {
    match action {
        FormAction::Draft(text) => model.draft = text,
        FormAction::Step(StepperAction::Back) => model.step = model.step.saturating_sub(1).max(1),
        FormAction::Step(StepperAction::Next) => model.step = (model.step + 1).min(FORM_STEPS),
        FormAction::Cancelled => model.draft.clear(),
        FormAction::Done => {
            let done = ControlsAction::FormDone {
                name: model.draft.clone(),
                step: model.step,
            };
            return (model, Some(done));
        }
    }
    (model, None)
}

const fn form_field_ended(end: FieldEnd) -> FormAction {
    match end {
        FieldEnd::Submitted => FormAction::Done,
        FieldEnd::Cancelled => FormAction::Cancelled,
    }
}

const FORM_STORE: StoreParts<FormModel, FormValues, FormAction, ControlsAction> = StoreParts {
    model: FormModel {
        draft: String::new(),
        step: 1,
    },
    make_values: make_form_values,
    stamp_values: stamp_form_values,
    apply: apply_form,
};

fn stepper(step: Reactive<u8>) -> View<StepperAction> {
    let step_words = derived("step words", move || {
        format!("Step {} of {FORM_STEPS}", step.get())
    });
    row((
        button("Back")
            .named("back button")
            .describe(Role::Button, "Back")
            .style(SMALL_BUTTON_STYLE)
            .on_press(StepperAction::Back),
        text(TextLook::WORDS, step_words)
            .named("step words")
            .describe(Role::Text, step_words),
        button("Next")
            .named("next button")
            .describe(Role::Button, "Next")
            .style(SMALL_BUTTON_STYLE)
            .on_press(StepperAction::Next),
    ))
    .style(Style {
        gap: 8.0,
        align_children: Alignment::Centre,
        ..Style::ROW
    })
}

fn draft_words(draft: &String) -> String {
    if draft.is_empty() {
        "No Draft".to_owned()
    } else {
        format!("Draft {draft}")
    }
}

fn form(_: ()) -> View<ControlsAction> {
    let form: Store<FormModel, FormValues, FormAction, ControlsAction> = store("form", FORM_STORE);
    let values = form.values();
    column((
        text_field_following(
            "name field",
            "Name",
            TextFieldLook {
                shape: TextFieldShape::Rounded,
                leading: None,
                placeholder: "Untitled".to_owned(),
            },
            TextFieldEvents {
                edited: FormAction::Draft,
                finished: form_field_ended,
            },
            values.draft,
        )
        .style(Style {
            width: Length::Fixed(240.0),
            ..Style::COLUMN
        }),
        text(TextLook::WORDS, values.draft.map(draft_words))
            .named("draft words")
            .describe(Role::Text, values.draft.map(draft_words)),
        component("stepper", values.step, stepper).map_actions(FormAction::Step),
        button("Done")
            .named("done button")
            .describe(Role::Button, "Done")
            .style(BUTTON_STYLE)
            .on_press(FormAction::Done),
    ))
    .named("form")
    .style(Style {
        gap: 12.0,
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
    .sending_to(form)
}

fn form_button_label(open: bool) -> String {
    if open { "Close Form" } else { "Open Form" }.to_owned()
}

/// The store page: a button that opens and closes a form, the form, whose draft and step are a store in its scope,
/// and the words that say what the form's Done last sent up.
pub fn store_page(form_open: Reactive<bool>, done_words: Reactive<String>) -> View<ControlsAction> {
    column((
        button(form_open.map(|open| form_button_label(*open)))
            .named("form button")
            .describe(Role::Button, form_open.map(|open| form_button_label(*open)))
            .style(BUTTON_STYLE)
            .on_press(ControlsAction::ToggleForm),
        shown_when(form_open, "form shown", (), form),
        text(TextLook::WORDS, done_words)
            .named("done words")
            .describe(Role::Text, done_words),
    ))
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        gap: 12.0,
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}
