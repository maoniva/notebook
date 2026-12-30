use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlId, DIALOG_VERSIONS, DialogAnswer, DialogBody, DialogButton, DialogButtonKind,
    DialogContent, DialogEvents, Role, Version, VersionOnEachPlatform, View, column,
    dialog_checking_wanting, dialog_wanting,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::menu_page::{FILLS_ITS_PARENT, fill_paper, page_button, page_line};

/// Where the dialog page's Rename… button lies.
pub const RENAME_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the dialog page's Throw Away… button lies.
pub const THROW_AWAY_BUTTON: Rect = Rect::new(Point::new(160.0, 20.0), Size::new(120.0, 28.0));

/// Where the dialog page's Rename… button lies whose dialog is the kit's on an iPhone too.
pub const OUR_RENAME_BUTTON: Rect = Rect::new(Point::new(20.0, 100.0), Size::new(120.0, 28.0));

/// Where the dialog page's Throw Away… button lies whose dialog is the kit's on an iPhone too.
pub const OUR_THROW_AWAY_BUTTON: Rect = Rect::new(Point::new(160.0, 100.0), Size::new(150.0, 28.0));

const OURS_ON_IOS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Drawn,
    ..DIALOG_VERSIONS
};

const NAME_LINE: Point = Point::new(20.0, 64.0);
const DIALOG: ControlId = ControlId::new("fruit dialog", 0);
const CANCEL: u32 = 0;
const CONFIRM: u32 = 1;
const TAKEN_NAME: &str = "pears";

/// What the dialog page's dialog asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    /// A new name for the fruit.
    Rename,
    /// Whether to throw the fruit away.
    ThrowAway,
}

/// What the dialog page's dialog asks, and the versions of it its button wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogAsked {
    /// What it asks.
    pub asking: Asking,
    /// The versions wanted.
    pub wanted: VersionOnEachPlatform,
}

impl DialogAsked {
    const fn by_default(asking: Asking) -> Self {
        Self {
            asking,
            wanted: DIALOG_VERSIONS,
        }
    }

    const fn ours_on_ios(asking: Asking) -> Self {
        Self {
            asking,
            wanted: OURS_ON_IOS,
        }
    }
}

/// The dialog page's values: the fruit's name, if there is one, and what its dialog asks.
#[derive(Clone, Copy, Debug)]
pub struct DialogPageValues {
    pub name: Reactive<Option<String>>,
    pub asking: Reactive<Option<DialogAsked>>,
}

/// What is wrong with `name` as the fruit's new name.
pub fn problem_with(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        Some("A fruit needs a name.".to_owned())
    } else if name.eq_ignore_ascii_case(TAKEN_NAME) {
        Some("There is already a fruit named Pears.".to_owned())
    } else {
        None
    }
}

/// The fruit's name after its dialog answered `answer` to `asking`, and whether the dialog closes.
pub fn answered(
    name: Option<String>,
    asking: Asking,
    answer: &DialogAnswer,
) -> (Option<String>, bool) {
    if answer.button != CONFIRM {
        return (name, true);
    }
    match asking {
        Asking::Rename => {
            let text = answer.text.clone().unwrap_or_default();
            if problem_with(&text).is_some() {
                return (name, false);
            }
            (Some(text.trim().to_owned()), true)
        }
        Asking::ThrowAway => (None, true),
    }
}

fn button(key: u32, label: &str, kind: DialogButtonKind) -> DialogButton {
    DialogButton {
        key,
        label: label.to_owned(),
        kind,
    }
}

/// The words of the dialog page's line of the fruit's name.
pub fn name_words(name: Option<&String>) -> String {
    name.map_or_else(|| "No Fruit".to_owned(), |name| format!("Fruit: {name}"))
}

#[derive(Clone, Copy)]
struct DialogProps {
    name: Reactive<Option<String>>,
    wanted: VersionOnEachPlatform,
}

fn rename_dialog(props: DialogProps) -> View<ControlsAction> {
    let DialogProps { name, wanted } = props;
    let content = derived("rename dialog", move || DialogContent {
        id: DIALOG,
        title: "Rename Fruit".to_owned(),
        message: Some("Choose a new name for the fruit.".to_owned()),
        body: DialogBody::TextField {
            text: name.get().unwrap_or_default(),
            placeholder: "Name".to_owned(),
            label: "Name".to_owned(),
        },
        buttons: vec![
            button(CANCEL, "Cancel", DialogButtonKind::Cancel),
            button(CONFIRM, "Rename", DialogButtonKind::Default),
        ],
    });
    dialog_checking_wanting(
        wanted,
        content,
        true,
        |_, text| problem_with(text),
        DialogEvents {
            answered: |answer| ControlsAction::DialogAnswered(Asking::Rename, answer),
        },
    )
}

fn throw_away_dialog(props: DialogProps) -> View<ControlsAction> {
    let DialogProps { name, wanted } = props;
    let content = derived("throw away dialog", move || DialogContent {
        id: DIALOG,
        title: format!("Throw Away {}?", name.get().unwrap_or_default()),
        message: Some("It cannot be brought back.".to_owned()),
        body: DialogBody::Nothing,
        buttons: vec![
            button(CANCEL, "Cancel", DialogButtonKind::Cancel),
            button(CONFIRM, "Throw Away", DialogButtonKind::Destructive),
        ],
    });
    dialog_wanting(
        wanted,
        content,
        DialogEvents {
            answered: |answer| ControlsAction::DialogAnswered(Asking::ThrowAway, answer),
        },
    )
}

fn asking_in_a_dialog(
    button: View<ControlsAction>,
    label: &'static str,
    asked: DialogAsked,
    values: DialogPageValues,
) -> View<ControlsAction> {
    let DialogPageValues { name, asking } = values;
    let set_up = match asked.asking {
        Asking::Rename => rename_dialog,
        Asking::ThrowAway => throw_away_dialog,
    };
    button
        .describe(Role::Button, label)
        .on_press(ControlsAction::DialogAsked(asked))
        .overlay(
            derived("dialog open", move || asking.get() == Some(asked)),
            "fruit dialog",
            DialogProps {
                name,
                wanted: asked.wanted,
            },
            set_up,
        )
}

/// `button` as the button "Rename…" that asks for the fruit's new name in a dialog.
pub fn opening_rename_dialog(
    button: View<ControlsAction>,
    values: DialogPageValues,
) -> View<ControlsAction> {
    let asked = DialogAsked::by_default(Asking::Rename);
    asking_in_a_dialog(button, "Rename…", asked, values)
}

/// The dialog page: a line of text "Fruit: Apples" and four buttons, "Rename…", which asks for a new name in a dialog,
/// "Throw Away…", which asks before the fruit goes, and "Our Rename…" and "Our Throw Away…", which ask the same in the
/// kit's dialog on an iPhone whose platform shows alerts too. Each dialog is an overlay of the button it opens from.
pub fn dialog_page(values: DialogPageValues) -> View<ControlsAction> {
    let name = values.name;
    let line = derived("fruit name words", move || {
        name.with(|name| name_words(name.as_ref()))
    });
    column((
        opening_rename_dialog(
            page_button("rename button", "Rename…", RENAME_BUTTON),
            values,
        ),
        asking_in_a_dialog(
            page_button("throw away button", "Throw Away…", THROW_AWAY_BUTTON),
            "Throw Away…",
            DialogAsked::by_default(Asking::ThrowAway),
            values,
        ),
        asking_in_a_dialog(
            page_button("our rename button", "Our Rename…", OUR_RENAME_BUTTON),
            "Our Rename…",
            DialogAsked::ours_on_ios(Asking::Rename),
            values,
        ),
        asking_in_a_dialog(
            page_button(
                "our throw away button",
                "Our Throw Away…",
                OUR_THROW_AWAY_BUTTON,
            ),
            "Our Throw Away…",
            DialogAsked::ours_on_ios(Asking::ThrowAway),
            values,
        ),
        page_line("fruit name", line, NAME_LINE, 200.0),
    ))
    .named("dialog page")
    .style(FILLS_ITS_PARENT)
    .draw(fill_paper)
}
