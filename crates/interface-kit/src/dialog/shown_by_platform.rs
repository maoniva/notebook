use std::rc::Rc;

use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, HostRequest,
    PlatformAlert, ServiceRequest, ServiceResult,
};

use super::dialog_view::DialogTextProblem;
use super::{DialogAnswer, DialogBody, DialogButtonKind, DialogContent, DialogEvents};
use crate::over_everything::{OnceClosed, ShownByPlatform, UntilClosed};

/// A dialog the host's platform shows as an alert.
pub struct PlatformDialog<A> {
    content: DialogContent,
    cancel: u32,
    check: Option<DialogTextProblem>,
    events: DialogEvents<A>,
}

impl<A: 'static> PlatformDialog<A> {
    /// The dialog of `content`, or `None` for one that is the kit's on every host: one without a Cancel button, which
    /// an alert closed with no button pressed would leave unanswered.
    pub fn of(
        content: DialogContent,
        check: Option<DialogTextProblem>,
        events: DialogEvents<A>,
    ) -> Option<Rc<Self>> {
        let cancel =
            (content.buttons.iter()).find(|button| button.kind == DialogButtonKind::Cancel)?;
        Some(Rc::new(Self {
            cancel: cancel.key,
            content,
            check,
            events,
        }))
    }

    /// The alert, and what the dialog does until it closed for good.
    pub fn shown(self: &Rc<Self>) -> ShownByPlatform<A> {
        let (checking, closing) = (Rc::clone(self), Rc::clone(self));
        ShownByPlatform {
            service: self.alert(None),
            until_closed: UntilClosed {
                close: HostRequest::CloseAlert,
                field_checked: Some(Box::new(move |alert, text| {
                    HostRequest::AlertFieldChecked(alert, checking.check_of(text))
                })),
                once_closed: Box::new(move |result| closing.once_closed(result)),
            },
        }
    }

    fn alert(&self, answered_with: Option<&str>) -> ServiceRequest {
        let buttons = self.content.buttons.iter().map(|button| AlertButton {
            label: button.label.clone(),
            kind: platform_kind(button.kind),
        });
        ServiceRequest::ShowAlert(Box::new(PlatformAlert {
            title: self.content.title.clone(),
            message: self.content.message.clone(),
            field: self.field(answered_with),
            buttons: buttons.collect(),
        }))
    }

    fn field(&self, answered_with: Option<&str>) -> Option<AlertField> {
        let DialogBody::TextField {
            text,
            placeholder,
            label,
        } = &self.content.body
        else {
            return None;
        };
        let text = answered_with.unwrap_or(text);
        let mut check = self.check_of(text);
        if let (AlertFieldCheck::Refused { problem }, None) = (&mut check, answered_with) {
            *problem = None;
        }
        Some(AlertField {
            text: text.to_owned(),
            placeholder: placeholder.clone(),
            label: label.clone(),
            check,
        })
    }

    fn check_of(&self, text: &str) -> AlertFieldCheck {
        let problem = self.check.as_ref().and_then(|check| check(text));
        problem.map_or(AlertFieldCheck::Accepted, |problem| {
            AlertFieldCheck::Refused {
                problem: Some(problem),
            }
        })
    }

    fn once_closed(self: &Rc<Self>, result: &ServiceResult) -> OnceClosed<A> {
        let AlertAnswer { button, text } = match result {
            ServiceResult::AlertAnswered(answer) => answer.clone(),
            _ => AlertAnswer::default(),
        };
        let pressed = button
            .and_then(|place| self.content.buttons.get(place))
            .filter(|button| button.kind != DialogButtonKind::Cancel);
        let Some(pressed) = pressed else {
            return OnceClosed {
                actions: vec![self.answer(self.cancel, text)],
                shown_again_by: None,
            };
        };
        let refused = pressed.kind == DialogButtonKind::Default
            && (text.as_deref())
                .is_some_and(|text| self.check_of(text) != AlertFieldCheck::Accepted);
        let (dialog, answered_with) = (Rc::clone(self), text.clone());
        OnceClosed {
            actions: (!refused)
                .then(|| self.answer(pressed.key, text))
                .into_iter()
                .collect(),
            shown_again_by: Some(Box::new(move || dialog.alert(answered_with.as_deref()))),
        }
    }

    fn answer(&self, button: u32, text: Option<String>) -> A {
        (self.events.answered)(DialogAnswer { button, text })
    }
}

const fn platform_kind(kind: DialogButtonKind) -> AlertButtonKind {
    match kind {
        DialogButtonKind::Cancel => AlertButtonKind::Cancel,
        DialogButtonKind::Default => AlertButtonKind::Default,
        DialogButtonKind::Destructive => AlertButtonKind::Destructive,
    }
}
