use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, HostRequest,
    PlatformAlert, RequestId, ServiceRequest, ServiceResult,
};

use super::{DialogAnswer, DialogBody, DialogButtonKind, DialogContent};

type ProblemWith<'check> = &'check dyn Fn(&str) -> Option<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum AlertProgress {
    ToAsk { answered_with: Option<String> },
    Asked(RequestId),
    Closed,
}

/// A dialog the host's platform shows as an alert, from the view's mounting until its opener closes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogShownByPlatform {
    content: DialogContent,
    cancel: u32,
    progress: AlertProgress,
}

impl DialogShownByPlatform {
    /// The dialog of `content`, not yet asked for, or `None` for one that is the kit's on every host: one that holds a
    /// calendar, which no alert does, or one without a Cancel button, which an alert closed with no button pressed
    /// would leave unanswered.
    pub fn of(content: DialogContent) -> Option<Self> {
        let cancel =
            (content.buttons.iter()).find(|button| button.kind == DialogButtonKind::Cancel)?;
        if matches!(content.body, DialogBody::Calendar(_)) {
            return None;
        }
        let cancel = cancel.key;
        Some(Self {
            cancel,
            content,
            progress: AlertProgress::ToAsk {
                answered_with: None,
            },
        })
    }

    pub const fn is_open(&self) -> bool {
        !matches!(self.progress, AlertProgress::Closed)
    }

    pub fn ask(
        &mut self,
        problem_with: ProblemWith<'_>,
        ask: &mut dyn FnMut(ServiceRequest) -> RequestId,
    ) {
        let AlertProgress::ToAsk { answered_with } = &self.progress else {
            return;
        };
        let alert = PlatformAlert {
            title: self.content.title.clone(),
            message: self.content.message.clone(),
            field: self.field(answered_with.as_deref(), problem_with),
            buttons: self
                .content
                .buttons
                .iter()
                .map(|button| AlertButton {
                    label: button.label.clone(),
                    kind: platform_kind(button.kind),
                })
                .collect(),
        };
        self.progress = AlertProgress::Asked(ask(ServiceRequest::ShowAlert(Box::new(alert))));
    }

    fn field(
        &self,
        answered_with: Option<&str>,
        problem_with: ProblemWith<'_>,
    ) -> Option<AlertField> {
        let DialogBody::TextField {
            text,
            placeholder,
            label,
        } = &self.content.body
        else {
            return None;
        };
        let text = answered_with.unwrap_or(text);
        let mut check = check_of(problem_with(text));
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

    /// What the host is told once the text in `alert`'s field has `problem`, or `None` when `alert` is not this one.
    pub fn check_changed(&self, alert: RequestId, problem: Option<String>) -> Option<HostRequest> {
        (self.progress == AlertProgress::Asked(alert))
            .then(|| HostRequest::AlertFieldChecked(alert, check_of(problem)))
    }

    pub fn close_unanswered(&mut self, requests: &mut Vec<HostRequest>) {
        if let AlertProgress::Asked(id) = self.progress {
            requests.push(HostRequest::CloseAlert(id));
        }
        self.progress = AlertProgress::Closed;
    }

    /// Takes the reply to the alert it asked for and gives what it answers, or `None` when `id` is not that alert's or
    /// the text it came with cannot be accepted. The alert is asked for again with that text unless Cancel closed it or
    /// the opener closes the dialog first.
    pub fn answer_of_reply(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
        problem_with: ProblemWith<'_>,
    ) -> Option<DialogAnswer> {
        if self.progress != AlertProgress::Asked(id) {
            return None;
        }
        let AlertAnswer { button, text } = match result {
            ServiceResult::AlertAnswered(answer) => answer.clone(),
            _ => AlertAnswer::default(),
        };
        let buttons = &self.content.buttons;
        let pressed = button
            .and_then(|place| buttons.get(place))
            .filter(|button| button.kind != DialogButtonKind::Cancel);
        let Some(pressed) = pressed else {
            self.progress = AlertProgress::Closed;
            return Some(answer_with(self.cancel, text));
        };
        self.progress = AlertProgress::ToAsk {
            answered_with: text.clone(),
        };
        let refused = pressed.kind == DialogButtonKind::Default
            && (text.as_deref()).is_some_and(|text| problem_with(text).is_some());
        (!refused).then(|| answer_with(pressed.key, text))
    }
}

const fn answer_with(button: u32, text: Option<String>) -> DialogAnswer {
    DialogAnswer {
        button,
        text,
        day: None,
    }
}

fn check_of(problem: Option<String>) -> AlertFieldCheck {
    problem.map_or(AlertFieldCheck::Accepted, |problem| {
        AlertFieldCheck::Refused {
            problem: Some(problem),
        }
    })
}

const fn platform_kind(kind: DialogButtonKind) -> AlertButtonKind {
    match kind {
        DialogButtonKind::Cancel => AlertButtonKind::Cancel,
        DialogButtonKind::Default => AlertButtonKind::Default,
        DialogButtonKind::Destructive => AlertButtonKind::Destructive,
    }
}
