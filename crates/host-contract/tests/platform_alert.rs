use host_contract::{AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, PlatformAlert};

fn rename_alert(check: AlertFieldCheck) -> PlatformAlert {
    PlatformAlert {
        title: "Rename Notebook".to_owned(),
        message: Some("Its notes stay as they are.".to_owned()),
        field: Some(AlertField {
            text: "Work".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Name".to_owned(),
            check,
        }),
        buttons: vec![AlertButton {
            label: "Rename".to_owned(),
            kind: AlertButtonKind::Default,
        }],
    }
}

#[test]
fn a_problem_with_the_text_shows_in_place_of_the_message() {
    let taken = rename_alert(AlertFieldCheck::Refused {
        problem: Some("There is already a notebook named “Work”.".to_owned()),
    });

    assert_eq!(
        taken.words_under_title(),
        Some("There is already a notebook named “Work”.")
    );
}

#[test]
fn the_message_shows_while_the_text_has_no_problem_to_show() {
    let accepted = rename_alert(AlertFieldCheck::Accepted);
    let refused_silently = rename_alert(AlertFieldCheck::Refused { problem: None });

    assert_eq!(
        accepted.words_under_title(),
        Some("Its notes stay as they are.")
    );
    assert_eq!(
        refused_silently.words_under_title(),
        Some("Its notes stay as they are.")
    );
}
